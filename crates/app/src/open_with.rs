//! Applications that can open a clip, and the temporary pictures they receive.

use crate::system;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSBundle, NSFileManager, NSString, NSURL};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

const DAY: i64 = 24 * 60 * 60 * 1_000;

pub enum Types {
    Images(Vec<String>),
    Files(Vec<PathBuf>),
    Link(Retained<NSURL>),
}

type AppUrl = Retained<NSURL>;
type ContentType = Retained<AnyObject>;

impl Types {
    /// Finds handlers by the kind of contents. A file URL never goes to Launch Services.
    pub fn apps(&self) -> Vec<AppUrl> {
        #[cfg(feature = "self-test")]
        crate::selftest::OPEN_LOOKUPS.set(crate::selftest::OPEN_LOOKUPS.get() + 1);
        let workspace = NSWorkspace::sharedWorkspace();
        let apps = match self {
            Self::Link(url) => {
                unique(workspace.URLForApplicationToOpenURL(url), workspace.URLsForApplicationsToOpenURL(url))
            }
            _ => {
                let mut seen = HashSet::new();
                let types: Option<Vec<_>> = match self {
                    Self::Images(utis) => utis.iter().map(|uti| content_type(uti)).collect(),
                    Self::Files(paths) => paths.iter().map(|p| type_of_file(p)).collect(),
                    Self::Link(_) => unreachable!(),
                };
                let Some(mut types) = types else { return Vec::new() };
                // SAFETY: all these objects are UTTypes, whose identifier is a string.
                types.retain(|kind| {
                    let identifier: Retained<NSString> = unsafe { msg_send![&**kind, identifier] };
                    seen.insert(identifier.to_string())
                });
                let Some((first, rest)) = types.split_first() else { return Vec::new() };
                // SAFETY: these are the AppKit methods taking a UTType and returning app URLs.
                let mut apps = unsafe {
                    unique(
                        msg_send![&*workspace, URLForApplicationToOpenContentType: &**first],
                        msg_send![&*workspace, URLsForApplicationsToOpenContentType: &**first],
                    )
                };
                for kind in rest {
                    let urls: Retained<NSArray<NSURL>> =
                        unsafe { msg_send![&*workspace, URLsForApplicationsToOpenContentType: &**kind] };
                    let ids: HashSet<_> = urls.iter().filter_map(|u| bundle_id(&u)).collect();
                    apps.retain(|(id, _)| ids.contains(id));
                }
                apps
            }
        };
        apps.into_iter().map(|(_, url)| url).collect()
    }
}

fn bundle_id(url: &NSURL) -> Option<String> {
    NSBundle::bundleWithURL(url)?.bundleIdentifier().map(|id| id.to_string())
}

fn unique(first: Option<AppUrl>, others: Retained<NSArray<NSURL>>) -> Vec<(String, AppUrl)> {
    let mut seen = HashSet::new();
    first
        .into_iter()
        .chain(others.iter())
        .filter_map(|url| bundle_id(&url).filter(|id| seen.insert(id.clone())).map(|id| (id, url)))
        .collect()
}

pub fn name(url: &NSURL) -> Option<String> {
    let path = url.path()?;
    let name = NSFileManager::defaultManager().displayNameAtPath(&path).to_string();
    Some(name.strip_suffix(".app").unwrap_or(&name).to_owned())
}

fn content_type(uti: &str) -> Option<ContentType> {
    // SAFETY: AppKit loads UTType. The selector takes a string and returns an optional UTType.
    unsafe { msg_send![class!(UTType), typeWithIdentifier: &*NSString::from_str(uti)] }
}

fn type_of_file(path: &Path) -> Option<ContentType> {
    let extension = path.extension().and_then(|e| e.to_str()).map(NSString::from_str);
    let folder = path.is_dir();
    let declared = |kind: &ContentType| -> bool {
        // SAFETY: the receiver is a UTType and isDeclared returns BOOL.
        unsafe { msg_send![&**kind, isDeclared] }
    };
    extension
        .and_then(|ext| {
            // SAFETY: both class methods take a filename extension and return an optional UTType.
            unsafe {
                if folder {
                    let package = content_type("com.apple.package")?;
                    msg_send![class!(UTType), typeWithFilenameExtension: &*ext, conformingToType: &*package]
                } else {
                    msg_send![class!(UTType), typeWithFilenameExtension: &*ext]
                }
            }
        })
        .filter(declared)
        .or_else(|| content_type(if folder { "public.folder" } else { "public.data" }))
}

/// The data directory may itself be a link chosen by the user. Opened is ours.
fn root(data: &Path, create: bool) -> io::Result<PathBuf> {
    let path = data.join("Opened");
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_dir() => return Ok(path),
        Ok(_) => fs::remove_file(&path)?,
        Err(e) if e.kind() == ErrorKind::NotFound && create => {}
        Err(e) => return Err(e),
    }
    fs::create_dir(&path)?;
    Ok(path)
}

pub fn new_folder(data: &Path, clip: i64) -> io::Result<PathBuf> {
    let root = root(data, true)?;
    let now = system::now();
    for n in 0.. {
        let path = root.join(format!("{clip}-{now}-{n}"));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

pub fn remove_copy(path: &Path) -> io::Result<()> {
    let folder: File = match OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY).open(path)
    {
        Ok(folder) => folder,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) if matches!(e.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) => return fs::remove_file(path),
        Err(e) => return Err(e),
    };
    folder.set_permissions(fs::Permissions::from_mode(0o700))?;
    fs::remove_dir_all(path)
}

/// A failed query must not mistake a clip for one that has been deleted.
pub fn sweep(data: &Path, all: bool, exists: impl Fn(i64) -> Option<bool>) -> io::Result<()> {
    let root = match root(data, false) {
        Ok(root) => root,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let now = system::now();
    let mut failed = None;
    for entry in fs::read_dir(&root)? {
        let remove = entry.and_then(|entry| {
            let name = entry.file_name();
            let known = name.to_str().and_then(|name| {
                let (clip, rest) = name.split_once('-')?;
                let (date, n) = rest.split_once('-')?;
                n.parse::<u64>().ok()?;
                Some((clip.parse().ok()?, date.parse::<i64>().ok()?))
            });
            let expired = || {
                known.is_none_or(|(clip, date)| {
                    !(0..DAY).contains(&now.saturating_sub(date)) || exists(clip) == Some(false)
                })
            };
            if all || !entry.file_type()?.is_dir() || expired() {
                remove_copy(&entry.path())?;
            }
            Ok(())
        });
        if let Err(e) = remove {
            failed.get_or_insert(e);
        }
    }
    if all && failed.is_none() {
        fs::remove_dir(root)?;
    }
    failed.map_or(Ok(()), Err)
}

//! Settings → History. The writer never holds the live SQLite database open.
use crate::{
    app::{self, app},
    maccy::{End, Outcome},
    strings::tr,
    system, views, voice,
};
use copylatch_core::{
    Store,
    history_file::{Exported, Flaw},
    room,
};
use objc2::{
    MainThreadMarker,
    rc::{Retained, autoreleasepool},
    sel,
};
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{
    NSArray, NSFileManager, NSObjectNSDelayedPerforming, NSSearchPathDirectory, NSSearchPathDomainMask, NSString,
    NSURL, ns_string,
};
use std::{
    cell::RefCell,
    collections::HashSet,
    ffi::{CStr, CString, c_void},
    fs, io,
    os::fd::AsRawFd,
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering::SeqCst},
        mpsc::{self, Receiver},
    },
    time::Duration,
};

pub fn question(mtm: MainThreadMarker) -> Retained<NSAlert> {
    let t = tr();
    let ask = app::alert(mtm, t.export_question, t.export_detail, None);
    app::add_answers(&ask, t.export, t.cancel, false);
    ask
}

pub fn export() {
    let mtm = app().main_thread();
    app().finish_deleting();
    if question(mtm).runModal() != NSAlertFirstButtonReturn {
        return;
    }
    let panel = NSSavePanel::savePanel(mtm);
    let stamp = views::file_stamp(system::now());
    let date = stamp.split_whitespace().next().unwrap_or_default();
    panel.setNameFieldStringValue(&NSString::from_str(&format!("Copylatch History {date}.copylatch")));
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_slice(&[ns_string!("copylatch")])));
    if panel.runModal() == NSModalResponseOK
        && let Some(path) = panel.URL().and_then(|u| u.to_file_path())
    {
        app().exports().start(path);
    }
}

pub fn import() {
    let panel = NSOpenPanel::openPanel(app().main_thread());
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_slice(&[ns_string!("copylatch")])));
    if panel.runModal() == NSModalResponseOK
        && let Some(path) = panel.URL().and_then(|u| u.to_file_path())
    {
        app().imports().start_file(path);
    }
}

type Answer = Result<Exported, Option<String>>;

pub fn export_alert(mtm: MainThreadMarker, result: &Answer) -> Retained<NSAlert> {
    let t = tr();
    match result {
        Ok(n) => {
            let detail = if n.missing == 0 { String::new() } else { (t.not_exported)(n.missing) };
            app::alert(mtm, &(t.exported)(n.clips), &detail, None)
        }
        Err(why) => app::alert(mtm, t.history_not_exported, why.as_deref().unwrap_or(t.disk_full), None),
    }
}

pub fn alert(mtm: MainThreadMarker, o: &Outcome) -> Retained<NSAlert> {
    let t = tr();
    let count = if o.new == 0 { t.nothing_new.into() } else { (t.imported)(o.new) };
    let mut detail = Vec::new();
    let title = match o.end {
        End::File(Flaw::Unreadable) => return app::alert(mtm, t.history_unreadable, "", None),
        End::File(Flaw::Other) => return app::alert(mtm, t.not_history, "", None),
        End::File(Flaw::Newer) => return app::alert(mtm, t.history_newer, t.history_update, None),
        End::Damaged | End::File(Flaw::Damaged) => {
            if o.new > 0 {
                detail.push(t.file_salvaged.into());
            }
            t.file_damaged
        }
        End::Whole => &count,
        _ => {
            if o.end == End::NoRoom {
                detail.push(t.disk_full.into());
            }
            t.import_stopped
        }
    };
    if o.end != End::Whole {
        detail.push(count.clone());
    }
    if o.left.private > 0 {
        detail.push((t.left_private)(o.left.private));
    }
    if o.left.unwanted > 0 {
        detail.push((t.left_unwanted)(o.left.unwanted));
        detail.push(t.history_limits.into());
    }
    if matches!(o.end, End::NoRoom | End::Stopped) {
        detail.push(t.import_again.into());
    }
    app::alert(mtm, title, &detail.join("\n"), None)
}

// A copy of the directory, even with its marker, belongs to whoever made it.
fn marker_name(opened: &fs::File) -> io::Result<CString> {
    Ok(CString::new(format!(".copylatch-snapshot-{}", opened.metadata()?.ino()))?)
}
const DATABASE: &CStr = c"history.sqlite";
const LOG: &CStr = c"history.sqlite-wal";

fn directory(folder: &Path) -> io::Result<fs::File> {
    fs::File::options().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW).open(folder)
}

fn still_here(folder: &Path, opened: &fs::File) -> io::Result<()> {
    let a = opened.metadata()?;
    let b = folder.symlink_metadata()?;
    if (a.dev(), a.ino()) != (b.dev(), b.ino()) {
        return Err(io::ErrorKind::NotFound.into());
    }
    Ok(())
}

/// Never remove a user's backup just because it has the same SQLite names.
pub fn clean(dir: &Path) -> io::Result<()> {
    let folder = dir.join("Export");
    match directory(&folder) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(opened) => remove_clone(&folder, &opened),
    }
}

fn remove_clone(folder: &Path, opened: &fs::File) -> io::Result<()> {
    let fd = opened.as_raw_fd();
    let name = marker_name(opened)?;
    let mut marker = std::mem::MaybeUninit::uninit();
    // SAFETY: fd stays open throughout. Every name is a single nul-terminated component.
    if unsafe { libc::fstatat(fd, name.as_ptr(), marker.as_mut_ptr(), libc::AT_SYMLINK_NOFOLLOW) } != 0 {
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::NotFound {
            return Err(e);
        }
        // Empty, it holds nothing of anybody's, and it would block every export: the disk was
        // full, or the app ended, just before the marker was made or after it was removed.
        if still_here(folder, opened).is_ok() {
            let _ = fs::remove_dir(folder);
        }
        return Ok(());
    }
    // SAFETY: fstatat succeeded above.
    let marker = unsafe { marker.assume_init() };
    if marker.st_mode & libc::S_IFMT != libc::S_IFREG
        || marker.st_size != 0
        || marker.st_uid != opened.metadata()?.uid()
    {
        return Ok(());
    }
    for name in [DATABASE, LOG, c"history.sqlite-shm", &name] {
        // SAFETY: unlinkat is relative to the same open directory, even if it moved.
        if unsafe { libc::unlinkat(fd, name.as_ptr(), 0) } != 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e);
            }
        }
    }
    still_here(folder, opened)?;
    match fs::remove_dir(folder) {
        Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => Ok(()),
        result => result,
    }
}

pub(crate) fn new_snapshot(folder: &Path) -> io::Result<fs::File> {
    fs::DirBuilder::new().mode(0o700).create(folder)?;
    let opened = directory(folder)?;
    if fs::read_dir(folder)?.next().is_some() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    still_here(folder, &opened)?;
    let name = marker_name(&opened)?;
    let fd = opened.as_raw_fd();
    let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_CLOEXEC;
    // SAFETY: openat creates a fresh file under the open directory.
    let marker = unsafe { libc::openat(fd, name.as_ptr(), flags, 0o600 as libc::c_int) };
    if marker < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: exclusive ownership of the descriptor returned by openat.
    unsafe { libc::close(marker) };
    Ok(opened)
}

#[test]
fn an_empty_folder_without_its_marker_does_not_block_exports() {
    let dir = std::env::temp_dir().join(format!("copylatch-marker-{}", std::process::id()));
    let folder = dir.join("Export");
    fs::create_dir_all(&folder).unwrap();
    // A full disk or a crash, before the marker was there or after it was gone.
    clean(&dir).unwrap();
    let retry = new_snapshot(&folder);
    fs::remove_dir_all(&dir).unwrap();
    assert!(retry.is_ok());
}

/// No open/close of the live files here: that would drop SQLite's process locks.
fn snapshot(dir: &Path, store: &Store) -> io::Result<fs::File> {
    let sources = store.export_files()?;
    clean(dir)?;
    let folder = dir.join("Export");
    let opened = new_snapshot(&folder)?;
    let fd = opened.as_raw_fd();
    for (from, to) in sources.iter().zip([DATABASE, LOG]) {
        let from = CString::new(from.as_os_str().as_bytes())?;
        // SAFETY: absolute source, open destination directory and two nul-terminated paths.
        if unsafe { libc::clonefileat(libc::AT_FDCWD, from.as_ptr(), fd, to.as_ptr(), 0) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    store.export_files()?;
    still_here(&folder, &opened)?;
    Ok(opened)
}

const GOING: u8 = 0;
const STOPPED: u8 = 1;
const PUBLISHING: u8 = 2;

struct Running {
    state: Arc<AtomicU8>,
    result: Receiver<Answer>,
}

#[derive(Default)]
pub struct Export {
    running: RefCell<Option<Running>>,
    pending: RefCell<Option<Answer>>,
}

extern "C" fn done(_: *mut c_void) {
    let export = app().exports();
    if export.receive() {
        app().refresh_transfers();
        app().store().release_memory();
        system::trim_memory();
        // Let the dispatch callback return before the modal alert.
        // SAFETY: a selector taking one object, defined on App.
        unsafe { app().performSelector_withObject_afterDelay(sel!(sayExport:), None, 0.0) };
    }
}

impl Export {
    pub fn is_running(&self) -> bool {
        self.running.borrow().is_some()
    }

    pub fn start(&self, to: PathBuf) {
        if self.is_running() || app().imports().is_running() || self.pending.borrow().is_some() {
            return;
        }
        let deleted = app().deleted();
        let dir = app().dir().to_owned();
        let snapshot = snapshot(&dir, &app().store());
        let opened = match snapshot {
            Ok(f) => f,
            Err(e) => {
                let _ = clean(&dir);
                app().alert(&export_alert(app().main_thread(), &Err(reason(e))));
                return;
            }
        };
        let state = Arc::new(AtomicU8::new(GOING));
        let (send, result) = mpsc::channel();
        self.running.replace(Some(Running { state: state.clone(), result }));
        std::thread::spawn(move || {
            let folder = dir.join("Export");
            let answer = autoreleasepool(|_| write(&folder, &opened, &to, &deleted, &state));
            let _ = remove_clone(&folder, &opened);
            system::trim_memory();
            if send.send(answer).is_ok() {
                system::on_main(done);
            }
        });
        app().refresh_transfers();
        voice::say(|| tr().exporting.into());
    }

    pub fn receive(&self) -> bool {
        let answer = self.running.borrow().as_ref().and_then(|r| r.result.try_recv().ok());
        let Some(answer) = answer else { return false };
        self.running.take();
        self.pending.replace(Some(answer));
        true
    }

    pub fn say(&self) {
        let Some(answer) = self.pending.take() else { return };
        app().alert(&export_alert(app().main_thread(), &answer));
    }

    pub fn finish(&self) -> bool {
        self.finish_with(Duration::from_secs(10))
    }

    pub fn finish_with(&self, timeout: Duration) -> bool {
        let complete = |a: Answer| a.is_ok_and(|n| n.missing == 0);
        let Some(r) = self.running.take() else { return self.pending.take().is_none_or(complete) };
        let answer = r.result.recv_timeout(timeout).ok().or_else(|| {
            r.state.compare_exchange(GOING, STOPPED, SeqCst, SeqCst).err()?;
            r.result.recv_timeout(Duration::from_secs(1)).ok()
        });
        let _ = clean(app().dir());
        answer.is_some_and(complete)
    }
}

fn reason(e: io::Error) -> Option<String> {
    (e.kind() != io::ErrorKind::StorageFull).then(|| e.to_string())
}

fn write(folder: &Path, opened: &fs::File, to: &Path, deleted: &HashSet<i64>, state: &AtomicU8) -> Answer {
    let url = NSURL::from_file_path(to).ok_or_else(|| Some(io::ErrorKind::InvalidInput.to_string()))?;
    let temp = NSFileManager::defaultManager()
        .URLForDirectory_inDomain_appropriateForURL_create_error(
            NSSearchPathDirectory::ItemReplacementDirectory,
            NSSearchPathDomainMask::UserDomainMask,
            Some(&url),
            true,
        )
        .map_err(|e| Some(e.localizedDescription().to_string()))?
        .to_file_path()
        .ok_or_else(|| Some(io::ErrorKind::InvalidInput.to_string()))?;
    let publish = || {
        let partial = temp.join("history.partial");
        let go = || state.load(SeqCst) == GOING;
        if !go() {
            return Err(None);
        }
        still_here(folder, opened).map_err(reason)?;
        let s = Store::open(&folder.join("history.sqlite")).map_err(|e| Some(e.to_string()))?;
        let size = s.usage().map_err(|e| Some(e.to_string()))?.1;
        if room(&partial).is_some_and(|free| free < size.saturating_add(100_000_000)) {
            return Err(None);
        }
        let out = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&partial).map_err(reason)?;
        let result = s
            .export(deleted, out, go, crate::incoming::free)
            .map_err(|e| (e.sqlite_error_code() != Some(copylatch_core::store::FULL)).then(|| e.to_string()))?
            .ok_or(None)?;
        drop(s);
        still_here(folder, opened).map_err(reason)?;
        #[cfg(feature = "self-test")]
        crate::selftest::history::hold_export(1);
        state.compare_exchange(GOING, PUBLISHING, SeqCst, SeqCst).map_err(|_| None)?;
        #[cfg(feature = "self-test")]
        crate::selftest::history::hold_export(2);
        fs::rename(&partial, to).map_err(reason)?;
        #[cfg(feature = "self-test")]
        crate::selftest::history::hold_export(3);
        Ok(result)
    };
    let result = publish();
    let _ = fs::remove_dir_all(temp);
    result
}

#[test]
fn cleanup_leaves_other_files_and_links_alone() {
    use std::os::unix::fs::symlink;
    let dir = std::env::temp_dir().join(format!("copylatch-clean-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let folder = dir.join("Export");
    fs::create_dir(&folder).unwrap();
    let ours = ["history.sqlite", "history.sqlite-wal", "history.sqlite-shm"].map(|n| folder.join(n));
    for f in &ours {
        fs::write(f, "old").unwrap();
    }
    let foreign = folder.join("mine");
    let link = folder.join("link");
    fs::write(&foreign, "mine").unwrap();
    symlink(&foreign, &link).unwrap();
    clean(&dir).unwrap();
    let intact = ours.iter().all(|p| p.exists());
    assert!(new_snapshot(&folder).is_err());
    let marker =
        folder.join(std::ffi::OsStr::from_bytes(marker_name(&directory(&folder).unwrap()).unwrap().as_bytes()));
    fs::write(&marker, "").unwrap();
    clean(&dir).unwrap();
    assert!(intact, "unmarked backup was deleted");
    assert!(ours.iter().all(|p| !p.exists()) && link.is_symlink() && fs::read(&foreign).unwrap() == b"mine");
    // Swap the directory after opening it. The cleanup must stay with the original.
    fs::write(&marker, "").unwrap();
    fs::write(&ours[0], "clone").unwrap();
    let opened = directory(&folder).unwrap();
    let moved = dir.join("moved");
    fs::rename(&folder, &moved).unwrap();
    fs::write(dir.join("history.sqlite"), "live").unwrap();
    symlink(&dir, &folder).unwrap();
    assert!(remove_clone(&folder, &opened).is_err());
    assert!(!moved.join("history.sqlite").exists() && dir.join("history.sqlite").exists());

    assert!(clean(&dir).is_err() && folder.is_symlink() && dir.join("history.sqlite").exists());
    fs::remove_dir_all(&dir).unwrap();
}

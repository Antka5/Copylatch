//! Reads the text inside images, with the text recognition of macOS.
//!
//! It takes more than 100 MB and does not give them all back, so it happens in another
//! process: this same program, called with an argument nobody else uses. It gets one
//! image, writes the text and ends. The app itself never uses that framework.
//!
//! A picture comes from anywhere, and decoding it is where an attack would begin. So that
//! process runs in a sandbox, `reader.sb`, and says when it is there: only then it gets the
//! picture. Where the sandbox does not start, `ask` says what is read without it.
//!
//! There is no list of what to do in memory: the history knows which images have not
//! been read. Those just copied are read at once, the others while nobody uses the Mac.

use crate::app::app;
use crate::images::{self, CgImage};
use crate::system;
use copylatch_core::reading::{self, Area, Line, Piece};
use objc2::msg_send;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::{
    NSArray, NSBundle, NSDictionary, NSError, NSProcessInfo, NSRect, NSSearchPathDirectory, NSSearchPathDomainMask,
    NSSearchPathForDirectoriesInDomains, NSString,
};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::{OsString, c_void};
use std::fs::File;
use std::io::{Error, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

pub const ARGUMENT: &str = "--read-image";
/// After the other one: writes a byte before anything else. Without it nothing changes,
/// because during an update an older app may start this program, or this app an older one.
pub const SAY_READY: &str = "--say-ready";
/// How long the sandbox may take to start. It takes a few hundredths of a second.
const PATIENCE: Duration = Duration::from_secs(30);

/// Seconds after which macOS ends a reading that never does. The first one
/// prepares the model and has taken 37 on a fast Mac: nothing waits for it, but cutting
/// it short would make it start over every time.
const LONGEST: u32 = 600;
/// More text than an image can hold, in bytes.
const MOST_TEXT: u64 = 1_000_000;
/// Pixels to look at, more than the largest screens have. Beyond, the image is made
/// smaller first.
const MOST_PIXELS: f64 = 24_000_000.0;

/// Seconds without keys or mouse after which nobody is using the Mac.
const IDLE: f64 = 60.0;
const SECOND: i64 = 1000;
/// Between an old image and the next.
const PAUSE: i64 = 5 * SECOND;
/// After a failure, which may come from the Mac and not from the image.
const REST: i64 = 10 * 60 * SECOND;

/// Whether a sandbox has started since the app opened. Then it does on this Mac.
pub static STARTED: AtomicBool = AtomicBool::new(false);

const FIND_CODES: &str = "--find-codes";
type Reading = (String, String);
type Answer = (i64, Result<Reading, String>);

pub struct Reader {
    /// The folder of the history, without links, as it was when the history was opened.
    folder: Option<PathBuf>,
    answers: (Sender<Answer>, Receiver<Answer>),
    /// One image at a time.
    busy: Cell<bool>,
    /// Just copied, or deleted while they were read. Those that are deleted wait here to be
    /// brought back. After a restart they are like all the others.
    fresh: RefCell<VecDeque<i64>>,
    /// Whether there may be others to read.
    others: Cell<bool>,
    /// The others wait until then.
    not_before: Cell<i64>,
    /// Self-tests read only when they say so, or the work would disturb the others.
    #[cfg(feature = "self-test")]
    held: Cell<bool>,
}

extern "C" fn answers_ready(_: *mut c_void) {
    app().reader().receive();
}

impl Reader {
    pub fn new(folder: &Path) -> Reader {
        Reader {
            folder: folder.canonicalize().ok(),
            answers: channel(),
            busy: Cell::new(false),
            fresh: RefCell::default(),
            others: Cell::new(true),
            // Leaves the Mac alone while it starts up.
            not_before: Cell::new(system::now() + 60 * SECOND),
            #[cfg(feature = "self-test")]
            held: Cell::new(true),
        }
    }

    fn wanted(&self) -> bool {
        #[cfg(feature = "self-test")]
        if self.held.get() && !app().live() {
            return false;
        }
        app().settings().read_images
    }

    /// An image has just been stored.
    pub fn copied(&self, id: i64) {
        if self.wanted() {
            self.fresh.borrow_mut().push_back(id);
            self.read_fresh();
        }
    }

    /// The user turned this on or off. What was already read stays.
    pub fn switched(&self) {
        self.fresh.borrow_mut().clear();
        self.others.set(true);
    }

    /// Images have come that nobody copied.
    pub fn look_again(&self) {
        self.others.set(true);
    }

    /// Something deleted is back.
    pub fn undone(&self) {
        self.others.set(true);
        self.read_fresh();
    }

    /// Called all the time: must cost nothing when there is nothing to do.
    pub fn read_others_if_idle(&self) {
        let ready = self.others.get() && !self.busy.get() && system::now() >= self.not_before.get();
        if ready && system::idle_seconds() >= IDLE && !NSProcessInfo::processInfo().isLowPowerModeEnabled() {
            self.read_others();
        }
    }

    /// Reads one of the images that were there before.
    pub fn read_others(&self) {
        if self.busy.get() || !self.wanted() {
            return;
        }
        match app().store().unread_image_but(&app().deleted()) {
            Ok(Some(id)) => self.read(id),
            Ok(None) => self.others.set(false),
            Err(e) => {
                eprintln!("copylatch: cannot look for images to read: {e}");
                self.others.set(false);
            }
        }
    }

    fn read_fresh(&self) {
        while !self.busy.get() {
            let deleted = app().deleted();
            let next = self.fresh.borrow().iter().position(|id| !deleted.contains(id));
            let Some(id) = next.and_then(|i| self.fresh.borrow_mut().remove(i)) else { return };
            // Copied again, it has nothing new to say.
            if !app().store().is_read(id).unwrap_or(true) {
                self.read(id);
            }
        }
    }

    fn read(&self, id: i64) {
        let images = match app().store().images(id) {
            Ok(all) => all,
            Err(e) => return eprintln!("copylatch: cannot read a clip: {e}"),
        };
        let private = self.folder.clone().zip(app().store().file());
        let private = private.map(|(folder, file)| Private { folder, file });
        // It may be what stopped a reader that had it. In doubt, it is.
        let failed = app().store().has_failed(id).unwrap_or(true);
        self.busy.set(true);
        let send = self.answers.0.clone();
        std::thread::spawn(move || {
            let texts = images.into_iter().try_fold((String::new(), String::new()), |(mut words, mut links), image| {
                let (text, codes) = ask(image, private.as_ref(), failed)?;
                for (all, part) in [(&mut words, text), (&mut links, codes)] {
                    if !part.is_empty() {
                        if !all.is_empty() {
                            all.push('\n');
                        }
                        all.push_str(&part);
                    }
                }
                Ok((words, links))
            });
            let _ = send.send((id, texts));
            system::trim_memory();
            system::on_main(answers_ready);
        });
    }

    fn receive(&self) {
        while let Ok((id, found)) = self.answers.1.try_recv() {
            self.busy.set(false);
            self.not_before.set(system::now() + if found.is_ok() { PAUSE } else { REST });
            // Turned off in the meantime: it is as if it had not started. But a failure is
            // written all the same, because `ask` must know of it.
            if !self.wanted() && found.is_ok() {
                continue;
            }
            if let Err(why) = &found {
                eprintln!("copylatch: cannot read an image: {why}");
                // It gets other chances, when nobody uses the Mac.
                self.others.set(true);
            } else if app().deleted().contains(&id) {
                // Nothing of it is written, unless it comes back. Then it is read again.
                self.fresh.borrow_mut().push_back(id);
                continue;
            }
            let text = found.as_ref().ok().map(|r| r.0.as_str());
            let codes = found
                .as_ref()
                .map(|r| reading::addresses(r.1.split('\n'), app().settings().hide_secrets))
                .unwrap_or_default();
            if let Err(e) = app().store().set_image_text(id, text, &codes) {
                eprintln!("copylatch: cannot keep the text of an image: {e}");
                self.others.set(false);
            } else if !codes.is_empty() || text.is_some_and(|t| !t.is_empty()) {
                app().with_panel(|p| p.text_found(id));
            }
        }
        self.read_fresh();
    }

    #[cfg(feature = "self-test")]
    pub fn hold(&self, held: bool) {
        self.held.set(held);
    }

    #[cfg(feature = "self-test")]
    pub fn is_busy(&self) -> bool {
        self.busy.get()
    }
}

// MARK: Off the main thread

/// What the other process must not see.
pub struct Private {
    pub folder: PathBuf,
    /// The history, which may be elsewhere if there is a link in the folder.
    pub file: PathBuf,
}

/// How the other process is started in its sandbox.
pub struct Launch {
    pub tool: PathBuf,
    pub profile: String,
    pub program: PathBuf,
    pub arguments: Vec<OsString>,
    /// The name that macOS gives to the folders where Vision keeps what it prepares.
    pub name: String,
    /// Where those folders are.
    pub caches: PathBuf,
    pub compiled: PathBuf,
    pub private: Private,
    pub patience: Duration,
}

impl Launch {
    pub fn new(program: &Path, private: &Private) -> Result<Launch, Error> {
        let name = NSBundle::mainBundle().bundleIdentifier();
        let name = name.unwrap_or_else(|| NSProcessInfo::processInfo().processName()).to_string();
        let caches = NSSearchPathForDirectoriesInDomains(
            NSSearchPathDirectory::CachesDirectory,
            NSSearchPathDomainMask::UserDomainMask,
            true,
        );
        let caches = caches.firstObject().map(|p| PathBuf::from(p.to_string())).unwrap_or_default();
        // Without it Vision could not make its own in there.
        std::fs::create_dir_all(&caches)?;
        Ok(Launch {
            tool: "/usr/bin/sandbox-exec".into(),
            profile: include_str!("reader.sb").into(),
            program: program.into(),
            arguments: [ARGUMENT, SAY_READY, FIND_CODES].map(OsString::from).into(),
            name,
            caches,
            compiled: compiled()?,
            private: Private { folder: private.folder.clone(), file: private.file.clone() },
            patience: PATIENCE,
        })
    }

    /// Starts it, and waits until it says that it is there. After an error there is no process.
    pub fn start(&self) -> Result<Child, Error> {
        // The rules are about real places. But the last folder keeps its name even if it is a
        // link: following it would open to writing whatever it leads to.
        let own = |parent: &Path| parent.canonicalize().map(|p| p.join(&self.name));
        let program = self.program.canonicalize()?;
        let (folder, file) = (self.private.folder.clone(), self.private.file.clone());
        let places = [
            ("PROGRAM", program.clone()),
            ("PREPARED", own(&self.caches)?),
            ("COMPILED", own(&self.compiled)?),
            ("HISTORY", folder),
            ("FILE", file),
        ];
        let mut command = Command::new(&self.tool);
        command.arg("-p").arg(&self.profile);
        for (key, place) in places {
            let mut value = OsString::from(format!("{key}="));
            value.push(place);
            command.arg("-D").arg(value);
        }
        let mut child = with_pipes(command.arg(program).args(&self.arguments))?;
        let why = match said_ready(&mut child, self.patience) {
            Ok(true) => {
                STARTED.store(true, Relaxed);
                return Ok(child);
            }
            Ok(false) => None,
            Err(e) => Some(e),
        };
        let _ = child.kill();
        let status = child.wait()?;
        Err(why.unwrap_or_else(|| Error::other(status.to_string())))
    }
}

/// Where macOS keeps, for this user, what Metal compiles.
fn compiled() -> Result<PathBuf, Error> {
    let mut path = vec![0u8; libc::PATH_MAX as usize];
    // SAFETY: it writes no more than the room there is, and says how much it needed.
    let long = unsafe { libc::confstr(libc::_CS_DARWIN_USER_CACHE_DIR, path.as_mut_ptr().cast(), path.len()) };
    if long < 2 || long > path.len() {
        return Err(Error::other("no folder for caches"));
    }
    path.truncate(long - 1);
    Ok(OsString::from_vec(path).into())
}

pub fn with_pipes(command: &mut Command) -> Result<Child, Error> {
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
}

/// Whether the first byte came, before the end of the process.
fn said_ready(child: &mut Child, patience: Duration) -> Result<bool, Error> {
    let Some(output) = child.stdout.as_mut() else { return Ok(false) };
    let end = std::time::Instant::now() + patience;
    loop {
        let left = end.saturating_duration_since(std::time::Instant::now()).as_millis() as i32;
        let mut look = libc::pollfd { fd: output.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one descriptor, which is open.
        match unsafe { libc::poll(&mut look, 1, left) } {
            0 => return Err(Error::other("it does not answer")),
            -1 if Error::last_os_error().raw_os_error() == Some(libc::EINTR) => {}
            -1 => return Err(Error::last_os_error()),
            _ => return output.read(&mut [0]).map(|n| n == 1),
        }
    }
}

/// Has another process read an image and waits for the answer. The image goes through a
/// pipe: it is never in a file, where others could find it.
///
/// Without a sandbox only if that does not start, which happens before the picture is sent.
/// And only if none has started since the app opened, and the clip has never `failed`: a
/// picture that stopped its reader must not get another one outside.
///
/// It would, on a Mac where the sandbox has stopped starting, if the failure was lost: the
/// app ended before it was written, or could not write it, or a damaged history was
/// recovered, or the clip was deleted and the picture copied again.
fn ask(image: Vec<u8>, private: Option<&Private>, failed: bool) -> Result<Reading, String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let launch = private.ok_or_else(|| Error::other("no place for the history")).and_then(|p| Launch::new(&program, p));
    #[cfg(feature = "self-test")]
    let launch = launch.map(crate::selftest::rehearsed);
    let child = match launch.and_then(|l| l.start()) {
        Ok(child) => child,
        Err(why) if failed || STARTED.load(Relaxed) => return Err(format!("its sandbox does not start: {why}")),
        Err(why) => {
            eprintln!("copylatch: an image is read without a sandbox, which does not start: {why}");
            #[cfg(feature = "self-test")]
            crate::selftest::OUTSIDE.fetch_add(1, Relaxed);
            with_pipes(Command::new(program).args([ARGUMENT, FIND_CODES])).map_err(|e| e.to_string())?
        }
    };
    text_from(child, image)
}

/// Sends the image and waits for its text.
pub fn text_from(mut child: Child, image: Vec<u8>) -> Result<Reading, String> {
    let (input, output) = (child.stdin.take(), child.stdout.take());
    let (Some(mut input), Some(output)) = (input, output) else { return Err("no pipes".into()) };
    let sent = input.write_all(&(image.len() as u64).to_le_bytes()).and_then(|()| input.write_all(&image));
    // It may take a while, and the other process has its own copy now.
    drop(image);
    let mut text = Vec::new();
    let read = output.take(MOST_TEXT).read_to_end(&mut text);
    // Open until now, because the other process ends with it: if the app quits, or is
    // killed, the reading does not go on without it.
    drop(input);
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(status.to_string());
    }
    sent.and(read).map_err(|e| e.to_string())?;
    Ok(decode(&text))
}

/// Older readers send only words. Never repair a damaged or incomplete address.
fn decode(bytes: &[u8]) -> Reading {
    let mut parts = bytes.split(|&b| b == 0);
    let text = String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned();
    parts.next_back();
    (text, reading::addresses(parts.filter_map(|p| std::str::from_utf8(p).ok()), false))
}

fn encode(mut text: String, codes: &str) -> String {
    text.retain(|c| c != '\0');
    if text.len() + codes.len() + 2 <= MOST_TEXT as usize {
        text.push('\0');
        for url in codes.lines() {
            text.push_str(url);
            text.push('\0');
        }
    }
    text
}

// MARK: In the other process

/// All that the other process does: an image comes in, its text goes out.
pub fn read_and_exit() -> ! {
    // SAFETY: plain C calls about this very process. Closing files is left to macOS.
    let (mut input, mut output) = unsafe {
        // In the background: slow cores, and everything else goes first.
        libc::setpriority(libc::PRIO_DARWIN_PROCESS, 0, libc::PRIO_DARWIN_BG);
        libc::alarm(LONGEST);
        (File::from_raw_fd(0), File::from_raw_fd(1))
    };
    if std::env::args_os().nth(2).is_some_and(|a| a == SAY_READY) && output.write_all(b"!").is_err() {
        exit(1);
    }
    let mut length = [0; 8];
    let mut image = Vec::new();
    let whole = input.read_exact(&mut length).is_ok() && {
        let length = u64::from_le_bytes(length);
        (&input).take(length).read_to_end(&mut image).is_ok_and(|n| n as u64 == length)
    };
    if !whole {
        exit(1);
    }
    std::thread::spawn(move || {
        // Nothing else ever comes: this returns when the app is no longer there.
        let _ = input.read(&mut [0]);
        exit(1);
    });
    let codes = std::env::args_os().skip(2).any(|a| a == FIND_CODES);
    let done = match recognize(&image, codes) {
        Ok(text) => output.write_all(text.as_bytes()).is_ok(),
        Err(why) => {
            eprintln!("copylatch: {why}");
            false
        }
    };
    exit(i32::from(!done))
}

/// Right away, without the farewells of the frameworks.
fn exit(code: i32) -> ! {
    // SAFETY: ends this process.
    unsafe { libc::_exit(code) }
}

/// The text in an image. Empty for one without text, and for one that is damaged: it
/// will not get better.
fn recognize(image: &[u8], codes: bool) -> Result<String, String> {
    autoreleasepool(|_| {
        images::with_pixels(image, MOST_PIXELS, |image, (width, height)| {
            let parts = reading::pieces(width, height);
            let whole = Area { left: 0.0, top: 0.0, right: f64::from(width), bottom: f64::from(height) };
            let areas: Vec<Area> = [whole].into_iter().chain(parts.iter().map(|p| p.area)).collect();
            let (found, vision) = autoreleasepool(|_| lines(image, whole, &areas))?;
            let mut found = found.into_iter();
            let all = found.next().unwrap_or_default();
            let parts: Vec<(Piece, Vec<Line>)> = parts.into_iter().zip(found).collect();
            let lines = reading::merge(all, parts);
            // A mark on a picture is not a text.
            let texts = lines.iter().map(|l| l.text.trim()).filter(|t| t.contains(char::is_alphanumeric));
            let text = texts.collect::<Vec<_>>().join("\n");
            if !codes {
                return Ok(text);
            }
            Ok(encode(text, &barcodes(image, vision).unwrap_or_default()))
        })
        .unwrap_or(Ok(String::new()))
    })
}

/// What Vision reads in each area of an image.
fn lines(image: *const CgImage, whole: Area, areas: &[Area]) -> Result<(Vec<Vec<Line>>, *mut c_void), String> {
    // Not linked, so that the app never asks for it.
    // SAFETY: a framework that comes with macOS.
    let loaded = unsafe {
        libc::dlopen(c"/System/Library/Frameworks/Vision.framework/Vision".as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL)
    };
    let request = AnyClass::get(c"VNRecognizeTextRequest");
    let handler = AnyClass::get(c"VNImageRequestHandler");
    let (false, Some(request), Some(handler)) = (loaded.is_null(), request, handler) else {
        return Err("no text recognition".into());
    };
    // SAFETY: the documented methods of these classes, there since macOS 13.
    unsafe {
        let requests: Vec<Retained<AnyObject>> = areas
            .iter()
            .map(|a| {
                const ACCURATE: isize = 0;
                let r: Retained<AnyObject> = msg_send![request, new];
                let _: () = msg_send![&*r, setRecognitionLevel: ACCURATE];
                let _: () = msg_send![&*r, setAutomaticallyDetectsLanguage: true];
                let _: () = msg_send![&*r, setRegionOfInterest: within(a, &whole)];
                r
            })
            .collect();
        let options: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::new();
        let handler: Retained<AnyObject> =
            msg_send![msg_send![handler, alloc], initWithCGImage: image, options: &*options];
        let done: Result<(), Retained<NSError>> =
            msg_send![&*handler, performRequests: &*NSArray::from_retained_slice(&requests), error: _];
        done.map_err(|e| e.localizedDescription().to_string())?;
        Ok((requests.iter().zip(areas).map(|(r, area)| results(r, area)).collect(), loaded))
    }
}

/// One request on the whole image. Failure here cannot discard a successful text reading.
fn barcodes(image: *const CgImage, vision: *mut c_void) -> Option<String> {
    #[cfg(feature = "self-test")]
    if std::env::args_os().any(|a| a == "--fail-codes") {
        return None;
    }
    let request = AnyClass::get(c"VNDetectBarcodesRequest")?;
    let handler = AnyClass::get(c"VNImageRequestHandler")?;
    // SAFETY: Vision remains loaded for the life of this reader. The exported QR
    // symbology is an NSString constant. Only barcode observations have a payload.
    unsafe {
        let symbol = libc::dlsym(vision, c"VNBarcodeSymbologyQR".as_ptr()).cast::<*const NSString>();
        let qr = (*symbol.as_ref()?).as_ref()?;
        let r: Retained<AnyObject> = msg_send![request, new];
        let _: () = msg_send![&*r, setSymbologies: &*NSArray::from_slice(&[qr])];
        let options: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::new();
        let handler: Retained<AnyObject> =
            msg_send![msg_send![handler, alloc], initWithCGImage: image, options: &*options];
        let done: Result<(), Retained<NSError>> =
            msg_send![&*handler, performRequests: &*NSArray::from_slice(&[&*r]), error: _];
        done.ok()?;
        let found: Option<Retained<NSArray<AnyObject>>> = msg_send![&*r, results];
        let payloads: Vec<_> = found?
            .iter()
            .filter_map(|o| {
                let value: Option<Retained<NSString>> = msg_send![&*o, payloadStringValue];
                value.map(|s| s.to_string())
            })
            .collect();
        Some(reading::addresses(payloads.iter().map(String::as_str), false))
    }
}

/// # Safety
/// `request` must be a text request that was performed.
unsafe fn results(request: &AnyObject, area: &Area) -> Vec<Line> {
    // SAFETY: the documented types of the results of a text request.
    unsafe {
        let found: Option<Retained<NSArray<AnyObject>>> = msg_send![request, results];
        let line = |o: Retained<AnyObject>| {
            let best: Retained<NSArray<AnyObject>> = msg_send![&*o, topCandidates: 1usize];
            let text: Retained<NSString> = msg_send![&*best.firstObject()?, string];
            // From 0 to 1, starting at the bottom left of the area.
            let place: NSRect = msg_send![&*o, boundingBox];
            let (left, top) = (area.left + place.min().x * area.width(), area.bottom - place.max().y * area.height());
            let (width, height) = (place.size.width * area.width(), place.size.height * area.height());
            Some(Line { text: text.to_string(), area: Area { left, top, right: left + width, bottom: top + height } })
        };
        found.map(|f| f.iter().filter_map(line).collect()).unwrap_or_default()
    }
}

/// Where an area is, the way Vision wants it.
fn within(a: &Area, whole: &Area) -> NSRect {
    let (width, height) = (whole.width(), whole.height());
    crate::views::rect(a.left / width, 1.0 - a.bottom / height, a.width() / width, a.height() / height)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_codes_after_the_text() {
        for bytes in [
            b"old".as_slice(),
            b"old\0",
            b"old\0\0",
            b"old\0https://site",
            b"old\0https://site/\xc3\0",
            b"old\0WIFI:abc\0",
        ] {
            assert_eq!(decode(bytes), ("old".into(), String::new()));
        }
        assert_eq!(decode(b"\xff\0https://one\0https://two\0bad"), ("�".into(), "https://one\nhttps://two".into()));
        let link = "https://site";
        for extra in [0, 1, 2] {
            let text = "a".repeat(MOST_TEXT as usize - link.len() - 3 + extra);
            let wire = encode(text.clone(), link);
            assert!(wire.len() <= MOST_TEXT as usize);
            assert_eq!(decode(wire.as_bytes()), (text, if extra == 2 { String::new() } else { link.into() }));
        }
        assert_eq!(encode("a\0b".into(), link), "ab\0https://site\0");
    }
}

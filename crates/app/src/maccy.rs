//! Imports a portable history or the history of Maccy, when the user asks for it.
//!
//! A thread reads it, draws the thumbnails and works out all it can, and the main one stores a
//! step at a time: at most 100 clips or 2 MB, or one larger clip, with everything else in
//! between. Only two steps are in memory at once, the one being stored and the next.

use crate::app::{self, App, app, leave_out_pages, secret_in};
use crate::incoming::{self, Formatting};
use crate::pasteboard::is_format;
use crate::strings::tr;
use crate::{images, system, voice};
use copylatch_core::history_file::{Flaw, HistoryFile};
use copylatch_core::maccy::{Closed, Deletions, Found, Left, Maccy, Next, Ready};
use copylatch_core::{Kind, Retention, Settings, room};
use objc2::rc::{Retained, autoreleasepool};
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSAlert, NSWorkspace};
use objc2_foundation::{NSFileManager, NSObjectNSDelayedPerforming, NSString, ns_string};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

const CLIPS: usize = 100;
/// A longer list gets a step of its own, even when each item is just one byte.
const FORMATS: usize = 2_000;
/// What a step writes goes to the disk before the main thread does anything else, and a busy
/// disk takes its time.
const BYTES: usize = 2_000_000;
/// A larger clip stays in Maccy. One that was just copied may be three times as large, but that
/// is one, and these may be many: two are in memory together, and SQLite makes copies of each.
/// A picture as large as a 4K screen, not compressed, takes 33 MB.
const LARGEST: usize = 34_000_000;
/// Left to the user, besides the room for a second copy of that history.
const SPARE: u64 = 100_000_000;

/// How it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Whole,
    Closed(Closed),
    File(Flaw),
    Damaged,
    NoRoom,
    /// Something could not be read or written. What came in before stays.
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub new: u64,
    pub left: Left,
    pub end: End,
}

struct Item {
    clip: Ready,
    /// It has a key or a card number in it.
    secret: bool,
    formatting: Formatting<Box<Ready>>,
}

enum Step {
    Clips(Vec<Item>),
    End(End, Left),
}

struct Running {
    file: bool,
    deleted: Deletions,
    steps: Receiver<Step>,
    /// Each step, as soon as it is taken: only then the next one is prepared.
    taken: Sender<()>,
    new: u64,
    left: Left,
}

/// The other end, for the thread that reads.
struct Line {
    steps: Sender<Step>,
    taken: Receiver<()>,
}

#[derive(Default)]
pub struct Import {
    running: RefCell<Option<Running>>,
    /// Still to be told.
    outcome: Cell<Option<(Outcome, bool, bool)>>,
    /// Whoever began in the panel finds the clips there.
    from_panel: Cell<bool>,
}

extern "C" fn step_ready(_: *mut c_void) {
    app().imports().take_step();
}

/// Where Maccy keeps its history, if macOS knows the app. Nobody looks in that folder.
fn history() -> Option<PathBuf> {
    #[cfg(feature = "self-test")]
    if !app().live() {
        return crate::selftest::maccy_history();
    }
    NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(ns_string!("org.p0deje.Maccy"))?;
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(home.join("Library/Containers/org.p0deje.Maccy/Data/Library/Application Support/Maccy/Storage.sqlite"))
}

pub fn is_there() -> bool {
    history().is_some()
}

impl Import {
    pub fn is_running(&self) -> bool {
        self.running.borrow().is_some()
    }

    /// Only after a click: here macOS may ask the user about the data of another app.
    pub fn start(&self, from_panel: bool) {
        let Some(file) = history().filter(|_| !self.is_running()) else { return };
        self.begin(file, false, from_panel);
    }

    pub fn is_file(&self) -> bool {
        self.running.borrow().as_ref().is_some_and(|r| r.file)
    }

    pub fn deleting(&self, ids: &[i64]) {
        let failed = self
            .running
            .borrow_mut()
            .as_mut()
            .is_some_and(|r| r.file && r.deleted.deleting(&app().store(), ids).is_err());
        if failed {
            self.finish(End::Stopped, Left::default());
        }
    }

    pub fn restored(&self, ids: &[i64]) {
        if let Some(r) = self.running.borrow_mut().as_mut() {
            for id in ids {
                r.deleted.restore(*id);
            }
        }
    }

    pub fn erasing(&self, ids: &[i64]) {
        let failed = self
            .running
            .borrow_mut()
            .as_mut()
            .is_some_and(|r| r.file && app().store().remember_deletions(ids, &mut r.deleted).is_err());
        if failed {
            self.finish(End::Stopped, Left::default());
        }
    }

    pub fn start_file(&self, path: PathBuf) {
        if !self.is_running() {
            self.begin(path, true, false);
        }
    }

    fn begin(&self, file: PathBuf, portable: bool, from_panel: bool) {
        let ((send, steps), (taken, was_taken)) = (channel(), channel());
        let mut deleted = Deletions::default();
        if portable {
            deleted.before = app().deleted();
        }
        self.running.replace(Some(Running { file: portable, deleted, steps, taken, new: 0, left: Left::default() }));
        self.from_panel.set(from_panel);
        let (settings, ours) = (app().settings(), app().history_file());
        std::thread::spawn(move || {
            let line = Line { steps: send, taken: was_taken };
            let (end, left) = read(&file, &ours, &settings, &line, portable);
            system::trim_memory();
            line.give(Step::End(end, left));
        });
        app().import_changed(false);
        voice::say(|| tr().importing.into());
    }

    /// The history is being cleared, or taken away. The thread ends by itself.
    pub fn stop(&self) {
        if self.running.take().is_some() {
            app().import_changed(false);
        }
    }

    fn take_step(&self) {
        // It may be of one that was stopped.
        let step = self.running.borrow().as_ref().and_then(|r| {
            let step = r.steps.try_recv().ok()?;
            let _ = r.taken.send(());
            Some(step)
        });
        match step {
            Some(Step::Clips(items)) => {
                // An empty step only waits for the previous allocation to be freed.
                if items.is_empty() {
                    return;
                }
                let settings = app().settings();
                let (clips, left) = wanted(items, &settings, self.is_file());
                let stored = {
                    let running = self.running.borrow();
                    let Some(r) = running.as_ref() else { return };
                    app().store_mut().import_replacing(&clips, Retention::from(&settings).max_bytes, &r.deleted)
                };
                clips.into_iter().for_each(free);
                match stored {
                    Ok((new, over, pinned)) => {
                        for id in pinned {
                            app().not_deleted(id);
                        }
                        if let Some(r) = self.running.borrow_mut().as_mut() {
                            r.new += new;
                            r.left.private += left.private;
                            r.left.unwanted += left.unwanted + over;
                        }
                        app().import_step();
                    }
                    Err(e) => {
                        eprintln!("copylatch: cannot import a clip: {e}");
                        let full = e.sqlite_error_code() == Some(copylatch_core::store::FULL);
                        self.finish(if full { End::NoRoom } else { End::Stopped }, Left::default());
                    }
                }
            }
            Some(Step::End(end, left)) => self.finish(end, left),
            None => {}
        }
    }

    fn finish(&self, end: End, mut left: Left) {
        let Some(r) = self.running.take() else { return };
        left.private += r.left.private;
        left.unwanted += r.left.unwanted;
        self.outcome.set(Some((Outcome { new: r.new, left, end }, r.file, self.from_panel.get())));
        // The Settings total reads the table again. Release its pages too.
        app().import_changed(true);
        app().store().release_memory();
        system::trim_memory();
        // Not from here: what comes to the main thread in this way waits for the alert.
        // SAFETY: the selector exists and takes one object argument.
        unsafe { app().performSelector_withObject_afterDelay(sel!(sayImport:), None, 0.0) };
    }

    /// Tells how it went, in a window: when macOS asks its question the panel closes.
    pub fn say(&self, app: &App) {
        let Some((outcome, file, from_panel)) = self.outcome.take() else { return };
        #[cfg(feature = "self-test")]
        crate::selftest::imported(outcome);
        let show = if file { crate::history_file::alert } else { alert };
        app.alert(&show(app.main_thread(), &outcome));
        if from_panel && outcome.new > 0 {
            app.open_panel(true);
        }
    }
}

/// What the settings of now let in, and how many stay out. The user may have changed them
/// since the thread began: an app never to save from, or keys to be hidden.
fn wanted(items: Vec<Item>, s: &Settings, file: bool) -> (Vec<Ready>, Left) {
    let (mut clips, mut left) = (Vec::with_capacity(items.len()), Left::default());
    for Item { mut clip, secret, formatting } in items {
        match formatting {
            Formatting::Strip if s.hide_secrets => clip.leave_out(|c, _| incoming::strip(c)),
            Formatting::Words(clean) if s.hide_secrets => free(std::mem::replace(&mut clip, *clean)),
            Formatting::Words(clean) => free(*clean),
            Formatting::Same | Formatting::Strip | Formatting::Wordless => {}
        }
        let found = clip.found();
        let out = if file && !found.fits(s, system::now()) || !s.lets_in(found.capture.app_id.as_deref(), false) {
            &mut left.unwanted
        } else if s.hide_secrets && secret && !found.pinned {
            // Here an old one is of no use. But whoever pinned something wants it, whatever it is.
            &mut left.private
        } else {
            if s.hide_secrets {
                clip.leave_out(leave_out_pages);
            }
            clips.push(clip);
            continue;
        };
        *out += 1;
        free(clip);
    }
    (clips, left)
}

fn free(clip: Ready) {
    clip.into_found().capture.reps.into_iter().for_each(|r| incoming::free(r.data));
}

pub fn alert(mtm: MainThreadMarker, o: &Outcome) -> Retained<NSAlert> {
    let t = tr();
    let count = |n: u64, text: fn(u64) -> String| (n > 0).then(|| text(n));
    let came = || (o.new > 0).then(|| (t.imported)(o.new));
    let title = match o.end {
        End::Closed(Closed::Missing) => t.maccy_empty.into(),
        End::Closed(Closed::Refused) => t.maccy_refused.into(),
        End::Closed(Closed::Unknown) => t.maccy_unknown.into(),
        End::NoRoom | End::Stopped | End::Damaged | End::File(_) => t.import_stopped.into(),
        End::Whole => came().unwrap_or_else(|| t.nothing_new.into()),
    };
    let (private, unwanted) = (count(o.left.private, t.left_private), count(o.left.unwanted, t.left_unwanted));
    let detail = match o.end {
        End::Closed(Closed::Refused) => vec![Some(t.maccy_refused_detail.into())],
        End::Closed(Closed::Unknown) => vec![Some(t.maccy_unknown_detail.into())],
        End::Closed(Closed::Missing) => vec![],
        End::NoRoom => vec![Some(t.disk_full.into()), came(), private, unwanted, Some(t.import_again.into())],
        End::Stopped | End::Damaged | End::File(_) => vec![came(), private, unwanted, Some(t.import_again.into())],
        End::Whole => vec![private, unwanted, Some(t.maccy_keeps.into())],
    };
    app::alert(mtm, &title, &detail.into_iter().flatten().collect::<Vec<_>>().join("\n"), None)
}

// MARK: Off the main thread

impl Line {
    /// Waits until it is taken. False once nobody wants it any more.
    fn give(&self, step: Step) -> bool {
        #[cfg(feature = "self-test")]
        crate::selftest::hold_import();
        if self.steps.send(step).is_err() {
            return false;
        }
        system::on_main(step_ready);
        self.taken.recv().is_ok()
    }
}

fn read(file: &Path, ours: &Path, settings: &Settings, to: &Line, portable: bool) -> (End, Left) {
    let short = |size: u64| room(ours).is_some_and(|room| room < size.saturating_add(SPARE));
    let mut names = HashMap::new();
    let (mut step, mut bytes) = (Vec::new(), 0);
    let (mut encoded, mut formats) = (0, 0);
    let mut give = |next| match next {
        // Before reading it, or a large one would be in memory besides two steps.
        Next::Soon(size) => {
            encoded = size;
            let full = !step.is_empty() && (step.len() == CLIPS || bytes + size > BYTES || formats >= FORMATS);
            if full {
                formats = 0;
                bytes = 0;
            }
            (!full || to.give(Step::Clips(std::mem::take(&mut step))))
                && (!portable || size <= LARGEST || to.give(Step::Clips(Vec::new())))
        }
        Next::Clip(found) => {
            let item = autoreleasepool(|_| prepare(*found, &mut names, portable));
            let f = item.clip.found();
            let (extra, more) = match &item.formatting {
                Formatting::Words(clean) => (clean.found().bytes(), clean.found().capture.reps.len()),
                _ => (0, 0),
            };
            if portable {
                let n = f.capture.reps.len() + more;
                // Include the vectors, format strings and allocator overhead for small blocks.
                let size = encoded.max(f.bytes() + n * (size_of::<copylatch_core::Representation>() + 64)) + extra;
                if !step.is_empty() && (formats + n > FORMATS || bytes + size > BYTES) {
                    if !to.give(Step::Clips(std::mem::take(&mut step))) {
                        return false;
                    }
                    bytes = 0;
                    formats = 0;
                }
                formats += n;
                bytes += size;
            } else {
                bytes += f.bytes() + extra;
            }
            step.push(item);
            true
        }
    };
    let outcome = if portable {
        let mut history = match HistoryFile::open(file) {
            Ok(h) => h,
            Err(e) => return (End::File(e), Left::default()),
        };
        if short(history.bytes()) {
            return (End::NoRoom, Left::default());
        }
        let (left, result) = history.read(system::now(), images::is_known, &mut give);
        let end = match result {
            Ok(true) => End::Whole,
            Ok(false) => End::Damaged,
            Err(_) => End::Stopped,
        };
        (end, left)
    } else {
        let maccy = match Maccy::open(file) {
            Ok(maccy) => maccy,
            Err(why) => return (End::Closed(why), Left::default()),
        };
        if short(maccy.bytes()) {
            return (End::NoRoom, Left::default());
        }
        match maccy.read(settings, system::now(), LARGEST, images::is_known, &mut give) {
            Ok(left) => (End::Whole, left),
            Err(e) => {
                eprintln!("copylatch: cannot read the history of Maccy: {e}");
                (End::Stopped, Left::default())
            }
        }
    };
    if !step.is_empty() {
        to.give(Step::Clips(step));
    }
    outcome
}

/// Adds what Maccy does not know: the name of the app, and the thumbnail. And does here what
/// would keep the main thread busy.
fn prepare(mut found: Found, names: &mut HashMap<String, Option<String>>, portable: bool) -> Item {
    if let Some(id) = found.capture.app_id.clone() {
        if names.len() >= 1000 {
            names.clear();
        }
        found.capture.app_name =
            names.entry(id).or_insert_with_key(|id| app_name(id)).clone().or(found.capture.app_name);
    }
    if found.kind == Kind::Image && portable {
        found.thumb = incoming::thumbnail(&found.capture);
    } else if found.kind == Kind::Image {
        let copy = incoming::prepare(found.capture, Vec::new());
        (found.capture, found.thumb) = (copy.capture, copy.thumb);
    }
    let mut secret = secret_in(&found.capture, found.kind).is_some();
    let formatting = incoming::formatting(&found.capture, found.kind);
    let mut clip = if portable { Ready::from_file(found) } else { found.into() };
    let formatting = match formatting {
        Formatting::Same => Formatting::Same,
        Formatting::Strip => {
            clip.may_lose(is_format);
            Formatting::Strip
        }
        // Left out, or as it is if it was pinned, like the others.
        Formatting::Wordless => {
            secret = true;
            Formatting::Wordless
        }
        Formatting::Words((capture, kind)) => {
            secret |= secret_in(&capture, kind).is_some();
            let f = clip.found();
            let clean = Found {
                capture,
                kind,
                thumb: None,
                first_at: f.first_at,
                last_at: f.last_at,
                copies: f.copies,
                pinned: f.pinned,
                name: f.name.clone(),
            };
            Formatting::Words(Box::new(clip.with_words(clean)))
        }
    };
    Item { secret, clip, formatting }
}

/// As macOS shows it. Nothing for an app that is no longer there.
pub(crate) fn app_name(id: &str) -> Option<String> {
    let app = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?;
    let name = NSFileManager::defaultManager().displayNameAtPath(&*app.path()?).to_string();
    Some(name.strip_suffix(".app").map(String::from).unwrap_or(name))
}

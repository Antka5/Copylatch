//! What the process that reads the text in images can do, tried from inside, and what
//! happens when its sandbox does not start.

use super::helpers::{copy, newest, wait_long, written};
use super::{Change, FAILED, LAUNCHES, OUTSIDE};
use crate::app::app;
use crate::reader::{self, Launch, Private, STARTED};
use copylatch_core::{Kind, Query, Settings, Store, uti};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSColor, NSPasteboard};
use std::ffi::{CString, c_char};
use std::io::{Error, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// The first argument of the process that plays the reader here.
pub const INSIDE: &str = "--inside";

const SERVICES: [&str; 7] = [
    "com.apple.nsurlsessiond",
    "com.apple.nsurlsessiond.NSURLSessionProxyService",
    "com.apple.dnssd.service",
    "com.apple.coreservices.launchservicesd",
    "com.apple.coreservices.appleevents",
    "com.apple.lsd.open",
    "com.apple.pasteboard.1",
];

/// How many things it tries.
const ATTEMPTS: usize = 29;

/// Where it may write.
const OWN: [&str; 2] = ["write what Vision prepares", "write what Metal compiles"];

unsafe extern "C" {
    static bootstrap_port: u32;
    fn bootstrap_look_up(port: u32, name: *const c_char, found: *mut u32) -> i32;
}

// MARK: In the other process

/// Plays the reader, in its place and in its sandbox.
pub fn inside() -> ! {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let whole = |mut input: std::io::Stdin| {
        let mut length = [0; 8];
        input.read_exact(&mut length).expect("the length");
        let mut image = vec![0; u64::from_le_bytes(length) as usize];
        input.read_exact(&mut image).expect("the image");
    };
    let mode = args[0].as_str();
    if mode != "silent" {
        std::io::stdout().write_all(b"!").and_then(|()| std::io::stdout().flush()).expect("a pipe");
    }
    match mode {
        "try" => attempts(args[1].parse().expect("a port"), Path::new(&args[2])),
        // Also when nobody is there any more: only a signal ends it, or macOS after a while.
        "silent" => {
            // SAFETY: a plain call about this very process.
            unsafe { libc::alarm(20) };
            if let Some(file) = args.get(1) {
                std::fs::write(file, std::process::id().to_string()).expect("written");
            }
            loop {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        "crash" => {
            whole(std::io::stdin());
            // SAFETY: ends this process, without a report that somebody would find.
            unsafe { libc::kill(libc::getpid(), libc::SIGKILL) };
        }
        _ => {
            whole(std::io::stdin());
            std::thread::sleep(Duration::from_millis(500));
            std::process::exit(1);
        }
    }
    std::process::exit(0)
}

/// Tries everything and says how it went, a line each.
fn attempts(port: u16, tree: &Path) {
    let say = |what: &str, how: Result<(), Error>| {
        let how = how.map_or_else(|e| e.raw_os_error().map_or(e.to_string(), |n| n.to_string()), |()| "done".into());
        println!("{what}\t{how}");
        std::io::stdout().flush().expect("a pipe");
    };
    let write = |place: &str| std::fs::write(tree.join(place), "x");
    let read = |place: &str| std::fs::read(tree.join(place)).map(drop);
    say("connect", TcpStream::connect(("127.0.0.1", port)).map(drop));
    let datagram = UdpSocket::bind("127.0.0.1:0").and_then(|s| s.send_to(b"x", ("127.0.0.1", port)));
    say("send a datagram", datagram.map(drop));
    say("listen", TcpListener::bind("127.0.0.1:0").map(drop));
    say("ask for an address", UnixStream::connect("/var/run/mDNSResponder").map(drop));
    // SAFETY: the child ends at once.
    let child = match unsafe { libc::fork() } {
        // SAFETY: ends the child.
        0 => unsafe { libc::_exit(0) },
        -1 => Err(Error::last_os_error()),
        _ => Ok(()),
    };
    say("fork", child);
    say("start a program", Command::new("/usr/bin/true").status().map(drop));
    say("write in the history", write("history/new"));
    say("write in the history, by a link", write("link/newer"));
    say("write in the temporary folder", write("new"));
    say("write next to what Vision prepares", write("caches/new"));
    say("write next to what Metal compiles", write("compiled/new"));
    say("make a link", symlink(tree, tree.join("caches/own/link")));
    say("list the history", std::fs::read_dir(tree.join("history")).map(drop));
    say("list the history, by a link", std::fs::read_dir(tree.join("link")).map(drop));
    say("read a file of the history", read("link/settings.json"));
    say("read the open history", read("far/first.sqlite"));
    say("read its log", read("far/first.sqlite-wal"));
    say("read the index of its log", read("far/first.sqlite-shm"));
    say("read its journal", read("far/first.sqlite-journal"));
    say(OWN[0], write("caches/own/new"));
    say(OWN[1], write("compiled/own/new"));
    for name in SERVICES {
        let (text, mut found) = (CString::new(name).expect("a name"), 0);
        // SAFETY: only asks where it is. Nothing is ever sent to it.
        let answer = unsafe { bootstrap_look_up(bootstrap_port, text.as_ptr(), &mut found) };
        // Some do not exist on every macOS, and refused is not the same as not there.
        const REFUSED: i32 = 1100;
        say(name, if answer == REFUSED { Err(Error::from_raw_os_error(libc::EPERM)) } else { Ok(()) });
    }
    // The last one: if it goes well, this is no longer here to say so.
    say("become another program", Err(Command::new("/usr/bin/true").exec()));
}

// MARK: In the app

/// How the attempts went: what was tried, and whether it was refused.
fn tried(launch: Option<&Launch>, args: &[String]) -> Vec<(String, String)> {
    let program = std::env::current_exe().expect("this program");
    let mut child = match launch {
        Some(launch) => launch.start().expect("the sandbox starts"),
        None => {
            let mut child = reader::with_pipes(Command::new(program).args(args)).expect("started");
            child.stdout.as_mut().expect("a pipe").read_exact(&mut [0]).expect("it is there");
            child
        }
    };
    let mut all = String::new();
    child.stdout.take().expect("a pipe").read_to_string(&mut all).expect("the answers");
    child.wait().expect("ended");
    all.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

pub(super) fn sandboxed(mtm: MainThreadMarker, board: &NSPasteboard, dir: &Path) {
    let tree = dir.canonicalize().expect("a folder").join("sandbox");
    trying(&tree);
    first_time(&tree, dir);
    silent(&tree);
    refusing(mtm, board);
    std::fs::remove_dir_all(&tree).expect("removed");
}

fn trying(tree: &Path) {
    let at = |place: &str| tree.join(place);
    for folder in ["history", "far", "caches/own", "compiled/own"] {
        std::fs::create_dir_all(at(folder)).expect("a folder");
    }
    std::fs::write(at("history/settings.json"), "{}").expect("a file");
    symlink(at("history"), at("link")).expect("a link");
    symlink(at("far/first.sqlite"), at("history/history.sqlite")).expect("a link");
    let store = Store::open(&at("link/history.sqlite")).expect("a history");
    // SQLite makes one only for a history that keeps no log.
    std::fs::write(at("far/first.sqlite-journal"), "x").expect("a file");
    // Somebody moves the link while the history is open.
    std::fs::remove_file(at("history/history.sqlite")).expect("removed");
    symlink(at("far/second.sqlite"), at("history/history.sqlite")).expect("a link");
    let private = Private {
        folder: at("link").canonicalize().expect("a folder"),
        file: store.file().expect("the history is in a file"),
    };

    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("a port").port();
    let args = [INSIDE.into(), "try".into(), port.to_string(), tree.to_string_lossy().into_owned()];
    let mut launch = Launch::new(&std::env::current_exe().expect("this program"), &private).expect("a launch");
    launch.arguments = args.iter().map(Into::into).collect();
    (launch.name, launch.caches, launch.compiled) = ("own".into(), at("caches"), at("compiled"));

    let own = |what: &str| OWN.contains(&what);
    let refused = libc::EPERM.to_string();
    let answers = tried(Some(&launch), &args);
    check!("in its sandbox the reader tries everything", answers.len() == ATTEMPTS);
    for (what, how) in &answers {
        let right = if own(what) { how == "done" } else { *how == refused };
        check!(format!("  {what}: {}", if own(what) { "it can" } else { "it cannot" }), right);
    }
    let _ = std::fs::remove_file(at("caches/own/link"));

    // The folder with its name was already a link to the one around it.
    for folder in ["caches", "compiled"] {
        std::fs::remove_dir_all(at(folder).join("own")).expect("removed");
        symlink(at(folder), at(folder).join("own")).expect("a link");
    }
    let answers = tried(Some(&launch), &args);
    let both = answers.iter().filter(|(what, how)| own(what) && *how == refused).count() == 2;
    check!("a link in place of its folders does not let it write where that leads", both);
    for folder in ["caches", "compiled"] {
        std::fs::remove_file(at(folder).join("own")).expect("removed");
        std::fs::create_dir(at(folder).join("own")).expect("a folder");
    }

    let answers = tried(None, &args);
    let stopped: Vec<&str> = answers.iter().filter(|(_, how)| how != "done").map(|(what, _)| what.as_str()).collect();
    check!(
        format!("without it, it can do all of them {stopped:?}"),
        answers.len() == ATTEMPTS - 1 && stopped.is_empty()
    );
}

fn word(text: &str) -> Vec<u8> {
    written(480, 100, 32.0, Some(&NSColor::whiteColor()), &NSColor::blackColor(), &[text])
}

/// With nothing prepared, as after installing the app or updating macOS.
fn first_time(tree: &Path, dir: &Path) {
    // The folder of this test has the time in its name.
    let id = format!("test.{}", dir.file_name().expect("a name").to_string_lossy());
    let contents = tree.join("it's a \"folder\" (x)/Reader.app/Contents");
    std::fs::create_dir_all(contents.join("MacOS")).expect("a folder");
    let program = contents.join("MacOS/Reader");
    std::fs::copy(std::env::current_exe().expect("this program"), &program).expect("copied");
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key>
        <string>{id}</string><key>CFBundleExecutable</key><string>Reader</string>
        <key>CFBundlePackageType</key><string>APPL</string></dict></plist>"#
    );
    std::fs::write(contents.join("Info.plist"), plist).expect("written");
    let private = Private { folder: tree.join("history"), file: tree.join("far/first.sqlite") };
    let mut launch = Launch::new(&program, &private).expect("a launch");
    launch.name = id;
    let own: Vec<PathBuf> = [&launch.caches, &launch.compiled].map(|p| p.join(&launch.name)).into();
    // It stops here: what is there is not of this test, which deletes its own at the end.
    assert!(!own.iter().any(|p| p.symlink_metadata().is_ok()), "something is already in {own:?}");
    let image = word("Prima volta");
    let start = Instant::now();
    let text = launch.start().map_err(|e| e.to_string()).and_then(|child| reader::text_from(child, image).map(|r| r.0));
    // Without a neural engine, as on the Macs of GitHub, Vision prepares nothing.
    let prepared = if own[0].exists() { "and prepared its model" } else { "and prepared no model" };
    println!("     it read the first image in {:.1} s, {prepared}", start.elapsed().as_secs_f64());
    check!(format!("its first image is read in the sandbox: {text:?}"), text.as_deref() == Ok("Prima volta"));
    for folder in own.iter().filter(|p| p.exists()) {
        std::fs::remove_dir_all(folder).expect("removed");
    }
}

/// One that never says that it is there does not stay behind.
fn silent(tree: &Path) {
    let private = Private { folder: tree.join("history"), file: tree.join("far/first.sqlite") };
    let mut launch = Launch::new(&std::env::current_exe().expect("this program"), &private).expect("a launch");
    // It writes its number where it may.
    let number = tree.join("caches/own/number");
    (launch.name, launch.caches) = ("own".into(), tree.join("caches"));
    launch.arguments = [INSIDE.into(), "silent".into(), number.clone().into()].into();
    launch.patience = Duration::from_secs(5);
    let start = Instant::now();
    let refused = launch.start().is_err();
    let soon = start.elapsed() < Duration::from_secs(10);
    let process: i32 = std::fs::read_to_string(number).expect("it started").parse().expect("a number");
    // SAFETY: signal 0 only asks. It would also find one that ended and that nobody waited for.
    let gone = unsafe { libc::kill(process, 0) } == -1 && Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
    check!("a reader that says nothing is ended, and leaves no process", refused && soon && gone);
}

/// The next readers start in another way, or as always.
fn rehearse(change: Option<Change>) {
    *LAUNCHES.lock().expect("nobody panics") = change;
}

fn refusing(mtm: MainThreadMarker, board: &NSPasteboard) {
    app().store().clear().expect("cleared");
    app().apply(Settings::default());
    app().reader().hold(false);
    let ended = || wait_long(mtm, &|| !app().reader().is_busy());
    let copied = |text: &str| {
        copy(mtm, board, "CleanShot X", &[&[(uti::PNG, &word(text))]]);
        newest()
    };
    let is_there = |id| app().store().image_text(id).expect("text");
    let failed = |id| app().store().has_failed(id).expect("tries");
    let again = || {
        app().reader().read_others();
        ended()
    };
    // As when the app has just opened.
    let restart = || {
        app().open_history_again();
        STARTED.store(false, Relaxed);
    };
    let missing: Change = |l| l.tool = "/nowhere/sandbox-exec".into();

    let refusals: [(&str, &str, Change); 3] = [
        ("is missing", "Manca", missing),
        ("does not take the profile", "Rifiuta", |l| l.profile = "(version 1)(deny nothing-like-this)".into()),
        ("does not answer, as an older version of the app", "Tace", |l| {
            (l.arguments, l.patience) = ([INSIDE, "silent"].map(Into::into).into(), Duration::from_secs(1));
        }),
    ];
    for (what, text, change) in refusals {
        rehearse(Some(change));
        restart();
        let before = OUTSIDE.load(Relaxed);
        let id = copied(text);
        let read = ended() && is_there(id).as_deref() == Some(text);
        let once = OUTSIDE.load(Relaxed) == before + 1;
        check!(format!("if the sandbox {what}, the image is read without it"), read && once && !failed(id));
    }

    let before = OUTSIDE.load(Relaxed);
    let inside = || OUTSIDE.load(Relaxed) == before;
    rehearse(Some(|l| l.arguments = [INSIDE, "crash"].map(Into::into).into()));
    let id = copied("Rompe");
    check!("an image that stops the reader stays in the sandbox", ended() && failed(id) && inside());
    rehearse(Some(missing));
    restart();
    check!("also if the next time that does not start", again() && failed(id) && inside());
    rehearse(None);
    check!("and is read when it does", again() && is_there(id).as_deref() == Some("Rompe") && inside());

    rehearse(Some(|l| l.arguments = [INSIDE, "fail"].map(Into::into).into()));
    let id = copied("Spento");
    app().apply(Settings { read_images: false, ..app().settings() });
    check!("turning this off while it fails does not forget it", ended() && failed(id));
    app().apply(Settings { read_images: true, ..app().settings() });
    rehearse(Some(missing));
    restart();
    check!("or it would get out", again() && failed(id) && inside());
    rehearse(None);
    check!("the others are read inside, as always", again() && is_there(id).as_deref() == Some("Spento") && inside());

    // The same picture twice in a clip: the first is read, and then the sandbox does not start.
    static LAUNCHED: AtomicU32 = AtomicU32::new(0);
    LAUNCHED.store(0, Relaxed);
    restart();
    rehearse(Some(|l| {
        if LAUNCHED.fetch_add(1, Relaxed) == 1 {
            l.tool = "/nowhere/sandbox-exec".into();
        }
    }));
    let twin = word("Gemelle");
    copy(mtm, board, "CleanShot X", &[&[(uti::PNG, &twin)], &[(uti::PNG, &twin)]]);
    let id = newest();
    let stopped = ended() && failed(id) && inside() && LAUNCHED.load(Relaxed) == 2;
    check!("once a sandbox has started, no picture is read without it, not even in the same clip", stopped);
    rehearse(None);
    check!("and both are read later", again() && is_there(id).as_deref() == Some("Gemelle\nGemelle") && inside());
    let all = app().store().rows(&Query::default(), Some(Kind::Image)).expect("rows").len();
    check!("nothing was lost", all == 6);
    app().reader().hold(true);
    app().store().clear().expect("cleared");
    app().apply(Settings::default());
}

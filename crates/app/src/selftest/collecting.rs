//! Collecting does not own the pasteboard. Only the second command takes it.
use super::footer::{tick, timer};
use super::helpers::{OtherApp, copy, items, look_at_board, newest, origin, painting, spin, titles, wait, write_items};
use super::{FAILED, HELD, LATER, PATIENCE, REFUSES, STORING};
use crate::app::app;
use crate::settings_file;
use copylatch_core::{Settings, uti};
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSBitmapImageFileType, NSMenu, NSPasteboard};
use objc2_foundation::NSString;
use std::sync::atomic::Ordering::Relaxed;

fn choose(menu: &NSMenu, action: &str) -> bool {
    let Some(i) = items(menu).iter().position(|i| i.1 == action) else { return false };
    menu.performActionForItemAtIndex(i as isize);
    true
}

pub(super) fn collecting(mtm: MainThreadMarker, board: &NSPasteboard) {
    app().apply(Settings { paste_directly: true, ignored_apps: vec!["com.apple.mail".into()], ..Settings::default() });
    super::helpers::delete_all();
    app().clear();
    let collect = || choose(&app().gear_menu(), "collect:");
    let start = || choose(&app().icon_menu(), "pasteInOrder:");
    let stop = || choose(&app().gear_menu(), "stopCollecting:");
    let on = || items(&app().gear_menu()).iter().any(|i| i.1 == "stopCollecting:");
    let n = |n: usize| {
        items(&app().gear_menu())
            .iter()
            .find(|i| i.1 == "pasteInOrder:")
            .map_or(n == 0 && on(), |i| i.0 == (crate::strings::tr().paste_in_order)(n as u64))
    };
    let key = "collect_hotkey";
    check!("the optional shortcut starts unset", settings_file::current().get(key).is_some_and(String::is_empty));
    let put = |s: &str| write_items(board, &[&[(uti::TEXT, s.as_bytes())]]);
    let text = |s: &str| copy(mtm, board, "Notes", &[&[(uti::TEXT, s.as_bytes())]]);
    let read = |kind: &str| board.dataForType(&NSString::from_str(kind)).map(|d| d.to_vec()).unwrap_or_default();
    let left = || app().queue().left();
    let paste = |kind: &str| {
        let before = left();
        app().set_pressing(1);
        let got = read(kind);
        if before > 0 {
            wait(mtm, &|| left() < before);
        }
        app().set_pressing(0);
        got
    };
    put("before");
    let before = board.changeCount();
    app().open_panel(false);
    let begun = collect();
    check!("the gear starts collecting and closes the panel", begun && app().with_panel(|_| ()).is_none() && n(0));
    if !begun {
        app().close_panel();
        app().apply(Settings::default());
        return;
    }
    stop();
    put("just before");
    let count = board.changeCount();
    collect();
    look_at_board(mtm, "Notes");
    check!(
        "an earlier copy is saved but never joins",
        count > before && board.changeCount() == count && n(0) && titles("just before").len() == 1
    );
    for (i, s) in ["a", "b", "a"].iter().enumerate() {
        put(s);
        let count = board.changeCount();
        look_at_board(mtm, "Notes");
        spin(mtm, 0.6);
        check!(
            format!("unchanged copy {i}"),
            board.changeCount() == count && read(uti::TEXT) == s.as_bytes() && n(i + 1)
        );
    }
    let png = painting(300, 200, 2, NSBitmapImageFileType::PNG);
    write_items(board, &[&[(uti::PNG, &png)]]);
    HELD.store(board.changeCount(), Relaxed);
    app().check_pasteboard(origin("Notes"));
    wait(mtm, &|| app().waiting() == 0);
    put("c");
    app().check_pasteboard(origin("Notes"));
    let ahead = wait(mtm, &|| n(4) && app().pending() == 1);
    HELD.store(0, Relaxed);
    check!("a later text overtakes a picture", ahead && wait(mtm, &|| n(5)));
    let old = app().gear_menu();
    let times = app().times_pasted();
    check!(
        "the second command only puts the first clip on the board",
        start() && !on() && left() == 5 && app().times_pasted() == times
    );
    for (i, s) in [b"a".as_slice(), b"b", b"a", &png, b"c"].iter().enumerate() {
        check!(
            format!("copy {} in order", i + 1),
            paste(if i == 3 { uti::PNG } else { uti::TEXT }) == *s && left() == 4 - i
        );
    }
    let count = board.changeCount();
    choose(&old, "pasteInOrder:");
    choose(&old, "stopCollecting:");
    check!("old commands cannot restart it", !on() && board.changeCount() == count);
    text("ordinary");
    check!("a later copy is ordinary", !on() && titles("ordinary").len() == 1);
    collect();
    text("a");
    for (from, kinds) in [
        ("Notes", vec![(uti::TEXT, b"password".as_slice()), ("org.nspasteboard.ConcealedType", b"")]),
        ("Mail", vec![(uti::TEXT, b"ignored")]),
        ("Notes", vec![(uti::TEXT, b"4539 1488 0343 6467")]),
    ] {
        write_items(board, &[&kinds]);
        let count = board.changeCount();
        look_at_board(mtm, from);
        spin(mtm, 0.6);
        check!(
            "a private copy stays untouched and out of the line",
            n(1) && board.changeCount() == count && read(uti::TEXT) == kinds[0].1
        );
    }
    check!(
        "password and ignored copy stay out of history",
        titles("password").is_empty() && titles("ignored").is_empty()
    );
    let late = OtherApp::copies(board, "late", 0.5, "org.nspasteboard.ConcealedType");
    let count = board.changeCount();
    app().check_pasteboard(origin("Notes"));
    std::thread::sleep(std::time::Duration::from_millis(900));
    look_at_board(mtm, "Notes");
    check!(
        "a late password marker keeps it off both lists",
        n(1) && board.changeCount() == count && titles("hunter").is_empty()
    );
    drop(late);
    app().pause_until(Settings::UNTIL_RESUMED);
    text("paused");
    check!("pause keeps the line", n(1) && titles("paused").is_empty() && read(uti::TEXT) == b"paused");
    check!(
        "a single clip can be prepared during pause",
        start() && !on() && read(uti::TEXT) == b"a" && app().times_pasted() == times
    );
    app().pause_until(0);
    collect();
    text("one");
    let first = newest();
    text("two");
    let second = newest();
    text("three");
    let third = newest();
    app().open_panel(false);
    let count = board.changeCount();
    app().delete(&[first, second, third]);
    check!("deleting everything leaves an empty collection", n(0));
    app().undo();
    app().delete(&[first, third]);
    check!("undoable deletions are skipped", n(1));
    app().undo();
    check!("undo restores every position", n(3));
    app().never_save_from("com.apple.Notes", "Notes", true);
    let still = titles("");
    check!(format!("nor are those of an app that was just left out {still:?}"), {
        n(0) && !["one", "two", "three"].iter().any(|t| still.iter().any(|s| s == t))
    });
    app().undo();
    check!("and undo brings them back too", n(3) && !app().ignores("com.apple.Notes"));
    app().delete(&[second]);
    check!(
        "deleted middle stays out",
        n(2) && board.changeCount() == count && start() && paste(uti::TEXT) == b"one" && paste(uti::TEXT) == b"three"
    );
    collect();
    let count = board.changeCount();
    app().delete(&[third]);
    spin(mtm, 0.6);
    check!("the previous last promise cannot be rewritten while collecting", n(0) && count == board.changeCount());
    text("pinned");
    let pin = newest();
    app().toggle_pin(&[pin]);
    app().clear();
    check!("clear leaves pins only in history", n(0) && titles("") == ["pinned"]);
    app().toggle_pin(&[pin]);
    text("to clear");
    put("unseen");
    let count = board.changeCount();
    app().clear();
    spin(mtm, 1.0);
    look_at_board(mtm, "Notes");
    check!(
        "clear resets the line and leaves the board alone",
        n(0) && count == board.changeCount() && titles("").is_empty()
    );
    put("held during clear");
    HELD.store(board.changeCount(), Relaxed);
    app().check_pasteboard(origin("Notes"));
    app().clear();
    HELD.store(0, Relaxed);
    check!(
        "a late answer after clear is discarded",
        wait(mtm, &|| app().pending() == 0) && n(0) && titles("").is_empty()
    );
    app().pause_until(Settings::UNTIL_NEXT_COPY);
    let asking = OtherApp::copies(board, "text", 0.8, "skip");
    app().check_pasteboard(origin("Notes"));
    spin(mtm, 0.15);
    put("next");
    app().check_pasteboard(origin("Notes"));
    app().clear();
    spin(mtm, 1.0);
    look_at_board(mtm, "Notes");
    check!(
        "clear drops the copy waiting behind Skip Next Copy",
        n(0) && titles("").is_empty() && read(uti::TEXT) == b"next"
    );
    drop(asking);
    app().pause_until(0);
    board.clearContents();
    app().clear();
    let empty = board.changeCount();
    board.setString_forType(&NSString::from_str("filled later"), &NSString::from_str(uti::TEXT));
    look_at_board(mtm, "Notes");
    check!(
        "an empty count seen at clear cannot come back",
        board.changeCount() == empty && n(0) && titles("").is_empty()
    );
    app().apply(Settings { max_mb: 100, ..app().settings() });
    text("still here");
    // A fresh history cannot yet trust the clock for age limits.
    super::helpers::meddle(app().dir(), "UPDATE clips SET bytes=120000000");
    app().purge();
    let count = board.changeCount();
    for minutes in [59, 61] {
        LATER.store(minutes * 60_000, Relaxed);
        tick(&timer());
        app().purge();
        check!(format!("collection after {minutes} minutes"), on() == (minutes == 59) && board.changeCount() == count);
        check!(format!("space limit after {minutes} minutes"), titles("").is_empty() == (minutes == 61));
    }
    LATER.store(0, Relaxed);
    collect();
    text("a");
    let slow = OtherApp::copies(board, "text", 0.3, "slow");
    check!(
        "a short wait includes the last copy",
        start() && left() == 2 && paste(uti::TEXT) == b"a" && paste(uti::TEXT) == b"slow"
    );
    drop(slow);
    collect();
    text("a");
    let slow = OtherApp::copies(board, "text", 1.0, "later");
    let count = board.changeCount();
    let beeps = app().beeps();
    check!(
        "a long wait never writes later",
        start() && app().beeps() == beeps + 1 && n(1) && wait(mtm, &|| n(2)) && board.changeCount() == count
    );
    drop(slow);
    check!("a second request starts it", start() && left() == 2);
    app().queue().stop();
    collect();
    text("a");
    PATIENCE.set(0.1);
    let stuck = OtherApp::copies(board, "text", 1000.0, "never");
    app().check_pasteboard(origin("Notes"));
    spin(mtm, 0.2);
    check!("an unanswered old reading no longer blocks", start() && !on() && read(uti::TEXT) == b"a");
    drop(stuck);
    PATIENCE.set(3.0);
    wait(mtm, &|| app().pending() == 0);
    collect();
    text("a");
    put("b");
    let other = app().board().retain();
    STORING.set(Some(Box::new(move || {
        write_items(&other, &[&[(uti::TEXT, b"private"), ("org.nspasteboard.ConcealedType", b"")]])
    })));
    check!("a copy during the wait wins", start() && n(2) && read(uti::TEXT) == b"private");
    let intervene = || {
        let board = app().board().retain();
        super::WRITING.set(Some(Box::new(move || {
            write_items(&board, &[&[(uti::TEXT, b"intervening"), ("org.nspasteboard.ConcealedType", b"")]])
        })));
        let beeps = app().beeps();
        start() && app().beeps() == beeps + 1 && left() == 0 && read(uti::TEXT) == b"intervening"
    };
    check!("a copy during the first promise wins", intervene() && n(2));
    REFUSES.set(1);
    start();
    REFUSES.set(0);
    check!("a refused queue can be retried", n(2) && left() == 0 && start() && left() == 2);
    app().queue().stop();
    collect();
    text("to stop");
    let count = board.changeCount();
    check!("stop only forgets the line", stop() && !on() && board.changeCount() == count);
    collect();
    text("single");
    check!("a copy during a single load wins", intervene() && n(1));
    stop();
    for plain_text in [true, false] {
        collect();
        let plain = |plain_text| app().apply(Settings { plain_text, ..app().settings() });
        plain(!plain_text);
        for word in ["rich", "another"] {
            copy(mtm, board, "Notes", &[&[(uti::TEXT, word.as_bytes()), (uti::HTML, b"<b>word</b>")]]);
        }
        plain(plain_text);
        start();
        plain(!plain_text);
        for word in ["rich", "another"] {
            check!(
                format!("format fixed at start, plain {plain_text}, {word}"),
                crate::pasteboard::types(board).iter().any(|t| t == uti::HTML) != plain_text
                    && paste(uti::TEXT) == word.as_bytes()
            );
        }
    }
    text("already here");
    collect();
    text("lately one");
    text("lately two");
    let last = objc2_app_kit::NSMenuItem::new(mtm);
    last.setTag(5);
    super::DELETION.set(true);
    super::MEANWHILE.set(Some(Box::new(move || {
        copy(mtm, app().board(), "Notes", &[&[(uti::TEXT, b"meanwhile")]]);
    })));
    // SAFETY: the selector exists and takes a menu item.
    let _: () = unsafe { objc2::msg_send![app(), deleteLast: &*last] };
    super::DELETION.take();
    check!("Delete the Last empties the line, but for a copy made during the question", {
        n(1) && titles("") == ["meanwhile"]
    });
    app().clear();
    stop();
    collect();
    text("panel one");
    let a = newest();
    text("panel two");
    let b = newest();
    check!("a panel choice does not join", app().use_clip(a, false, false) && n(2));
    check!("combined clips do not join", app().use_clips(&[a, b], false, false) && n(2));
    check!("one by one replaces collecting", app().use_in_turn(&[b, a], false, false) && !on() && left() == 2);
    app().queue().stop();
    app().close_panel();
    shortcuts(mtm);
    app().apply(Settings::default());
    app().clear();
}

fn shortcuts(mtm: MainThreadMarker) {
    use super::helpers::{find, press_in};
    use crate::{strings::tr, system};
    use copylatch_core::{Hotkey, settings::modifier};
    use objc2_app_kit::{NSAccessibility, NSButton, NSEventModifierFlags as Flags};
    let p = app().settings().hotkey;
    let c = Hotkey { key_code: 40, modifiers: modifier::CONTROL | modifier::OPTION };
    let which = || app().settings().collect_hotkey;
    let enabled = || app().active_shortcuts();
    app().open_settings();
    let prefs = app().prefs().unwrap();
    prefs.select_tab(0);
    spin(mtm, 0.2);
    let window = prefs.window();
    let buttons = find::<NSButton>(&window.contentView().unwrap());
    let button = |title: &str| buttons.iter().find(|b| b.title().to_string() == title).expect("a recorder");
    let (panel, collect) = (button(&system::describe(p)), button(tr().no_shortcut));
    check!(
        "the optional recorder has its own spoken name",
        collect.accessibilityLabel().is_some_and(|s| s.to_string().contains(tr().collect_copies))
    );
    // SAFETY: both buttons accept a nil sender.
    let click = |b: &NSButton| unsafe { b.performClick(None) };
    let press = |k, s, f| press_in(mtm, window.clone(), k, s, f);
    click(panel);
    click(collect);
    check!("changing recorders keeps both keys disabled", enabled() == [None, None]);
    press(40, "k", Flags::Control | Flags::Option);
    check!("both chords are enabled after recording", which() == Some(c) && enabled() == [Some(p), Some(c)]);
    click(panel);
    press(40, "k", Flags::Control | Flags::Option);
    check!(
        "a duplicate does not replace the panel shortcut",
        enabled() == [Some(p), Some(c)] && app().settings().hotkey == p
    );
    click(collect);
    press(51, "\u{8}", Flags::empty());
    check!(
        "delete clears only collection",
        which().is_none() && enabled() == [Some(p), None] && collect.title().to_string() == tr().no_shortcut
    );
    window.close();
    spin(mtm, 0.1);
    let import = |v: &str| settings_file::apply(&[("collect_hotkey".into(), v.into())].into());
    app().refuse_key(Some(c));
    check!(
        "import reports a refused key and restores the old pair",
        import("40,6144").is_err() && enabled() == [Some(p), None] && which().is_none()
    );
    app().refuse_key(None);
    check!(
        "import enables only the requested shortcut",
        import("40,6144").is_ok()
            && enabled() == [Some(p), Some(c)]
            && settings_file::current()["collect_hotkey"] == "40,6144"
    );
    let event = |id| system::test_hotkey(id, crate::app::hotkey_pressed);
    event(1);
    check!("event 1 opens the panel", app().with_panel(|_| ()).is_some());
    event(2);
    let number = || app().menu_number();
    check!("event 2 starts collecting and closes the panel", number() == "+0" && app().with_panel(|_| ()).is_none());
    event(2);
    check!("the same shortcut with nothing to paste stops it", number().is_empty());
    event(2);
    write_items(app().board(), &[&[(uti::TEXT, b"first")]]);
    look_at_board(mtm, "Notes");
    write_items(app().board(), &[&[(uti::TEXT, b"second")]]);
    event(2);
    check!("the shortcut picks up the latest unseen copy", number() == "2" && app().queue().left() == 2);
    let beeps = app().beeps();
    event(2);
    check!("a repeated press cannot discard a queue", number() == "2" && app().beeps() == beeps + 1);
    app().queue().stop();
    app().apply(Settings::default());
}

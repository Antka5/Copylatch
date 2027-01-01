//! Pasting in the right window, one by one, and sharing.

use super::helpers::{
    Item, copy, find, items, key_event, look_at_board, meddle, newest, painting, press, spin, titles, unpin_all, wait,
    write_items,
};
use super::{FAILED, FRONT, HELPER, PRESSED, QUIT, REFUSES, REHEARSAL};
use crate::app::app;
use crate::share::Contents;
use crate::strings::tr;
use crate::system;
use copylatch_core::{Capture, Kind, PanelPosition, Query, Representation, Settings, uti};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationTerminateReply, NSBitmapImageFileType, NSButton, NSEventModifierFlags, NSMenu,
    NSMenuDelegate, NSPasteboard, NSPasteboardItem, NSWindow,
};
use objc2_foundation::{NSNotification, NSString, ns_string};
use std::cell::Cell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

// MARK: Pasting

/// ⌘V comes a moment after a clip is chosen, and is only for the app it was chosen in.
pub(super) fn aiming(mtm: MainThreadMarker, board: &NSPasteboard) {
    let none = NSEventModifierFlags::empty();
    let read = || board.stringForType(&NSString::from_str(uti::TEXT)).map(|s| s.to_string()).unwrap_or_default();
    app().clear();
    ["uno", "due", "tre"].iter().for_each(|t| copy(mtm, board, "Notes", &[&[(uti::TEXT, t.as_bytes())]]));
    let sounding = |name: &str| {
        let sound_name = name.into();
        app().apply(Settings { paste_directly: true, sound: true, sound_name, ..Settings::default() });
    };
    // The last one heard is not the one of a copy.
    sounding("dot");
    app().play_sound();
    sounding("glass");
    // The loop does not turn here, so ⌘V waits however slow the Mac is.
    let send_at_once = |window: Retained<NSWindow>, code: u16, chars: &str, flags| {
        let event = key_event(&window, code, chars, flags, false).expect("a key");
        autoreleasepool(|_| window.sendEvent(&event));
    };
    let at_once = |code: u16, chars: &str, flags| {
        send_at_once(app().with_panel(|p| p.windows().0).expect("a panel"), code, chars, flags);
    };
    let choose = |flags| {
        autoreleasepool(|_| app().open_panel(false));
        app().with_panel(|p| p.select_first());
        press(mtm, 125, "\u{F701}", none);
        at_once(36, "\r", flags);
    };
    // Whether ⌘V was pressed, with this app in front by then.
    let pressed = |then: i32| {
        PRESSED.set(0);
        let waiting = app().is_pasting();
        FRONT.set(Some(then).filter(|pid| *pid != 0));
        assert!(waiting && wait(mtm, &|| !app().is_pasting()), "a clip was chosen");
        PRESSED.get()
    };

    FRONT.set(Some(1));
    choose(none);
    check!("⌘V is pressed in the app that was in front", pressed(1) == 1 && read() == "due");
    check!("which makes no sound", app().last_sound() == Some("dot"));
    choose(none);
    check!("not if another one has come in front since then", pressed(2) == 0);
    check!(
        "the clip is there to be pasted, and heard as a copy",
        read() == "tre" && app().last_sound() == Some("glass")
    );
    choose(none);
    check!("the next one is for the new app", pressed(2) == 1 && read() == "due");

    FRONT.set(None);
    choose(none);
    check!("nor if nobody knows who is in front, not even both times", pressed(0) == 0 && read() == "tre");
    FRONT.set(Some(2));

    // Quicker than ⌘V. It is not lost: the panel stays, to choose it again.
    let id = newest();
    assert!(app().use_clip(id, false, true), "a clip to paste");
    let (first, beeps) = (read(), app().beeps());
    FRONT.set(Some(3));
    let is_open = || app().with_panel(|_| ()).is_some();
    // The second clip of the list, alone or with the third.
    let refused = [none, NSEventModifierFlags::Command, NSEventModifierFlags::Option].into_iter().all(|flags| {
        autoreleasepool(|_| app().open_panel(false));
        app().with_panel(|p| p.select_first());
        at_once(125, "\u{F701}", none);
        if flags == NSEventModifierFlags::Option {
            at_once(125, "\u{F701}", NSEventModifierFlags::Shift);
        }
        at_once(36, "\r", flags);
        is_open() && read() == first && app().is_pasting()
    });
    check!("nothing takes the place of what is about to be pasted", refused && app().beeps() == beeps + 3);
    check!("which is not pasted in the app of the second choice", pressed(3) == 0 && read() == first);
    at_once(36, "\r", none);
    check!("then the second one can be chosen", !is_open() && pressed(3) == 1 && read() != first);

    crate::voice::heard::listen(true);
    let said = |then: i32| {
        crate::voice::heard::take();
        let ids: Vec<i64> = app().store().rows(&Query::default(), None).expect("rows").iter().map(|r| r.id).collect();
        app().use_clips(&ids[..2], false, true);
        let before = crate::voice::heard::take();
        pressed(then);
        (before, crate::voice::heard::take())
    };
    let words = |done: &str| vec![format!("{done}, {}", (tr().found)(2))];
    check!("pasting is said once, while there is a window to say it from", said(3) == (words(tr().did_paste), vec![]));
    check!("and corrected if nothing was pasted", said(2) == (words(tr().did_paste), words(tr().did_copy)));
    crate::voice::heard::listen(false);

    let edit = || {
        autoreleasepool(|_| app().open_panel(false));
        app().edit(newest());
        app().editors().into_iter().rfind(|e| !e.is_closed()).expect("a text to change")
    };
    let use_text = |text: &str| {
        let e = edit();
        e.text().setString(&NSString::from_str(text));
        e.text().didChangeText();
        send_at_once(e.window(), 36, "\r", NSEventModifierFlags::Command);
    };
    use_text("cambiato");
    check!("the same goes for a text that was changed", pressed(3) == 0 && read() == "cambiato");
    use_text("cambiato ancora");
    check!("which is pasted where it was written", pressed(3) == 1 && read() == "cambiato ancora");

    let ids: Vec<i64> = app().store().rows(&Query::default(), None).expect("rows").iter().map(|r| r.id).collect();
    app().use_clips(&ids[..2], false, true);
    check!("for several clips together", pressed(4) == 0 && read() == "cambiato ancora\ncambiato");
    app().use_in_turn(&ids[..2], false, true);
    let held = pressed(5) == 0;
    check!("and for those one by one, which all wait", held && app().queue().left() == 2);
    app().queue().stop();

    // Quitting waits for ⌘V, also when there is none.
    use_text("prima di uscire");
    QUIT.set(false);
    PRESSED.set(0);
    FRONT.set(Some(6));
    NSApplication::sharedApplication(mtm).terminate(None);
    check!("quitting does not wait for ever", PRESSED.get() == 0 && wait(mtm, &|| QUIT.take()));
    FRONT.set(Some(1));
    app().apply(Settings::default());
    app().clear();
    spin(mtm, 0.6);
}

/// Several clips, pasted one by one.
pub(super) fn in_turn(mtm: MainThreadMarker, board: &NSPasteboard, dir: &Path) {
    let none = NSEventModifierFlags::empty();
    let (command, option) = (NSEventModifierFlags::Command, NSEventModifierFlags::Option);
    let shift = NSEventModifierFlags::Shift;
    let text = |s: &str| copy(mtm, board, "Notes", &[&[(uti::TEXT, s.as_bytes())]]);
    let is_open = || app().with_panel(|_| ()).is_some();
    let footer = || app().with_panel(|p| p.footer_text()).unwrap_or_default();
    let open = || {
        app().close_panel();
        spin(mtm, 0.05);
        app().open_panel(false);
        spin(mtm, 0.05);
    };
    let choose = |title: &str| {
        let nth = titles("").iter().position(|t| t == title).expect("a clip");
        app().with_panel(|p| {
            let row = (0..1000).filter(|r| p.is_clip(*r)).nth(nth).expect("a row");
            p.click(row, command);
        });
    };
    // Chooses these clips, and begins to paste them one by one.
    let start = |all: &[&str], flags| {
        open();
        all.iter().for_each(|t| choose(t));
        press(mtm, 36, "\r", option | flags);
        spin(mtm, 0.05);
    };
    let left = || app().queue().left();
    let offers = |kind: &str| crate::pasteboard::types(board).iter().any(|t| t == kind);
    let temporary = || offers("org.nspasteboard.TransientType");
    // An app reads the pasteboard: by itself, or because somebody pastes.
    let read = |kind: &str| {
        let data = autoreleasepool(|_| board.dataForType(&NSString::from_str(kind)).map(|d| d.to_vec()));
        data.unwrap_or_default()
    };
    let paste = |kind: &str| {
        let before = left();
        app().set_pressing(1);
        let got = read(kind);
        // After the last one there is nothing to wait for.
        if before == 0 {
            spin(mtm, 0.2);
        } else {
            wait(mtm, &|| left() < before);
        }
        got
    };
    let paste_all =
        |n: usize| (0..n).map(|_| String::from_utf8_lossy(&paste(uti::TEXT)).into_owned()).collect::<Vec<_>>();

    unpin_all();
    app().store().clear().expect("cleared");
    app().apply(Settings { position: PanelPosition::Center, ..Settings::default() });
    ["uno", "due", "tre", "quattro"].into_iter().for_each(text);
    open();
    let usual = footer();
    let before = titles("");
    start(&["uno", "due", "tre"], none);
    check!("option-return closes the panel, with three to paste", !is_open() && left() == 3);
    check!("the pasteboard says that it is only for a moment", temporary());
    open();
    check!("the panel says how many are left", footer() == (tr().still_to_paste)(3));
    app().close_panel();
    check!("each paste gives the next one", paste_all(3) == ["uno", "due", "tre"] && left() == 0);
    check!("without sounds it ends in silence", app().last_sound() != Some("done"));
    check!("the last one can be pasted again", paste_all(1) == ["tre"]);
    look_at_board(mtm, "Notes");
    check!("they are used like any other clip", titles("")[..3] == ["tre", "due", "uno"]);
    check!("and nothing is saved twice", titles("").len() == before.len());
    open();
    check!("the footer is the usual one again", footer() == usual);
    // Also where macOS puts off all other timers, as on GitHub's machines.
    use std::time::Instant;
    thread_local! { static RANG: Cell<Option<Instant>> = const { Cell::new(None) }; }
    extern "C" fn ring(_: *mut c_void) {
        RANG.set(Some(Instant::now()));
    }
    let alarm = system::Alarm::new(ring);
    let mut late = [0; 5].map(|_| {
        let start = Instant::now();
        alarm.set(0.05);
        spin(mtm, 0.12);
        RANG.take().map_or(1.0, |r| (r - start).as_secs_f64() - 0.05)
    });
    late.sort_by(f64::total_cmp);
    check!("the next clip is never late", (0.0..0.015).contains(&late[2]));

    let id = |t: &str| app().store().rows(&Query::parse(t), None).expect("rows")[0].id;

    // Who only looks at the pasteboard.
    start(&["uno", "due"], none);
    let looks = |n: usize| {
        (0..n).all(|_| {
            let before = board.changeCount();
            read(uti::TEXT) == b"uno" && wait(mtm, &|| board.changeCount() > before) && left() == 2
        })
    };
    check!("a look is not a paste", looks(3) && paste_all(1) == ["uno"] && left() == 1);
    check!("the number next to the icon keeps its room", app().queue().begun() == 2 && left() == 1);
    app().set_pressing(0);
    [0; 4].iter().for_each(|_| {
        read(uti::TEXT);
        spin(mtm, 0.2);
    });
    let count = board.changeCount();
    read(uti::TEXT);
    spin(mtm, 0.2);
    check!("whoever reads all that is copied is left alone", board.changeCount() == count && left() == 1);
    check!("and the clip is still there", read(uti::TEXT) == b"due");

    // The end is heard, because nobody is looking at the number next to the icon.
    let sounds = |sound| app().apply(Settings { sound, sound_name: "glass".into(), ..app().settings() });
    sounds(true);
    start(&["uno", "due"], none);
    check!("the first one sounds like a copy", app().last_sound() == Some("glass"));
    check!("one in the middle is silent", paste_all(1) == ["uno"] && app().last_sound() == Some("glass"));
    check!("the last one has a sound of its own", paste_all(1) == ["due"] && app().last_sound() == Some("done"));
    app().play_sound();
    check!("heard once", paste_all(1) == ["due"] && app().last_sound() == Some("glass"));
    start(&["uno", "due"], none);
    app().queue().stop();
    check!("stopped by hand it ends in silence", left() == 0 && app().last_sound() == Some("glass"));
    start(&["uno", "due"], none);
    app().delete(&[id("due")]);
    app().queue().forget(&[id("uno")]);
    check!("and so when they are deleted", left() == 0 && app().last_sound() == Some("glass"));
    ["uno", "due"].into_iter().for_each(text);
    start(&["uno", "due"], none);
    REFUSES.set(1);
    let first = paste_all(1) == ["uno"];
    let refused = REFUSES.replace(0) == 0;
    check!("and when macOS refuses the last one", {
        first && refused && left() == 0 && app().last_sound() == Some("glass")
    });
    sounds(false);

    // What ends it.
    start(&["uno", "due", "tre"], none);
    let menu = app().icon_menu();
    check!("the menu of the icon can stop it", items(&menu)[0].0 == tr().stop_one_by_one);
    open();
    let gear = items(&app().gear_menu());
    check!("and the one of the gear, next to where it is said", {
        gear[0].0 == tr().stop_one_by_one && gear[1].0.is_empty() && gear[2].0 == tr().new_text
    });
    app().close_panel();
    paste(uti::TEXT);
    menu.performActionForItemAtIndex(0);
    check!("the next one stays there for good", left() == 0 && !temporary() && read(uti::TEXT) == b"due");
    check!("and the menu is the usual one", items(&app().icon_menu())[0].0 == tr().new_text);
    check!("also in the panel", items(&app().gear_menu())[0].0 == tr().new_text);
    start(&["uno", "due", "tre"], none);
    paste(uti::TEXT);
    text("copiato intanto");
    check!("another copy ends it", left() == 0 && titles("")[0] == "copiato intanto");
    start(&["uno", "due", "tre"], none);
    app().use_clip(id("quattro"), false, true);
    check!("and so does another clip", left() == 0 && !temporary() && read(uti::TEXT) == b"quattro");

    // macOS does not take one. It is not as if it was gone: what comes after it would be
    // pasted in its place.
    let stops = |what: &dyn Fn()| {
        start(&["uno", "due", "tre"], none);
        let beeps = app().beeps();
        REFUSES.set(1);
        what();
        spin(mtm, 0.2);
        let refused = REFUSES.replace(0) == 0;
        refused && left() == 0 && app().beeps() == beeps + 1 && read(uti::TEXT).is_empty()
    };
    check!("the next one, refused by macOS, ends it with a beep", stops(&|| assert!(paste(uti::TEXT) == b"uno")));
    let looks = || {
        app().set_pressing(0);
        read(uti::TEXT);
    };
    check!("and so does the same one after a look", stops(&looks));
    check!("or after deleting the one whose turn it was", stops(&|| app().delete(&[id("uno")])));
    text("uno");
    // The history cannot be read for a while, which is not the same as a clip that is gone.
    let unreadable = |what: &dyn Fn()| {
        start(&["uno", "due", "tre"], none);
        let beeps = app().beeps();
        what();
        meddle(dir, "ALTER TABLE reps RENAME TO away");
        spin(mtm, 0.3);
        meddle(dir, "ALTER TABLE away RENAME TO reps");
        left() == 0 && app().beeps() == beeps + 1 && read(uti::TEXT).is_empty()
    };
    let pastes = || {
        app().set_pressing(1);
        read(uti::TEXT);
    };
    check!("one that cannot be read ends it with a beep too", unreadable(&pastes));
    check!("also after a look", unreadable(&looks));
    start(&["uno", "due", "tre"], none);
    let beeps = app().beeps();
    meddle(dir, "ALTER TABLE reps RENAME TO away");
    app().set_pressing(1);
    let nothing = read(uti::TEXT).is_empty();
    meddle(dir, "ALTER TABLE away RENAME TO reps");
    spin(mtm, 0.3);
    check!("or when an app asks for it", nothing && left() == 0 && app().beeps() == beeps + 1);
    // Gone while an app was only having a look, as the oldest ones may be.
    start(&["uno", "due", "tre"], none);
    looks();
    meddle(dir, &format!("PRAGMA foreign_keys = ON; DELETE FROM clips WHERE id = {}", id("uno")));
    spin(mtm, 0.3);
    check!("one that is gone after a look is skipped", left() == 2 && paste_all(2) == ["due", "tre"]);
    text("uno");

    // Deleted while they wait.
    let again = || ["uno", "due", "tre"].into_iter().for_each(text);
    start(&["uno", "due", "tre"], none);
    app().delete(&[id("due")]);
    check!("one that is deleted is skipped", left() == 2 && paste_all(2) == ["uno", "tre"]);
    again();
    start(&["uno", "due", "tre"], none);
    app().delete(&[id("uno"), id("due")]);
    check!("also when it is its turn", left() == 1 && paste_all(1) == ["tre"] && left() == 0);
    again();
    start(&["uno", "due"], none);
    app().delete(&[id("uno"), id("due")]);
    check!("with all of them gone it ends", left() == 0 && !temporary() && read(uti::TEXT) == b"uno");
    again();

    // The other ways to begin.
    start(&["due"], none);
    check!("one alone is an ordinary clip", left() == 0 && !temporary() && read(uti::TEXT) == b"due");
    open();
    ["uno", "due"].into_iter().for_each(choose);
    app().with_panel(|p| p.update_preview());
    let side = app().with_panel(|p| p.windows().1).flatten().and_then(|w| w.contentView()).expect("the preview");
    let button = find::<NSButton>(&side).into_iter().find(|b| b.title().to_string() == tr().one_by_one);
    // SAFETY: a click with no sender is allowed.
    unsafe { button.expect("a button").performClick(None) };
    spin(mtm, 0.05);
    check!("the button in the preview begins too", !is_open() && paste_all(2) == ["uno", "due"] && left() == 0);
    app().apply(Settings { paste_directly: true, ..app().settings() });
    let pastes = app().times_pasted();
    start(&["uno", "due"], none);
    check!("the first is pasted right away, if chosen so", app().times_pasted() == pastes + 1 && left() == 2);
    // Nothing can be chosen while ⌘V is still to be pressed.
    check!("⌘V is pressed", wait(mtm, &|| !app().is_pasting()));
    start(&["uno", "due"], command);
    check!("but not with command", app().times_pasted() == pastes + 1 && paste_all(2) == ["uno", "due"]);
    app().apply(Settings { paste_directly: false, ..app().settings() });

    // Whatever they are.
    copy(mtm, board, "Mail", &[&[(uti::TEXT, b"grassetto"), (uti::HTML, b"<b>grassetto</b>")]]);
    let urls = ["file:///tmp/a.pdf", "file:///tmp/b.pdf"];
    let files = urls.map(|f| [(uti::FILE_URL, f.as_bytes())]);
    copy(mtm, board, "Finder", &files.each_ref().map(|f| &f[..]));
    let png = painting(300, 200, 3, NSBitmapImageFileType::PNG);
    copy(mtm, board, "Preview", &[&[(uti::PNG, &png)]]);
    let picture = titles("")[0].clone();
    let several = titles("")[1].clone();
    start(&[&picture, "grassetto", &several, "uno"], none);
    check!("texts, pictures and files wait together", left() == 4 && offers(uti::PNG) && !offers(uti::TEXT));
    check!("a picture is pasted whole", paste(uti::PNG) == png);
    check!("a formatted text keeps its formats", paste(uti::HTML) == b"<b>grassetto</b>");
    app().set_pressing(1);
    let items = board.pasteboardItems().map(|i| i.to_vec()).unwrap_or_default();
    let url = |i: &Retained<NSPasteboardItem>| i.stringForType(&NSString::from_str(uti::FILE_URL));
    let given: Vec<String> = items.iter().filter_map(url).map(|u| u.to_string()).collect();
    check!("files copied together stay together", given == urls);
    spin(mtm, 0.2);
    check!("and count as one", left() == 1 && paste_all(1) == ["uno"]);
    start(&["grassetto", "uno"], none);
    let slow = paste(uti::HTML) == b"<b>grassetto</b>" && left() == 1 && read(uti::TEXT) == b"grassetto";
    check!("an app that is slow to paste one gets nothing of the next", slow);
    spin(mtm, 0.2);
    check!("which is still to be pasted", left() == 1 && paste_all(1) == ["uno"] && left() == 0);
    // Pressed three times at once: the app was busy, and does the other two later.
    start(&["uno", "due", "tre", "quattro"], none);
    app().set_pressing(3);
    let read_all = |n: usize| {
        let one = || {
            let (before, got) = (left(), read(uti::TEXT));
            wait(mtm, &|| left() < before);
            String::from_utf8_lossy(&got).into_owned()
        };
        (0..n).map(|_| one()).collect::<Vec<_>>()
    };
    check!("an app that is behind gets one for each time", read_all(3) == ["uno", "due", "tre"] && left() == 1);
    let more = read(uti::TEXT);
    spin(mtm, 0.2);
    check!("and no more than that", more == b"tre" && left() == 1 && paste_all(1) == ["quattro"]);
    start(&["grassetto", "uno"], shift);
    check!("with shift they are plain", !offers(uti::HTML) && paste_all(2) == ["grassetto", "uno"]);
    app().close_panel();
    spin(mtm, 0.05);
    app().apply(Settings::default());
}

fn menu_for(ids: &[i64]) -> Retained<NSMenu> {
    app().open_panel(false);
    app()
        .with_panel(|p| {
            p.bring_back(ids);
            p.chosen_menu()
        })
        .expect("the panel is open")
}

fn perform(menu: &NSMenu, action: Sel) -> bool {
    let Some(at) = menu.itemArray().iter().position(|i| i.action() == Some(action)) else { return false };
    menu.performActionForItemAtIndex(at as isize);
    true
}

pub(super) fn opening_with(mtm: MainThreadMarker, board: &NSPasteboard) {
    use super::{FAIL_OPEN_IMAGE, OPEN_LOOKUPS, OPENED};
    use crate::open_with::Types;
    use objc2_foundation::NSURL;
    use std::fs::{self, Permissions};
    use std::os::unix::fs::{PermissionsExt, symlink};

    app().apply(Settings::default());
    unpin_all();
    app().clear();
    let data = app().dir();
    let root = data.join("Opened");
    let mode = |p: &Path| fs::metadata(p).expect("mode").permissions().mode() & 0o777;
    let chmod = |p: &Path, mode| fs::set_permissions(p, Permissions::from_mode(mode)).expect("permissions");
    let urls =
        |id| app().to_open(id).expect("openable").iter().map(|u| u.to_file_path().expect("file")).collect::<Vec<_>>();
    let folder = |paths: &[PathBuf]| paths[0].parent().expect("copy folder").to_owned();
    let submenu =
        |m: &NSMenu| m.itemArray().iter().find(|i| i.title().to_string() == tr().open_with).and_then(|i| i.submenu());
    // AppKit sends this delegate callback when tracking begins. The test stays off screen.
    let update = |menu: &NSMenu| menu.delegate().expect("submenu delegate").menuNeedsUpdate(menu);
    let png = painting(36, 27, 1, NSBitmapImageFileType::PNG);
    let tiff = painting(36, 27, 2, NSBitmapImageFileType::TIFF);
    copy(mtm, board, "Preview", &[&[(uti::PNG, &png)]]);
    let id = newest();
    OPEN_LOOKUPS.set(0);
    let first_menu = menu_for(&[id]);
    check!("a picture offers an Open With submenu", submenu(&first_menu).is_some());
    let first_sub = submenu(&first_menu).expect("picture menu");
    check!("Open With is reachable from the clip menu without a custom spoken action", {
        app().with_panel(|p| p.spoken_actions(id).iter().all(|action| action.name().to_string() != tr().open_with))
            == Some(true)
    });
    check!("a closed submenu looks up no apps and writes nothing", OPEN_LOOKUPS.get() == 0 && !root.exists());
    update(&first_sub);
    let child = first_sub.itemArray().iter().find(|i| i.action() == Some(sel!(openWith:))).expect("PNG handler");
    let chosen_app = child.title().to_string();
    check!("updating the submenu looks up apps once without writing the picture", {
        OPEN_LOOKUPS.get() == 1 && !root.exists()
    });
    let text = |s: &str| {
        copy(mtm, board, "Notes", &[&[(uti::TEXT, s.as_bytes())]]);
        newest()
    };
    let other = text("different row");
    let _other_menu = menu_for(&[other]);
    check!("a retained submenu action still opens its original clip and app", {
        perform(&first_sub, sel!(openWith:))
            && OPENED.with_borrow(|opened| {
                opened.len() == 1 && crate::open_with::name(&opened[0].1).as_deref() == Some(&chosen_app)
            })
            && app().with_panel(|_| ()).is_none()
    });
    let opened = OPENED.take();
    let first = opened[0].0[0].to_file_path().expect("picture copy");
    let parent = first.parent().expect("folder");
    let substitute = data.join("atomic-save.tmp");
    fs::write(&substitute, b"changed").expect("temporary contents");
    check!("a plain save and an atomic replacement of the copy are refused", {
        mode(&first) == 0o400
            && mode(parent) == 0o500
            && fs::write(&first, b"changed").is_err()
            && fs::rename(&substitute, &first).is_err()
            && fs::read(&first).ok().as_deref() == Some(&png)
    });
    chmod(parent, 0o700);
    chmod(&first, 0o600);
    fs::write(&first, b"changed").expect("the owner can edit the copy");
    let renamed = root.join("renamed");
    fs::rename(parent, &renamed).expect("the owner can move the copy");
    spin(mtm, 0.01);
    let second = urls(id);
    check!("each opening writes the history bytes to a fresh folder", {
        second[0] != first
            && fs::read(&second[0]).ok().as_deref() == Some(&png)
            && fs::read(&app().image_files(id, 0)[0]).ok().as_deref() == Some(&png)
    });

    // Capture normally converts small TIFFs to PNG. Model a TIFF that could not be converted.
    let mixed = Capture {
        reps: vec![
            Representation { item: 0, uti: uti::PNG.into(), data: png.clone() },
            Representation { item: 1, uti: uti::TIFF.into(), data: tiff.clone() },
        ],
        ..Capture::default()
    };
    let pictures = app().store_mut().insert(&mixed, Kind::Image, None, system::now()).unwrap().id;
    let count = || fs::read_dir(&root).expect("copies").count();
    let before = count();
    FAIL_OPEN_IMAGE.set(Some(1));
    let dummy_app = NSURL::from_file_path(data.join("Made-up.app")).expect("app URL");
    app().open_with(pictures, &dummy_app);
    FAIL_OPEN_IMAGE.set(None);
    check!(
        "a failed second export leaves no partial folder or open request",
        count() == before && OPENED.with_borrow(Vec::is_empty)
    );
    let both = urls(pictures);
    check!("the two distinct formats go together", {
        both.len() == 2
            && both[0].parent() == both[1].parent()
            && fs::read(&both[0]).ok().as_deref() == Some(&png)
            && fs::read(&both[1]).ok().as_deref() == Some(&tiff)
    });

    let contains = |types: Types, u: &NSURL| types.apps().iter().any(|a| &**a == u);
    let all = app().types_of(pictures).expect("picture types").apps();
    check!("every offered picture handler supports PNG and TIFF", {
        !all.is_empty()
            && all.iter().all(|u| {
                contains(Types::Images(vec![uti::PNG.into()]), u) && contains(Types::Images(vec![uti::TIFF.into()]), u)
            })
    });
    let make_file = |name| {
        let path = data.join(name);
        fs::write(&path, b"made-up file").expect("file");
        path
    };
    let pdf = make_file("made-up.pdf");
    let jpg = make_file("made-up.jpg");
    let folder_path = data.join("made-up-folder");
    fs::create_dir(&folder_path).expect("ordinary folder");
    let no_ext = make_file("made-up-extensionless");
    let unknown = make_file("made-up.cplatchunknownext");
    let as_url = |p: &Path| NSURL::from_file_path(p).unwrap().absoluteString().unwrap().to_string();
    let files = |paths: &[PathBuf]| {
        let urls: Vec<_> = paths.iter().map(|p| as_url(p)).collect();
        let data: Vec<_> = urls.iter().map(|u| [(uti::FILE_URL, u.as_bytes())]).collect();
        let items: Vec<Item<'_>> = data.iter().map(|d| d.as_slice()).collect();
        copy(mtm, board, "Finder", &items);
        newest()
    };
    let file_id = files(&[pdf.clone(), jpg.clone()]);
    let all = app().types_of(file_id).expect("file types").apps();
    check!("the file clip hands out its own two paths", urls(file_id) == [pdf.clone(), jpg.clone()]);
    check!("every offered file handler supports PDF and JPEG", {
        !all.is_empty()
            && all
                .iter()
                .all(|u| contains(Types::Files(vec![pdf.clone()]), u) && contains(Types::Files(vec![jpg.clone()]), u))
    });
    let other_files = files(&[folder_path, no_ext, unknown]);
    let names = |paths: Vec<PathBuf>| {
        Types::Files(paths).apps().iter().filter_map(|u| u.absoluteString()).map(|s| s.to_string()).collect::<Vec<_>>()
    };
    check!("an unknown extension has the same handlers as an extensionless file", {
        let files = urls(other_files);
        files.len() == 3
            && !names(vec![files[0].clone()]).is_empty()
            && !names(vec![files[1].clone()]).is_empty()
            && names(vec![files[1].clone()]) == names(vec![files[2].clone()])
    });
    fs::remove_file(&pdf).expect("remove original");
    check!("only the existing file is opened", urls(file_id) == [jpg.clone()]);
    fs::remove_file(&jpg).expect("remove original");
    check!("a clip with no existing files and a selection of several clips have no Open With", {
        submenu(&menu_for(&[file_id])).is_none() && submenu(&menu_for(&[id, pictures])).is_none()
    });

    let url = "https://example.com/ghp_abcdefghijklmnopqrstuvwxyzABCDEFGHIJ";
    copy(mtm, board, "Safari", &[&[(uti::TEXT, url.as_bytes()), (uti::URL, url.as_bytes())]]);
    let hidden = newest();
    app().open_with(hidden, &dummy_app);
    check!("a genuinely hidden link supplies no type, contents or application launch", {
        app().store().clip(hidden).unwrap().is_some_and(|c| c.kind == Kind::Link && c.hidden.is_some())
            && app().types_of(hidden).is_none()
            && app().to_open(hidden).is_none()
            && app().to_share(hidden).is_none()
            && OPENED.with_borrow(Vec::is_empty)
    });
    let deleting_menu = menu_for(&[id]);
    let deleting = submenu(&deleting_menu).expect("submenu");
    update(&deleting);
    app().delete(&[id]);
    check!("a retained menu child and both content paths refuse a clip pending deletion", {
        perform(&deleting, sel!(openWith:))
            && OPENED.with_borrow(Vec::is_empty)
            && app().to_open(id).is_none()
            && app().to_share(id).is_none()
            && app().types_of(id).is_none()
    });
    app().close_panel();
    check!("deletion removes earlier opened copies", wait(mtm, &|| !folder(&second).exists()));

    let fake_folder = |clip, hours: i64| root.join(format!("{clip}-{}-0", system::now() - hours * 3_600_000));
    fs::create_dir_all(&root).unwrap();
    let ancient = fake_folder(pictures, 48);
    let future = fake_folder(pictures, -24);
    let recent = fake_folder(pictures, 20);
    for p in [&ancient, &future, &recent] {
        fs::create_dir(p).unwrap();
    }
    app().use_in_turn(&[pictures, other], false, false);
    app().open_panel(false);
    app().delete(&[other]);
    // SAFETY: the block takes one timer argument and the timer is never scheduled.
    let timer = unsafe {
        objc2_foundation::NSTimer::timerWithTimeInterval_repeats_block(1.0, false, &block2::StackBlock::new(|_| {}))
    };
    app().sweep_opened_now_for_test();
    // SAFETY: the tick takes the timer as an unused argument.
    let (): () = unsafe { msg_send![app(), tick: &*timer] };
    check!("the tick sweeps old and future pictures while the queue and Undo are active", {
        !ancient.exists() && !future.exists() && recent.exists() && app().queue().left() == 2 && app().can_undo()
    });
    app().queue().stop();
    app().close_panel();
    let loan = fake_folder(pictures, 48);
    fs::create_dir(&loan).unwrap();
    let lent = app().use_joined(&[other_files], copylatch_core::several::Separator::NewLine, false);
    let loan_count = board.changeCount();
    app().sweep_opened(false).unwrap();
    check!("the sweep removes old pictures during a file loan without touching the pasteboard", {
        lent && !loan.exists() && board.changeCount() == loan_count
    });
    app().sweep_opened(true).expect("sweep copies");

    let target = data.join("made-up-outside-Opened");
    let target_child = target.join(fake_folder(pictures, 48).file_name().unwrap());
    fs::create_dir_all(&target_child).unwrap();
    fs::write(target_child.join("kept"), b"keep it").unwrap();
    chmod(&target_child, 0o500);
    let intact = || mode(&target_child) == 0o500 && fs::read(target_child.join("kept")).unwrap() == b"keep it";
    symlink(&target, &root).unwrap();
    let after_root_link = urls(pictures);
    check!("opening replaces a symlink at Opened without touching its target", {
        fs::symlink_metadata(&root).unwrap().is_dir() && folder(&after_root_link).starts_with(&root) && intact()
    });
    app().sweep_opened(true).unwrap();
    symlink(&target, &root).unwrap();
    app().sweep_opened(false).unwrap();
    check!("a sweep also replaces a symlink at Opened without following it", {
        fs::symlink_metadata(&root).unwrap().is_dir() && intact()
    });
    let child_link = fake_folder(pictures, 48);
    symlink(&target_child, &child_link).unwrap();
    app().sweep_opened(false).unwrap();
    check!("the sweep unlinks a child link without changing the target mode", {
        fs::symlink_metadata(&child_link).is_err() && intact()
    });
    chmod(&target_child, 0o700);

    let latest = urls(pictures);
    // Let the history trust the date for retention, without changing the Mac's clock.
    let now = system::now();
    app().store().enforce(&copylatch_core::Retention::from(&Settings::default()), now - 24 * 3_600_000 - 1).unwrap();
    app().store().touch(pictures, system::now() - 48 * 3_600_000).unwrap();
    app().apply(Settings { image_days: 1, ..Settings::default() });
    app().purge();
    check!("the retention purge removes the copies of an expired picture", {
        wait(mtm, &|| !folder(&latest).exists()) && app().store().clip(pictures).unwrap().is_none()
    });
    copy(mtm, board, "Preview", &[&[(uti::PNG, &png)]]);
    let clear = urls(newest());
    app().clear();
    check!("clearing the history sweeps its copies", wait(mtm, &|| !folder(&clear).exists()));
    let mut large = png.clone();
    large.resize(2_000_000, 42);
    copy(mtm, board, "Preview", &[&[(uti::PNG, &large)]]);
    let space_id = newest();
    let space = urls(space_id);
    app().apply(Settings { max_mb: 1, ..Settings::default() });
    app().purge();
    check!("the space limit also sweeps the copies of a removed picture", {
        wait(mtm, &|| !folder(&space).exists()) && app().store().clip(space_id).unwrap().is_none()
    });
    app().apply(Settings::default());
    app().sweep_opened(true).unwrap();
}

pub(super) fn line_by_line(mtm: MainThreadMarker, board: &NSPasteboard) {
    unpin_all();
    app().clear();
    app().apply(Settings::default());
    let text = |s: &str| {
        copy(mtm, board, "Notes", &[&[(uti::TEXT, s.as_bytes())]]);
        newest()
    };
    let original = "alpha\r\n\t \r bravo \t\ncharlie\u{2028}delta";
    let id = text(original);
    let read = || board.stringForType(&NSString::from_str(uti::TEXT)).map(|s| s.to_string()).unwrap_or_default();
    let action = sel!(pasteLines:);
    let next = sel!(skipPasting:);
    let stop = sel!(stopPasting:);
    let option = NSEventModifierFlags::Option;
    let left = || app().queue().left();
    let marked = |suffix: &str| crate::pasteboard::types(board).iter().any(|t| t.ends_with(suffix));
    let enter = |flags| press(mtm, 36, "\r", flags);
    let offered = |id| menu_for(&[id]).itemArray().iter().any(|item| item.action() == Some(action));
    let start = || assert!(perform(&menu_for(&[id]), action), "offered the line paste");
    let paste = |expected: &str| {
        let before = left();
        app().set_pressing(1);
        let got = read();
        got == expected && wait(mtm, &|| left() < before)
    };
    check!("a multiline text has a line-by-line menu item", offered(id));
    enter(option);
    check!("option-return offers the first nonblank line", left() == 4 && paste("alpha"));
    let count = board.changeCount();
    let late = read() == "alpha";
    app().set_pressing(1);
    let repeats = read() == "alpha" && left() == 3;
    check!("a late reader can make an immediate paste repeat the previous line", {
        late && repeats && wait(mtm, &|| board.changeCount() != count) && left() == 3
    });
    check!("the remaining lines still paste in order", {
        paste(" bravo \t")
            && paste("charlie")
            && paste("delta")
            && left() == 0
            && read() == "delta"
            && app().on_pasteboard().is_none()
            && titles("").len() == 1
    });
    app().queue().stop();

    for (direct, permitted) in [(false, true), (true, false), (true, true)] {
        app().apply(Settings { paste_directly: direct, ..Settings::default() });
        app().set_may_paste(permitted);
        for how in ["menu", "VoiceOver", "option-return", "command-option-return"] {
            let menu = menu_for(&[id]);
            let count = app().times_pasted();
            match how {
                "menu" => {
                    perform(&menu, action);
                }
                "VoiceOver" => {
                    let actions = app().with_panel(|p| p.spoken_actions(id)).expect("the panel");
                    let chosen =
                        actions.iter().find(|a| a.name().to_string() == tr().line_by_line).expect("the action");
                    // SAFETY: the handler belongs to the retained Accessibility action.
                    unsafe { &*chosen.handler() }.call(());
                    wait(mtm, &|| left() == 4);
                }
                "option-return" => enter(option | NSEventModifierFlags::Shift),
                _ => enter(option | NSEventModifierFlags::Command),
            }
            let expected = u32::from(direct && permitted && how != "command-option-return");
            let expect_settings = direct && !permitted && how == "menu";
            let prefs = app().prefs();
            let showed_settings = prefs.as_ref().is_some_and(|p| p.window().isVisible());
            if let Some(prefs) = prefs.filter(|_| showed_settings) {
                prefs.window().close();
            }
            check!(format!("first line from {how}, direct={direct}, permitted={permitted}"), {
                wait(mtm, &|| !app().is_pasting())
                    && app().times_pasted() == count + expected
                    && left() == 4
                    && paste("alpha")
                    && showed_settings == expect_settings
            });
            app().queue().stop();
        }
    }
    app().set_may_paste(true);
    app().apply(Settings::default());

    // The board alone would read every item of a clip at once.
    let piece = |n: usize| {
        let item = board.pasteboardItems().filter(|all| n < all.len()).map(|all| all.objectAtIndex(n));
        item.and_then(|i| i.stringForType(&NSString::from_str(uti::TEXT))).map(|s| s.to_string()).unwrap_or_default()
    };
    let stall = |expected: &str| {
        for n in 0..4 {
            let count = board.changeCount();
            app().set_pressing(0);
            if piece(0) != expected || !wait(mtm, &|| board.changeCount() != count || app().queue().stuck()) {
                return false;
            }
            if app().queue().stuck() != (n == 3) {
                return false;
            }
        }
        true
    };
    start();
    check!("the fourth look marks a stalled line while keeping it pasteable", {
        stall("alpha")
            && app().menu_number() == "4!"
            && app().tip().contains(tr().not_moving)
            && left() == 4
            && read() == "alpha"
    });
    app().open_panel(false);
    check!("the footer explains the stall and both menus offer Next above Stop", {
        app().with_panel(|p| p.footer_text()).as_deref() == Some(tr().not_moving)
            && [&app().icon_menu(), &app().gear_menu()].iter().all(|menu| {
                let actions = items(menu);
                actions.windows(2).any(|pair| pair[0].0 == tr().go_to_next && pair[1].0 == tr().stop_one_by_one)
            })
    });
    check!("Next resumes line pasting", {
        perform(&app().gear_menu(), next) && app().menu_number() == "3" && paste(" bravo \t") && paste("charlie")
    });
    spin(mtm, 1.05);
    check!("Next on the last stalled line leaves that line and clears the number", {
        stall("delta")
            && perform(&app().icon_menu(), next)
            && read() == "delta"
            && left() == 0
            && app().menu_number().is_empty()
            && !marked("TransientType")
    });

    let one = text("only one line");
    for bad in [one, text(&"line\n".repeat(1_000)), text(&"xy".repeat(500_001)), text("https://example.com")] {
        check!(format!("ineligible clip {bad} has no line action"), !offered(bad));
    }
    let key = "-----BEGIN PRIVATE KEY-----\nabcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+/\n-----END PRIVATE KEY-----";
    let hidden = text(key);
    check!("a hidden multiline key has no line action", {
        app().store().is_hidden(hidden).unwrap_or(false) && !offered(hidden)
    });
    menu_for(&[one]);
    enter(option);
    check!("an ineligible clip still uses the ordinary paste pathway", left() == 0 && read() == "only one line");
    copy(mtm, board, "Notes", &[&[(uti::TEXT, b"one\ntwo")], &[(uti::HTML, b"<b>three</b>")]]);
    check!("a clip with an HTML-only item has no line action", !offered(newest()));
    let picture = painting(36, 27, 1, NSBitmapImageFileType::PNG);
    copy(mtm, board, "Preview", &[&[(uti::PNG, &picture)]]);
    check!("a picture has no line action", !offered(newest()));

    app().collect();
    text(original);
    check!("one collected text is pasted whole", {
        perform(&app().icon_menu(), sel!(pasteInOrder:)) && left() == 0 && read() == original
    });
    app().collect();
    text("collected copy");
    let menu = menu_for(&[id]);
    REFUSES.set(1);
    check!(
        "a refused line queue leaves collection active",
        perform(&menu, action) && app().collecting_text().is_some()
    );
    REFUSES.set(0);
    check!("starting a line queue successfully ends collection", {
        perform(&menu, action) && left() == 4 && app().collecting_text().is_none()
    });
    let beeps = app().beeps();
    app().collect();
    check!("collecting cannot replace a live line queue", left() == 4 && app().beeps() == beeps + 1);
    app().queue().stop();

    check!("a whole-clip queue can also recover from a stall", {
        app().use_in_turn(&[one, id], false, false)
            && stall("only one line")
            && perform(&app().icon_menu(), next)
            && left() == 1
            && paste(original)
    });
    app().queue().stop();
    copy(mtm, board, "Notes", &[&[(uti::TEXT, b"first item")], &[(uti::TEXT, b"second item")]]);
    let two = newest();
    check!("a paste that asks for another item still moves a stalled queue", {
        let stalled = app().use_in_turn(&[two, one], false, false) && stall("first item");
        app().set_pressing(1);
        stalled
            && piece(1) == "second item"
            && wait(mtm, &|| left() == 1)
            && !app().queue().stuck()
            && paste("only one line")
    });
    app().queue().stop();
    let (stays, goes) = (text("stays"), text("goes"));
    check!("Next with nothing left to give ends like Stop", {
        let stalled = app().use_in_turn(&[stays, goes], false, false) && stall("stays");
        // As when a text that was changed takes the place of another: the queue is not told.
        app().store().delete(goes).unwrap();
        stalled
            && perform(&app().icon_menu(), next)
            && left() == 0
            && read() == "stays"
            && !marked("TransientType")
            && app().menu_number().is_empty()
    });
    start();
    assert!(stall("alpha"), "stalled the line queue");
    let saved_menu = app().icon_menu();
    write_items(board, &[&[(uti::TEXT, b"new external copy")]]);
    check!("a stale Next menu never replaces a newer copy", {
        perform(&saved_menu, next) && read() == "new external copy" && left() == 0
    });

    let card = "4539 1488 0343 6467";
    let card_clip = text(&format!("heading\n{card}"));
    for (at_card, hides) in [(false, true), (true, true), (true, false)] {
        app().apply(Settings { hide_secrets: hides, ..Settings::default() });
        let begun = perform(&menu_for(&[card_clip]), action) && (!at_card || paste("heading"));
        check!(format!("a promised line is marked as secret: card={at_card}, with hiding={hides}"), {
            marked("TransientType") && marked("ConcealedType") == (at_card && hides)
        });
        check!(format!("stopping on a card={at_card}, with hiding={hides}"), {
            begun
                && perform(&app().icon_menu(), stop)
                && left() == 0
                && !marked("TransientType")
                && marked("ConcealedType") == (at_card && hides)
                && read() == if at_card { card } else { "heading" }
                && app().on_pasteboard().is_none()
                && app().menu_number().is_empty()
        });
    }
    app().apply(Settings::default());
    check!("a hidden clip is marked as secret while it is promised, and while a late reader can have it", {
        let clip = text(key);
        app().use_in_turn(&[clip, id], false, false)
            && app().store().is_hidden(clip).unwrap_or(false)
            && marked("TransientType")
            && marked("ConcealedType")
            && paste(key)
            && marked("ConcealedType")
            && {
                let count = board.changeCount();
                read() == key && wait(mtm, &|| board.changeCount() != count)
            }
            && marked("TransientType")
            && !marked("ConcealedType")
            && paste(original)
    });
    app().queue().stop();
    start();
    app().open_panel(false);
    app().delete(&[id]);
    check!("an undoable deletion leaves the lines in order", paste("alpha") && left() == 3);
    app().close_panel();
    check!("closing commits the deletion and leaves the current line", {
        wait(mtm, &|| left() == 0) && !marked("TransientType") && read() == " bravo \t"
    });
    let id = text(original);
    let restart = || assert!(perform(&menu_for(&[id]), action), "offered the line paste again");
    restart();
    let note = unsafe { NSNotification::notificationWithName_object(ns_string!("TestLeaving"), None) };
    // SAFETY: the termination handler takes one notification argument.
    let (): () = unsafe { msg_send![app(), leaving: &*note] };
    check!(
        "quitting leaves the current line without a promise",
        left() == 0 && read() == "alpha" && !marked("TransientType")
    );
    restart();
    app().clear();
    check!(
        "clearing also leaves the current line without a promise",
        left() == 0 && read() == "alpha" && !marked("TransientType")
    );
    app().apply(Settings::default());
    app().close_panel();
}

/// Choices for a joined copy, and saving another clip without writing to the pasteboard.
pub(super) fn joined(mtm: MainThreadMarker, board: &NSPasteboard, dir: &Path) {
    fn submenu(menu: &NSMenu) -> Option<Retained<NSMenu>> {
        menu.itemArray().iter().find_map(|i| i.submenu())
    }
    app().clear();
    app().apply(Settings { paste_directly: true, ..Settings::default() });
    app().set_may_paste(false);
    let text = |s: &str| {
        copy(mtm, board, "Notes", &[&[(uti::TEXT, s.as_bytes())]]);
        app().on_pasteboard().expect("the text just copied")
    };
    let ids = [text("prima\r\n"), text("seconda\n")];
    let read = || board.stringForType(&NSString::from_str(uti::TEXT)).map(|s| s.to_string()).unwrap_or_default();
    let (pastes, count) = (app().times_pasted(), titles("").len());
    let separators = submenu(&menu_for(&ids)).is_some_and(|s| s.numberOfItems() == 4);
    check!("the chosen texts have four separator actions", separators);
    check!("the chosen texts can be saved as one", {
        menu_for(&ids).itemArray().iter().any(|i| i.action() == Some(sel!(saveJoined:)))
    });
    if !separators {
        app().close_panel();
        app().set_may_paste(true);
        app().apply(Settings::default());
        return;
    }
    for (n, expected) in
        ["prima seconda\n", "prima, seconda\n", "prima\tseconda\n", "prima\n\nseconda\n"].iter().enumerate()
    {
        let sub = submenu(&menu_for(&ids)).expect("the separators");
        sub.performActionForItemAtIndex(n as isize);
        check!(format!("separator {n} copies without opening Settings"), {
            read() == *expected
                && app().times_pasted() == pastes
                && app().prefs().is_none()
                && titles("").len() == count
        });
    }
    app().set_may_paste(true);
    let sub = submenu(&menu_for(&ids)).expect("the separators");
    sub.performActionForItemAtIndex(1);
    check!("the paste choice asks to paste the same result", {
        app().times_pasted() == pastes + 1 && read() == "prima, seconda\n" && wait(mtm, &|| !app().is_pasting())
    });

    let known = text("prima\r\nseconda\n");
    let menu = menu_for(&ids);
    app().fold_pinned(true);
    app().with_panel(|p| p.type_text("unrelated search"));
    app().pause_until(Settings::UNTIL_RESUMED);
    let before = board.changeCount();
    check!("saving pins the existing join, selects it, and does not copy", {
        perform(&menu, sel!(saveJoined:))
            && board.changeCount() == before
            && titles("").len() == count + 1
            && app().store().clip(known).ok().flatten().is_some_and(|c| c.pinned)
            && app().with_panel(|p| p.selected()) == Some(Some(known))
            && !app().folds_pinned()
    });
    app().pause_until(0);

    let menu = menu_for(&ids);
    let sub = submenu(&menu).expect("the separators");
    app().delete(&ids[..1]);
    let beeps = app().beeps();
    sub.performActionForItemAtIndex(1);
    check!(
        "an old join menu never substitutes the surviving clip",
        board.changeCount() == before && app().beeps() == beeps + 1
    );
    check!("an old save menu never pins the surviving clip", {
        perform(&menu, sel!(saveJoined:))
            && app().beeps() == beeps + 2
            && app().store().clip(ids[1]).ok().flatten().is_some_and(|c| !c.pinned)
    });
    app().close_panel();
    app().finish_deleting();

    app().apply(Settings { hide_secrets: true, ..Settings::default() });
    let head = "-----BEGIN PRIVATE KEY-----";
    let body = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+/\n-----END PRIVATE KEY-----";
    let pieces = [text(head), text(body)];
    let key = format!("{head}\n{body}");
    let on_disk = |s: &str| {
        let path = dir.join("history.sqlite");
        [path.clone(), path.with_file_name("history.sqlite-wal")]
            .iter()
            .any(|p| std::fs::read(p).is_ok_and(|bytes| bytes.windows(s.len()).any(|part| part == s.as_bytes())))
    };
    let menu = menu_for(&pieces);
    let beeps = app().beeps();
    check!("the two ordinary clips cannot be saved as a key", {
        perform(&menu, sel!(saveJoined:))
            && app().beeps() == beeps + 1
            && !on_disk(&key)
            && app().with_panel(|p| p.footer_text()).as_deref() == Some(tr().joined_has_key)
    });
    let hidden = text(&key);
    let menu = menu_for(&[ids[1], hidden]);
    check!("a hidden input has no Save command", !perform(&menu, sel!(saveJoined:)) && !on_disk(&key));
    // A caller may still have the action without the current menu's eligibility.
    let saved = app().with_panel(|p| {
        let args = crate::panel::numbers(&[ids[1], hidden]);
        // SAFETY: the tested action takes one object, and the menu has already proved it exists.
        let (): () = unsafe { msg_send![p, saveJoined: &*args] };
    });
    check!("the save action also refuses a hidden input directly", {
        saved.is_some() && !app().save_joined(&[ids[1], hidden]) && !on_disk(&key)
    });
    let sub = submenu(&menu).expect("a hidden clip can still be joined for a copy");
    let count = titles("").len();
    sub.performActionForItemAtIndex(0);
    check!("a joined hidden clip stays concealed outside the history", {
        crate::pasteboard::types(board).iter().any(|t| t == "org.nspasteboard.ConcealedType")
            && titles("").len() == count
            && !on_disk(&key)
    });
    app().apply(Settings { hide_secrets: false, ..Settings::default() });
    check!("joining and saving works when key hiding is off", {
        perform(&menu_for(&pieces), sel!(saveJoined:)) && on_disk(&key)
    });
    let another = text("terza");
    let wanted = [ids[1], another];
    let menu = menu_for(&wanted);
    meddle(dir, "CREATE TRIGGER refuse_join BEFORE INSERT ON clips BEGIN SELECT RAISE(ABORT, 'a test'); END");
    check!("a refused save keeps the selection and explains what happened", {
        perform(&menu, sel!(saveJoined:))
            && app().with_panel(|p| p.chosen()).as_deref() == Some(&wanted[..])
            && app().with_panel(|p| p.footer_text()).as_deref() == Some(tr().text_not_saved)
    });
    meddle(dir, "DROP TRIGGER refuse_join");
    let pictures = [1, 2].map(|seed| {
        let png = painting(70, 50, seed, NSBitmapImageFileType::PNG);
        copy(mtm, board, "Preview", &[&[(uti::PNG, &png)]]);
        app().on_pasteboard().expect("the picture just copied")
    });
    let menu = menu_for(&pictures);
    check!("pictures have no join commands and a direct save writes no drag files", {
        submenu(&menu).is_none()
            && !perform(&menu, sel!(saveJoined:))
            && !app().save_joined(&pictures)
            && std::fs::read_dir(dir.join("Drag")).into_iter().flatten().next().is_none()
    });
    app().apply(Settings::default());
    unpin_all();
    app().clear();
}

pub(super) fn using_up(mtm: MainThreadMarker, board: &NSPasteboard, dir: &Path) {
    unpin_all();
    app().clear();
    app().apply(Settings { paste_directly: true, ..Settings::default() });
    app().set_may_paste(false);
    let keep = |id| app().store().clip(id).ok().flatten().is_some();
    let action = sel!(copyAndDelete:);
    let format = [(uti::TEXT, &b"formatted"[..]), (uti::HTML, &b"<b>formatted</b>"[..])];
    copy(mtm, board, "Notes", &[&format]);
    let id = newest();
    let menu = menu_for(&[id]);
    let offered = menu.itemArray().iter().any(|item| item.action() == Some(action));
    check!("an unpinned clip offers Copy and Delete", offered);
    if !offered {
        app().close_panel();
        app().set_may_paste(true);
        app().apply(Settings::default());
        return;
    }
    let beeps = app().beeps();
    REFUSES.set(1);
    perform(&menu, action);
    REFUSES.set(0);
    check!("a refused write keeps the clip and the panel", {
        keep(id) && app().with_panel(|_| ()).is_some() && app().beeps() == beeps + 1 && !app().deleted().contains(&id)
    });
    app().store().set_pinned(id, true).expect("pin it after making the menu");
    let changes = board.changeCount();
    perform(&menu, action);
    check!("a pin given while the menu was open keeps the clip", {
        keep(id) && board.changeCount() == changes && !perform(&menu_for(&[id]), action)
    });
    app().store().set_pinned(id, false).expect("unpin it");
    let menu = menu_for(&[id]);
    meddle(dir, "ALTER TABLE reps RENAME TO away");
    perform(&menu, action);
    meddle(dir, "ALTER TABLE away RENAME TO reps");
    check!("an unreadable clip stays in the history", keep(id) && board.changeCount() == changes);

    let file = dir.join("once.txt");
    std::fs::write(&file, "keep this file").expect("sample file");
    let url = format!("file://{}", file.display());
    let png = painting(70, 50, 1, NSBitmapImageFileType::PNG);
    let other = [(uti::FILE_URL, &b"file:///tmp/another-copylatch-file"[..])];
    let hidden = [(uti::TEXT, &b"4539 1488 0343 6467"[..])];
    let picture = [(uti::PNG, &png[..])];
    let files = [(uti::FILE_URL, url.as_bytes())];
    let snapshot = || -> Vec<Vec<(String, Vec<u8>)>> {
        board
            .pasteboardItems()
            .into_iter()
            .flat_map(|a| a.to_vec())
            .map(|i| {
                let mut types: Vec<_> =
                    i.types().iter().filter_map(|t| Some((t.to_string(), i.dataForType(&t)?.to_vec()))).collect();
                types.sort();
                types
            })
            .collect()
    };
    app().apply(Settings { hide_secrets: true, ..Settings::default() });
    for (name, reps) in [
        ("formatted text", &[&format[..]][..]),
        ("picture", &[&picture[..]]),
        ("two files", &[&files[..], &other[..]]),
        ("hidden clip", &[&hidden[..]]),
    ] {
        copy(mtm, board, "Notes", reps);
        let id = newest();
        assert!(app().use_clip(id, false, false));
        let expected = snapshot();
        let menu = menu_for(&[id]);
        write_items(board, &[&[(uti::TEXT, b"unrelated pasteboard contents")]]);
        let applied = perform(&menu, action);
        let count = board.changeCount();
        let gone = applied && app().deleted().contains(&id) && wait(mtm, &|| !keep(id));
        let actual = snapshot();
        check!(format!("Copy and Delete keeps every item of {name} on the pasteboard"), {
            gone && !app().can_undo()
                && board.changeCount() == count
                && expected == actual
                && expected == snapshot()
                && (name != "hidden clip"
                    || actual.iter().flatten().any(|(t, _)| t == "org.nspasteboard.ConcealedType"))
        });
    }
    check!(
        "only the file clip goes away",
        std::fs::read_to_string(&file).as_deref().is_ok_and(|s| s == "keep this file")
    );

    app().apply(Settings { paste_directly: true, ..Settings::default() });
    copy(mtm, board, "Notes", &[&[(uti::TEXT, b"spoken action")]]);
    let id = newest();
    app().open_panel(false);
    let offered = app().with_panel(|p| p.spoken_actions(id)).expect("the panel is open");
    let use_up = offered.iter().find(|action| action.name().to_string() == tr().copy_and_delete);
    write_items(board, &[&[(uti::TEXT, b"unrelated pasteboard contents")]]);
    check!("VoiceOver uses and erases the clip it asked for without opening Settings", {
        use_up.is_some_and(|action| {
            // SAFETY: the block is alive as long as its action.
            unsafe { &*action.handler() }.call(()).as_bool()
        }) && wait(mtm, &|| !keep(id))
            && app().prefs().is_none()
            && board.stringForType(&NSString::from_str(uti::TEXT)).is_some_and(|s| s.to_string() == "spoken action")
    });

    app().set_may_paste(true);
    let others: Vec<_> = (0..200)
        .map(|n| {
            let r = Representation { item: 0, uti: uti::TEXT.into(), data: format!("erase after pasting {n}").into() };
            let c = Capture { reps: vec![r], ..Capture::default() };
            app().store_mut().insert(&c, Kind::Text, None, system::now()).expect("stored").id
        })
        .collect();
    copy(mtm, board, "Notes", &[&[(uti::TEXT, b"paste before erasing")]]);
    let id = newest();
    let menu = menu_for(&[id]);
    app().delete(&others);
    PRESSED.set(0);
    let pasted = perform(&menu, sel!(pasteAndDelete:));
    // Reopening while the old deletions still offer Undo runs their cleanup immediately.
    app().open_panel(false);
    let intact = keep(id) && others.iter().all(|id| keep(*id)) && PRESSED.get() == 0;
    let sent = wait(mtm, &|| PRESSED.get() == 1) && keep(id);
    app().close_panel();
    check!("the synthetic paste is sent before the pending clips are erased", {
        pasted && intact && sent && wait(mtm, &|| !keep(id) && others.iter().all(|id| !keep(*id)))
    });

    app().apply(Settings::default());
    copy(mtm, board, "Notes", &[&[(uti::TEXT, b"disk refuses the deletion")]]);
    let id = newest();
    let menu = menu_for(&[id]);
    meddle(dir, "CREATE TRIGGER refuse_used BEFORE DELETE ON clips BEGIN SELECT RAISE(ABORT, 'a test'); END");
    check!("a refused deletion stays out of the list and is reported", {
        perform(&menu, action)
            && wait(mtm, &|| app().troubles().has(crate::trouble::Trouble::Erasing))
            && keep(id)
            && app().deleted().contains(&id)
            && titles("").is_empty()
    });
    meddle(dir, "DROP TRIGGER refuse_used");
    app().set_erase_due();
    app().erase_if_due(std::time::Instant::now());
    check!(
        "the erase retry removes the clip and clears the warning",
        !keep(id) && !app().troubles().has(crate::trouble::Trouble::Erasing)
    );

    copy(mtm, board, "Notes", &[&[(uti::TEXT, b"gone on quit")]]);
    let id = newest();
    let menu = menu_for(&[id]);
    perform(&menu, action);
    app().open_panel(false);
    // SAFETY: no observer is given and the termination handler takes one notification argument.
    let note = unsafe { NSNotification::notificationWithName_object(ns_string!("TestLeaving"), None) };
    let (): () = unsafe { msg_send![app(), leaving: &*note] };
    app().open_history_again();
    check!("quitting with the panel open commits Copy and Delete", !keep(id));
    app().close_panel();

    app().apply(Settings { paste_directly: true, ..Settings::default() });
    copy(mtm, board, "Notes", &[&[(uti::TEXT, b"paste on quit")]]);
    let id = newest();
    let menu = menu_for(&[id]);
    QUIT.set(false);
    PRESSED.set(0);
    let pasted = perform(&menu, sel!(pasteAndDelete:));
    let ns = NSApplication::sharedApplication(mtm);
    // SAFETY: this delegate method takes the application and returns its termination reply.
    let reply: NSApplicationTerminateReply = unsafe { msg_send![app(), applicationShouldTerminate: &*ns] };
    check!("quitting waits for Paste and Delete to send the key", {
        pasted
            && reply == NSApplicationTerminateReply::TerminateLater
            && keep(id)
            && PRESSED.get() == 0
            && !QUIT.get()
            && wait(mtm, &|| QUIT.take())
            && PRESSED.get() == 1
    });
    // SAFETY: a hidden test cancels termination after the reply, so deliver its final notification here.
    let (): () = unsafe { msg_send![app(), leaving: &*note] };
    app().open_history_again();
    check!("the pasteboard still has the clip after the quitting erase", {
        !keep(id)
            && board.stringForType(&NSString::from_str(uti::TEXT)).is_some_and(|s| s.to_string() == "paste on quit")
    });
    app().apply(Settings::default());
    app().clear();
}

// MARK: Sharing

fn running(pid: u32) -> bool {
    // SAFETY: signal 0 only asks whether the process exists.
    pid != 0 && unsafe { libc::kill(pid as i32, 0) } == 0
}

/// What would be shared, and the process that shares it, without its menu.
pub(super) fn sharing(mtm: MainThreadMarker, board: &NSPasteboard, dir: &Path) {
    app().store().clear().expect("cleared");
    let shared = |items: &[Item]| {
        copy(mtm, board, "Notes", items);
        let id = newest();
        let clip = app().store().clip(id).expect("clip").expect("exists");
        app().can_share(&clip).then(|| app().to_share(id))
    };
    let text = Contents::Text("Nota da\ncondividere".into());
    check!("a text is shared as it is", shared(&[&[(uti::TEXT, b"Nota da\ncondividere")]]) == Some(Some(text)));
    let link = Contents::Link("https://example.com/a".into());
    check!("a link as an address", shared(&[&[(uti::TEXT, b"https://example.com/a ")]]) == Some(Some(link)));
    check!("only formatting is not offered", shared(&[&[(uti::HTML, b"<b>Solo HTML</b>")]]).is_none());

    let [one, two] = [1, 2].map(|seed| painting(64, 48, seed, NSBitmapImageFileType::PNG));
    let pictures = shared(&[&[(uti::PNG, &one)], &[(uti::PNG, &two)]]);
    let pictures = match pictures {
        Some(Some(Contents::Files(f))) => f,
        _ => Vec::new(),
    };
    let read: Vec<_> = pictures.iter().filter_map(|f| std::fs::read(f).ok()).collect();
    check!("every picture of a clip as a file", read == [one, two]);

    let paths = ["Relazione finale.txt", "bozza.txt"].map(|n| dir.join(n));
    paths.iter().for_each(|p| std::fs::write(p, "testo").expect("sample file"));
    let urls = paths.each_ref().map(|p| format!("file://{}", p.display()).replace(' ', "%20"));
    let files: [Item; 2] = [&[(uti::FILE_URL, urls[0].as_bytes())], &[(uti::FILE_URL, urls[1].as_bytes())]];
    check!("every file of a clip", shared(&files) == Some(Some(Contents::Files(paths.to_vec()))));
    std::fs::remove_file(&paths[0]).expect("deleted");
    let left = Contents::Files(vec![paths[1].clone()]);
    check!("without the ones that are gone", app().to_share(newest()) == Some(left));
    std::fs::remove_file(&paths[1]).expect("deleted");
    check!("and nothing when they all are", app().to_share(newest()).is_none());
    app().open_panel(false);
    app().share(newest());
    check!("then no menu opens", app().shares().count() == 0 && app().with_panel(|_| ()).is_none());

    // A process that shows nothing, for a second.
    shared(&[&[(uti::PNG, &painting(80, 60, 3, NSBitmapImageFileType::PNG))]]);
    let id = newest();
    let files = || app().image_files(id, 0);
    let exists = |f: &[PathBuf]| !f.is_empty() && f.iter().all(|f| f.exists());
    REHEARSAL.set(("--hidden", 1.0));
    HELPER.store(0, Relaxed);
    app().open_panel(false);
    app().share(id);
    check!("sharing closes the panel", app().with_panel(|_| ()).is_none() && app().shares().count() == 1);
    let written = files();
    check!("another process does it", wait(mtm, &|| running(HELPER.load(Relaxed))));
    app().delete(&[id]);
    app().clear();
    check!("its files stay as long as it runs, even without the clip", exists(&written) && app().shares().count() == 1);
    check!("then it quits by itself", wait(mtm, &|| app().shares().count() == 0) && !running(HELPER.load(Relaxed)));
    app().purge();
    check!("its files last a little longer", exists(&written));
    app().clear();
    check!("and go away with the history", !written.iter().any(|f| f.exists()));
    // As when Messages takes over, in a window of its own.
    REHEARSAL.set(("--handed-over", 0.0));
    let start = std::time::Instant::now();
    copy(mtm, board, "Notes", &[&[(uti::TEXT, b"Ancora una nota")]]);
    app().share(newest());
    let handed = (0..300).any(|_| {
        spin(mtm, 0.05);
        app().shares().count() == 0
    });
    let seconds = start.elapsed().as_secs_f64();
    check!(format!("handed over to another app, it lasts a little ({seconds:.0} s)"), handed && seconds > 9.0);
    REHEARSAL.set(("--hidden", 0.0));
}

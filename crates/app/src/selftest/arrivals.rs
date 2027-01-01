//! A copy that comes while the panel is open: what stays as it is, and what is written again.

use super::helpers::{
    answer_setting, by_hand, clips, copy, delete_all, down_row, drawing, find, in_maccy, list, make_maccy, marks,
    meddle, press, pull_row, reduce_motion, see_preview, spin, titles, wait, wait_long,
};
use super::rows::{glide, known};
use super::{ALERTS, FAILED, MACCY, MOTION, STEPS};
use crate::app::app;
use crate::strings::tr;
use crate::views::{ClipRow, Tile};
use crate::{system, views};
use copylatch_core::{Clip, PanelPosition, Query, Settings, uti};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSBezierPath, NSBitmapImageFileType, NSButton, NSColor, NSEventModifierFlags, NSPasteboard,
    NSTextField, NSTextView, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

pub(super) fn services(mtm: MainThreadMarker, board: &NSPasteboard, dir: &Path) {
    use super::helpers::{OtherApp, PASSWORD_PAGE, origin, write_items};
    use super::{HELD, STORING};
    use crate::incoming::TestWriter;
    use crate::trouble::Trouble;
    use objc2::runtime::NSObjectProtocol;
    use std::time::Duration;

    check!("the app provides Add to Copylatch", app().respondsToSelector(sel!(addToHistory:userData:error:)));
    delete_all();
    let settings = app().settings();
    let excluded = "com.example.excluded";
    app().apply(Settings { ignored_apps: Vec::new(), hide_secrets: true, ..settings.clone() });
    app().never_save_from(excluded, "Excluded", false);

    let selection = b"example selection";
    let rich = |text| {
        [
            (uti::TEXT, text),
            (uti::RTF, &br"{\rtf1 \b formatted selection}"[..]),
            (uti::CHROMIUM_SOURCE, &b"https://example.com/"[..]),
        ]
    };
    copy(mtm, board, "Safari", &[&rich(selection)]);
    let clipboard = (board.changeCount(), app().on_pasteboard());
    let service = NSPasteboard::pasteboardWithUniqueName();
    let select = |text: &[u8]| write_items(&service, &[&[(uti::TEXT, text)]]);
    let add = || app().add_selected(&service, None);
    let clip = |id| app().store().clip(id).expect("clip").expect("present");
    let reps = |id| app().store().representations(id).expect("representations");
    let newest = || {
        let id = app().store().rows(&Query::default(), None).expect("rows")[0].id;
        clip(id)
    };
    let kept = |before: Clip, original| {
        let mut after = clip(before.id);
        let moved = after.copies == before.copies + 1 && after.last_at > before.last_at;
        after.copies = before.copies;
        after.last_at = before.last_at;
        moved && before == after && reps(before.id) == original
    };
    let id = clipboard.1.expect("stored formatted copy");
    app().store().set_pinned(id, true).expect("pin");
    app().store().set_name(id, "Pinned selection").expect("name");
    let (before, original) = (clip(id), reps(id));
    std::thread::sleep(Duration::from_millis(2));
    select(selection);
    check!("adding a pinned formatted selection only updates its date and count", {
        // SAFETY: App implements the selector and the error slot is optional.
        unsafe {
            let _: () = msg_send![app(), addToHistory: &*service, userData: None::<&NSString>, error: std::ptr::null_mut::<*mut NSString>()];
        }
        original.iter().any(|r| r.uti == uti::RTF)
            && before.app_name.is_some()
            && before.source_url.is_some()
            && kept(before, original)
    });
    check!(
        "adding a selection leaves the clipboard unchanged",
        (board.changeCount(), app().on_pasteboard()) == clipboard
    );
    app().store().set_pinned(id, false).expect("unpin");

    let key = ["ghp_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6", "zzzz"].concat();
    let kept_key = key.replace("zzzz", "wwww");
    copy(mtm, board, "Safari", &[&rich(kept_key.as_bytes())]);
    let saved = newest();
    app().store().keep_hidden(&[saved.id]).expect("keep key");
    let (before, original) = (clip(saved.id), reps(saved.id));
    select(kept_key.as_bytes());
    std::thread::sleep(Duration::from_millis(2));
    check!("adding a kept key only updates its date and count", add() && kept(before, original));

    app().store().start_clearing().expect("start clearing");
    select(selection);
    check!("a re-added selection does not revive the clip being cleared", {
        add() && app().store().clip(id).expect("old row").is_none() && {
            let fresh = newest();
            let plain = reps(fresh.id);
            fresh.id != id
                && fresh.name.is_none()
                && fresh.app_id.is_none()
                && fresh.app_name.is_none()
                && fresh.source_url.is_none()
                && fresh.copies == 1
                && matches!(&plain[..], [rep] if rep.uti == uti::TEXT && rep.data == selection)
        }
    });
    while app().store().clear_some().expect("clear") {}

    app().collect();
    copy(mtm, board, "Notes", &[&[(uti::TEXT, b"in the collection")]]);
    select(b"outside the collection");
    check!("adding a selection neither joins nor stops collection", {
        app().menu_number() == "+1" && add() && app().menu_number() == "+1"
    });
    app().stop_collecting();

    app().pause_until(i64::MAX);
    select(b"added during pause");
    check!("the service works during a pause", add() && newest().title == "added during pause" && app().paused());
    let beeps = app().beeps();
    select(b"selection in excluded app");
    check!("the service refuses an excluded frontmost app once", {
        !app().add_selected(&service, Some(excluded))
            && app().beeps() == beeps + 1
            && titles("selection in excluded app").is_empty()
    });
    app().pause_until(0);

    let slow_format = OtherApp::copies(&service, "service format", 10.0, "plain from the provider");
    check!("the service does not ask for RTF", add() && newest().title == "plain from the provider");
    drop(slow_format);
    write_items(&service, &[&[(uti::RTF, br"{\rtf1 formatted only}")]]);
    check!("the service refuses a selection without plain text", !add());
    let marker = "org.nspasteboard.ConcealedType";
    write_items(&service, &[&[(uti::TEXT, b"test password"), (marker, b"")]]);
    check!("a private marker keeps the selection out", !add());
    let writer = TestWriter::new(&service, &[b"test password"]);
    STORING.set(Some(Box::new(move || writer.add(1, marker, b""))));
    check!("a marker added after reading keeps the selection out", !add() && STORING.take().is_none());
    let writer = TestWriter::new(&service, &[b"test password", b"second item"]);
    let count = service.changeCount();
    STORING.set(Some(Box::new(move || writer.add(2, uti::CHROMIUM_SOURCE, PASSWORD_PAGE))));
    check!("a password page added late to the second item keeps everything out", {
        !add() && STORING.take().is_none() && service.changeCount() == count && titles("test password").is_empty()
    });

    if super::copies::expires(&service) {
        use super::NO_HISTORY_METHOD;
        use crate::pasteboard::{asks_to_stay_out, marked, types};

        let text = NSString::from_str("private window selection");
        assert!(service.setString_forType(&text, &NSString::from_str(uti::TEXT)));
        let kinds = types(&service);
        assert!(asks_to_stay_out(&service, &kinds) && !marked(&kinds));
        check!("a private-window selection stays out", !add() && titles("private window selection").is_empty());

        // macOS only sets the expiry on an empty board. Let the worker miss the signal,
        // then let the main thread see the actual expiry on the same board.
        let count = service.changeCount();
        NO_HISTORY_METHOD.store(true, Relaxed);
        STORING.set(Some(Box::new(|| NO_HISTORY_METHOD.store(false, Relaxed))));
        let added = add();
        let checked = STORING.take().is_none();
        NO_HISTORY_METHOD.store(false, Relaxed);
        check!("the last look also refuses a private-window selection", {
            !added && checked && service.changeCount() == count && titles("private window selection").is_empty()
        });
    }

    select(key.as_bytes());
    check!("the service hides keys without writing their contents to disk", {
        add()
            && newest().hidden.is_some()
            && ["history.sqlite", "history.sqlite-wal"].iter().all(|file| {
                !std::fs::read(dir.join(file))
                    .expect("history file")
                    .windows(key.len())
                    .any(|bytes| bytes == key.as_bytes())
            })
    });
    let hidden = newest().id;
    let invalid = vec![0xff; copylatch_core::secrets::MOST + 1];
    let _writer = TestWriter::new(&service, &[key.as_bytes(), &invalid]);
    let accepted = add();
    check!("invalid text cannot turn a hidden key into a saved selection", !accepted && clip(hidden).hidden.is_some());

    let label = b"selection with a damaged second item";
    let damaged = [&b"\xff "[..], key.as_bytes()].concat();
    let _writer = TestWriter::new(&service, &[label, &damaged]);
    let accepted = add();
    select(label);
    let ordinary = add();
    check!("a label alone cannot save a malformed selection", {
        !accepted && ordinary && reps(newest().id).len() == 1 && newest().hidden.is_none()
    });

    let _writer = TestWriter::new(&service, &[b"partial selection", b"unavailable"]);
    *super::UNSEEN.lock().unwrap() = Some(("data", 2));
    let accepted = add();
    *super::UNSEEN.lock().unwrap() = None;
    check!(
        "one missing promised text refuses the whole selection",
        !accepted && titles("partial selection").is_empty()
    );

    meddle(dir, "CREATE TRIGGER refuse BEFORE INSERT ON clips BEGIN SELECT RAISE(ABORT, 'a test'); END");
    select(b"selection refused by the disk");
    check!("a storage failure is reported for ordinary text", !add() && app().troubles().has(Trouble::Copy));
    let refused = key.replace("zzzz", "yyyy");
    select(refused.as_bytes());
    check!("a storage failure is also reported for a hidden key", !add() && app().troubles().has(Trouble::Copy));
    meddle(dir, "DROP TRIGGER refuse");

    let slow = OtherApp::copies(&service, "text", 0.9, "selection that came too late");
    let since = Instant::now();
    check!("a slow provider does not hold the main thread", !add() && since.elapsed() < Duration::from_millis(400));
    let since = Instant::now();
    check!(
        "the next request is refused while the provider still waits",
        !add() && since.elapsed() < Duration::from_millis(100)
    );
    spin(mtm, 1.0);
    drop(slow);
    check!("the late answer was discarded", titles("selection that came too late").is_empty());

    app().collect();
    let late = b"selection with a late copy";
    write_items(board, &[&[(uti::TEXT, late)]]);
    let held = board.changeCount();
    HELD.store(held, Relaxed);
    app().check_pasteboard(origin("Notes"));
    std::thread::sleep(Duration::from_millis(2));
    select(late);
    // The test holds readers by count, which can coincide on different pasteboards.
    if service.changeCount() == held {
        select(late);
    }
    check!("adding a selection can finish while another copy is being read", {
        app().pending() == 1 && add() && app().pending() == 1
    });
    let selected = newest();
    check!("the service leaves the pending copy out of the collection until it is read", app().menu_number() == "+0");
    HELD.store(0, Relaxed);
    check!("an older copy of the same text keeps the selection’s date and origin", {
        wait_long(mtm, &|| app().pending() == 0) && {
            let again = newest();
            again.id == selected.id
                && again.last_at == selected.last_at
                && again.app_name.is_none()
                && again.copies == selected.copies + 1
        }
    });
    check!("the older pending copy joins the collection exactly once", app().menu_number() == "+1");
    app().stop_collecting();
    app().apply(settings);
    delete_all();
    // SAFETY: this board was created for this test alone, and is no longer needed.
    unsafe {
        let _: () = msg_send![&*service, releaseGlobally];
    }
}

/// How far from the top of what one sees each clip on show is drawn.
type Drawn = Vec<(String, f64)>;

pub(super) fn arriving(mtm: MainThreadMarker, board: &NSPasteboard, dir: &Path) {
    let (none, command) = (NSEventModifierFlags::empty(), NSEventModifierFlags::Command);
    let text = |s: &str| copy(mtm, board, "Notes", &[&[(uti::TEXT, s.as_bytes())]]);
    let pasted = || board.stringForType(&NSString::from_str(uti::TEXT)).map(|s| s.to_string()).unwrap_or_default();
    let all = || {
        let rows = app().store().rows(&Query::default(), None).expect("rows");
        rows.iter().map(|r| app().store().clip(r.id).expect("read").expect("a clip")).collect::<Vec<Clip>>()
    };
    let clip = |title: &str| all().into_iter().find(|c| c.title == title).expect("a clip");
    let labels = |v: &NSView| find::<NSTextField>(v).iter().map(|f| f.stringValue().to_string()).collect::<Vec<_>>();
    let is_clip = |row: isize| app().with_panel(|p| p.is_clip(row)) == Some(true);
    let row_of = |title: &str| {
        let folded = if app().folds_pinned() { all().iter().filter(|c| c.pinned).count() } else { 0 };
        let nth = titles("").iter().position(|t| t == title).expect("a clip") - folded;
        (0..list().numberOfRows()).filter(|r| is_clip(*r)).nth(nth).expect("a row")
    };
    let seen = || list().enclosingScrollView().expect("a list").contentView().bounds();
    let scroll_to = |y: f64| {
        let scroll = list().enclosingScrollView().expect("a list");
        scroll.contentView().scrollToPoint(NSPoint::new(0.0, y));
        scroll.reflectScrolledClipView(&scroll.contentView());
        spin(mtm, 0.01);
    };
    let on_show = || clips(&list()).into_iter().filter(|c| list().rowForView(c) >= 0).collect::<Vec<_>>();
    let type_in = |q: &str| {
        app().with_panel(|p| p.type_text(q));
        spin(mtm, 0.01);
    };
    // Looks more often than `wait`, for what is a matter of moments.
    let wait_until = |what: &dyn Fn() -> bool| {
        (0..600).any(|_| {
            what() || {
                spin(mtm, 0.005);
                false
            }
        })
    };
    let selected = || app().with_panel(|p| p.selected()).flatten();
    let side = || app().with_panel(|p| p.preview()).flatten();
    let page = || app().with_panel(|p| p.windows().1).flatten().and_then(|w| w.contentView());
    let told = |what: &str| page().is_some_and(|p| labels(&p).iter().any(|l| l == what));
    let offers =
        |what: &str| page().is_some_and(|p| find::<NSButton>(&p).iter().any(|b| b.title().to_string() == what));

    let off = |a: f64, b: f64| (a - b).abs() > 0.01;

    // What is drawn, before the table is asked where any row is: an answer puts right what it had
    // only guessed. `wanted` are the clips from the top, `chosen` those with a number.
    let drawn = |wanted: &[Clip], chosen: &[i64], words: &[&str]| -> Option<Drawn> {
        spin(mtm, 0.01);
        let (t, seen) = (list(), seen());
        let rows = find::<ClipRow>(&t);
        let frames: Vec<NSRect> = rows.iter().map(|r| r.convertRect_toView(r.bounds(), Some(&t))).collect();
        let (mut y, mut nth, mut out, mut wrong) = (0.0, 0, Vec::new(), Vec::new());
        for row in 0..t.numberOfRows() {
            let high = match (is_clip(row), row) {
                (true, _) => 38.0,
                (false, 0) => 22.0,
                _ => 28.0,
            };
            let at = rows.iter().position(|r| t.rowForView(r) == row);
            let on_show = y < seen.max().y && y + high > seen.origin.y;
            if at.is_none() && on_show {
                wrong.push(format!("row {row} is not there"));
            }
            if let Some(f) = at.map(|i| frames[i]).filter(|f| off(f.origin.y, y) || off(f.size.height, high)) {
                wrong.push(format!("row {row} is drawn at {} and {} high, not at {y}", f.origin.y, f.size.height));
            }
            y += high;
            nth += usize::from(is_clip(row));
            let Some(at) = at.filter(|_| is_clip(row)) else { continue };
            let (cell, Some(c)) = (clips(&rows[at]), wanted.get(nth - 1)) else {
                wrong.push(format!("row {row} is of no clip"));
                continue;
            };
            let key = match (chosen.iter().position(|id| *id == c.id), nth) {
                (Some(i), _) => (i + 1).to_string(),
                (None, 1) if t.selectedRow() < 0 => "↩".into(),
                (None, 1..=9) => format!("⌘{nth}"),
                _ => String::new(),
            };
            let says = labels(&rows[at]);
            if says[..2] != [views::clip_title(c), views::clip_subtitle(c, system::now())] || says.last() != Some(&key)
            {
                wrong.push(format!("row {row} says {says:?}, not {:?} and {key}", c.title));
            }
            let spoken = cell[0].accessibilityLabel().map(|l| l.to_string()).unwrap_or_default();
            if !spoken.contains(&views::clip_title(c))
                || cell[0].accessibilityCustomActions().is_none_or(|a| a.is_empty())
            {
                wrong.push(format!("voiceover reads {spoken:?} in row {row}"));
            }
            let marked = words.iter().map(|w| c.title.matches(w).count()).sum::<usize>();
            if marks(&cell[0]).len() != marked {
                wrong.push(format!("row {row} has {} marks, not {marked}", marks(&cell[0]).len()));
            }
            if frames[at].origin.y >= seen.origin.y && frames[at].max().y <= seen.max().y {
                out.push((c.title.clone(), frames[at].origin.y - seen.origin.y));
            }
        }
        if nth != wanted.len() {
            wrong.push(format!("{nth} clips, not {}", wanted.len()));
        }
        wrong.iter().take(4).for_each(|w| println!("     {w}"));
        wrong.is_empty().then_some(out)
    };
    let right = || drawn(&all(), &[], &[]);
    let start = |notes: usize| {
        app().close_panel();
        app().finish_deleting();
        delete_all();
        app().finish_deleting();
        (1..=notes).rev().for_each(|i| text(&format!("nota {i}")));
    };
    let open = || {
        app().open_panel(false);
        spin(mtm, 0.03);
    };
    let days_ago = |notes: std::ops::RangeInclusive<usize>, days: i64| {
        let names: Vec<String> = notes.map(|i| format!("'nota {i}'")).collect();
        let sql =
            format!("UPDATE clips SET last_at = last_at - {} WHERE title IN ({})", days * 86_400_000, names.join(","));
        meddle(dir, &sql);
    };
    app().apply(Settings { position: PanelPosition::Center, ..Settings::default() });

    // One after the other, with nothing that has the list read again in between. The first one
    // brings the title of today, and the second takes away the title it was alone under.
    let several = |scrolled: f64| {
        start(40);
        days_ago(1..=10, 1);
        days_ago(11..=11, 3);
        days_ago(12..=40, 30);
        open();
        scroll_to(scrolled);
        let (mut good, mut still, mut stayed) = (true, true, true);
        let mut before = right().unwrap_or_default();
        for s in ["uno", "nota 11", "due", "nota 3", "nota 38", "tre"] {
            let (cells, top) = (on_show(), seen().origin.y);
            text(s);
            let new = on_show().iter().filter(|c| !known(&cells, c)).count();
            // One that comes, one that a title made room for, and two more at the edges.
            stayed &= cells.len() > 8 && new <= if scrolled > 0.0 { 3 } else { 1 };
            let after = right();
            good &= after.is_some();
            let after = after.unwrap_or_default();
            let where_it_was = |(name, y): &(String, f64)| after.iter().any(|(n, now)| n == name && !off(*now, *y));
            still &= if scrolled > 0.0 {
                before.iter().find(|b| b.0 != s).is_some_and(where_it_was)
            } else {
                top == 0.0 && seen().origin.y == 0.0 && after.first().is_some_and(|a| a.0 == s)
            };
            before = after;
        }
        (good, still, stayed)
    };
    let (good, still, stayed) = several(0.0);
    check!("with the list at the top, each copy goes in above, and all rows are right", good && still);
    check!("the rows on show stay", stayed);
    let (good, still, stayed) = several(400.0);
    check!("further down, all rows are drawn where they are", good);
    check!("nothing moves there", still);
    check!("and there too the rows stay", stayed);
    app().with_panel(|p| p.select_first());
    text("quattro");
    check!("the selected clip stays selected", selected() == Some(clip("tre").id) && right().is_some());

    // The time goes on for the others too, and for the clip in the preview.
    start(20);
    open();
    (0..2).for_each(|_| press(mtm, 125, "\u{F701}", none));
    see_preview(mtm);
    meddle(dir, "UPDATE clips SET last_at = last_at - 7200000, first_at = first_at - 7200000");
    let old = views::full_date(clip("nota 2").last_at);
    let was = told(&old);
    text("altro");
    check!("every row says again how long ago it was", right().is_some());
    check!("and the preview when", !was && wait(mtm, &|| told(&old)) && selected() == Some(clip("nota 2").id));
    let shown = || page().map(|p| find::<NSTextField>(&p)).unwrap_or_default();
    let before = shown();
    text("altro ancora");
    text("e un altro");
    spin(mtm, 0.3);
    let same = |a: &[Retained<NSTextField>], b: &[Retained<NSTextField>]| {
        a.len() > 3 && a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Retained::as_ptr(a) == Retained::as_ptr(b))
    };
    check!("a copy of something else leaves the preview alone", same(&before, &shown()));
    let before = shown();
    // AppKit can report a selection change while an arrival moves the selected row.
    // Send it inside the same update, even on systems that keep the selection silently.
    super::ARRIVAL_SELECTION_NOTICE.set(true);
    text("ancora uno");
    spin(mtm, 0.3);
    check!("an arrival's selection notification leaves the same preview alone", same(&before, &shown()));
    let first = views::full_date(clip("nota 2").first_at);
    text("nota 2");
    let again = clip("nota 2");
    let now = views::full_date(again.last_at);
    check!("the selected clip, copied again, goes to the top with its new date", {
        all()[0] == again && again.copies == 2 && now != old && selected() == Some(again.id) && right().is_some()
    });
    check!("the preview has it too, and how many copies there were", {
        wait(mtm, &|| told(&now) && told(&first) && told("2")) && side().and_then(|p| p.clip()) == Some(again.id)
    });

    // The selected clip is no longer there.
    // With all it had, or a recovery would find it again.
    let lose = |id: i64| meddle(dir, &format!("PRAGMA foreign_keys = ON; DELETE FROM clips WHERE id = {id}"));
    lose(again.id);
    text("dopo");
    let next = all()[0].id;
    check!("without the selected clip, the one in its line is selected", selected() == Some(next) && right().is_some());
    check!("and the preview is of that one", wait(mtm, &|| side().and_then(|p| p.clip()) == Some(next)));
    lose(clip("nota 20").id);
    text("al posto dell'ultima");
    check!("the oldest one can go meanwhile", titles("").last().is_some_and(|t| t == "nota 19") && right().is_some());

    // A clip that cannot be read, while the copy is of something the search leaves out.
    type_in("nota");
    let found = |q: &str| all().into_iter().filter(|c| c.title.contains(q)).collect::<Vec<_>>();
    see_preview(mtm);
    let bad = selected().expect("the first one");
    let spoil = |copies: &str| meddle(dir, &format!("UPDATE clips SET copies = {copies} WHERE id = {bad}"));
    spoil("'x'");
    text("fuori");
    let gone = wait(mtm, &|| side().is_none());
    let empty = on_show().iter().all(|c| !labels(c).contains(&"nota 1".to_string()));
    check!("a clip that cannot be read any more leaves no preview", gone && empty && selected() == Some(bad));
    spoil("1");
    text("fuori di nuovo");
    check!("once it can be read, both come back", {
        wait(mtm, &|| side().and_then(|p| p.clip()) == Some(bad)) && drawn(&found("nota"), &[], &["nota"]).is_some()
    });
    spoil("'x'");
    text("fuori un'altra volta");
    let gone = wait(mtm, &|| side().is_none());
    spoil("1");
    // Both at once: with the preview of the one below already open, the next comes without a wait.
    let since = Instant::now();
    app().with_panel(|p| [1, -1].map(|by| p.step(by)));
    text("fuori anche questo");
    let came = wait_until(&|| side().is_some());
    check!("but not sooner than any other, once it is selected again", {
        gone && came && selected() == Some(bad) && since.elapsed().as_secs_f64() >= 0.12
    });
    type_in("");
    type_in("nota");
    let cells = on_show();
    text("fuori ancora");
    check!("what the search leaves out changes nothing", {
        on_show().iter().all(|c| known(&cells, c)) && drawn(&found("nota"), &[], &["nota"]).is_some()
    });
    text("una nota nuova");
    check!("what it finds has its marks", {
        found("nota")[0].title == "una nota nuova"
            && drawn(&found("nota"), &[], &["nota"]).is_some()
            && selected() == Some(bad)
    });

    // No preview, and rightly so.
    start(12);
    open();
    text("uno");
    spin(mtm, 0.3);
    check!("with nothing selected a copy opens no preview", side().is_none());
    let since = Instant::now();
    press(mtm, 125, "\u{F701}", none);
    text("due");
    let came = wait_until(&|| side().is_some());
    check!("nor does it hurry the one that is about to open", came && since.elapsed().as_secs_f64() >= 0.12);
    let window = app().with_panel(|p| p.windows().0).expect("the panel is open");
    let usual = window.frame();
    // It steps aside while an edge is pulled, and comes back 0.15 seconds after.
    let since = Instant::now();
    window.setFrame_display(NSRect::new(usual.origin, NSSize::new(usual.size.width + 40.0, usual.size.height)), true);
    let away = side().is_none();
    text("tre");
    let came = wait_until(&|| side().is_some());
    check!("nor does it bring back one that stepped aside", {
        away && came && since.elapsed().as_secs_f64() >= 0.15 && right().is_some()
    });
    window.setFrame_display(usual, true);
    spin(mtm, 0.3);

    // The keys, after the numbers have changed.
    start(12);
    open();
    let before = right();
    text("nuovo");
    check!("the first one is for Return, and the ninth loses its number", before.is_some() && right().is_some());
    press(mtm, 25, "9", command);
    check!("command-9 uses the one that has that number now", pasted() == "nota 8");
    open();
    text("nuovissimo");
    press(mtm, 20, "3", command);
    check!("so does command-3", pasted() == "nuovo");
    open();
    text("prima di tutti");
    board.clearContents();
    press(mtm, 36, "\r", none);
    check!("and Return the first one", pasted() == "prima di tutti");

    // Several clips, not in the order of the list.
    start(12);
    open();
    let three = ["nota 5", "nota 2", "nota 7"];
    let ids = three.map(|t| clip(t).id);
    three.iter().for_each(|t| _ = app().with_panel(|p| p.click(row_of(t), command)));
    let listed = || {
        let says = page().map(|p| labels(&p)).unwrap_or_default();
        ["1", three[0], "2", three[1], "3", three[2]].iter().all(|w| says.contains(&w.to_string()))
            && says.iter().filter(|l| three.contains(&l.as_str())).eq(three.iter())
    };
    let chosen = || {
        let rows: Vec<isize> = (0..list().numberOfRows()).filter(|r| list().isRowSelected(*r)).collect();
        let mut wanted = three.map(row_of);
        wanted.sort_unstable();
        app().with_panel(|p| p.chosen()).as_deref() == Some(&ids[..])
            && rows == wanted
            && drawn(&all(), &ids, &[]).is_some()
    };
    let good = chosen() && wait(mtm, &listed);
    text("nuovo");
    check!("chosen clips stay chosen, with their numbers", good && chosen());
    spin(mtm, 0.3);
    check!("and in the preview", listed());
    text("nota 2");
    check!("also when one of them is copied again", chosen() && titles("")[0] == "nota 2");
    press(mtm, 36, "\r", none);
    check!("Return gives them in the order they were chosen", pasted() == three.join("\n"));

    // One alone, chosen with a click, whose preview was scrolled.
    let long = (0..200).map(|i| format!("parola {i}\n")).collect::<String>();
    start(12);
    text(&long);
    open();
    app().with_panel(|p| p.click(1, command));
    see_preview(mtm);
    let scrolled = || {
        let text = page().and_then(|p| find::<NSTextView>(&p).into_iter().next())?;
        Some((Retained::as_ptr(&text), text.enclosingScrollView()?.contentView().bounds().origin.y))
    };
    let view = page().and_then(|p| find::<NSTextView>(&p).into_iter().next()).expect("a text");
    let clip_view = view.enclosingScrollView().expect("it scrolls").contentView();
    clip_view.scrollToPoint(NSPoint::new(0.0, 100.0));
    let (was, before) = (scrolled(), shown());
    text("un altro ancora");
    spin(mtm, 0.3);
    check!("a copy leaves alone also the preview of one chosen with a click", {
        was.is_some_and(|w| w.1 == 100.0) && scrolled() == was && same(&before, &shown())
    });

    // With the pinned ones folded away.
    start(12);
    app().toggle_pin(&[clip("nota 4").id]);
    app().toggle_pin(&[clip("nota 9").id]);
    app().fold_pinned(true);
    days_ago(1..=12, 1);
    open();
    let others = || all().into_iter().filter(|c| !c.pinned).collect::<Vec<_>>();
    let folded = drawn(&others(), &[], &[]).is_some() && !is_clip(0);
    let good = ["uno", "nota 4", "due"].iter().all(|s| {
        text(s);
        drawn(&others(), &[], &[]).is_some() && !is_clip(0)
    });
    check!("under the title of the pinned ones too", folded && good && others()[0].title == "due");
    app().fold_pinned(false);
    open();
    text("tre");
    check!("and under the pinned ones themselves", right().is_some() && all()[2].title == "tre");
    all().iter().filter(|c| c.pinned).for_each(|c| app().toggle_pin(&[c.id]));

    // A picture, in a row that was of a text.
    let png = drawing(300, 300, NSBitmapImageFileType::PNG, || {
        NSColor::redColor().set();
        NSBezierPath::fillRect(NSRect::new(NSPoint::ZERO, NSSize::new(300.0, 300.0)));
    });
    copy(mtm, board, "Safari", &[&[(uti::PNG, &png)]]);
    let has_picture = |row: isize| {
        let Some(cell) = on_show().into_iter().find(|c| list().rowForView(c) == row) else { return false };
        let tile = find::<Tile>(&cell);
        let layer = tile.first().filter(|t| !t.isHiddenOrHasHiddenAncestor()).and_then(|t| t.layer());
        layer.is_some_and(|l| {
            // SAFETY: a property of CALayer, whose contents are an object.
            let contents: Option<Retained<AnyObject>> = unsafe { msg_send![&*l, contents] };
            contents.is_some()
        })
    };
    let picture = right().is_some() && has_picture(1);
    text("dopo la figura");
    check!("a picture comes with its picture, and keeps it", {
        picture && !has_picture(1) && has_picture(2) && right().is_some()
    });

    // With a clip in hand.
    by_hand(|| {
        let hand = pull_row(mtm, row_of("nota 2"), 12.0).expect("a drag");
        text("intanto");
        let given = hand.gives();
        check!("a clip in hand is still that one", {
            given.iter().flatten().any(|(_, data)| data == b"nota 2") && right().is_some()
        });
        hand.release();
        let three = ["nota 1", "nota 3", "nota 6"].map(|t| clip(t).id);
        three.iter().for_each(|id| app().toggle_pin(&[*id]));
        let order = || all().iter().filter(|c| c.pinned).map(|c| c.id).collect::<Vec<_>>();
        let before = order();
        app().with_panel(|p| p.select_first());
        spin(mtm, 0.05);
        let hand = pull_row(mtm, 1, 12.0).expect("a drag");
        let over = hand.over(down_row(3, 0.8));
        text("e intanto");
        check!("a pinned one can still be let go in another place", {
            over && hand.release() && order() == [before[1], before[2], before[0]] && right().is_some()
        });
        app().toggle_pin(&three);
    });

    // A clip that hides itself. In two pieces, so that nobody takes this file for one with a key.
    start(20);
    let key = format!("{}{}", "ghp_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P67d1c");
    let secret = || copy(mtm, board, "Terminal", &[&[(uti::TEXT, key.as_bytes())]]);
    secret();
    open();
    let id = all()[0].id;
    let reveals = || app().with_panel(|p| p.reveals(id)) == Some(true);
    let legible = || page().is_some_and(|p| find::<NSTextView>(&p).iter().any(|t| t.string().to_string() == key));
    let reveal = || {
        see_preview(mtm);
        let show =
            page().and_then(|p| find::<NSButton>(&p).into_iter().find(|b| b.action() == Some(sel!(showHidden:))));
        // SAFETY: a click with no sender is allowed.
        unsafe { show.expect("show").performClick(None) };
        reveals() && legible()
    };
    app().with_panel(|p| p.click(1, command));
    let was = reveal();
    scroll_to(10.0);
    secret();
    spin(mtm, 0.3);
    let alone = app().with_panel(|p| p.chosen()) == Some(vec![id]) && list().selectedRow() == 1;
    check!("a clip chosen with a click stays legible when it is copied again", was && alone && reveals() && legible());
    app().close_panel();
    open();
    press(mtm, 125, "\u{F701}", none);
    let was = reveal();
    // The title above it is cut, so its row goes and comes back.
    scroll_to(10.0);
    secret();
    let at_once = legible();
    spin(mtm, 0.3);
    check!(
        "a clip on show that is copied again stays legible",
        was && at_once && selected() == Some(id) && reveals() && legible()
    );
    text("altro");
    spin(mtm, 0.3);
    check!("also when something else is", selected() == Some(id) && reveals() && legible());
    app().delete(&[id]);
    let gone = selected() != Some(id) && !reveals() && !legible();
    press(mtm, 6, "z", command);
    check!("deleted and undone, it is hidden", gone && selected() == Some(id) && !reveals());
    press(mtm, 125, "\u{F701}", none);
    secret();
    check!("not once another one is selected", !reveals() && !legible());
    app().with_panel(|p| p.select_first());
    spin(mtm, 0.3);
    check!("nor when it is selected again", selected() == Some(id) && !reveals() && !legible());
    // Whatever selects something else, without waiting for the next preview.
    let point = |row: isize| _ = app().with_panel(|p| p.point_at_row(row));
    // What an arrow does, without the time that a key gives the preview to come.
    let down = || _ = app().with_panel(|p| p.step(1));
    let pick = |row: isize| _ = app().with_panel(|p| p.pick(row, command));
    let leaves: [(&str, &dyn Fn()); 5] = [
        ("an arrow", &down),
        ("the mouse", &|| point(row_of("nota 3"))),
        ("one more chosen with a click", &|| pick(row_of("nota 3"))),
        ("an arrow and then a copy", &|| {
            down();
            text("altro ancora");
        }),
        ("closing the panel", &|| app().close_panel()),
    ];
    for (what, leave) in leaves {
        app().close_panel();
        secret();
        open();
        app().with_panel(|p| p.select_first());
        let was = reveal();
        leave();
        check!(format!("{what} takes it off the screen at once"), was && !reveals() && !legible());
    }
    open();
    app().with_panel(|p| p.select_first());
    see_preview(mtm);
    check!("opened again, it is hidden", selected() == Some(id) && !reveals() && !legible());
    // Something else comes back to its very row, which the table does not tell.
    app().close_panel();
    text("da cancellare");
    open();
    app().with_panel(|p| p.select_first());
    let other = selected().expect("a clip");
    app().delete(&[other]);
    let was = selected() == Some(id) && reveal();
    let row = list().selectedRow();
    // Not with the keyboard, which gives the preview the time to come.
    app().undo();
    let same = selected() == Some(other) && list().selectedRow() == row;
    check!("what comes back to its row takes it off the screen at once", was && same && !reveals() && !legible());
    check!("and has its own preview", wait(mtm, &|| side().and_then(|p| p.clip()) == Some(other)));
    // Nowhere to lay out a page: the window goes instead.
    app().delete(&[other]);
    let window = app().with_panel(|p| p.windows().0).expect("a panel");
    let at = window.frame().origin;
    let hide = || {
        let button = find::<NSButton>(&page().expect("a preview"));
        let button = button.into_iter().find(|b| b.action() == Some(sel!(hideHidden:)));
        // SAFETY: a click with no sender is allowed.
        unsafe { button.expect("hide").performClick(None) };
    };
    for (what, leave) in [("another clip", &(|| point(row_of("nota 3"))) as &dyn Fn()), ("hiding it", &hide)] {
        app().with_panel(|p| p.select_first());
        let was = selected() == Some(id) && reveal();
        window.setFrameOrigin(NSPoint::new(-90_000.0, -90_000.0));
        let nowhere = window.screen().is_none();
        leave();
        check!(format!("with the panel off every screen, so does {what}"), was && nowhere && !reveals() && !legible());
        window.setFrameOrigin(at);
    }

    // While the rows are still on their way.
    let real = reduce_motion(false);
    start(20);
    open();
    let moving = || find::<ClipRow>(&list()).iter().any(|r| glide(r).is_some());
    MOTION.set(true);
    text("uno");
    let one = moving();
    text("due");
    let two = moving();
    MOTION.set(false);
    text("tre");
    check!("a copy that is there at once ends a movement", one && two && !moving() && right().is_some());
    start(20);
    days_ago(5..=20, 1);
    open();
    app().with_panel(|p| p.select_first());
    (0..4).for_each(|_| press(mtm, 125, "\u{F701}", none));
    see_preview(mtm);
    let old = views::full_date(clip("nota 5").last_at);
    let was = told(&old);
    let of_row = |row: isize| on_show().into_iter().find(|c| list().rowForView(c) == row);
    let its = of_row(list().selectedRow()).expect("its row");
    MOTION.set(true);
    text("nota 5");
    let moves = moving();
    MOTION.set(false);
    let now = views::full_date(clip("nota 5").last_at);
    check!("one that is seen to move keeps its row, with the new date", {
        was && moves
            && wait(mtm, &|| !moving())
            && right().is_some()
            && now != old
            && of_row(1).is_some_and(|c| Retained::as_ptr(&c) == Retained::as_ptr(&its))
            && labels(&its)[..2] == ["nota 5".to_string(), views::clip_subtitle(&clip("nota 5"), system::now())]
    });
    check!("and so does its preview", wait(mtm, &|| told(&now) && told("2")));

    // While the clips of Maccy come in, which nobody tells the list.
    let notes = "com.apple.Notes";
    let mut sql = in_maccy(1, 5, notes, "b", "scelto", uti::TEXT, "scelto");
    sql += &(2..=250)
        .map(|i| in_maccy(i, 100 + i, notes, "", &format!("riga {i}"), uti::TEXT, &format!("riga {i}")))
        .collect::<String>();
    sql += &in_maccy(251, 6, notes, "c", "La mia firma", uti::TEXT, "firma");
    make_maccy(dir, &sql);
    for moves in [false, true] {
        start(20);
        text("firma");
        app().toggle_pin(&[clip("firma").id]);
        text("scelto");
        ALERTS.take();
        open();
        app().with_panel(|p| p.select_first());
        press(mtm, 125, "\u{F701}", none);
        see_preview(mtm);
        let before = offers(tr().pin);
        STEPS.store(1, Relaxed);
        app().imports().start(false);
        let pinned =
            wait(mtm, &|| clip("scelto").pinned && clip("firma").name.is_some()) && app().imports().is_running();
        let (stale, cells) = (offers(tr().pin), on_show());
        MOTION.set(moves);
        text("altro");
        MOTION.set(false);
        check!("during an import the list is read again, also with its names", {
            pinned && !moving() && on_show().iter().all(|c| !known(&cells, c)) && right().is_some()
        });
        check!("and the preview says what can be done now", before && stale && wait(mtm, &|| offers(tr().unpin)));
        STEPS.store(u32::MAX, Relaxed);
        wait_long(mtm, &|| !app().imports().is_running() && ALERTS.with_borrow(|a| !a.is_empty()));
    }
    answer_setting(sel!(accessibilityDisplayShouldReduceMotion), real);
    ALERTS.take();
    MACCY.set(None);
    start(0);
    app().close_panel();
    app().open_history_again();
    app().apply(Settings::default());
    check!("the history is a good one for the steps that follow", !app().store().is_damaged());
}

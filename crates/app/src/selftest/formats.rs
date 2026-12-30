//! Choosing with formatting removed by default.

use super::FAILED;
use super::helpers::{Item, clips, copy, delete_all, find, newest, painting, press, press_in, see_preview, spin, wait};
use crate::app::app;
use crate::strings::{self, Language, tr};
use crate::{settings_file, voice};
use copylatch_core::{Settings, uti};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAccessibility, NSBitmapImageFileType, NSButton, NSEventModifierFlags, NSPasteboard};
use objc2_foundation::NSString;
use std::collections::HashMap;

pub(super) fn plain_first(mtm: MainThreadMarker, board: &NSPasteboard) {
    let before = app().settings();
    let language = strings::choice();
    app().close_panel();
    app().apply(Settings::default());
    delete_all();
    app().set_language(Some(Language::English));

    let settings = |plain: bool, paste: bool| {
        let pairs = HashMap::from([
            ("plain_text".into(), u8::from(plain).to_string()),
            ("paste_directly".into(), u8::from(paste).to_string()),
        ]);
        assert!(settings_file::apply(&pairs).is_ok());
    };
    let add = |item: Item<'_>| {
        copy(mtm, board, "Notes", &[item]);
        newest()
    };
    let data = |kind: &str| board.dataForType(&NSString::from_str(kind)).map(|d| d.to_vec());
    let gives = |item: Item<'_>| {
        board.pasteboardItems().is_some_and(|items| items.len() == 1)
            && [uti::TEXT, uti::HTML, uti::RTF, uti::URL, uti::FILE_URL, uti::PNG]
                .iter()
                .all(|kind| data(kind).as_deref() == item.iter().find(|r| r.0 == *kind).map(|r| r.1))
    };
    let open = |id| {
        app().open_panel(false);
        app().with_panel(|p| p.select_clip(id));
        spin(mtm, 0.05);
    };
    let closed = || wait(mtm, &|| app().with_panel(|_| ()).is_none());
    let key = |code, chars, flags| press(mtm, code, chars, flags);
    let enter = |flags| key(36, "\r", flags);
    let none = NSEventModifierFlags::empty();
    let shift = NSEventModifierFlags::Shift;
    let command = NSEventModifierFlags::Command;
    let option = NSEventModifierFlags::Option;

    settings(true, false);
    let rich: Item<'_> =
        &[(uti::TEXT, b"Open report"), (uti::URL, b"https://example.com/report"), (uti::HTML, b"<b>Open report</b>")];
    let plain = &rich[..2];
    let link = add(rich);
    check!("a copy from another app still has its formatting", gives(rich));
    let choose = |id, action: &dyn Fn()| {
        open(id);
        let count = board.changeCount();
        action();
        closed() && board.changeCount() != count
    };
    let gestures: [(&str, &dyn Fn(), Item<'_>); 4] = [
        ("Return", &|| enter(none), plain),
        ("Shift-Return", &|| enter(shift), rich),
        ("Command-C", &|| key(8, "c", command), plain),
        ("Shift-Command-Return", &|| enter(shift | command), rich),
    ];
    for (name, action, wanted) in gestures {
        check!(name, choose(link, action) && gives(wanted));
    }

    let row = |id| {
        let nth = app()
            .store()
            .rows(&copylatch_core::Query::default(), None)
            .expect("rows")
            .iter()
            .position(|r| r.id == id)
            .expect("clip");
        app().with_panel(|p| (0..256).filter(|r| p.is_clip(*r)).nth(nth)).flatten().expect("a row")
    };
    for (flags, wanted) in [(none, plain), (shift, rich)] {
        check!("click follows the default and Shift reverses it", {
            choose(link, &|| {
                {
                    let row = row(link);
                    app().with_panel(|p| p.click(row, flags))
                }
                .expect("the panel")
            }) && gives(wanted)
        });
    }
    check!("Command-1 follows the default", choose(link, &|| key(18, "1", command)) && gives(plain));

    add(&[(uti::TEXT, b"Copied afterwards")]);
    let count = board.changeCount();
    app().press_shortcut();
    app().press_shortcut();
    app().with_panel(|p| p.modifiers(none));
    check!("releasing the shortcut follows the default", closed() && board.changeCount() != count && gives(plain));

    voice::heard::listen(true);
    let cell = || {
        let page = app().with_panel(|p| p.windows().0.contentView()).flatten().expect("contents");
        clips(&page)
            .into_iter()
            .find(|c| c.accessibilityLabel().is_some_and(|l| l.to_string().contains("Open report")))
            .expect("the link row")
    };
    check!("VoiceOver press follows the default", {
        choose(link, &|| assert!(cell().accessibilityPerformPress())) && gives(plain)
    });
    let count = board.changeCount();
    open(link);
    let actions = cell().accessibilityCustomActions().expect("VoiceOver actions");
    let acted = actions.iter().find(|a| a.name().to_string() == "Copy with Formatting").is_some_and(|a| {
        // SAFETY: the block lives as long as its action.
        unsafe { &*a.handler() }.call(()).as_bool()
    });
    check!(
        "VoiceOver's named action keeps the formatting",
        acted && closed() && board.changeCount() != count && gives(rich)
    );
    voice::heard::listen(false);
    app().close_panel();

    for remove in [false, true] {
        for paste in [false, true] {
            settings(remove, paste);
            let title = match (remove, paste) {
                (false, false) => tr().copy_plain,
                (false, true) => tr().paste_plain,
                (true, false) => "Copy with Formatting",
                (true, true) => "Paste with Formatting",
            };
            let wanted = if remove { rich } else { &rich[..1] };
            open(link);
            check!("the footer names the Shift action", {
                app().with_panel(|p| {
                    p.footer_text().contains(if remove { "⇧↩ formatted" } else { "⇧↩ plain text" })
                }) == Some(true)
            });
            let row = row(link);
            let menu = app().with_panel(|p| p.clip_menu(row)).expect("the menu");
            let index = menu.itemArray().iter().position(|i| i.title().to_string() == title);
            let count = board.changeCount();
            let pasted = app().times_pasted();
            if let Some(i) = index {
                menu.performActionForItemAtIndex(i as isize);
            }
            check!(
                "the named menu action gives the advertised contents and pastes only when named Paste",
                index.is_some()
                    && closed()
                    && board.changeCount() != count
                    && gives(wanted)
                    && wait(mtm, &|| !app().is_pasting())
                    && app().times_pasted() == pasted + u32::from(paste)
            );
            app().close_panel();
            wait(mtm, &|| !app().is_pasting());
            open(link);
            see_preview(mtm);
            let page =
                app().with_panel(|p| p.windows().1).flatten().and_then(|w| w.contentView()).expect("the preview");
            let button = find::<NSButton>(&page).into_iter().find(|b| b.title().to_string() == title);
            let count = board.changeCount();
            let pasted = app().times_pasted();
            if let Some(b) = &button {
                // SAFETY: a click with no sender is allowed.
                unsafe { b.performClick(None) };
            }
            check!(
                "the named preview action gives the advertised contents and pastes only when named Paste",
                button.is_some()
                    && closed()
                    && board.changeCount() != count
                    && gives(wanted)
                    && wait(mtm, &|| !app().is_pasting())
                    && app().times_pasted() == pasted + u32::from(paste)
            );
            app().close_panel();
            wait(mtm, &|| !app().is_pasting());
        }
    }

    settings(true, false);
    open(link);
    key(14, "e", command);
    let editor = app().editors().into_iter().find(|e| !e.is_closed()).expect("the editor");
    let count = board.changeCount();
    press_in(mtm, editor.window(), 36, "\r", command);
    check!(
        "an unchanged text chosen in the editor follows the default",
        editor.is_closed() && board.changeCount() != count && gives(plain)
    );

    for (kind, formatted, words) in [
        (uti::HTML, &b"<b>Only HTML</b>"[..], &b"Only HTML"[..]),
        (uti::RTF, &b"{\\rtf1\\ansi {\\b Only RTF}}"[..], &b"Only RTF"[..]),
    ] {
        let id = add(&[(kind, formatted)]);
        check!(
            "text from a formatted-only clip is recovered",
            choose(id, &|| enter(none)) && gives(&[(uti::TEXT, words)])
        );
    }

    let file: Item<'_> = &[(uti::FILE_URL, b"file:///tmp/first-report.pdf"), (uti::TEXT, b"first-report.pdf")];
    let file_id = add(file);
    let png = painting(64, 64, 3, NSBitmapImageFileType::PNG);
    let picture: Item<'_> = &[(uti::PNG, &png), (uti::TEXT, b"https://example.com/picture.png")];
    let image_id = add(picture);
    for (id, wanted) in [(file_id, file), (image_id, picture)] {
        check!("Return preserves the media and its text", choose(id, &|| enter(none)) && gives(wanted));
        check!("Shift-Return preserves the same media and text", choose(id, &|| enter(shift)) && gives(wanted));
    }

    let start = |ids: &[i64], flags| {
        app().open_panel(false);
        for id in ids {
            let row = row(*id);
            app().with_panel(|p| p.click(row, command));
        }
        enter(flags);
        assert!(closed());
    };
    let second: Item<'_> = &[(uti::TEXT, b"Second report"), (uti::HTML, b"<b>Second report</b>")];
    let second_id = add(second);
    for flags in [none, shift] {
        start(&[link, second_id], flags);
        check!(
            "several texts together always give one unformatted string",
            gives(&[(uti::TEXT, b"Open report\nSecond report")])
        );
    }

    let paste = |wanted: Item<'_>| {
        let left = app().queue().left();
        app().set_pressing(1);
        let good = gives(wanted);
        let advanced = wait(mtm, &|| app().queue().left() < left);
        good && advanced
    };
    start(&[link, file_id, image_id], option);
    check!("the mixed queue gives every payload in order", {
        let first = paste(plain);
        let second = paste(file);
        let third = paste(picture);
        first && second && third && app().queue().left() == 0
    });
    start(&[link, second_id], option | shift);
    check!("Shift starts a queue with formatting", {
        let first = paste(rich);
        let next = paste(second);
        first && next
    });

    settings(true, false);
    start(&[link, second_id], option);
    settings(false, false);
    let count = board.changeCount();
    app().set_pressing(0);
    check!("a look reissues the same promise without advancing", {
        gives(plain) && wait(mtm, &|| board.changeCount() != count) && app().queue().left() == 2
    });
    check!("the first paste still gives the plain link and advances once", paste(plain) && app().queue().left() == 1);
    check!("the next paste still uses the original setting", paste(&second[..1]) && app().queue().left() == 0);
    settings(true, false);

    let removed = add(&[(uti::TEXT, &b"Remove this clip"[..]), (uti::HTML, &b"<b>Remove this clip</b>"[..])]);
    start(&[link, removed, file_id, second_id, image_id], option);
    settings(false, false);
    app().delete(&[removed]);
    check!("an existing promise stays plain after turning the setting off", paste(plain));
    app().delete(&[file_id]);
    check!(
        "after deleting the current clip, the next is still plain",
        app().queue().left() == 2 && paste(&second[..1])
    );
    app().queue().stop();
    check!("stopping leaves the current picture whole", app().queue().left() == 0 && gives(picture));
    settings(true, false);
    start(&[link, second_id], option);
    settings(false, false);
    app().queue().stop();
    check!("stopping after changing the box preserves the chosen text format", gives(plain));
    start(&[link, second_id], option);
    check!("a new queue uses the changed setting", {
        let first = paste(rich);
        let next = paste(second);
        first && next
    });

    settings(true, false);
    check!(
        "the plain default is in exported settings",
        settings_file::current().get("plain_text").is_some_and(|v| v == "1")
    );
    assert!(settings_file::apply(&HashMap::from([("paste_directly".into(), "0".into())])).is_ok());
    check!("an older settings file keeps the current value", choose(link, &|| enter(none)) && gives(plain));
    let shape: Item<'_> = &[(uti::HTML, br#"<span data-buffer="<!--(figma)AA==(/figma)-->"></span>"#)];
    let button: Item<'_> = &[(uti::TEXT, b"Buy"), (uti::HTML, shape[0].1)];
    for remove in [false, true] {
        settings(remove, false);
        for design in [shape, button] {
            let id = add(design);
            add(&[(uti::TEXT, b"Something else")]);
            check!("choosing a Figma object keeps its HTML", choose(id, &|| enter(none)) && gives(design));
            if !remove && design == button {
                check!("Shift gives the words alone", choose(id, &|| enter(shift)) && gives(&button[..1]));
            }
        }
    }
    app().clear();
    app().apply(before);
    app().set_language(language);
    spin(mtm, 0.1);
}

pub(super) fn color_forms(mtm: MainThreadMarker, board: &NSPasteboard) {
    app().close_panel();
    delete_all();
    let menu = |s: &str| {
        copy(mtm, board, "Notes", &[&[(uti::TEXT, s.as_bytes())]]);
        let id = newest();
        app().open_panel(false);
        let forms = app()
            .with_panel(|p| {
                p.select_clip(id);
                let row = (0..256).find(|r| p.is_clip(*r)).unwrap();
                p.clip_menu(row).itemArray().iter().find(|i| i.title().to_string() == tr().copy_color)?.submenu()
            })
            .flatten();
        (id, forms)
    };
    check!("a color only in the title has no menu", menu("r\u{200B}gb(1,2,3)").1.is_none());
    app().close_panel();
    let (id, forms) = menu("#FF0000");
    check!("a color has other forms", forms.is_some());
    if let Some(forms) = forms {
        let titles = forms.itemArray().iter().map(|i| i.title().to_string()).collect::<Vec<_>>();
        check!("only the other two forms", titles == ["rgb(255, 0, 0)", "hsl(0, 100%, 50%)"]);
        check!(
            "VoiceOver skips the submenu holder",
            app().with_panel(|p| p.spoken_actions(id).iter().all(|a| a.name().to_string() != tr().copy_color))
                == Some(true)
        );
        let unchanged = || {
            let count = board.changeCount();
            let beeps = app().beeps();
            forms.performActionForItemAtIndex(0);
            board.changeCount() == count && app().beeps() == beeps + 1 && app().with_panel(|_| ()).is_some()
        };
        check!("the red command refuses blue", app().rewrite(Some(id), "#0000FF") && unchanged());
        check!("and an ordinary word", app().rewrite(Some(id), "rosso") && unchanged());
        app().delete(&[id]);
        check!("and a deleted clip", unchanged());
    }
    app().close_panel();
    let (id, forms) = menu("rgba(255, 136, 0, 0.5)");
    let before = super::helpers::titles("");
    if let Some(forms) = forms {
        forms.performActionForItemAtIndex(1);
    }
    check!(
        "the form is copied alone and the original stays",
        board
            .stringForType(&NSString::from_str(uti::TEXT))
            .is_some_and(|s| s.to_string() == "hsla(32, 100%, 50%, 0.5)")
            && app().with_panel(|_| ()).is_none()
            && newest() == id
            && super::helpers::titles("") == before
    );
    app().close_panel();
    delete_all();
}

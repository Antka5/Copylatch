//! What is really on the screen of the text of a preview, which our own views draw.

use super::FAILED;
use super::helpers::{copy, find, picture_of, preview, see_preview, spin};
use super::memory::display_asleep;
use crate::app::app;
use crate::preview::Panes;
use crate::strings::tr;
use block2::RcBlock;
use copylatch_core::{PanelPosition, Settings, uti};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, Bool};
use objc2::{MainThreadMarker, available, class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSBitmapImageRep, NSButton, NSGraphicsContext, NSPasteboard, NSScreen, NSSearchField,
    NSStandardKeyBindingResponding, NSTextLayoutFragment, NSTextLayoutFragmentEnumerationOptions,
    NSTextSelectionDataSource, NSTextView, NSView, NSWindow,
};
use objc2_foundation::{NSPoint, NSSize, NSString};
use std::cell::Cell;
use std::collections::HashMap;
use std::ptr::NonNull;

/// The pixels of a view, as they are on the screen: how much each one differs from what is
/// behind the letters. That can change by itself, with what is under the window.
#[derive(Default)]
pub(super) struct Seen {
    width: usize,
    letters: Vec<[i16; 4]>,
}

/// As much as a stroke of a letter differs from what is under it, and more than the edge of
/// one that is moved by a fraction of a pixel.
const STROKE: i16 = 70;

impl Seen {
    fn of(window: &Retained<NSWindow>, view: &NSView, without: f64) -> Option<Seen> {
        let picture = autoreleasepool(|_| picture_of(std::slice::from_ref(window), false))?;
        let scale = window.backingScaleFactor();
        let (size, r) = (window.frame().size, view.convertRect_toView(view.bounds(), None));
        let (width, height) = (picture.pixelsWide() as usize, picture.pixelsHigh() as usize);
        let points = |n: f64| (n * scale).round() as usize;
        // Anything else would be another window, or the pixels of another place.
        if picture.bitsPerPixel() != 32 || (width, height) != (points(size.width), points(size.height)) {
            return None;
        }
        let (left, right) = (points(r.origin.x), points(r.max().x - without));
        let (top, bottom) = (points(size.height - r.max().y), points(size.height - r.origin.y));
        let row = picture.bytesPerRow() as usize;
        // SAFETY: as many bytes as the picture says, which is there until the end.
        let bytes = unsafe { std::slice::from_raw_parts(picture.bitmapData(), row * height) };
        let line = |y: usize| bytes[y * row + left * 4..y * row + right * 4].as_chunks::<4>().0;
        let pixels: Vec<[u8; 4]> = (top..bottom).flat_map(|y| line(y).iter().copied()).collect();
        let mut colors = HashMap::new();
        // One in a few is enough: it is the most common color.
        pixels.iter().step_by(7).for_each(|p| *colors.entry(*p).or_insert(0) += 1);
        let behind = colors.into_iter().max_by_key(|(_, n)| *n)?.0;
        let letter = |p: &[u8; 4]| std::array::from_fn(|i| i16::from(p[i]) - i16::from(behind[i]));
        Some(Seen { width: right - left, letters: pixels.iter().map(letter).collect() })
    }

    pub(super) fn ink(&self) -> usize {
        self.letters.iter().filter(|p| p.iter().any(|n| n.abs() > STROKE)).count()
    }

    /// The pixels that one has and the other has not, nor right beside: macOS puts a thin mark
    /// a pixel higher or lower when the text is scrolled by parts of one.
    fn apart(&self, other: &Seen) -> usize {
        if (self.width, self.letters.len()) != (other.width, other.letters.len()) {
            return usize::MAX;
        }
        let (mine, theirs) = (&self.letters, &other.letters);
        let near = |a: &[i16; 4], b: &[i16; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= STROKE);
        let width = self.width as isize;
        let around = [0, -1, 1, -width, width, -width - 1, -width + 1, width - 1, width + 1];
        let missing = |from: &[[i16; 4]], to: &[[i16; 4]], i: usize| {
            !around
                .iter()
                .any(|by| i.checked_add_signed(*by).and_then(|j| to.get(j)).is_some_and(|b| near(&from[i], b)))
        };
        (0..mine.len()).filter(|&i| missing(mine, theirs, i) || missing(theirs, mine, i)).count()
    }

    /// The same letters in the same places. Never two empty ones.
    pub(super) fn same(&self, other: &Seen) -> bool {
        self.ink().min(other.ink()) > 300 && self.apart(other) <= FEW
    }
}

/// A few dots of the marks, when the text is scrolled by parts of a pixel. The ends of four
/// marks that are missing are more than forty.
const FEW: usize = 24;

/// The bar at the side of a long text.
const BAR: f64 = 18.0;

fn on_show() -> (Retained<NSWindow>, Retained<NSTextView>) {
    let window = app().with_panel(|p| p.windows().1).flatten().expect("a preview");
    let text = find::<NSTextView>(&window.contentView().expect("a page")).remove(0);
    (window, text)
}

/// Now and then macOS gives a picture of a window that is still moving, so there are to be two
/// alike. In the meantime the app does nothing: what is wrong stays wrong. Without one it is
/// empty, which is the same as nothing.
pub(super) fn seen() -> Seen {
    let (window, text) = on_show();
    let clip = text.enclosingScrollView().expect("its room").contentView();
    let mut before = Seen::of(&window, &clip, BAR);
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        let now = Seen::of(&window, &clip, BAR);
        if now.as_ref().zip(before.as_ref()).is_some_and(|(a, b)| a.letters == b.letters || a.apart(b) == 0) {
            return now.unwrap_or_default();
        }
        before = now;
    }
    Seen::default()
}

fn scroll(mtm: MainThreadMarker, to: f64) {
    let (_, text) = on_show();
    let room = text.enclosingScrollView().expect("its room");
    let clip = room.contentView();
    clip.scrollToPoint(NSPoint::new(0.0, to));
    room.reflectScrolledClipView(&clip);
    spin(mtm, 0.15);
}

/// From here on macOS draws the text that is on show, as it would without us.
fn native(mtm: MainThreadMarker) {
    let (_, text) = on_show();
    Panes::of(&text).expect("panes").removeFromSuperview();
    text.textLayoutManager().expect("a layout").setDelegate(None);
    let (string, font, color) = (text.string(), text.font(), text.textColor());
    text.setString(&string);
    text.setFont(font.as_deref());
    text.setTextColor(color.as_deref());
    spin(mtm, 0.15);
}

/// Shows the first clip, or the one after it.
fn show(mtm: MainThreadMarker, row: isize) {
    app().open_panel(false);
    app().with_panel(|p| p.select_first());
    app().with_panel(|p| p.step(row));
    preview(mtm).expect("the preview is open");
    spin(mtm, 0.3);
}

/// Where the preview is moved, one after the other: its own place, and a screen that is more
/// or less sharp, if there is one.
fn screens(mtm: MainThreadMarker, window: &NSWindow) -> Vec<(f64, NSPoint)> {
    let (own, home) = (window.backingScaleFactor(), window.frame().origin);
    let other = NSScreen::screens(mtm).iter().find(|s| s.backingScaleFactor() != own).map(|s| {
        let corner = s.visibleFrame().origin;
        (s.backingScaleFactor(), NSPoint::new(corner.x + 40.0, corner.y + 40.0))
    });
    [Some((own, home)), other, other.map(|_| (own, home))].into_iter().flatten().collect()
}

/// Only its place changes, and with it how many pixels a point has.
fn move_to(mtm: MainThreadMarker, window: &NSWindow, (scale, to): (f64, NSPoint)) -> bool {
    let size = window.frame().size;
    window.setFrameOrigin(to);
    spin(mtm, 0.3);
    (window.backingScaleFactor(), window.frame().size) == (scale, size)
}

/// The text of a preview as we draw it, and then as macOS does. Whether it was the same preview
/// from the beginning to the end, and what was found.
fn compared(mtm: MainThreadMarker, board: &NSPasteboard, name: &str, text: &str) -> (bool, Vec<(String, bool)>) {
    let mut found = Vec::new();
    app().close_panel();
    copy(mtm, board, "Notes", &[&[(uti::TEXT, text.as_bytes())]]);
    app().open_panel(false);
    app().with_panel(|p| p.select_first());
    preview(mtm).expect("the preview is open");
    // At once, with most of a long text not laid out yet.
    let (window, view) = on_show();
    let stayed = Cell::new(true);
    let seen = || {
        let picture = seen();
        stayed.set(stayed.get() && std::ptr::eq(&*on_show().1, &*view));
        picture
    };
    let room = view.enclosingScrollView().expect("its room");
    // SAFETY: nobody is the sender.
    unsafe { view.scrollToEndOfDocument(None) };
    spin(mtm, 0.3);
    // How far under what is in sight the last paragraph ends. That its last letter is among
    // those laid out says little: a long paragraph is laid out as a whole.
    let below = Cell::new(f64::NAN);
    let last = RcBlock::new(|p: NonNull<NSTextLayoutFragment>| {
        // SAFETY: there while the block runs.
        let bottom = unsafe { p.as_ref() }.layoutFragmentFrame().max().y + view.textContainerOrigin().y;
        below.set(bottom - room.contentView().bounds().max().y);
        Bool::NO
    });
    let layout = view.textLayoutManager().expect("a layout");
    layout.enumerateTextLayoutFragmentsFromLocation_options_usingBlock(
        Some(&layout.documentRange().endLocation()),
        NSTextLayoutFragmentEnumerationOptions::Reverse,
        &last,
    );
    found.push((format!("{name}: its end is on show, {:.1} points under", below.get()), {
        below.get() < 1.0 && room.contentView().bounds().origin.y > 50.0
    }));
    let panes = Panes::of(&view).expect("panes");
    found.push((format!("{name}: all of it is there for VoiceOver"), {
        view.accessibilityValue()
            .is_some_and(|v| v.downcast::<NSString>().is_ok_and(|v| v.to_string() == text.trim_end()))
    }));
    let (settled, again) = (seen(), {
        panes.subviews().iter().for_each(|p| p.setNeedsDisplay(true));
        spin(mtm, 0.1);
        seen()
    });
    found.push((format!("{name}: right at its end, with nothing left to draw again"), {
        settled.same(&again) && settled.apart(&again) == 0
    }));
    let whole = || {
        let layout = on_show().1.textLayoutManager().expect("a layout");
        layout.ensureLayoutForRange(&layout.documentRange());
        spin(mtm, 0.1);
    };
    whole();
    let clip = room.contentView();
    let height = view.textLayoutManager().expect("a layout").usageBoundsForTextContainer().size.height;
    let end = height.ceil() - clip.bounds().size.height;
    // So far that the edge of a pane is right under a paragraph that goes out of its place.
    let under = |edge: f64| {
        let first = Cell::new(0.0);
        let each = RcBlock::new(|p: NonNull<NSTextLayoutFragment>| {
            // SAFETY: there while the block runs.
            let p = unsafe { p.as_ref() };
            let (place, whole) = (p.layoutFragmentFrame(), p.renderingSurfaceBounds());
            let goes_out = whole.max().y - place.size.height;
            if place.max().y > edge && place.max().y < edge + end && goes_out > 4.0 {
                first.set(place.max().y - edge);
            }
            Bool::new(first.get() == 0.0)
        });
        let options = NSTextLayoutFragmentEnumerationOptions::EnsuresLayout;
        layout.enumerateTextLayoutFragmentsFromLocation_options_usingBlock(None, options, &each);
        first.get()
    };
    // Over the edges of the panes, by pixels and by parts of one.
    let places = [0.0, 7.5, 33.4, 60.0, under(96.0), under(192.0), 103.7, end - 0.5, end];
    let screens = screens(mtm, &window);
    let there = Cell::new(true);
    let all = || {
        let on = |s: &(f64, NSPoint)| {
            // It arrives with the text as it was, and shows that first.
            there.set(there.get() && move_to(mtm, &window, *s));
            let arrived = seen();
            let rest = places.map(|y| {
                scroll(mtm, y);
                seen()
            });
            std::iter::once(arrived).chain(rest)
        };
        scroll(mtm, 45.5);
        screens.iter().flat_map(on).collect::<Vec<Seen>>()
    };
    let ours = all();
    panes.setHidden(true);
    spin(mtm, 0.1);
    let blank = seen();
    panes.setHidden(false);
    native(mtm);
    whole();
    let macos = all();
    let last = macos.last().expect("a picture");
    let (apart, wrong): (Vec<_>, Vec<_>) =
        ours.iter().zip(&macos).map(|(a, b)| (a.apart(b), usize::from(!a.same(b)))).unzip();
    let (pictures, worst) = (apart.len(), apart.iter().max().copied().unwrap_or(usize::MAX));
    println!("     {name}, {} screens: at most {worst} pixels of {} in {pictures} pictures", screens.len(), last.ink());
    found.push((format!("{name}: as macOS draws it, wherever it is"), {
        there.get() && ours.len() == macos.len() && wrong.iter().sum::<usize>() == 0
    }));
    found.push((
        "an empty pane would be noticed".into(),
        blank.width == last.width && !blank.same(last) && !blank.same(&blank),
    ));
    found.push(("and one that has not moved".into(), !ours[2].same(&macos[3])));
    (stayed.get(), found)
}

pub(super) fn on_screen(mtm: MainThreadMarker, board: &NSPasteboard) {
    if !available!(macos = 15.0) {
        return println!("skip: macOS draws the texts itself here");
    }
    let awake = !display_asleep();
    if !awake && super::is_hidden() {
        return println!("skip: the pixels of a preview, which take a screen that is on and not locked");
    }
    check!("the screen is on", awake);
    app().store().clear().expect("cleared");
    app().apply(Settings { position: PanelPosition::Center, ..Settings::default() });
    let latin = "Testo di prova abbastanza lungo, con parole di ogni lunghezza. ";
    // Marks one on the other, at the end of a paragraph and in the middle of one, and letters
    // that go out of their paragraph.
    let tower = |n: usize| format!("e{} ", "\u{301}\u{323}".repeat(n / 2)).repeat(4);
    let under = "\u{f67}\u{f71}\u{f74}\u{f83} \u{f68}\u{f7c}\u{f7e} ".repeat(3);
    let towers = (0..14).map(|i| format!("{latin}{}\n{latin}{}{latin}\n{under}\n", tower(8 + i), tower(24))).collect();
    let many = (0..180).map(|i| format!("{i}. {latin}\n{}", "\n".repeat(i % 3))).collect();
    let texts: [(&str, String); 3] =
        [("a long paragraph", latin.repeat(20)), ("towers of marks", towers), ("many paragraphs", many)];
    for (name, text) in &texts {
        // When the colors of the Mac change the app makes the preview again, from its start,
        // and what was measured before has nothing to do with it. Then it is measured again.
        for more in (0..3).rev() {
            let (stayed, found) = compared(mtm, board, name, text);
            if stayed || more == 0 {
                check!(format!("{name}: the same preview all the time"), stayed);
                found.into_iter().for_each(|(what, good)| check!(what, good));
                break;
            }
            println!("     {name}: another preview has taken its place, so once more");
        }
    }

    // From one clip to another while the text moves.
    app().close_panel();
    copy(mtm, board, "Notes", &[&[(uti::TEXT, "Un altro testo, diverso dal primo. ".repeat(20).as_bytes())]]);
    show(mtm, 0);
    let second = seen();
    show(mtm, 1);
    let first = seen();
    check!("a pane of another clip would be noticed", first.ink().min(second.ink()) > 300 && !first.same(&second));
    let (_, view) = on_show();
    let clip = view.enclosingScrollView().expect("its room").contentView();
    for y in [10.0, 45.5, 90.0] {
        clip.scrollToPoint(NSPoint::new(0.0, y));
        spin(mtm, 0.01);
    }
    drop((view, clip));
    app().with_panel(|p| p.step(-1));
    see_preview(mtm);
    spin(mtm, 0.2);
    check!("another clip takes the place of a text that is moving", seen().same(&second));
    app().close_panel();
    spin(mtm, 0.1);

    // A key, in two pieces so that nobody takes this file for one with a key in it.
    let key = format!("{}{}", "ghp_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P67d1c");
    copy(mtm, board, "Terminal", &[&[(uti::TEXT, key.as_bytes())]]);
    show(mtm, 0);
    let push = |title: &str| {
        let page = on_show().0.contentView().expect("a page");
        let button = find::<NSButton>(&page).into_iter().find(|b| b.title().to_string() == title);
        // SAFETY: nothing is passed on.
        unsafe { button.expect(title).performClick(None) };
        // What is on the screen as soon as macOS has it, without a turn of the run loop.
        on_show().0.displayIfNeeded();
        // SAFETY: a class method that takes nothing.
        let _: () = unsafe { msg_send![class!(CATransaction), flush] };
        seen()
    };
    let dots = seen();
    let shown = push(tr().show);
    let hidden = push(tr().hide);
    println!("     dots: ink {}, the key: {}, then {} pixels apart", dots.ink(), shown.ink(), hidden.apart(&dots));
    // Without a picture there would be no ink at all.
    let there = dots.ink().min(hidden.ink()) > 50;
    check!("a key that is shown is on the screen", there && shown.ink() > 3 * dots.ink());
    check!("hidden again, nothing of it is left, at once", there && hidden.apart(&dots) == 0);
    app().close_panel();
    app().apply(Settings::default());
}

/// The strips of the search field, one beside the other, are what its cell draws in one go.
pub(super) fn strips() {
    if !available!(macos = 26.0) {
        return println!("skip: macOS makes the field of layers here");
    }
    app().apply(Settings { position: PanelPosition::Center, ..Settings::default() });
    app().open_panel(false);
    let window = app().with_panel(|p| p.windows().0).expect("the panel is open");
    let field = find::<NSSearchField>(&window.contentView().expect("a page")).remove(0);
    let bytes = |rep: &NSBitmapImageRep| {
        let long = (rep.bytesPerRow() * rep.pixelsHigh()) as usize;
        // SAFETY: as many bytes as the picture says, copied at once.
        unsafe { std::slice::from_raw_parts(rep.bitmapData(), long) }.to_vec()
    };
    let long = "0123456789 ".repeat(40);
    let mut most = (0, 0);
    for (width, wanted) in [(420.0, 1), (512.0, 1), (513.0, 2), (1100.0, 3), (700.0, 2)] {
        field.setFrameSize(NSSize::new(width, field.frame().size.height));
        for words in ["", "testo", &long] {
            field.setStringValue(&NSString::from_str(words));
            // Without the caret, the cell draws the words too.
            window.makeFirstResponder(None);
            let all = field.bounds();
            let empty = || field.bitmapImageRepForCachingDisplayInRect(all).expect("a picture");
            let (ours, plain) = (empty(), empty());
            field.cacheDisplayInRect_toBitmapImageRep(all, &ours);
            let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&plain).expect("a context");
            let context = NSGraphicsContext::graphicsContextWithCGContext_flipped(&context.CGContext(), true);
            NSGraphicsContext::saveGraphicsState_class();
            NSGraphicsContext::setCurrentContext(Some(&context));
            // SAFETY: a transform for the current context: down is down, as in the field.
            unsafe {
                let by: Retained<AnyObject> = msg_send![class!(NSAffineTransform), transform];
                let _: () = msg_send![&*by, translateXBy: 0.0f64, yBy: all.size.height];
                let _: () = msg_send![&*by, scaleXBy: 1.0f64, yBy: -1.0f64];
                let _: () = msg_send![&*by, concat];
            }
            field.cell().expect("a cell").drawWithFrame_inView(all, &field);
            NSGraphicsContext::restoreGraphicsState_class();
            let (ours, plain) = (bytes(&ours), bytes(&plain));
            let drawn = plain.iter().filter(|b| **b > 0).count();
            let apart = ours.iter().zip(&plain).filter(|(a, b)| a.abs_diff(**b) > 8).count();
            most = (most.0.max(apart), most.1.max(drawn));
            let cut = field.subviews().iter().filter(|v| v.class().name() == c"CopylatchStrip").count();
            check!(format!("a field {width} wide, {} letters: {cut} strips as one drawing", words.len()), {
                cut == wanted && ours.len() == plain.len() && drawn > 1000 && apart == 0
            });
        }
    }
    println!("     at most {} bytes apart, of {}", most.0, most.1);
    app().close_panel();
}

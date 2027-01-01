//! Reading and writing the system pasteboard.

use crate::queue::Promise;
use copylatch_core::classify::{html_text, html_words, is_design, is_image};
use copylatch_core::{Capture, Representation, uti};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, msg_send, sel};
use objc2_app_kit::{
    NSAttributedStringAppKitDocumentFormats, NSPasteboard, NSPasteboardContentsOptions, NSPasteboardItem,
    NSPasteboardType, NSPasteboardWriting, NSWorkspace,
};
use objc2_foundation::NSObjectProtocol;
use objc2_foundation::{NSArray, NSAttributedString, NSData, NSString, NSURL};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Larger copies are left alone: they would only fill the disk. Several clips together
/// have the same limit.
pub use copylatch_core::history_file::MAX_BYTES;
/// Set by macOS on content that arrived from another Apple device.
const REMOTE: &str = "com.apple.is-remote-clipboard";
/// Set on what is there only for a moment, so that no history keeps it.
const TRANSIENT: &str = "org.nspasteboard.TransientType";

/// Set on a password. Other histories leave it alone, and so do we.
const CONCEALED: &str = "org.nspasteboard.ConcealedType";

/// Where a copy came from.
#[derive(Clone, Debug, Default)]
pub struct Origin {
    pub id: Option<String>,
    pub name: Option<String>,
}

impl Origin {
    /// The app in front is the one the user just copied from.
    pub fn frontmost() -> Origin {
        match NSWorkspace::sharedWorkspace().frontmostApplication() {
            Some(a) => Origin {
                id: a.bundleIdentifier().map(|s| s.to_string()),
                name: a.localizedName().map(|s| s.to_string()),
            },
            None => Origin::default(),
        }
    }
}

/// What the pasteboard offers, in every item.
pub fn types(board: &NSPasteboard) -> Vec<String> {
    board.types().map(|all| all.iter().map(|t| t.to_string()).collect()).unwrap_or_default()
}

/// Whether a marker says to leave it alone.
pub fn marked(types: &[String]) -> bool {
    types.iter().any(|t| uti::PRIVATE.contains(&t.as_str()))
}

/// Private windows can give a copy an expiration date without marking its types.
/// macOS gives the same answer for another device: there only the markers count.
pub fn asks_to_stay_out(board: &NSPasteboard, types: &[String]) -> bool {
    #[cfg(feature = "self-test")]
    if crate::selftest::NO_HISTORY_METHOD.load(std::sync::atomic::Ordering::Relaxed) {
        return false;
    }
    if marked(types) || is_remote(types) || !board.respondsToSelector(sel!(_shouldExcludeFromHistory)) {
        return false;
    }
    // SAFETY: this optional NSPasteboard method takes no arguments and returns BOOL.
    unsafe { msg_send![board, _shouldExcludeFromHistory] }
}

/// Whether the user copied this, saved or not. Programs also use the pasteboard for
/// themselves, and some empty it by writing a text with nothing in it: with only a text
/// nobody knows without reading it, which takes time.
pub fn is_a_copy(types: &[String]) -> Option<bool> {
    let offers = |t: &str| types.iter().any(|o| o == t);
    if marked(types) {
        return Some(uti::PASSWORD.into_iter().any(offers));
    }
    let only_text = offers(uti::TEXT) && !uti::STORED.into_iter().any(|t| t != uti::TEXT && offers(t));
    (!only_text).then_some(true)
}

/// Screenshot tools delete their files after a while. Apps look at the file
/// first, so one that is gone would hide the picture, which is still here.
pub fn without_lost_file(reps: Vec<Representation>) -> Vec<Representation> {
    let mut capture = Capture { reps, ..Default::default() };
    // Checking that a file exists needs no permission, unlike opening it.
    if capture.is_picture_file() && capture.files().iter().any(|f| !Path::new(f).exists()) {
        capture.reps.retain(|r| is_image(&r.uti));
    }
    capture.reps
}

/// Where the copied files are now. Finder may give a number instead of a path, which
/// also finds a file that was moved.
pub fn files(reps: &[Representation]) -> Vec<PathBuf> {
    let urls = reps.iter().filter(|r| r.uti == uti::FILE_URL).filter_map(|r| std::str::from_utf8(&r.data).ok());
    let path = |u: &str| NSURL::URLWithString(&NSString::from_str(u))?.to_file_path();
    urls.filter_map(path).collect()
}

/// Another device had it on its pasteboard.
pub fn is_remote(types: &[String]) -> bool {
    types.iter().any(|t| t == REMOTE)
}

/// Whether a browser says which page it comes from.
pub fn has_page(types: &[String]) -> bool {
    types.iter().any(|t| t == uti::CHROMIUM_SOURCE)
}

/// How much of a clip goes on the pasteboard.
#[derive(Clone, Copy)]
pub enum Give {
    /// Every representation of the clip.
    Whole,
    /// Only the texts, as ⇧ does with the box off: for a file with a name, its name.
    Text,
    /// Remove text formatting, preserving other representations.
    Unformatted,
}

pub fn is_format(rep: &Representation) -> bool {
    matches!(rep.uti.as_str(), uti::HTML | uti::RTF)
}

/// The words of an item that came with no plain text, from its formatted one.
pub fn unformatted(item: &[Representation]) -> Option<String> {
    let get = |kind| item.iter().find(|r| r.uti == kind).map(|r| r.data.as_slice());
    let html = get(uti::HTML).and_then(html_text).map(|html| html_words(&html));
    html.filter(|words| !words.is_empty()).or_else(|| {
        let rtf = NSData::with_bytes(get(uti::RTF)?);
        // SAFETY: nobody asks for the attributes of the document.
        let text =
            unsafe { NSAttributedString::initWithRTF_documentAttributes(NSAttributedString::alloc(), &rtf, None) };
        Some(text?.string().to_string())
    })
}

/// The plain text of each item that has one, also when it is only inside the formatted
/// one. The words around a picture or a file are not what was copied.
pub fn texts(reps: &[Representation]) -> Vec<(u32, String)> {
    let text = |item: &[Representation]| {
        let plain = item.iter().find(|r| r.uti == uti::TEXT).map(|r| String::from_utf8_lossy(&r.data).into_owned());
        let other = || item.iter().any(|r| r.uti == uti::FILE_URL || is_image(&r.uti));
        Some((item[0].item, plain.or_else(|| if other() { None } else { unformatted(item) })?))
    };
    reps.chunk_by(|a, b| a.item == b.item).filter_map(text).collect()
}

/// The same, one under the other.
pub fn plain_text(reps: &[Representation]) -> String {
    texts(reps).into_iter().map(|(_, text)| text).collect::<Vec<_>>().join("\n")
}

/// Remove HTML and RTF from a text clip, keeping its other contents and item boundaries.
fn without_format(reps: &[Representation]) -> Cow<'_, [Representation]> {
    if !reps.iter().any(is_format) || reps.iter().any(|r| r.uti == uti::FILE_URL || is_image(&r.uti)) {
        return Cow::Borrowed(reps);
    }

    let mut given = Vec::new();
    for item in reps.chunk_by(|a, b| a.item == b.item) {
        if item.iter().any(is_design) {
            if item.len() == reps.len() {
                return Cow::Borrowed(reps);
            }
            given.extend_from_slice(item);
            continue;
        }
        let text = item.iter().find(|r| r.uti == uti::TEXT);
        let invalid = text.is_some_and(|r| std::str::from_utf8(&r.data).is_err());
        let words = if text.is_none() || invalid { unformatted(item) } else { None };
        let words = words.filter(|words| !words.trim().is_empty());
        // Keep the original when removing its formatting would leave no usable text or other content.
        if words.is_none() && (invalid || item.iter().all(is_format)) {
            given.extend_from_slice(item);
            continue;
        }
        given.extend(item.iter().filter(|r| !is_format(r) && !(invalid && r.uti == uti::TEXT)).cloned());
        if let Some(words) = words {
            given.push(Representation { item: item[0].item, uti: uti::TEXT.into(), data: words.into_bytes() });
        }
    }
    Cow::Owned(given)
}

/// What is used of a clip.
fn wanted(reps: &[Representation], give: Give) -> Cow<'_, [Representation]> {
    match give {
        Give::Whole => return Cow::Borrowed(reps),
        Give::Unformatted => return without_format(reps),
        Give::Text => {}
    }
    let texts = texts(reps);
    let mut others = reps.iter().filter(|r| r.uti == uti::FILE_URL || is_image(&r.uti));
    if others.any(|r| texts.iter().all(|(item, _)| *item != r.item)) {
        return Cow::Borrowed(reps);
    }
    if texts.iter().all(|(_, text)| text.is_empty()) {
        return Cow::Borrowed(reps);
    }
    let text = |(item, text): (u32, String)| Representation { item, uti: uti::TEXT.into(), data: text.into_bytes() };
    Cow::Owned(texts.into_iter().map(text).collect())
}

/// Replaces the pasteboard contents. False if macOS did not take the new ones. What is
/// `secret` stays on this Mac, with a marker for the other histories.
pub fn write(board: &NSPasteboard, reps: &[Representation], give: Give, secret: bool) -> bool {
    let mut items: Vec<(u32, Retained<NSPasteboardItem>)> = Vec::new();
    let mut complete = true;
    for r in wanted(reps, give).iter() {
        if items.last().is_none_or(|(n, _)| *n != r.item) {
            items.push((r.item, NSPasteboardItem::new()));
        }
        if let Some((_, item)) = items.last() {
            complete &= item.setData_forType(&NSData::with_bytes(&r.data), &NSString::from_str(&r.uti));
        }
    }
    if secret {
        complete &= items.iter().all(|(_, i)| i.setData_forType(&NSData::new(), &NSString::from_str(CONCEALED)));
    }
    // Asked last: nothing may come between the answer and the write.
    if !complete || !crate::app::app().may_write() {
        return false;
    }
    if secret {
        board.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    } else {
        board.clearContents();
    }
    put(board, items.into_iter().map(|(_, i)| i))
}

fn put(board: &NSPasteboard, items: impl Iterator<Item = Retained<NSPasteboardItem>>) -> bool {
    #[cfg(feature = "self-test")]
    if crate::selftest::refuses() {
        return false;
    }
    let objects: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> =
        items.map(ProtocolObject::from_retained).collect();
    board.writeObjects(&NSArray::from_retained_slice(&objects))
}

/// The same, but it only says what there is. Who wants it has to ask, and gets it from
/// the promise that `make` gives for each item. They have to live as long as the contents.
/// None if macOS did not take them. What is `secret` has the marker for it too.
pub fn promise(
    board: &NSPasteboard,
    reps: &[Representation],
    give: Give,
    secret: bool,
    make: impl Fn(u32) -> Retained<Promise>,
) -> Option<(isize, Vec<Retained<Promise>>)> {
    let mut items: Vec<(u32, Vec<Retained<NSPasteboardType>>)> = Vec::new();
    for r in wanted(reps, give).iter() {
        let kind = NSString::from_str(&r.uti);
        match items.last_mut() {
            Some((n, kinds)) if *n == r.item => kinds.push(kind),
            _ => items.push((r.item, vec![kind])),
        }
    }
    let mut complete = true;
    let (items, promises): (Vec<_>, Vec<_>) = items
        .into_iter()
        .map(|(n, kinds)| {
            let (item, promise) = (NSPasteboardItem::new(), make(n));
            item.setDataProvider_forTypes(ProtocolObject::from_ref(&*promise), &NSArray::from_retained_slice(&kinds));
            for marker in [Some(TRANSIENT), secret.then_some(CONCEALED)].into_iter().flatten() {
                complete &= item.setData_forType(&NSData::new(), &NSString::from_str(marker));
            }
            (item, promise)
        })
        .unzip();
    if !complete || !crate::app::app().may_write() {
        return None;
    }
    // Another device that asked for it would not be pasting.
    board.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    put(board, items.into_iter()).then(|| (board.changeCount(), promises))
}

/// Keeps the promise made for an item.
pub fn fill(item: &NSPasteboardItem, reps: &[Representation], give: Give, nth: u32) {
    for r in wanted(reps, give).iter().filter(|r| r.item == nth) {
        item.setData_forType(&NSData::with_bytes(&r.data), &NSString::from_str(&r.uti));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_item_gives_its_own_plain_text() {
        let rep = |item, uti: &str, data: &[u8]| Representation { item, uti: uti.into(), data: data.into() };
        let plain = |reps: &[Representation]| -> Vec<(u32, String, String)> {
            let text = |r: &Representation| String::from_utf8_lossy(&r.data).into_owned();
            wanted(reps, Give::Text).iter().map(|r| (r.item, r.uti.clone(), text(r))).collect()
        };
        let text = |item, text: &str| (item, uti::TEXT.to_string(), text.to_string());
        let (html, rtf) = (rep(0, uti::HTML, b"<b>uno</b>"), rep(1, uti::RTF, br"{\rtf1\ansi {\b due}}"));
        let both = [rep(2, uti::TEXT, b"tre"), rep(2, uti::HTML, b"<i>tre</i>")];
        let all = [&[html.clone(), rtf.clone()][..], &both].concat();
        assert_eq!(plain(&all[..2]), [text(0, "uno"), text(1, "due")]);
        assert_eq!((plain_text(&all[..1]), plain_text(&all[1..2])), ("uno".into(), "due".into()));
        assert_eq!(plain_text(&all), "uno\ndue\ntre");
        assert_eq!(plain(&all), [text(0, "uno"), text(1, "due"), text(2, "tre")]);
        // The page around a picture is not a text that was copied.
        let picture = [html, rep(0, uti::PNG, b"png")];
        assert_eq!(*wanted(&picture, Give::Text), picture);
        assert_eq!(wanted(&all, Give::Whole).len(), 4);
        // Nor is a file lost for the text next to it, unless it has one of its own.
        let file = [rep(0, uti::FILE_URL, b"file:///uno.txt"), rep(1, uti::HTML, b"<b>due</b>")];
        assert_eq!(*wanted(&file, Give::Text), file);
        let image = [rep(0, uti::PNG, b"png"), rep(1, uti::TEXT, b"due")];
        assert_eq!(*wanted(&image, Give::Text), image);
        let named = [&[file[0].clone(), rep(0, uti::TEXT, b"uno.txt")][..], &file[1..]].concat();
        assert_eq!(plain(&named), [text(0, "uno.txt"), text(1, "due")]);
    }

    #[test]
    fn removing_format_recovers_words_from_invalid_text() {
        let rep = |uti: &str, data: &[u8]| Representation { item: 0, uti: uti.into(), data: data.into() };
        let invalid = rep(uti::TEXT, b"\xff");
        let blank = rep(uti::HTML, b"<style>sheet</style>");
        let html = rep(uti::HTML, b"<b>Report</b>12");
        let words = rep(uti::TEXT, b"Report12");
        assert_eq!(wanted(&[invalid.clone(), html], Give::Unformatted).as_ref(), std::slice::from_ref(&words));
        let fallback = [invalid, blank.clone()];
        assert_eq!(*wanted(&fallback, Give::Unformatted), fallback);
        let rtf = rep(uti::RTF, br"{\rtf1\ansi Report12}");
        assert_eq!(*wanted(&[blank, rtf], Give::Text), [words]);
    }

    #[test]
    fn removing_format_keeps_other_contents_and_each_item() {
        let rep = |item, uti: &str, data: &[u8]| Representation { item, uti: uti.into(), data: data.into() };
        let label = rep(0, uti::TEXT, b"Open report");
        let html = rep(0, uti::HTML, b"<b>Open report</b>");
        let url = rep(1, uti::URL, b"https://example.com/report");
        let empty = rep(2, uti::RTF, br"{\rtf1\ansi}");
        let other_html = rep(3, uti::HTML, b"<p></p>");
        let rtf = rep(3, uti::RTF, br"{\rtf1\ansi {\b Words}}");
        let words = rep(3, uti::TEXT, b"Words");
        let formatted = [label.clone(), html, url.clone(), empty.clone(), other_html, rtf];
        assert_eq!(*wanted(&formatted, Give::Unformatted), [label.clone(), url, empty, words]);

        for media in [rep(0, uti::FILE_URL, b"file:///tmp/report.pdf"), rep(0, uti::PNG, b"png")] {
            let item = [media, label.clone(), formatted[1].clone()];
            assert_eq!(*wanted(&item, Give::Unformatted), item);
        }
    }
}

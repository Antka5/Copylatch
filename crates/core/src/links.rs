//! Looks for keys in the links of a formatted text.
//!
//! Only in their addresses: the rest of a page is full of tokens that look like keys and are
//! not. Where it is not clear what is an address, it is one: a wrong guess costs only bold and
//! links, the other one writes a key.

use crate::classify::{html_entity, percent_decode, utf16};
use crate::{Representation, secrets, uti};
use std::borrow::Cow;

/// A longer format is not looked at, or a large copy would take seconds.
pub const MOST_FORMATTED: usize = 1_000_000;

/// Whether a link in this format has a key in its address.
pub fn has_key(r: &Representation) -> bool {
    if r.data.len() > MOST_FORMATTED {
        return false;
    }
    match r.uti.as_str() {
        // Read in all three ways, whatever it seems to be: a wrong guess would write the key.
        uti::HTML => {
            let wide = [u16::from_le_bytes, u16::from_be_bytes];
            html(&String::from_utf8_lossy(&r.data))
                || r.data.contains(&0) && wide.into_iter().any(|read| html(&utf16(&r.data, read)))
        }
        uti::RTF => rtf(&r.data),
        _ => false,
    }
}

/// Every `href=` there is, also in a comment, a script or another value. To know which ones a
/// browser would follow takes all its rules, and with a mistake in one a key is written.
fn html(page: &str) -> bool {
    let ends = |c: char| c.is_ascii_whitespace() || c == '>';
    let (mut at, mut read) = (0, 0);
    while let Some(i) = page.as_bytes()[at..].windows(4).position(|w| w.eq_ignore_ascii_case(b"href")) {
        let before = page[..at + i].chars().next_back();
        at += i + 4;
        // `data-href` is another name, `xlink:href` is a link in a drawing.
        if before.is_some_and(|c| !c.is_ascii_whitespace() && !"/\"':".contains(c)) {
            continue;
        }
        let Some(value) = page[at..].trim_ascii_start().strip_prefix('=') else { continue };
        let value = value.trim_ascii_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        // A quote that never ends is taken for a letter. After it there is no other like it,
        // and what has no quotes is read once, so no byte is read more than a few times.
        let target = if let Some((target, _)) = quote.and_then(|q| value[1..].split_once(q)) {
            target
        } else if at < read {
            continue;
        } else {
            let target = &value[..value.find(ends).unwrap_or(value.len())];
            read = page.len() - value.len() + target.len();
            target.trim_start_matches(['"', '\''])
        };
        if is_secret(&address(target)) {
            return true;
        }
    }
    false
}

/// As a browser reads it: without entities, and then without line breaks.
fn address(mut s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    while let Some((before, rest)) = s.split_once('&') {
        let (c, next) = html_entity(rest).unwrap_or(('&', rest));
        out.push_str(before);
        out.push(c);
        s = next;
    }
    out.push_str(s);
    out.retain(|c| !matches!(c, '\t' | '\n' | '\r'));
    out
}

/// The links of a mail often go through another site, or a few, each with the next address
/// inside, escaped once more. Of a long one this looks at the end: with no quotes, another
/// link may be there, and the two end together.
fn is_secret(address: &str) -> bool {
    let start = (address.len().saturating_sub(secrets::MOST)..).find(|i| address.is_char_boundary(*i));
    let mut address = Cow::Borrowed(&address[start.unwrap_or(0)..]);
    for _ in 0..5 {
        if secrets::find(&address).is_some() {
            return true;
        }
        if !address.contains('%') {
            break;
        }
        address = Cow::Owned(percent_decode(&address));
    }
    false
}

/// The instructions of every field, with the fields that are inside. Word splits them into
/// groups and lines, also in the middle of an address, so everything is undone while reading.
fn rtf(mut input: &[u8]) -> bool {
    let has_key = |field: &str| field.split(|c: char| c == '"' || c.is_whitespace()).any(is_secret);
    // How many groups are open where the field is, and what it says.
    let mut field: Option<(usize, String)> = None;
    let mut groups = Vec::new();
    // After a letter in Unicode, how many others say the same for an old app.
    let (mut fallback, mut skip) = (1, 0);
    while let Some((&b, rest)) = input.split_first() {
        input = rest;
        // A control counts as a letter of the fallback also when it says none.
        let c = match b {
            b'{' | b'}' => {
                skip = 0;
                if b == b'{' {
                    groups.push(fallback);
                    continue;
                }
                fallback = groups.pop().unwrap_or(1);
                if let Some((_, said)) = field.take_if(|(depth, _)| groups.len() < *depth)
                    && has_key(&said)
                {
                    return true;
                }
                continue;
            }
            b'\r' | b'\n' => continue,
            b'\\' => match input.first() {
                None => break,
                Some(b'\'') => {
                    let hex = input.get(1..3).and_then(|v| u8::from_str_radix(std::str::from_utf8(v).ok()?, 16).ok());
                    input = input.get(3..).unwrap_or_default();
                    hex.map(char::from)
                }
                Some(symbol) if !symbol.is_ascii_alphabetic() => {
                    input = &input[1..];
                    match symbol {
                        b'\\' | b'{' | b'}' | b'"' => Some(char::from(*symbol)),
                        b'_' => Some('-'),
                        b'~' | b'\r' | b'\n' => Some(' '),
                        _ => None,
                    }
                }
                Some(_) => {
                    let (control, rest) = input.split_at(input.iter().take_while(|b| b.is_ascii_alphabetic()).count());
                    let negative = matches!(rest, [b'-', b'0'..=b'9', ..]);
                    input = &rest[usize::from(negative)..];
                    let digits = input.iter().take_while(|b| b.is_ascii_digit());
                    let count = digits.clone().count();
                    let n = digits.fold(0_usize, |n, d| n.saturating_mul(10).saturating_add(usize::from(d - b'0')));
                    input = &input[count..];
                    input = input.strip_prefix(b" ").unwrap_or(input);
                    match control {
                        b"u" => {
                            skip = fallback;
                            let n = if negative { (n as u16).wrapping_neg() } else { n as u16 };
                            if let Some((_, said)) = &mut field {
                                said.push(char::from_u32(n.into()).unwrap_or('?'));
                            }
                            continue;
                        }
                        b"bin" => {
                            input = input.get(n..).unwrap_or_default();
                            None
                        }
                        b"uc" => {
                            fallback = n;
                            None
                        }
                        b"fldinst" => {
                            field.get_or_insert((groups.len(), String::new()));
                            None
                        }
                        b"par" | b"line" | b"tab" => Some(' '),
                        _ => None,
                    }
                }
            },
            _ => Some(char::from(b)),
        };
        if skip > 0 {
            skip -= 1;
        } else if let (Some(c), Some((_, said))) = (c, &mut field) {
            said.push(c);
        }
    }
    field.is_some_and(|(_, said)| has_key(&said))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::html_text;

    fn hit(kind: &str, s: &str) -> bool {
        has_key(&Representation { item: 0, uti: kind.into(), data: s.as_bytes().to_vec() })
    }

    #[test]
    fn attributes() {
        let key = format!("{}{}", "ghp_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P68844");
        for q in ["'", "\"", ""] {
            assert!(hit(
                uti::HTML,
                &format!("<SPAN data-x='>' HREF = {q}https://a.org/{}{q}>", key.replace('_', "&#95;"))
            ));
        }
        assert!(!hit(uti::HTML, &format!("<b data-href={key} src={key} title={key}>href={key}</b><a href>{key}</a>")));
        for before in [
            "<a title=it's",
            "<a don't",
            "<p class=don't>it's<a",
            "<p title='never closed><a",
            "<p title=\"never closed><a",
            "<!--><a",
            "<!-- <a",
            "a<b && c=\"<a",
            "<a =\"",
            "<a/title=''/",
            "<a <a",
            "<!-- <b title=\" --><a",
            "<!-- <b href=\" --><a",
            "<script>let s='<b title=\"';</script><a",
            "<script>s = '<a href=' + \"</script><a",
            "<svg xlink:href='#a'/><use",
            "<a href='",
            "X\0<a",
        ] {
            assert!(hit(uti::HTML, &format!("{before} href=https://a.org/{key}>x</a>")), "{before}");
            assert!(!hit(uti::HTML, &format!("{before} href=https://a.org/>{key}</a>")), "{before}");
        }
        assert!(hit(uti::HTML, &format!("<a href='https://a.org/{key}>x</a>")));
        assert!(hit(uti::HTML, &format!("<use xlink:href='https://a.org/{key}'/>")));
        let long = format!("<a title=\" href={}\"href=https://a.org/{key}>x</a>", "x".repeat(16_500));
        assert!(hit(uti::HTML, &long), "two addresses that end together");
        for (sign, written) in [
            ("_", "&lowbar;"),
            ("_", "&#95"),
            ("_", "&#x5f;"),
            ("_", "_\n"),
            ("_", "&#10;_"),
            ("/g", "%2Fg"),
            ("/g", "%252Fg"),
            ("/g", "%25252Fg"),
        ] {
            let link = format!("<a href=\"https://a.org/{key}\">x</a>").replace(sign, written);
            assert!(hit(uti::HTML, &link), "{written}");
        }
        for odd in [
            "<a title='",
            "<a title=\"",
            "<a '",
            "<!--",
            "<a =",
            "<",
            "<a href=\"&",
            "/href=",
            "/href='",
            "/href=%25",
            " href=\"",
            " href=",
            " href='&#",
            "href =  ",
            "&",
        ] {
            assert!(!hit(uti::HTML, &odd.repeat(MOST_FORMATTED / odd.len())));
        }
        let mut bytes = b"\xe8 <a href='".to_vec();
        bytes.extend(key.bytes());
        assert!(has_key(&Representation { item: 0, uti: uti::HTML.into(), data: bytes }), "not UTF-8");
        let page = format!("<p>\u{e8}</p><a href='https://a.org/{key}'>x</a>");
        let chinese = format!("\u{5b57}{page}");
        // In the other order its first two letters are a tag.
        let both = format!("\u{3c00}\u{4100}{page}");
        let data = both.encode_utf16().flat_map(u16::to_be_bytes).collect();
        assert!(has_key(&Representation { item: 0, uti: uti::HTML.into(), data }));
        for (mark, big, page) in [
            ("", false, &page),
            ("", true, &page),
            ("\u{feff}", false, &page),
            ("\u{feff}", true, &page),
            ("", false, &chinese),
            ("", true, &chinese),
        ] {
            let units = format!("{mark}{page}");
            let bytes = |u: u16| if big { u.to_be_bytes() } else { u.to_le_bytes() };
            let data: Vec<u8> = units.encode_utf16().flat_map(bytes).collect();
            assert_eq!(html_text(&data).as_deref(), Some(page.as_str()));
            assert!(has_key(&Representation { item: 0, uti: uti::HTML.into(), data }), "UTF-16, {big}");
        }
    }

    #[test]
    fn fields() {
        let end = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P68844";
        for start in [
            r"ghp_",
            r"g\'68p_",
            r"gh\u112?_",
            r"gh\u112\'3f_",
            r"g{\b h}p_",
            r"{\u103}hp_",
            r"\u103\~hp_",
            r"\u103\bin2 ??hp_",
            r"\bin3 \{}ghp_",
            r"\uc0\u103hp_",
            r"\uc2\u103\'67\'67hp_",
            r"\u-65433?hp_",
        ] {
            for q in ["", "\""] {
                assert!(hit(uti::RTF, &format!("{{\\fldinst HYP{{ER}}LINK {q}https://a.org/{start}\n{end}{q}}}")));
            }
        }
        for switches in [r#"\\t "_blank""#, r#"\\n \\o "a tip""#, r"\\l here"] {
            assert!(hit(uti::RTF, &format!("{{\\fldinst HYPERLINK {switches} \"https://a.org/ghp_{end}\"}}")));
        }
        let quote = format!(
            "{{\\fldinst HYPERLINK {{\\field{{\\*\\fldinst QUOTE \"a\"}}{{\\fldrslt https://a.org/ghp_{end}}}}}}}"
        );
        assert!(hit(uti::RTF, &quote), "a field in the address");
        for odd in ["{", "{\\fldinst ", "}", "\\u", "\\bin", "\\fldinst \"", "\\'"] {
            assert!(!hit(uti::RTF, &odd.repeat(MOST_FORMATTED / odd.len())));
        }
        let open = format!("{{\\fldinst HYPERLINK \"https://a.org/ghp_{end}}}{{\\fldrslt {}}}", "word ".repeat(9000));
        assert!(hit(uti::RTF, &open), "no quote at the end");
        let after = "{\\fldinst HYPERLINK \"https://a.org\"}{\\fldrslt open}";
        assert!(!hit(uti::RTF, &format!("{{\\rtf1 {after} ghp_{end}}}")), "a key in the words");
        assert!(!hit(uti::RTF, &format!("{{\\rtf1 ghp_{end}}}")));
    }
}

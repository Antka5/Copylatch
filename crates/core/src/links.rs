//! Looks for keys in the links of a formatted text.
//!
//! Only in their addresses, one at a time: the rest of a page is full of tokens that look
//! like keys and are not.

use crate::classify::{html_entity, html_text};
use crate::{Representation, secrets, uti};

/// A longer format is not looked at, or a large copy would take seconds.
pub const MOST_FORMATTED: usize = 1_000_000;

/// Whether a link in this format has a key in its address.
pub fn has_key(r: &Representation) -> bool {
    if r.data.len() > MOST_FORMATTED {
        return false;
    }
    match r.uti.as_str() {
        uti::HTML => html(&html_text(&r.data).unwrap_or_else(|| String::from_utf8_lossy(&r.data))),
        uti::RTF => rtf(&r.data),
        _ => false,
    }
}

/// Every tag, also in a comment or after a mistake, as a browser reads it: a quote counts only
/// where a value begins. One that never ends is taken for a letter, and as there is no other
/// like it after that, nothing is read more than a few times.
fn html(mut input: &str) -> bool {
    let ends = |c: char| c.is_ascii_whitespace() || c == '>';
    while let Some((_, tag)) = input.split_once('<') {
        input = tag;
        if !tag.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        input = &tag[tag.find(|c| ends(c) || c == '/').unwrap_or(tag.len())..];
        loop {
            input = input.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
            if input.is_empty() || input.starts_with('>') {
                break;
            }
            // Here a sign of equality is the first letter of a name.
            let first = input.chars().next().map_or(0, char::len_utf8);
            let end = input[first..].find(|c| ends(c) || c == '/' || c == '=').map_or(input.len(), |i| first + i);
            let (name, rest) = input.split_at(end);
            input = rest.trim_ascii_start();
            let Some(value) = input.strip_prefix('=') else { continue };
            let value = value.trim_ascii_start();
            let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
            let quoted = quote.and_then(|q| value[1..].split_once(q));
            let (target, rest) = quoted.unwrap_or_else(|| {
                let value = value.trim_start_matches(['"', '\'']);
                value.split_at(value.find(ends).unwrap_or(value.len()))
            });
            input = rest;
            if name.eq_ignore_ascii_case("href") && address(target) {
                return true;
            }
        }
    }
    false
}

fn address(mut s: &str) -> bool {
    if !s.contains('&') {
        return secrets::find(s).is_some();
    }
    let mut decoded = String::new();
    while let Some((prefix, rest)) = s.split_once('&') {
        decoded.push_str(prefix);
        let (c, next) = html_entity(rest).unwrap_or(('&', rest));
        decoded.push(c);
        s = next;
    }
    decoded.push_str(s);
    secrets::find(&decoded).is_some()
}

/// Word splits its fields into groups and lines, also in the middle of the name or of the
/// address, so everything is undone while reading. After the name there may be switches,
/// `\\t "_blank"` for example, before the address.
fn rtf(mut input: &[u8]) -> bool {
    const WORD: &[u8] = b"HYPERLINK";
    let mut matched = 0;
    let mut target = String::new();
    let (mut quoted, mut after_switch) = (false, false);
    let mut fallback = 1;
    let mut skip = 0;
    let mut stack = Vec::new();
    while let Some((&b, rest)) = input.split_first() {
        input = rest;
        let mut unicode = false;
        let c = match b {
            b'{' => {
                stack.push(fallback);
                continue;
            }
            b'}' => {
                fallback = stack.pop().unwrap_or(1);
                continue;
            }
            b'\r' | b'\n' => continue,
            b'\\' => {
                let rest = input;
                let Some((&symbol, after)) = input.split_first() else { break };
                input = after;
                match symbol {
                    b'\'' if input.len() >= 2 => {
                        let hex = std::str::from_utf8(&input[..2]).ok().and_then(|v| u8::from_str_radix(v, 16).ok());
                        input = &input[2..];
                        hex.unwrap_or(b'?') as char
                    }
                    b'\\' | b'{' | b'}' | b'"' => symbol as char,
                    _ if symbol.is_ascii_alphabetic() => {
                        let control = &rest[..rest.iter().take_while(|v| v.is_ascii_alphabetic()).count()];
                        input = &rest[control.len()..];
                        let negative = input.starts_with(b"-");
                        if negative {
                            input = &input[1..]
                        }
                        let mut n = 0u16;
                        while let Some(d @ b'0'..=b'9') = input.first().copied() {
                            n = n.wrapping_mul(10).wrapping_add((d - b'0') as u16);
                            input = &input[1..];
                        }
                        if input.starts_with(b" ") {
                            input = &input[1..]
                        }
                        match control {
                            b"uc" => {
                                fallback = n;
                                continue;
                            }
                            b"u" => {
                                unicode = true;
                                skip = fallback;
                                char::from_u32(if negative { n.wrapping_neg() } else { n } as u32).unwrap_or('?')
                            }
                            // The words of the link begin, also if the address has no end.
                            b"fldrslt" => {
                                if secrets::find(&target).is_some() {
                                    return true;
                                }
                                target.clear();
                                (matched, quoted, after_switch) = (0, false, false);
                                continue;
                            }
                            b"par" | b"tab" => ' ',
                            _ => continue,
                        }
                    }
                    _ => continue,
                }
            }
            _ => b as char,
        };
        if skip > 0 && !unicode {
            skip -= 1;
            continue;
        }
        if matched < WORD.len() {
            matched = if c.eq_ignore_ascii_case(&(WORD[matched] as char)) {
                matched + 1
            } else {
                usize::from(c == 'H' || c == 'h')
            };
        } else if target.is_empty() && !quoted && c.is_whitespace() {
            continue;
        } else if target.is_empty() && !quoted && c == '"' {
            quoted = true;
        } else if c == '"' || (!quoted && c.is_whitespace()) {
            if secrets::find(&target).is_some() {
                return true;
            }
            let switch = target.starts_with('\\');
            if !switch && !after_switch {
                matched = 0;
            }
            after_switch = switch;
            target.clear();
            quoted = false;
        } else {
            target.push(c)
        }
    }
    secrets::find(&target).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(!hit(
            uti::HTML,
            &format!("<b data-href={key} src={key} title=' href={key}'>href={key}</b> < a href={key}>")
        ));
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
        ] {
            assert!(hit(uti::HTML, &format!("{before} href=https://a.org/{key}>x</a>")), "{before}");
            assert!(!hit(uti::HTML, &format!("{before} href=https://a.org/>{key}</a>")), "{before}");
        }
        assert!(hit(uti::HTML, &format!("<a href='https://a.org/{key}>x</a>")));
        for odd in ["<a title='", "<a title=\"", "<a '", "<!--", "<a =", "<", "<a href=\"&"] {
            assert!(!hit(uti::HTML, &odd.repeat(MOST_FORMATTED / odd.len())));
        }
        let mut bytes = b"\xe8 <a href='".to_vec();
        bytes.extend(key.bytes());
        assert!(has_key(&Representation { item: 0, uti: uti::HTML.into(), data: bytes }), "not UTF-8");
        let page = format!("<p>\u{e8}</p><a href='https://a.org/{key}'>x</a>");
        for (mark, big) in [("", false), ("", true), ("\u{feff}", false), ("\u{feff}", true)] {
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
        for start in [r"ghp_", r"g\'68p_", r"gh\u112?_", r"gh\u112\'3f_", r"g{\b h}p_"] {
            for q in ["", "\""] {
                assert!(hit(uti::RTF, &format!("{{\\fldinst HYP{{ER}}LINK {q}https://a.org/{start}\n{end}{q}}}")));
            }
        }
        for switches in [r#"\\t "_blank""#, r#"\\n \\o "a tip""#, r"\\l here"] {
            assert!(hit(uti::RTF, &format!("{{\\fldinst HYPERLINK {switches} \"https://a.org/ghp_{end}\"}}")));
        }
        let open = format!("{{\\fldinst HYPERLINK \"https://a.org/ghp_{end}}}{{\\fldrslt {}}}", "word ".repeat(9000));
        assert!(hit(uti::RTF, &open), "no quote at the end");
        let after = "{\\fldinst HYPERLINK \"https://a.org\"}{\\fldrslt open}";
        assert!(!hit(uti::RTF, &format!("{{\\rtf1 {after} ghp_{end}}}")), "a key in the words");
        assert!(!hit(uti::RTF, &format!("{{\\rtf1 ghp_{end}}}")));
    }
}

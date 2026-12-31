//! Looks for keys in the links of a formatted text.
//!
//! Only in their addresses, one at a time: the rest of a page is full of tokens that look
//! like keys and are not.

use crate::classify::{html_entity, html_tag};
use crate::{Representation, secrets, uti};

/// A longer format is not looked at, or a large copy would take seconds.
pub const MOST_FORMATTED: usize = 1_000_000;

/// Whether a link in this format has a key in its address.
pub fn has_key(r: &Representation) -> bool {
    if r.data.len() > MOST_FORMATTED {
        return false;
    }
    match r.uti.as_str() {
        uti::HTML => html(&String::from_utf8_lossy(&r.data)),
        uti::RTF => rtf(&r.data),
        _ => false,
    }
}

fn html(mut input: &str) -> bool {
    while let Some((_, tail)) = input.split_once('<') {
        let tag = &input[input.len() - tail.len() - 1..];
        input = tail;
        if let Some(comment) = tail.strip_prefix("!--") {
            input = comment.split_once("-->").map_or("", |(_, rest)| rest);
            continue;
        }
        let Some((name, closing, rest)) = html_tag(tag) else { continue };
        // With a quote that never ends this is the end, so no part is read twice.
        input = rest;
        if closing {
            continue;
        }
        let mut attrs = tail[name.len()..tail.len() - rest.len()].trim_end_matches('>');
        loop {
            attrs = attrs.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
            if attrs.is_empty() {
                break;
            }
            let end = attrs.find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/').unwrap_or(attrs.len());
            let attr = &attrs[..end];
            attrs = attrs[end..].trim_ascii_start();
            let Some(value) = attrs.strip_prefix('=') else { continue };
            let value = value.trim_ascii_start();
            let (target, next) = if let Some(q @ ('"' | '\'')) = value.chars().next() {
                value[1..].split_once(q).unwrap_or((&value[1..], ""))
            } else {
                value.split_once(|c: char| c.is_ascii_whitespace()).unwrap_or((value, ""))
            };
            attrs = next;
            if attr.eq_ignore_ascii_case("href") && address(target) {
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
                            b"fldrslt" | b"par" | b"tab" => ' ',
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
        assert!(!hit(uti::HTML, &format!("<!-- <a href={key}> --><b data-href={key} src={key} title=' href={key}'>")));
        assert!(!hit(uti::HTML, &"<a title='".repeat(90000)));
        let mut bytes = b"\xe8 <a href='".to_vec();
        bytes.extend(key.bytes());
        assert!(has_key(&Representation { item: 0, uti: uti::HTML.into(), data: bytes }), "not UTF-8");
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
        let after = "{\\fldinst HYPERLINK \"https://a.org\"}{\\fldrslt open}";
        assert!(!hit(uti::RTF, &format!("{{\\rtf1 {after} ghp_{end}}}")), "a key in the words");
        assert!(!hit(uti::RTF, &format!("{{\\rtf1 ghp_{end}}}")));
    }
}

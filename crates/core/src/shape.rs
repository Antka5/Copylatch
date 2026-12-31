//! More specific searches over the existing titles of texts and links.
use crate::text;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Email,
    Color,
    Phone,
}

impl Shape {
    pub fn fits(self, title: &str) -> bool {
        match self {
            Self::Email => email(title),
            Self::Color => text::color(title).is_some(),
            Self::Phone => phone(title),
        }
    }
}

fn email(s: &str) -> bool {
    let s = if text::prefix(s, 7).eq_ignore_ascii_case("mailto:") { &s[7..] } else { s };
    let Some((user, site)) = s.split_once('@') else { return false };
    // A decomposed accent belongs to its letter. It cannot stand for a letter by itself.
    let composed;
    let (user, site) = if !s.is_ascii() && s.chars().any(is_combining_mark) {
        composed = s.nfc().collect::<String>();
        composed.split_once('@').unwrap()
    } else {
        (user, site)
    };
    let Some((_, end)) = site.rsplit_once('.') else { return false };
    !user.is_empty()
        && !user.starts_with('.')
        && !user.ends_with('.')
        && !user.contains("..")
        && user.chars().all(|c| c.is_alphanumeric() || ".!#$%&'*+-/=?^_`{|}~".contains(c))
        && end.chars().count() >= 2
        && end.chars().all(char::is_alphabetic)
        && site.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
}

fn phone(s: &str) -> bool {
    let number = s.strip_prefix('+').unwrap_or(s);
    if !number.ends_with(|c: char| c.is_ascii_digit()) || !number.starts_with(|c: char| c.is_ascii_digit() || c == '(')
    {
        return false;
    }
    let mut groups = [0; 15];
    let (mut digits, mut n, mut gap, mut open) = (0, 0, true, false);
    for b in number.bytes() {
        if b.is_ascii_digit() {
            if digits == 15 {
                return false;
            }
            digits += 1;
            n += usize::from(gap);
            groups[n - 1] += 1;
            gap = false;
        } else {
            match b {
                b'(' if !open => open = true,
                b')' if open && !gap => open = false,
                b' ' | b'-' => (),
                _ => return false,
            }
            gap = true;
        }
    }
    if open {
        return false;
    }
    if s.starts_with('+') {
        return digits >= 8;
    }
    (9..=11).contains(&digits)
        && n > 1
        && (s.starts_with(['0', '('])
            || matches!(&groups[..n], [3, 3, 4] | [3, 7] | [3, 6] | [3, 3, 3] | [3, 2, 2, 2] | [3, 3, 2, 2]))
}

#[cfg(test)]
mod tests {
    use super::Shape::*;

    #[test]
    fn accents_in_addresses() {
        for address in ["café@café.fr", "cafe\u{301}@cafe\u{301}.fr", "a@b.éé", "a@b.e\u{301}e\u{301}"] {
            assert!(Email.fits(address), "{address}");
        }
        for address in ["\u{301}@example.org", "a@\u{301}.org", "a@b.\u{301}a", "a@b.e\u{301}"] {
            assert!(!Email.fits(address), "{address}");
        }
    }

    #[test]
    fn one_address_or_number() {
        for s in ["MailTo:a+b@sub.example.org", "x@2x.png", "a@b.it"] {
            assert!(Email.fits(s), "{s}")
        }
        for s in ["a@b.c", "a@b..it", "a@-b.it", "a@b.12", "Anna <a@b.it>", "a@b.it;b@c.it", "two words@a.it"] {
            assert!(!Email.fits(s), "{s}")
        }
        for s in [
            "+12345678",
            "+123456789012345",
            "+1 (202) 555-0123",
            "02 12345678",
            "(212) 555-0123",
            "333 123456",
            "333 123 456",
            "333 12 34 56",
            "333 123 45 67",
        ] {
            assert!(Phone.fits(s), "{s}")
        }
        for s in [
            "+1234567",
            "+1234567890123456",
            "3331234567",
            "0123456789",
            "(212 555-0123",
            "192.168.100.100",
            "2026-12-30",
            "978-1-4028-9462-6",
            "4111 1111 1111 1111",
            "1,234,567.00",
            "call +39 3331234567",
            "••••••••",
        ] {
            assert!(!Phone.fits(s), "{s}")
        }
        for shape in [Phone, Email, Color] {
            assert!(!shape.fits(&"9".repeat(20_000)));
        }
    }
}

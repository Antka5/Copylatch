//! A portable history. Only one clip at a time crosses the boundary, and only after
//! checking the lengths, contents and checksum. The checksum detects damage, not authorship.
use crate::{
    Capture, Clip, Kind, Representation, Store,
    classify::{is_image, is_web, keeps_passwords},
    maccy::{Found, Left, Next},
    rescue::is_same,
    store::disk_error,
    uti,
};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

const MAGIC: &[u8; 16] = b"Copylatch clips\n";
const VERSION: u32 = 1;
pub const MAX_BYTES: usize = 100_000_000;
const REPS: usize = 20_000;
const CLIPS: u64 = 1_000_000;
const RECORD: u64 = MAX_BYTES as u64 + 16_000_000;
const SHORT: u64 = 1000;
const NAME_OR_PAGE: u64 = 4096;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exported {
    /// Records actually written, including those with a surviving subset of formats.
    pub clips: u64,
    /// Clips omitted or incomplete. A partial record counts in both totals.
    pub missing: u64,
}

impl Store {
    /// Called only on the private clone. Exclude pending deletions as well as
    /// the invisible rows of an unfinished clear or a hidden key.
    pub fn export(
        &self,
        not: &HashSet<i64>,
        file: File,
        go_on: impl Fn() -> bool,
        free: fn(Vec<u8>),
    ) -> rusqlite::Result<Option<Exported>> {
        self.forget_hidden()?;
        let mut out = BufWriter::new(file);
        let mut n = Exported::default();
        out.write_all(MAGIC).and_then(|_| out.write_all(&VERSION.to_le_bytes())).map_err(disk_error)?;
        // The list indexes may omit a middle row even if their first and last are right.
        let mut rows = self.db.prepare(&format!(
            "SELECT id FROM clips NOT INDEXED WHERE {} ORDER BY pin IS NULL, pin, last_at DESC, id DESC",
            self.there("clips")
        ))?;
        for id in rows.query_map([], |r| r.get::<_, i64>(0))? {
            let id = id?;
            if !go_on() {
                return Ok(None);
            }
            if not.contains(&id) {
                continue;
            }
            if n.clips < CLIPS
                && let Some((clip, c, whole)) = self.for_export(id)?
            {
                let written = write_clip(&mut out, &clip, &c);
                c.reps.into_iter().for_each(|r| free(r.data));
                written.map_err(disk_error)?;
                n.clips += 1;
                n.missing += u64::from(!whole);
            } else {
                n.missing += 1;
            }
        }
        out.write_all(b"end \x08\0\0\0\0\0\0\0")
            .and_then(|_| out.write_all(&n.clips.to_le_bytes()))
            .and_then(|_| out.flush())
            .and_then(|_| out.get_ref().sync_all())
            .map_err(disk_error)?;
        Ok(Some(n))
    }

    fn for_export(&self, id: i64) -> rusqlite::Result<Option<(Clip, Capture, bool)>> {
        let read = || {
            let Some(clip) = self.clip(id)? else { return Ok(None) };
            let (count, size, thumb): (i64, i64, i64) = self
                .db
                .prepare_cached(
                    "SELECT count(*), coalesce(sum(length(data)), 0),
                 coalesce((SELECT length(png) FROM thumbs WHERE clip = ?1), 0) FROM reps WHERE clip = ?1",
                )?
                .query_row([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            if !(1..=REPS as i64).contains(&count) || size > MAX_BYTES as i64 {
                return Ok(None);
            }
            // Older versions could keep title-only HTML or Figma's blank plain text.
            // Never promise a complete backup when reading it would change the clip.
            let c = Capture { reps: self.representations(id)?, ..Default::default() };
            let Some((c, kind)) = c.normalize() else { return Ok(None) };
            if c.reps.len() != count as usize || kind != clip.kind {
                return Ok(None);
            }
            let known: Vec<u8> =
                self.db.prepare_cached("SELECT fingerprint FROM clips WHERE id=?1")?.query_row([id], |r| r.get(0))?;
            let print = c.fingerprint(clip.kind);
            let mut types = HashSet::new();
            if c.reps.iter().any(|r| invalid_file(r) || !types.insert((r.item, &r.uti)))
                || !is_same(&c, &[print, c.written_fingerprint()], &known)
            {
                return Ok(None);
            }
            // Older versions kept the first thumbnail on a recopy but counted the new one.
            // Trust the actual image fingerprint here, never the pre-0.4 multi-item fallback.
            let recopy = clip.kind == Kind::Image && clip.copies > 1 && known == print;
            let whole = recopy || size.checked_add(thumb) == Some(clip.bytes as i64);
            Ok(Some((clip, c, whole)))
        };
        match read() {
            Err(e) if crate::store::is_damage(&e) => Ok(None),
            r => r,
        }
    }
}

fn write_clip(out: &mut impl Write, clip: &Clip, c: &Capture) -> io::Result<()> {
    let meta = [
        (b"name", &clip.name, NAME_OR_PAGE),
        (b"appi", &clip.app_id, SHORT),
        (b"appn", &clip.app_name, SHORT),
        (b"page", &clip.source_url, NAME_OR_PAGE),
    ];
    let strings = meta
        .into_iter()
        .filter_map(|(tag, s, limit)| Some((tag, s.as_ref().filter(|s| s.len() <= limit as usize)?.as_bytes())));
    let size = 36
        + 32
        + if clip.pinned { 12 } else { 0 }
        + strings.clone().map(|(_, b)| 12 + b.len()).sum::<usize>()
        + c.reps.iter().map(|r| 20 + r.uti.len() + r.data.len()).sum::<usize>();
    out.write_all(b"clip")?;
    out.write_all(&(size as u64).to_le_bytes())?;
    let mut hash = Sha256::new();
    let mut field = |tag: &[u8; 4], parts: &[&[u8]]| -> io::Result<()> {
        let length = parts.iter().map(|p| p.len() as u64).sum::<u64>().to_le_bytes();
        for part in [tag.as_slice(), &length].into_iter().chain(parts.iter().copied()) {
            hash.update(part);
            out.write_all(part)?;
        }
        Ok(())
    };
    field(
        b"time",
        &[&clip.first_at.to_le_bytes(), &clip.last_at.to_le_bytes(), &i64::from(clip.copies).to_le_bytes()],
    )?;
    if clip.pinned {
        field(b"pin ", &[])?;
    }
    for (tag, b) in strings {
        field(tag, &[b])?;
    }
    for r in &c.reps {
        field(b"data", &[&r.item.to_le_bytes(), &(r.uti.len() as u32).to_le_bytes(), r.uti.as_bytes(), &r.data])?;
    }
    out.write_all(&hash.finalize())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flaw {
    Unreadable,
    Other,
    Newer,
    Damaged,
}

pub struct HistoryFile {
    input: BufReader<File>,
    bytes: u64,
}

fn bad() -> io::Error {
    ErrorKind::InvalidData.into()
}

/// A length must fit its parent before it can be used, even to skip a field.
struct LeftIn(u64);
impl LeftIn {
    fn take(&mut self, n: u64) -> io::Result<Self> {
        self.0 = self.0.checked_sub(n).ok_or_else(bad)?;
        Ok(Self(n))
    }
    fn piece(&mut self, input: &mut impl Read) -> io::Result<([u8; 4], Self)> {
        self.take(12)?;
        Ok((array(input)?, self.take(u64::from_le_bytes(array(input)?))?))
    }
    fn skip(self, input: &mut impl Read) -> io::Result<()> {
        if io::copy(&mut input.take(self.0), &mut io::sink())? != self.0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        Ok(())
    }
}
fn array<const N: usize>(input: &mut impl Read) -> io::Result<[u8; N]> {
    let mut b = [0; N];
    input.read_exact(&mut b)?;
    Ok(b)
}

/// Hash fields as they are read, including ones from a later version.
struct Fields<'a> {
    input: &'a mut BufReader<File>,
    hash: Sha256,
}
impl Read for Fields<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.input.read(b)?;
        self.hash.update(&b[..n]);
        Ok(n)
    }
}

impl HistoryFile {
    pub fn open(path: &Path) -> Result<Self, Flaw> {
        // Opening a named pipe must not wait for another process.
        let file =
            File::options().read(true).custom_flags(libc::O_NONBLOCK).open(path).map_err(|_| Flaw::Unreadable)?;
        let meta = file.metadata().map_err(|_| Flaw::Unreadable)?;
        if !meta.is_file() {
            return Err(Flaw::Unreadable);
        }
        let mut input = BufReader::new(file);
        let why = |e: io::Error| if e.kind() == ErrorKind::UnexpectedEof { Flaw::Damaged } else { Flaw::Unreadable };
        if &array(&mut input).map_err(why)? != MAGIC {
            return Err(Flaw::Other);
        }
        match u32::from_le_bytes(array(&mut input).map_err(why)?) {
            VERSION => Ok(Self { input, bytes: meta.len() }),
            0 => Err(Flaw::Damaged),
            _ => Err(Flaw::Newer),
        }
    }
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
    pub fn read(
        &mut self,
        now: i64,
        known: fn(&[u8]) -> bool,
        mut give: impl FnMut(Next) -> bool,
    ) -> (Left, io::Result<bool>) {
        let mut left = Left::default();
        let mut read = || {
            let mut file = LeftIn(self.bytes.saturating_sub(20));
            let (mut count, mut good, mut latest) = (0, true, now.max(1));
            loop {
                let (tag, mut size) = file.piece(&mut self.input)?;
                match &tag {
                    b"end " => return Ok(good && size.0 == 8 && u64::from_le_bytes(array(&mut self.input)?) == count),
                    b"clip" => {
                        count += 1;
                        if count > CLIPS {
                            return Ok(false);
                        }
                        if !(32..=RECORD).contains(&size.0) {
                            good = false;
                            size.skip(&mut self.input)?;
                            continue;
                        }
                        if !give(Next::Soon(size.0 as usize)) {
                            return Ok(false);
                        }
                        size.take(32)?;
                        let mut fields = Fields { input: &mut self.input, hash: Sha256::new() };
                        let mut part = (&mut fields).take(size.0);
                        let clip = parse(&mut part, &mut size, now.max(1), known);
                        LeftIn(part.limit()).skip(&mut part)?;
                        let sum = fields.hash.finalize();
                        let expected = array::<32>(&mut self.input)?;
                        match clip {
                            Err(e) if e.kind() != ErrorKind::InvalidData => return Err(e),
                            _ if sum[..] != expected => good = false,
                            Err(_) => good = false,
                            Ok(None) => left.private += 1,
                            Ok(Some(mut f)) => {
                                if !f.pinned {
                                    f.last_at = f.last_at.min(latest);
                                    f.first_at = f.first_at.min(f.last_at);
                                    latest = (f.last_at - 1).max(1);
                                }
                                if !give(Next::Clip(f)) {
                                    return Ok(false);
                                }
                            }
                        }
                    }
                    _ => size.skip(&mut self.input)?,
                }
            }
        };
        let result = match read() {
            Err(e) if matches!(e.kind(), ErrorKind::UnexpectedEof | ErrorKind::InvalidData) => Ok(false),
            r => r,
        };
        (left, result)
    }
}

fn parse(
    input: &mut impl Read,
    remaining: &mut LeftIn,
    now: i64,
    known: fn(&[u8]) -> bool,
) -> io::Result<Option<Box<Found>>> {
    let mut capture = Capture::default();
    let (mut name, mut time, mut pinned, mut private) = (None, None, false, false);
    let mut seen = HashSet::new();
    let (mut last, mut types, mut count, mut bytes) = (None, HashSet::new(), 0, LeftIn(MAX_BYTES as u64));
    let mut item = 0;
    while remaining.0 != 0 {
        let (tag, mut field) = remaining.piece(input)?;
        if &tag != b"data"
            && matches!(&tag, b"time" | b"pin " | b"name" | b"appi" | b"appn" | b"page")
            && !seen.insert(tag)
        {
            return Err(bad());
        }
        match &tag {
            b"time" if field.0 == 24 => {
                let mut next = || array(input).map(i64::from_le_bytes);
                time = Some((next()?, next()?, next()?));
            }
            b"pin " if field.0 == 0 => pinned = true,
            b"time" | b"pin " => return Err(bad()),
            b"name" | b"appi" | b"appn" | b"page" => {
                let page = &tag == b"page";
                let limit = if page || &tag == b"name" { NAME_OR_PAGE } else { SHORT };
                if field.0 > limit {
                    private |= page;
                    field.skip(input)?;
                    continue;
                }
                let mut data = vec![0; field.0 as usize];
                input.read_exact(&mut data)?;
                if page && (data.is_empty() || keeps_passwords(&data)) {
                    private = true;
                    continue;
                }
                let value = String::from_utf8(data).map_err(|_| bad())?;
                match &tag {
                    b"name" => name = Some(value),
                    b"appi" => capture.app_id = Some(value),
                    b"appn" => capture.app_name = Some(value),
                    _ if is_web(&value) => capture.source_url = Some(value),
                    _ => {}
                }
            }
            b"data" => {
                count += 1;
                if count > REPS {
                    return Err(bad());
                }
                field.take(8)?;
                let index = u32::from_le_bytes(array(input)?);
                if last != Some(index) {
                    if last.is_some() {
                        item += 1;
                    }
                    last = Some(index);
                    types.clear();
                }
                let n = u64::from(u32::from_le_bytes(array(input)?));
                field.take(n)?;
                if n > SHORT {
                    return Err(bad());
                }
                let mut t = vec![0; n as usize];
                input.read_exact(&mut t)?;
                let uti = String::from_utf8(t).map_err(|_| bad())?;
                private |= uti::PRIVATE.contains(&uti.as_str()) || uti == uti::CHROMIUM_SOURCE;
                if !types.insert(uti.clone()) {
                    return Err(bad());
                }
                bytes.take(field.0)?;
                if private || !uti::STORED.contains(&uti.as_str()) {
                    field.skip(input)?;
                    continue;
                }
                if uti == uti::FILE_URL && field.0 > NAME_OR_PAGE {
                    return Err(bad());
                }
                let mut data = vec![0; field.0 as usize];
                input.read_exact(&mut data)?;
                if !is_image(&uti) || known(&data) {
                    capture.reps.push(Representation { item, uti, data });
                }
            }
            _ => field.skip(input)?,
        }
    }
    if private {
        return Ok(None);
    }
    if capture.reps.iter().any(invalid_file) {
        return Err(bad());
    }
    let (first, last, copies) = time.ok_or_else(bad)?;
    let last_at = last.clamp(1, now);
    let (capture, kind) = capture.normalize().ok_or_else(bad)?;
    Ok(Some(Box::new(Found {
        capture,
        kind,
        thumb: None,
        first_at: first.clamp(1, last_at),
        last_at,
        copies: copies.clamp(1, i32::MAX.into()),
        pinned,
        name,
    })))
}

/// Local file URLs, including Finder's file:///.file/id=... references.
fn invalid_file(r: &Representation) -> bool {
    if r.uti != uti::FILE_URL {
        return false;
    }
    let Ok(s) = std::str::from_utf8(&r.data) else { return true };
    let Some((scheme, rest)) = s.split_once("://") else { return true };
    let Some((host, _)) = rest.split_once('/') else { return true };
    s.len() > NAME_OR_PAGE as usize
        || !scheme.eq_ignore_ascii_case("file")
        || !(host.is_empty() || host.eq_ignore_ascii_case("localhost"))
        || s.chars().any(char::is_control)
        || s.contains("%00")
}

//! Portable histories are read as untrusted input, including those made by Copylatch.
use copylatch_core::{
    Capture, Query, Representation, Store,
    classify::is_web,
    history_file::{Exported, Flaw, HistoryFile},
    maccy::{Found, Left, Next, Ready},
    secrets, uti,
};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File},
    path::PathBuf,
};

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("copylatch-file-{}-{name}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn file(&self) -> PathBuf {
        self.0.join("file")
    }
    fn read(&self, bytes: &[u8]) -> (Vec<Found>, Left, bool) {
        fs::write(self.file(), bytes).unwrap();
        let mut clips = vec![];
        let Ok(mut reader) = HistoryFile::open(&self.file()) else { return (clips, Left::default(), false) };
        let (left, result) = reader.read(
            1_000_000,
            |b| b.starts_with(b"png"),
            |next| {
                match next {
                    Next::Soon(n) => assert!(n <= 116_000_000),
                    Next::Clip(c) => clips.push(*c),
                }
                true
            },
        );
        (clips, left, result.unwrap())
    }
    fn export(&self, s: &Store, not: &HashSet<i64>) -> (Vec<u8>, Exported) {
        let result = s.export(not, File::create(self.file()).unwrap(), || true, drop).unwrap().unwrap();
        (fs::read(self.file()).unwrap(), result)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn rep(item: u32, uti: &str, data: &str) -> Representation {
    Representation { item, uti: uti.into(), data: data.into() }
}
fn add(s: &mut Store, reps: Vec<Representation>, at: i64) -> i64 {
    let (c, k) = Capture {
        reps,
        app_name: Some("Gone".into()),
        app_id: Some("com.example.gone".into()),
        source_url: Some("https://example.org".into()),
    }
    .normalize()
    .unwrap();
    s.insert(&c, k, None, at).unwrap().id
}
fn ids(s: &Store) -> Vec<i64> {
    s.rows(&Query::default(), None).unwrap().into_iter().map(|r| r.id).collect()
}

#[test]
fn there_and_back() {
    let dir = Folder::new("roundtrip");
    let mut s = Store::in_memory().unwrap();
    let a = add(&mut s, vec![rep(0, uti::TEXT, "one"), rep(0, uti::HTML, "<b>one</b>"), rep(0, uti::RTF, "rtf")], 10);
    let b = add(&mut s, vec![rep(0, uti::PNG, "png")], 20);
    let c = add(&mut s, vec![rep(0, uti::FILE_URL, "file:///one"), rep(1, uti::FILE_URL, "file:///two")], 30);
    add(&mut s, vec![rep(0, uti::TEXT, "https://example.org")], 40);
    s.set_name(a, &"😀 ".repeat(201)).unwrap();
    assert_eq!(s.clip(a).unwrap().unwrap().name.unwrap().len(), 1002);
    s.set_name(c, "Files").unwrap();
    s.pin_all(&[b, a], true).unwrap();
    for i in 0..110 {
        add(&mut s, vec![rep(0, uti::TEXT, &format!("text {i}"))], 1000);
    }
    let (bytes, n) = dir.export(&s, &HashSet::new());
    assert_eq!(n, Exported { clips: 114, missing: 0 });
    let (all, left, ok) = dir.read(&bytes);
    assert!(ok && left == Left::default());
    let ready: Vec<Ready> = all.into_iter().map(Into::into).collect();
    let mut dest = Store::in_memory().unwrap();
    for step in ready.chunks(100) {
        dest.import(step, None).unwrap();
    }
    assert_eq!(dest.import(&ready, None).unwrap(), (0, 0));
    assert_eq!(ids(&dest).len(), 114);
    for (from, to) in ids(&s).into_iter().zip(ids(&dest)) {
        let mut orig = s.clip(from).unwrap().unwrap();
        let actual = dest.clip(to).unwrap().unwrap();
        orig.id = to;
        if orig.last_at == 1000 {
            assert!(actual.last_at <= 1000);
            orig.last_at = actual.last_at;
            orig.first_at = actual.last_at;
        }
        assert_eq!(orig, actual);
        assert_eq!(s.representations(from).unwrap(), dest.representations(to).unwrap());
    }
    let id = ids(&dest)[113];
    for (name, expected) in [("", "Files"), ("Here", "Here")] {
        dest.set_name(id, name).unwrap();
        dest.import(&ready, None).unwrap();
        assert_eq!(dest.clip(id).unwrap().unwrap().name.as_deref(), Some(expected));
    }
}

#[test]
fn excluded_or_damaged() {
    let dir = Folder::new("excluded");
    let path = dir.0.join("history.sqlite");
    let mut s = Store::open(&path).unwrap();
    let key = "ghp_00000001aB3dE5fG7hJ9kL1mN2pQ4rS6tU8v";
    let (c, k) =
        Capture { reps: vec![rep(0, uti::TEXT, key)], app_name: Some("PrivateApp".into()), ..Default::default() }
            .normalize()
            .unwrap();
    s.insert_hidden(&c, k, &secrets::find(key).unwrap(), 11, 11, &[]).unwrap();
    drop(s);
    let mut s = Store::open(&path).unwrap();
    let deleted = add(&mut s, vec![rep(0, uti::TEXT, "deleted")], 20);
    add(&mut s, vec![rep(0, uti::TEXT, "first"), rep(0, uti::TEXT, "second")], 25);
    let broken = add(&mut s, vec![rep(0, uti::TEXT, "broken")], 30);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute("UPDATE reps SET data=CAST('broKen' AS BLOB) WHERE clip=?1", [broken])
        .unwrap();
    let gone = add(&mut s, vec![rep(0, uti::TEXT, &"X".repeat(9_000_000))], 40);
    assert_eq!(s.erase_some(&[gone]).unwrap(), 0);
    add(&mut s, vec![rep(0, uti::TEXT, "kept")], 50);
    let (bytes, n) = dir.export(&s, &HashSet::from([deleted]));
    assert_eq!(n, Exported { clips: 1, missing: 2 });
    assert!(dir.read(&bytes).2);
    for absent in [key, "PrivateApp", "deleted", "broKen", "XXXXX"] {
        assert!(!bytes.windows(absent.len()).any(|w| w == absent.as_bytes()));
    }
    s.start_clearing().unwrap();
    let (bytes, n) = dir.export(&s, &HashSet::new());
    assert_eq!(n, Exported { clips: 0, missing: 0 });
    assert!(dir.read(&bytes).2);
}

fn piece(tag: &[u8; 4], b: &[u8]) -> Vec<u8> {
    [tag.as_slice(), &(b.len() as u64).to_le_bytes(), b].concat()
}
fn data(i: u32, t: &str, b: &[u8]) -> Vec<u8> {
    piece(b"data", &[i.to_le_bytes().as_slice(), &(t.len() as u32).to_le_bytes(), t.as_bytes(), b].concat())
}
fn record(fields: &[u8]) -> Vec<u8> {
    let time = [2_000_000_i64, 1_000_001, i64::MAX].map(i64::to_le_bytes).concat();
    let mut body = [piece(b"time", &time), fields.to_vec()].concat();
    body.extend(Sha256::digest(&body));
    piece(b"clip", &body)
}
fn file(clip: Vec<u8>) -> Vec<u8> {
    [b"Copylatch clips\n\x01\0\0\0".to_vec(), clip, piece(b"end ", &1_u64.to_le_bytes())].concat()
}

#[test]
fn every_cut_and_one_changed_byte() {
    let dir = Folder::new("cuts");
    let bytes = include_bytes!("history-v1.copylatch");
    let (clips, _, ok) = dir.read(bytes);
    assert!(ok && clips.len() == 1 && clips[0].capture.text().unwrap() == "hello");
    for i in 0..bytes.len() {
        let mut other = bytes.to_vec();
        other[i] ^= 1;
        for variant in [&bytes[..i], &other] {
            let (got, _, good) = dir.read(variant);
            assert!(!good && (got.is_empty() || got == clips), "{i}");
        }
    }
    fs::write(dir.file(), b"Copylatch clips\n\x02\0\0\0").unwrap();
    assert!(matches!(HistoryFile::open(&dir.file()), Err(Flaw::Newer)));
}

#[test]
fn hostile_fields_with_right_sums() {
    let dir = Folder::new("fields");
    let text = data(u32::MAX, uti::TEXT, b"one");
    let bogus = [b"data".as_slice(), &u64::MAX.to_le_bytes()].concat();
    for other in [
        piece(b"data", &[0; 7]),
        piece(b"data", &[0xff; 8]),
        bogus,
        text.clone(),
        piece(b"time", &[1; 24]),
        piece(b"pin ", &[0]),
    ] {
        let (got, _, ok) = dir.read(&file(record(&[text.clone(), other].concat())));
        assert!(!ok && got.is_empty());
    }
    for broken in [piece(b"clip", &[0; 31]), [b"clip".as_slice(), &u64::MAX.to_le_bytes()].concat()] {
        assert!(!dir.read(&file(broken)).2);
    }
    for t in uti::PRIVATE.into_iter().chain([uti::CHROMIUM_SOURCE]) {
        let (got, left, ok) = dir.read(&file(record(&[text.clone(), piece(b"pin ", &[]), data(7, t, &[])].concat())));
        assert!(ok && got.is_empty() && left.private == 1);
    }
    for page in [b"".as_slice(), b"chrome-extension://aeblfdkhhhdcdjpifhhbdiojplfjncoa/"] {
        let private = record(&[text.clone(), piece(b"pin ", &[]), piece(b"page", page)].concat());
        let (got, left, ok) = dir.read(&file(private));
        assert!(ok && got.is_empty() && left.private == 1);
    }
    let mut broken = record(&text);
    *broken.last_mut().unwrap() ^= 1;
    let mut two = file([broken, piece(b"more", b"ignored"), record(&text)].concat());
    let last = two.len() - 8;
    two[last] = 2;
    let (got, _, ok) = dir.read(&two);
    assert!(!ok && got.len() == 1 && got[0].capture.text().unwrap() == "one");
    let fields = [
        text,
        piece(b"name", &vec![b'a'; 1_000_000]),
        piece(b"page", b"file:///tmp"),
        piece(b"more", b"ignored"),
        data(0, uti::TEXT, b"two"),
        data(0, uti::PNG, b"wrong"),
    ]
    .concat();
    let (got, _, ok) = dir.read(&file(record(&fields)));
    assert!(ok);
    let c = &got[0];
    assert_eq!((c.first_at, c.last_at, c.copies), (1_000_000, 1_000_000, i64::from(i32::MAX)));
    assert!(c.name.is_none() && c.capture.source_url.is_none());
    assert_eq!(c.capture.reps, [rep(0, uti::TEXT, "one"), rep(1, uti::TEXT, "two")]);
    let many: Vec<u8> = (0..20001).flat_map(|i| data(i, uti::TEXT, b"x")).collect();
    assert!(!dir.read(&file(record(&many))).2);
    assert!(!is_web("mailto://x") && !is_web("file:///x") && is_web("HTTPS://example.org"));
}

#[test]
fn a_new_pin_makes_room_in_the_same_step() {
    let dir = Folder::new("room");
    let mut source = Store::in_memory().unwrap();
    let big = rep(0, uti::TEXT, &"a".repeat(100_000));
    let id = add(&mut source, vec![big.clone()], 123);
    source.set_pinned(id, true).unwrap();
    add(&mut source, vec![rep(0, uti::TEXT, "small")], 234);
    let all: Vec<Ready> = dir.read(&dir.export(&source, &HashSet::new()).0).0.into_iter().map(Into::into).collect();
    for size in [1, 2] {
        let mut s = Store::in_memory().unwrap();
        add(&mut s, vec![big.clone()], 345);
        for step in all.chunks(size) {
            assert_eq!(s.import(step, Some(100_000)).unwrap().1, 0);
        }
        assert_eq!(ids(&s).len(), 2);
    }
}

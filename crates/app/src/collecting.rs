//! Copies made since the command, in pasteboard order even if a picture
//! reaches the history after the text copied next.
use std::collections::HashSet;

pub struct Collecting {
    pub from: isize,
    used: i64,
    clips: Vec<(isize, i64)>,
}

impl Collecting {
    pub fn new(from: isize, used: i64) -> Self {
        Self { from, used, clips: Vec::new() }
    }

    pub fn join(&mut self, count: isize, id: i64, now: i64) {
        if count > self.from
            && let Err(i) = self.clips.binary_search_by_key(&count, |&(n, _)| n)
        {
            self.clips.insert(i, (count, id));
            self.used = now;
        }
    }

    pub fn clear(&mut self, from: isize) {
        self.from = from;
        self.clips.clear();
    }

    pub fn forget(&mut self, ids: &[i64]) {
        self.clips.retain(|(_, id)| !ids.contains(id));
    }

    pub fn waiting(&self) -> bool {
        !self.clips.is_empty()
    }

    pub fn ids<'a>(&'a self, deleted: &'a HashSet<i64>) -> impl Iterator<Item = i64> + 'a {
        self.clips.iter().map(|&(_, id)| id).filter(|id| !deleted.contains(id))
    }

    pub fn expired(&self, now: i64) -> bool {
        now - self.used >= 3_600_000
    }
}

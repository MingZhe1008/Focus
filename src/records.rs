//! Packed directory records. Filenames and optional pinyin share one UTF-8
//! buffer per directory. Borrowed rows never outlive their immutable bucket.
use crate::{
    cache::KINDS,
    index::{Bucket, Item, Shared},
    storage::{Builder, Mapping, Span},
};
use std::sync::Arc;

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct Record {
    size: u64,
    time: u64,
    low: u32,
    len: u16,
    high: u8,
    kind: u8,
}
const _: () = assert!(std::mem::size_of::<Record>() == 24);
// SAFETY: repr(C), consecutive integers, no padding, no pointers.
unsafe impl crate::storage::Plain for Record {}
impl Record {
    fn start(&self) -> usize {
        self.low as usize | ((self.high as usize) << 32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemRef<'a> {
    pub name: &'a str,
    pub folder: bool,
    pub size: u64,
    pub time: u64,
    pub kind: &'static str,
    pub phonetic: Option<&'a str>,
}
impl ItemRef<'_> {
    pub fn ext(&self) -> &str {
        self.name.rsplit_once('.').map(|p| p.1).unwrap_or("")
    }
}

enum Data {
    Local(Vec<Record>, String),
    Shared(Mapping, Span<Record>, Span<u8>),
}
pub struct Items(Data);
impl Default for Items {
    fn default() -> Self {
        Self::with_capacity(0)
    }
}
impl Items {
    pub fn with_capacity(n: usize) -> Self {
        Self(Data::Local(Vec::with_capacity(n), String::new()))
    }
    pub(crate) fn compact(&mut self) {
        if let Data::Local(rows, text) = &mut self.0 {
            rows.shrink_to_fit();
            text.shrink_to_fit();
        }
    }
    pub fn push(&mut self, f: Item) {
        self.append(
            &f.name,
            f.phonetic.as_deref().unwrap_or(""),
            f.kind,
            f.size,
            f.time,
        );
    }
    pub(crate) fn append(&mut self, name: &str, phonetic: &str, kind: &str, size: u64, time: u64) {
        let Data::Local(rows, text) = &mut self.0 else {
            panic!("immutable directory")
        };
        let start = text.len();
        // 40-bit byte position per directory. Windows component lengths
        // and cache/EFU input limits are below u16::MAX.
        assert!(start < (1usize << 40) && name.len() <= u16::MAX as usize);
        let kind = KINDS.iter().position(|k| *k == kind).expect("file kind") as u8;
        rows.push(Record {
            size,
            time,
            low: start as u32,
            high: (start >> 32) as u8,
            len: name.len() as u16,
            kind,
        });
        text.push_str(name);
        text.push_str(phonetic);
    }
    #[inline]
    fn parts(&self) -> (&[Record], &str) {
        match &self.0 {
            Data::Local(rows, text) => (rows, text),
            // SAFETY: text is copied from the exact String above into a
            // private immutable mapping. It never comes from an untrusted file.
            Data::Shared(m, r, t) => (m.get(*r), unsafe {
                std::str::from_utf8_unchecked(m.get(*t))
            }),
        }
    }
    pub fn len(&self) -> usize {
        self.parts().0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    #[inline]
    pub fn get(&self, i: usize) -> ItemRef<'_> {
        let (rows, text) = self.parts();
        let row = &rows[i];
        let start = row.start();
        let mid = start + row.len as usize;
        let end = rows.get(i + 1).map_or(text.len(), Record::start);
        let kind = KINDS[row.kind as usize];
        ItemRef {
            name: &text[start..mid],
            folder: kind == "folder",
            size: row.size,
            time: row.time,
            kind,
            phonetic: if mid < end {
                Some(&text[mid..end])
            } else {
                None
            },
        }
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = ItemRef<'_>> {
        (0..self.len()).map(move |i| self.get(i))
    }
}
impl PartialEq for Items {
    fn eq(&self, other: &Self) -> bool {
        self.parts() == other.parts()
    }
}
impl FromIterator<Item> for Items {
    fn from_iter<I: IntoIterator<Item = Item>>(iter: I) -> Self {
        let it = iter.into_iter();
        let mut out = Self::with_capacity(it.size_hint().0);
        for item in it {
            out.push(item)
        }
        out
    }
}
impl From<Vec<Item>> for Items {
    fn from(v: Vec<Item>) -> Self {
        v.into_iter().collect()
    }
}

/// Reuse unchanged regions across generations. Only swap a live directory
/// if the watcher hasn't replaced it during serialization. No I/O under lock.
fn freeze(db: Option<&Shared>, dirs: &mut [Arc<Bucket>]) {
    let mut builder = Builder::default();
    let mut spans = Vec::new();
    for (i, b) in dirs.iter().enumerate() {
        if let Data::Local(rows, text) = &b.items.0 {
            if !rows.is_empty() {
                spans.push((i, builder.push(rows), builder.push(text.as_bytes())));
            }
        }
    }
    let Some(mapping) = builder.finish() else {
        return;
    };
    for group in spans.chunks(512) {
        let mut state = db.map(|db| db.write().unwrap());
        for &(i, rows, text) in group {
            let old = &mut dirs[i];
            let items = Items(Data::Shared(mapping.clone(), rows, text));
            if let Some(unique) = Arc::get_mut(old) {
                unique.items = items;
                continue;
            }
            let fresh = Arc::new(Bucket {
                stamp: old.stamp,
                path: old.path.clone(),
                items,
            });
            if let Some(current) = state.as_mut().and_then(|s| s.dirs.get_mut(&old.path)) {
                if Arc::ptr_eq(current, old) {
                    *current = fresh.clone();
                }
            }
            *old = fresh;
        }
    }
}
pub(crate) fn freeze_catalog(db: &Shared, dirs: &mut [Arc<Bucket>]) {
    freeze(Some(db), dirs)
}
pub(crate) fn freeze_loaded(dirs: &mut [Arc<Bucket>]) {
    freeze(None, dirs)
}

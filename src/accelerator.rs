//! A read-only, sorted filename index. IDs refer to positions in the caller's
//! ordered snapshot, so a short query can return its count and first page
//! without touching the source filenames or sorting a list of matching IDs.
//!
//! The direct table covers ASCII grams only. A non-ASCII scalar occupies one
//! sparse slot; we never allocate a table of all possible Unicode pairs.
use crate::index::Bucket;
use std::{collections::HashMap, mem::size_of, sync::Arc, thread};

// Printable ASCII folded to lowercase, with consecutive groups of 1, 2 and
// 3 characters. The extra dot-prefixed group indexes any ".xyz" substring,
// including occurrences in the middle of a name, not just the extension.
const A: u32 = 95 - 26;
const TRI: u32 = A + A * A;
const DOT: u32 = TRI + A * A * A;
const UNICODE: u32 = DOT + A * A * A;

#[inline(always)]
fn symbol(c: u8) -> u32 {
    let b = c.to_ascii_lowercase();
    u32::from(b - b' ') - if b > b'Z' { 26 } else { 0 }
}

/// Caller handles query syntax. Use the general Unicode regex matcher for
/// terms that need case-folding beyond plain ASCII. In a Unicode pattern
/// regex also folds ASCII 'k' and 's' to Kelvin sign and long S.
pub fn supports(s: &str) -> bool {
    !s.chars().any(|c| {
        c.is_control()
            || (!c.is_ascii() && (!c.to_uppercase().eq([c]) || !c.to_lowercase().eq([c])))
    }) && (s.is_ascii() || !s.contains(['k', 'K', 's', 'S']))
}

#[inline]
fn grams<const PHONETIC: bool>(s: &str, mut visit: impl FnMut(u32, usize)) {
    let (mut older, mut prev, mut n) = (0u32, 0u32, 0usize);
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if !(b' '..=b'~').contains(&byte) || (PHONETIC && !byte.is_ascii_alphabetic()) {
            n = 0;
            if byte >= 128 {
                let c = s[i..].chars().next().unwrap();
                if !PHONETIC {
                    visit(UNICODE + c as u32, i)
                }
                i += c.len_utf8();
            } else {
                i += 1
            }
            continue;
        }
        let cur = symbol(byte);
        if !PHONETIC {
            visit(cur, i)
        }
        if n >= 1 {
            visit(A + prev * A + cur, i)
        }
        if n >= 2 {
            let triple = (older * A + prev) * A + cur;
            visit(TRI + triple, i);
            if !PHONETIC && n >= 3 && bytes[i - 3] == b'.' {
                visit(DOT + triple, i)
            }
        }
        n += 1;
        older = prev;
        prev = cur;
        i += 1;
    }
}

enum Encoding {
    Deltas(Vec<u8>),
    Bits(Vec<u64>),
}
/// A certificate shared by every occurrence list: the common bytes on
/// either side of one witness gram in every posted filename. A query found
/// in this intersection is guaranteed to match *every* ID in the list.
/// This is independent of query history and built entirely from filenames.
#[derive(Default)]
struct Context {
    anchor: usize,
    left: u8,
    right: u8,
}
impl Context {
    #[inline]
    fn observe(
        &mut self,
        names: &str,
        begin: usize,
        at: usize,
        first: bool,
        mandatory_left: usize,
    ) {
        let new_anchor = begin + at;
        let mut left = at.min(24);
        let mut right = (names.len() - new_anchor).min(24);
        if !first {
            if self.left as usize == mandatory_left && self.right == 1 {
                return;
            }
            left = left.min(self.left as usize);
            right = right.min(self.right as usize);
            let bytes = names.as_bytes();
            let old = self.anchor;
            let mut l = mandatory_left;
            while l < left && bytes[old - 1 - l] == bytes[new_anchor - 1 - l] {
                l += 1
            }
            left = l;
            let mut r = 1;
            while r < right && bytes[old + r] == bytes[new_anchor + r] {
                r += 1
            }
            right = r;
        }
        self.anchor = new_anchor;
        self.left = left as u8;
        self.right = right as u8;
    }
    fn covers(&self, names: &str, needle: &[u8]) -> bool {
        let p = self.anchor;
        names.as_bytes()[p - self.left as usize..p + self.right as usize]
            .windows(needle.len())
            .any(|s| s == needle)
    }
}
struct Posting {
    context: Context,
    last: u32,
    len: u32,
    data: Encoding,
}
impl Default for Posting {
    fn default() -> Self {
        Self {
            context: Context::default(),
            last: u32::MAX,
            len: 0,
            data: Encoding::Deltas(Vec::new()),
        }
    }
}
impl Posting {
    /// Omit duplicate grams from a single name. Switch to a bitmap only when
    /// it costs less than the increasing ID stream in this shard.
    #[inline]
    fn add(&mut self, id: u32, words: usize) {
        if self.last == id {
            return;
        }
        let mut gap = id.wrapping_sub(self.last);
        self.last = id;
        self.len += 1;
        match &mut self.data {
            Encoding::Bits(v) => v[id as usize / 64] |= 1 << (id % 64),
            Encoding::Deltas(v) => {
                while gap >= 128 {
                    v.push((gap as u8) | 128);
                    gap >>= 7;
                }
                v.push(gap as u8);
                if v.len() > words * 8 {
                    let mut bits = vec![0; words];
                    for x in self.ids() {
                        bits[x as usize / 64] |= 1 << (x % 64)
                    }
                    self.data = Encoding::Bits(bits)
                }
            }
        }
    }
    fn finish(&mut self) {
        if let Encoding::Deltas(v) = &mut self.data {
            if v.capacity() > v.len() + 32 {
                v.shrink_to_fit()
            }
        }
    }
    fn bytes(&self) -> usize {
        match &self.data {
            Encoding::Deltas(v) => v.capacity(),
            Encoding::Bits(v) => v.capacity() * 8,
        }
    }
    fn ids(&self) -> Ids<'_> {
        match &self.data {
            Encoding::Deltas(v) => Ids::Deltas(v, u32::MAX),
            Encoding::Bits(v) => Ids::Bits(v, 0, 0),
        }
    }
}
enum Ids<'a> {
    Deltas(&'a [u8], u32),
    Bits(&'a [u64], usize, u64),
}
impl Iterator for Ids<'_> {
    type Item = u32;
    #[inline]
    fn next(&mut self) -> Option<u32> {
        match self {
            Ids::Deltas(bytes, id) => {
                let (&head, tail) = bytes.split_first()?;
                *bytes = tail;
                let mut d = u32::from(head & 127);
                if head >= 128 {
                    let mut shift = 7;
                    loop {
                        let b = bytes[0];
                        *bytes = &bytes[1..];
                        d |= u32::from(b & 127) << shift;
                        if b < 128 {
                            break;
                        }
                        shift += 7;
                    }
                }
                *id = id.wrapping_add(d);
                Some(*id)
            }
            Ids::Bits(words, base, bits) => {
                while *bits == 0 {
                    let (&next, rest) = words.split_first()?;
                    *words = rest;
                    *bits = next;
                    *base += 64;
                }
                let id = (*base - 64) as u32 + bits.trailing_zeros();
                *bits &= *bits - 1;
                Some(id)
            }
        }
    }
}

#[derive(Default)]
struct Part {
    // 1-based list numbers; zero is the empty posting.
    direct: Vec<u32>,
    // Folded filenames in row order keep candidate verification contiguous.
    names: String,
    // Byte offsets can exceed 4 GiB even when all row IDs fit u32.
    offsets: Vec<usize>,
    sparse: HashMap<u32, u32>,
    postings: Vec<Posting>,
    phonetic: HashMap<u32, Posting>,
    start: u32,
}
type Row = (u32, u32);
impl Part {
    #[inline]
    fn slot(&self, key: u32) -> u32 {
        if key < self.direct.len() as u32 {
            self.direct[key as usize]
        } else {
            self.sparse.get(&key).copied().unwrap_or_default()
        }
    }
    fn build(dirs: &[Arc<Bucket>], order: &[Row], start: u32) -> Self {
        let words = order.len().div_ceil(64);
        let mut part = Self {
            start,
            names: String::with_capacity(order.len() * 24),
            offsets: Vec::with_capacity(order.len() + 1),
            direct: vec![
                0;
                if order.len() >= 5000 {
                    DOT as usize
                } else {
                    TRI as usize
                }
            ],
            postings: vec![Posting::default()],
            ..Self::default()
        };
        for (row, &(d, i)) in order.iter().enumerate() {
            let item = &dirs[d as usize].items[i as usize];
            let id = row as u32;
            let begin = part.names.len();
            part.offsets.push(begin);
            part.names.push_str(&item.name);
            part.names[begin..].make_ascii_lowercase();
            grams::<false>(&item.name, |key, at| {
                let slot = if key < part.direct.len() as u32 {
                    &mut part.direct[key as usize]
                } else {
                    part.sparse.entry(key).or_default()
                };
                if *slot == 0 {
                    *slot = part.postings.len() as u32;
                    part.postings.push(Posting::default())
                }
                let p = &mut part.postings[*slot as usize];
                if key >= TRI && p.last != id {
                    let width = if key >= UNICODE {
                        0
                    } else if key >= DOT {
                        3
                    } else {
                        2
                    };
                    p.context.observe(&part.names, begin, at, p.len == 0, width);
                }
                p.add(id, words);
            });
            if let Some(py) = &item.phonetic {
                grams::<true>(py, |key, _| {
                    // Alias-only postings remain disjoint from each name
                    // posting, making their summed count exact.
                    if part.postings[part.slot(key) as usize].last != id {
                        part.phonetic.entry(key).or_default().add(id, words)
                    }
                });
            }
        }
        for p in part.postings.iter_mut().chain(part.phonetic.values_mut()) {
            p.finish()
        }
        part.postings.shrink_to_fit();
        part.names.shrink_to_fit();
        part.offsets.push(part.names.len());
        part
    }
    fn memory_bytes(&self) -> usize {
        self.offsets.capacity() * size_of::<usize>()
            + self.names.capacity()
            + self.direct.capacity() * 4
            + self.postings.capacity() * size_of::<Posting>()
            + self.sparse.capacity() * (size_of::<(u32, u32)>() + 1)
            + self.phonetic.capacity() * (size_of::<(u32, Posting)>() + 1)
            + self
                .postings
                .iter()
                .chain(self.phonetic.values())
                .map(Posting::bytes)
                .sum::<usize>()
    }
}

#[derive(Default)]
pub struct Accelerator {
    parts: Vec<Part>,
    len: usize,
}

impl Accelerator {
    pub fn build(dirs: &[Arc<Bucket>], order: &[Row]) -> Self {
        assert!(order.len() < u32::MAX as usize);
        if order.is_empty() {
            return Self::default();
        }
        let parallelism = thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4);
        let jobs = order.len().div_ceil(400_000).min(parallelism);
        let chunk = order.len().div_ceil(jobs);
        let parts = if jobs == 1 {
            vec![Part::build(dirs, order, 0)]
        } else {
            thread::scope(|scope| {
                order
                    .chunks(chunk)
                    .enumerate()
                    .map(|(i, slice)| {
                        scope.spawn(move || Part::build(dirs, slice, (i * chunk) as u32))
                    })
                    .collect::<Vec<_>>()
                    .into_iter()
                    .map(|handle| handle.join().unwrap())
                    .collect()
            })
        };
        Self {
            parts,
            len: order.len(),
        }
    }
    // Approximate heap payload; excludes the catalog and row permutation
    // already owned by the caller, allocator metadata and thread stacks.
    pub fn memory_bytes(&self) -> usize {
        self.parts.iter().map(Part::memory_bytes).sum::<usize>()
            + self.parts.capacity() * size_of::<Part>()
    }
    pub fn search(
        &self,
        dirs: &[Arc<Bucket>],
        order: &[Row],
        text: &str,
        pinyin: bool,
    ) -> Vec<u32> {
        self.search_page(dirs, order, text, pinyin, 0, usize::MAX).1
    }
    pub fn search_page(
        &self,
        dirs: &[Arc<Bucket>],
        order: &[Row],
        text: &str,
        pinyin: bool,
        offset: usize,
        limit: usize,
    ) -> (usize, Vec<u32>) {
        debug_assert_eq!(order.len(), self.len);
        if text.is_empty() {
            let end = offset.saturating_add(limit).min(self.len);
            return (self.len, (offset.min(end) as u32..end as u32).collect());
        }
        let py = pinyin && text.len() >= 2 && text.bytes().all(|x| x.is_ascii_alphabetic());
        let folded = text.to_ascii_lowercase();
        let needle = folded.as_bytes();
        let finder = memchr::memmem::Finder::new(needle);
        let direct = (text.is_ascii()
            && (text.len() <= 3 || text.len() == 4 && text.starts_with('.')))
            || (!text.is_ascii() && text.chars().count() == 1);
        let mut result = Vec::new();
        let mut total = 0usize;
        let mut keys = Vec::with_capacity(text.len() * 3);
        grams::<false>(text, |k, _| keys.push(k));
        for shard in &self.parts {
            let mut best = usize::MAX;
            let mut certified = false;
            let mut lists = None;
            for &key in &keys {
                let primary = &shard.postings[shard.slot(key) as usize];
                let alias = if py && key >= A {
                    shard.phonetic.get(&key)
                } else {
                    None
                };
                if py && key < A {
                    continue;
                }
                let len = primary.len as usize + alias.map_or(0, |p| p.len as usize);
                if len <= best {
                    best = len;
                    lists = Some((primary, alias));
                    if len == 0 {
                        break;
                    }
                    if !direct
                        && alias.is_none()
                        && key >= TRI
                        && primary.context.covers(&shard.names, needle)
                    {
                        certified = true;
                        break;
                    }
                }
            }
            let Some((name, alias)) = lists else { continue };
            if best == 0 {
                continue;
            }
            let mut visit = |ids: &mut dyn Iterator<Item = u32>| {
                if direct || certified {
                    let skip = offset.saturating_sub(total).min(best);
                    let take = (best - skip).min(limit - result.len());
                    if take != 0 {
                        result.reserve(take);
                        result.extend(ids.skip(skip).take(take).map(|i| shard.start + i))
                    }
                    total += best;
                } else {
                    for local in ids {
                        let id = shard.start + local;
                        let k = local as usize;
                        let s = &shard.names[shard.offsets[k]..shard.offsets[k + 1]];
                        let alias_matches = || {
                            let (d, i) = order[id as usize];
                            dirs[d as usize].items[i as usize]
                                .phonetic
                                .as_ref()
                                .is_some_and(|p| {
                                    p.as_bytes()
                                        .windows(needle.len())
                                        .any(|w| w.eq_ignore_ascii_case(needle))
                                })
                        };
                        if finder.find(s.as_bytes()).is_some() || (py && alias_matches()) {
                            if total >= offset && result.len() < limit {
                                result.push(id)
                            }
                            total += 1
                        }
                    }
                }
            };
            if let Some(p) = alias {
                let mut a = name.ids().peekable();
                let mut b = p.ids().peekable();
                let mut merged = std::iter::from_fn(|| match (a.peek(), b.peek()) {
                    (Some(x), Some(y)) if x <= y => a.next(),
                    (Some(_), Some(_)) => b.next(),
                    (Some(_), None) => a.next(),
                    _ => b.next(),
                });
                visit(&mut merged)
            } else {
                visit(&mut name.ids())
            }
        }
        (total, result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Item;
    fn dataset(n: usize) -> (Vec<Arc<Bucket>>, Vec<Row>) {
        let names = [
            "A",
            "aAaA.EXT",
            "你好世界.txt",
            "app-📚.md",
            "Report.docx",
            "foobar",
            "foo_qux",
            "FOOBAR!.txt",
            "报告-年度.PDF",
            "baogao-报告.docx",
            "f00bar_",
            "项目记录",
            "a.......zzz",
            "a中a文字",
            ".DLLx",
            "a._b../v",
        ];
        let items = (0..n)
            .map(|i| {
                Item::new(
                    format!(
                        "{}-{:05}_{}",
                        names[i % names.len()],
                        (i * 79) % n,
                        names[(i * 13 + i / 4) % names.len()]
                    ),
                    false,
                    0,
                    0,
                )
            })
            .collect();
        let dirs = vec![Arc::new(Bucket {
            stamp: 0,
            path: "T:\\".into(),
            items,
        })];
        let order = (0..n as u32).rev().map(|i| (0, i)).collect();
        (dirs, order)
    }
    #[test]
    fn pages_are_exact_across_gram_lengths_and_boundaries() {
        let (dirs, order) = dataset(8193);
        let idx = Accelerator::build(&dirs, &order);
        for token in [
            "",
            "A",
            "aA",
            "AAA",
            "aaaa",
            "aaaaa",
            "foObar",
            "ooba",
            "foobar!",
            "foobar!_",
            "._b",
            "👍",
            "📚.m",
            "好",
            "你好",
            "中a",
            "中a文字",
            "a中a文",
            "项目",
            "报告",
            "报报",
            "你好世界",
            "docx",
            ".Dll",
            ".dllx",
            "x.docx",
            ".txt",
            "..",
            ".......",
            "........",
            "0000",
            "1234",
            "bg",
            "bao",
            "baogao",
            "nihaoshijie",
            "xmjl",
            "年度",
            "ND",
            "foo_qux",
            "b../v",
        ] {
            assert!(supports(token));
            for py in [false, true] {
                let folded = token.to_ascii_lowercase();
                let expected: Vec<_> = order
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &(d, f))| {
                        let item = &dirs[d as usize].items[f as usize];
                        let name_matches = item.name.to_ascii_lowercase().contains(&folded);
                        let py_matches = py
                            && token.len() >= 2
                            && token.bytes().all(|b| b.is_ascii_alphabetic())
                            && item
                                .phonetic
                                .as_ref()
                                .is_some_and(|s| s.to_ascii_lowercase().contains(&folded));
                        (name_matches || py_matches).then_some(i as u32)
                    })
                    .collect();
                assert_eq!(
                    idx.search(&dirs, &order, token, py),
                    expected,
                    "query {token:?}, pinyin {py}"
                );
                for (offset, n) in [(0, 0), (0, 160), (159, 321), (8190, 10), (9000, 200)] {
                    let (total, ids) = idx.search_page(&dirs, &order, token, py, offset, n);
                    assert_eq!(total, expected.len());
                    assert_eq!(ids, expected[offset.min(total)..(offset + n).min(total)]);
                }
            }
        }
    }
    #[test]
    fn compressed_sparse_ids_and_dense_bitsets() {
        let mut sparse = Posting::default();
        let ids = [0, 1, 128, 256, 16500, 16501, 3_000_000, 400_000_000];
        for id in ids {
            sparse.add(id, 400);
            sparse.add(id, 400)
        }
        assert_eq!(sparse.ids().collect::<Vec<_>>(), ids);
        let mut dense = Posting::default();
        let ids: Vec<u32> = (0..1100).filter(|i| i % 11 != 0).collect();
        for &id in &ids {
            dense.add(id, 18);
            dense.add(id, 18)
        }
        assert!(matches!(dense.data, Encoding::Bits(_)));
        assert_eq!(dense.ids().collect::<Vec<_>>(), ids);
    }
    #[test]
    fn multiple_part_offsets_and_case_fallback() {
        let (dirs, order) = dataset(901);
        let idx = Accelerator {
            len: order.len(),
            parts: order
                .chunks(161)
                .enumerate()
                .map(|(i, chunk)| Part::build(&dirs, chunk, (161 * i) as u32))
                .collect(),
        };
        let other = Accelerator::build(&dirs, &order);
        for term in [
            "a", "b", "baogao", "你", "foo", "📚", "FOOBAR", ".txt", "00", "__", "0000",
        ] {
            assert_eq!(
                idx.search_page(&dirs, &order, term, true, 40, 160),
                other.search_page(&dirs, &order, term, true, 40, 160)
            );
        }
        assert!(!supports("Straße"));
        assert!(!supports("Été"));
        assert!(!supports("ǅ"));
        assert!(!supports("中K"));
        assert!(!supports("\n"));
        assert!(Accelerator::build(&[], &[])
            .search(&[], &[], "a", false)
            .is_empty());
    }
}

impl Posting {
    fn save(&self, w: &mut crate::cache::Output) -> std::io::Result<()> {
        w.word(self.len)?;
        w.wide(self.context.anchor as u64)?;
        w.byte(self.context.left)?;
        w.byte(self.context.right)?;
        match &self.data {
            Encoding::Bits(v) => {
                w.byte(1)?;
                for &word in v {
                    w.wide(word)?;
                }
            }
            Encoding::Deltas(v) => {
                w.byte(0)?;
                w.count(v.len())?;
                w.bytes(v)?;
            }
        }
        Ok(())
    }
    fn load(r: &mut crate::cache::Input, n: usize, bytes: usize) -> std::io::Result<Self> {
        use crate::cache::check;
        let len = r.word()?;
        let anchor = r.wide()? as usize;
        let left = r.byte()?;
        let right = r.byte()?;
        check(
            len as usize <= n
                && anchor >= left as usize
                && anchor <= bytes
                && right as usize <= bytes - anchor,
        )?;
        let context = Context {
            anchor,
            left,
            right,
        };
        let words = n.div_ceil(64);
        let data = match r.byte()? {
            1 => {
                let mut bits = Vec::with_capacity(words.min(65536));
                let mut total = 0usize;
                for _ in 0..words {
                    let word = r.wide()?;
                    total += word.count_ones() as usize;
                    bits.push(word);
                }
                check(
                    total == len as usize
                        && (n % 64 == 0 || bits.last().copied().unwrap_or(0) >> (n % 64) == 0),
                )?;
                Encoding::Bits(bits)
            }
            0 => {
                let size = r.count(words * 8, 1)?;
                let data = r.bytes(size)?;
                // Verify the variable-length stream once before using its
                // fast indexing iterator on arbitrary subsequent queries.
                let (mut id, mut shift, mut count, mut delta) = (0u64, 0u32, 0u64, 0u64);
                for &b in &data {
                    delta |= u64::from(b & 127) << shift;
                    if b < 128 {
                        id += delta;
                        check(delta != 0 && id <= n as u64)?;
                        shift = 0;
                        delta = 0;
                        count += 1;
                    } else {
                        shift += 7;
                        check(shift <= 28)?;
                    }
                }
                check(shift == 0 && count == len as u64)?;
                Encoding::Deltas(data)
            }
            _ => return Err(std::io::ErrorKind::InvalidData.into()),
        };
        Ok(Self {
            context,
            last: u32::MAX,
            len,
            data,
        })
    }
}

impl Accelerator {
    pub(crate) fn save(&self, w: &mut crate::cache::Output) -> std::io::Result<()> {
        w.count(self.parts.len())?;
        for part in &self.parts {
            w.count(part.offsets.len() - 1)?;
            // Folded names and offsets are losslessly derived from the saved
            // row permutation; retaining a second copy on disk is unnecessary.
            w.wide(part.names.len() as u64)?;
            w.count(part.postings.len() - 1)?;
            for p in part.postings.iter().skip(1) {
                p.save(w)?;
            }
            for (key, &id) in part.direct.iter().enumerate() {
                if id != 0 {
                    w.word(key as u32)?;
                    w.word(id)?;
                }
            }
            for (&key, &id) in &part.sparse {
                w.word(key)?;
                w.word(id)?;
            }
            w.count(part.phonetic.len())?;
            for (&key, p) in &part.phonetic {
                w.word(key)?;
                p.save(w)?;
            }
        }
        Ok(())
    }
    pub(crate) fn load(
        r: &mut crate::cache::Input,
        dirs: &[Arc<Bucket>],
        order: &[Row],
    ) -> std::io::Result<Self> {
        use crate::cache::check;
        let mut first = 0;
        let mut parts = Vec::new();
        for _ in 0..r.count(4, 20)? {
            let n = r.count(order.len() - first, 0)?;
            check(n != 0)?;
            let expected = r.wide()? as usize;
            check(expected >= n && expected <= n.saturating_mul(4096))?;
            let mut part = Part {
                start: first as u32,
                names: String::with_capacity(expected.min(n.saturating_mul(80))),
                offsets: Vec::with_capacity(n + 1),
                direct: vec![
                    0;
                    if n >= 5000 {
                        DOT as usize
                    } else {
                        TRI as usize
                    }
                ],
                postings: vec![Posting::default()],
                ..Default::default()
            };
            for &(d, i) in &order[first..first + n] {
                let name = &dirs[d as usize].items[i as usize].name;
                let at = part.names.len();
                part.offsets.push(at);
                part.names.push_str(name);
                part.names[at..].make_ascii_lowercase();
            }
            check(part.names.len() == expected)?;
            part.offsets.push(expected);
            let count = r.count(UNICODE as usize + 0x110000, 23)?;
            for _ in 0..count {
                part.postings.push(Posting::load(r, n, expected)?);
            }
            part.postings.shrink_to_fit();
            for _ in 0..count {
                let key = r.word()?;
                let id = r.word()?;
                check(id != 0 && id as usize <= count && key < UNICODE + 0x110000)?;
                if let Some(slot) = part.direct.get_mut(key as usize) {
                    check(*slot == 0)?;
                    *slot = id;
                } else {
                    check(part.sparse.insert(key, id).is_none())?;
                }
            }
            for _ in 0..r.count(DOT as usize, 19)? {
                let key = r.word()?;
                check(
                    (A..DOT).contains(&key)
                        && part.phonetic.insert(key, Posting::load(r, n, 0)?).is_none(),
                )?;
            }
            first += n;
            parts.push(part);
        }
        check(first == order.len())?;
        Ok(Self { parts, len: first })
    }
}

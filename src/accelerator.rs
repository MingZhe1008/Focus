//! A read-only, sorted filename index. IDs refer to positions in the caller's
//! ordered snapshot, so a short query can return its count and first page
//! without touching the source filenames or sorting a list of matching IDs.
//!
//! The direct table covers ASCII grams only. A non-ASCII scalar occupies one
//! sparse slot; we never allocate a table of all possible Unicode pairs.
use crate::index::Bucket;
use crate::storage::{Array, Builder, Span};
use std::{borrow::Cow, collections::HashMap, mem::size_of, sync::Arc, thread};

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
    Deltas(Array<u8>),
    Bits(Array<u64>),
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
    // Short certificates stay with their posting. The existing anchor is
    // still persisted and handles longer witnesses without truncation.
    witness: [u8; 14],
}
impl Context {
    #[inline]
    fn observe(
        &mut self,
        names: &[u8],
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
            let bytes = names;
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
    fn seal(&mut self, names: &[u8]) {
        let width = self.left as usize + self.right as usize;
        if width > 0 && width <= self.witness.len() {
            let begin = self.anchor - self.left as usize;
            self.witness[..width].copy_from_slice(&names[begin..begin + width]);
        }
    }
    fn covers(&self, names: &Array<u8>, needle: &[u8]) -> bool {
        let width = self.left as usize + self.right as usize;
        if needle.len() > width {
            return false;
        }
        let bytes = if width <= self.witness.len() {
            &self.witness[..width]
        } else {
            let begin = self.anchor - self.left as usize;
            &names[begin..begin + width]
        };
        bytes.windows(needle.len()).any(|s| s == needle)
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
            data: Encoding::Deltas(Array::default()),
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
            Encoding::Bits(v) => v.as_mut_vec()[id as usize / 64] |= 1 << (id % 64),
            Encoding::Deltas(v) => {
                let v = v.as_mut_vec();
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
                    self.data = Encoding::Bits(Array::owned(bits))
                }
            }
        }
    }
    fn finish(&mut self) {
        if let Encoding::Deltas(v) = &mut self.data {
            if v.capacity() > v.len() + 32 {
                v.as_mut_vec().shrink_to_fit()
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

enum Offsets {
    Small(Array<u32>),
    Wide(Array<usize>),
}
impl Default for Offsets {
    fn default() -> Self {
        Self::Small(Array::default())
    }
}
impl Offsets {
    fn with_capacity(n: usize) -> Self {
        Self::Small(Array::owned(Vec::with_capacity(n)))
    }
    fn push(&mut self, at: usize) {
        match self {
            Self::Small(v) if at <= u32::MAX as usize => v.push(at as u32),
            Self::Small(v) => {
                let mut wide = Vec::with_capacity(v.capacity().max(v.len() + 1));
                wide.extend(v.iter().map(|&n| n as usize));
                wide.push(at);
                *self = Self::Wide(Array::owned(wide));
            }
            Self::Wide(v) => v.push(at),
        }
    }
    fn len(&self) -> usize {
        match self {
            Self::Small(v) => v.len(),
            Self::Wide(v) => v.len(),
        }
    }
    fn bytes(&self) -> usize {
        match self {
            Self::Small(v) => v.capacity() * size_of::<u32>(),
            Self::Wide(v) => v.capacity() * size_of::<usize>(),
        }
    }
    #[inline]
    fn range(&self, k: usize) -> std::ops::Range<usize> {
        match self {
            Self::Small(v) => v[k] as usize..v[k + 1] as usize,
            Self::Wide(v) => v[k]..v[k + 1],
        }
    }
}

#[derive(Default)]
struct Part {
    // 1-based list numbers; zero is the empty posting.
    direct: Vec<u32>,
    // Folded filenames in row order keep candidate verification contiguous.
    names: Array<u8>,
    // Usually four bytes per row. Very long names may produce a shard over 4 GiB.
    offsets: Offsets,
    sparse: HashMap<u32, u32>,
    postings: Vec<Posting>,
    phonetic: HashMap<u32, Posting>,
    // One bit per row avoids random catalog lookups for names without aliases.
    has_phonetic: Vec<u64>,
    start: u32,
    frozen: bool,
}
type Row = (u32, u32);
impl Part {
    // Publish only after the entire shard was mapped successfully. On a full
    // disk or denied mapping, every heap-backed array remains usable.
    fn freeze(&mut self) {
        if self.frozen {
            return;
        }
        self.frozen = true;
        enum Position {
            Deltas(Span<u8>),
            Bits(Span<u64>),
        }
        let mut builder = Builder::default();
        let names = builder.push(&self.names[..]);
        let (small, wide) = match &self.offsets {
            Offsets::Small(v) => (Some(builder.push(&v[..])), None),
            Offsets::Wide(v) => (None, Some(builder.push(&v[..]))),
        };
        let mut positions = Vec::with_capacity(self.postings.len() + self.phonetic.len());
        // Pair each range with the same posting without relying on HashMap
        // traversal order across two separate passes.
        for p in self.postings.iter_mut().chain(self.phonetic.values_mut()) {
            let range = match &p.data {
                Encoding::Deltas(v) => Position::Deltas(builder.push(&v[..])),
                Encoding::Bits(v) => Position::Bits(builder.push(&v[..])),
            };
            positions.push((p, range));
        }
        let Some(map) = builder.finish() else { return };
        self.names = Array::mapped(map.clone(), names);
        self.offsets = match (small, wide) {
            (Some(range), None) => Offsets::Small(Array::mapped(map.clone(), range)),
            (None, Some(range)) => Offsets::Wide(Array::mapped(map.clone(), range)),
            _ => unreachable!(),
        };
        for (posting, pos) in positions {
            posting.data = match pos {
                Position::Deltas(span) => Encoding::Deltas(Array::mapped(map.clone(), span)),
                Position::Bits(span) => Encoding::Bits(Array::mapped(map.clone(), span)),
            }
        }
    }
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
            has_phonetic: vec![0; words],
            names: Array::owned(Vec::with_capacity(order.len() * 24)),
            offsets: Offsets::with_capacity(order.len() + 1),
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
            let item = dirs[d as usize].items.get(i as usize);
            let id = row as u32;
            let begin = part.names.len();
            part.offsets.push(begin);
            part.names
                .as_mut_vec()
                .extend_from_slice(item.name.as_bytes());
            part.names.as_mut_vec()[begin..].make_ascii_lowercase();
            grams::<false>(item.name, |key, at| {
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
            if let Some(py) = item.phonetic {
                part.has_phonetic[row / 64] |= 1 << (row % 64);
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
            p.context.seal(&part.names);
            p.finish()
        }
        part.postings.shrink_to_fit();
        part.names.as_mut_vec().shrink_to_fit();
        part.offsets.push(part.names.len());
        part
    }
    fn memory_bytes(&self) -> usize {
        self.offsets.bytes()
            + self.names.capacity()
            + self.direct.capacity() * 4
            + self.has_phonetic.capacity() * 8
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

struct Needle<'a> {
    bytes: Cow<'a, [u8]>,
    pinyin: bool,
    direct: Option<u32>,
    keys: Vec<u32>,
}
impl<'a> Needle<'a> {
    fn new(text: &'a str, pinyin: bool) -> Self {
        let pinyin = pinyin && text.len() >= 2 && text.bytes().all(|c| c.is_ascii_alphabetic());
        let ascii = text.is_ascii();
        let direct = if ascii {
            text.len() <= 3 || text.len() == 4 && text.starts_with('.')
        } else {
            text.chars().nth(1).is_none()
        };
        let mut out = Self {
            bytes: Cow::Borrowed(text.as_bytes()),
            pinyin,
            direct: None,
            keys: Vec::new(),
        };
        if direct {
            // The last gram is the entire term. No allocations, no shard
            // scans of shorter prefixes, and no need to build a substring finder.
            grams::<false>(text, |key, _| out.direct = Some(key));
        } else {
            if text.bytes().any(|c| c.is_ascii_uppercase()) {
                out.bytes = Cow::Owned(text.as_bytes().to_ascii_lowercase());
            }
            out.keys.reserve(text.len());
            grams::<false>(text, |key, _| {
                // For contiguous printable ASCII every unigram and digram
                // is already implied by at least one indexed trigram.
                if key >= TRI || !ascii {
                    out.keys.push(key);
                }
            });
        }
        out
    }
    fn select<'a_>(&self, shard: &'a_ Part) -> Option<Selection<'a_>> {
        let mut selected: Option<Selection<'a_>> = None;
        let keys = if self.direct.is_some() {
            self.direct.as_slice()
        } else {
            &self.keys
        };
        for &key in keys {
            let primary = &shard.postings[shard.slot(key) as usize];
            let alias = if self.pinyin {
                shard.phonetic.get(&key)
            } else {
                None
            };
            let len = primary.len as usize + alias.map_or(0, |p| p.len as usize);
            if len == 0 {
                return None;
            }
            if let Some(choice) = &mut selected {
                if std::ptr::eq(primary, choice.primary) && alias.is_none() {
                    continue;
                }
                if len > choice.len {
                    if alias.is_none() && choice.secondary.is_none_or(|p| p.len > primary.len) {
                        choice.secondary = Some(primary);
                    }
                    continue;
                }
            }
            let exact = self.direct.is_some()
                || (alias.is_none()
                    && key >= TRI
                    && primary.context.covers(&shard.names, &self.bytes));
            let secondary = selected.and_then(|old| {
                if old.alias.is_none() {
                    Some(old.primary)
                } else {
                    old.secondary
                }
            });
            selected = Some(Selection {
                primary,
                alias,
                secondary,
                exact,
                len,
            });
            if exact {
                break;
            }
        }
        selected
    }
}

struct Selection<'a> {
    primary: &'a Posting,
    alias: Option<&'a Posting>,
    secondary: Option<&'a Posting>,
    exact: bool,
    len: usize,
}

// Amortized linear membership test for nondecreasing IDs. Bitmap postings
// have direct access, delta postings stream at most once per shard.
enum Membership<'a> {
    Bits(&'a [u64]),
    Sparse(std::iter::Peekable<Ids<'a>>),
}
impl<'a> Membership<'a> {
    fn new(list: &'a Posting) -> Self {
        match &list.data {
            Encoding::Bits(bits) => Self::Bits(bits),
            Encoding::Deltas(_) => Self::Sparse(list.ids().peekable()),
        }
    }
    #[inline]
    fn contains(&mut self, id: u32) -> bool {
        match self {
            Self::Bits(bits) => bits[id as usize / 64] & (1u64 << (id % 64)) != 0,
            Self::Sparse(ids) => {
                while ids.peek().is_some_and(|&i| i < id) {
                    ids.next();
                }
                ids.peek() == Some(&id)
            }
        }
    }
}

fn matches_name(
    shard: &Part,
    local: u32,
    dirs: &[Arc<Bucket>],
    order: &[Row],
    query: &Needle<'_>,
    finder: &memchr::memmem::Finder<'_>,
) -> bool {
    if finder
        .find(&shard.names[shard.offsets.range(local as usize)])
        .is_some()
    {
        return true;
    }
    if !query.pinyin || shard.has_phonetic[local as usize / 64] & (1u64 << (local % 64)) == 0 {
        return false;
    }
    let (d, i) = order[(shard.start + local) as usize];
    dirs[d as usize]
        .items
        .get(i as usize)
        .phonetic
        .is_some_and(|p| {
            p.as_bytes()
                .windows(query.bytes.len())
                .any(|w| w.eq_ignore_ascii_case(&query.bytes))
        })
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
        // Bound live build buffers independently of the number of query
        // shards. Retire each worker's vectors before starting the next pair.
        let lanes = if order.len() >= 2_000_000 { 2 } else { jobs };
        let mut parts = Vec::with_capacity(jobs);
        for batch in order.chunks(chunk * lanes) {
            let base = parts.len() * chunk;
            thread::scope(|scope| {
                let pending: Vec<_> = batch
                    .chunks(chunk)
                    .enumerate()
                    .map(|(i, slice)| {
                        scope.spawn(move || {
                            let mut part = Part::build(dirs, slice, (base + i * chunk) as u32);
                            part.freeze();
                            part
                        })
                    })
                    .collect();
                for job in pending {
                    parts.push(job.join().unwrap());
                }
            });
        }
        Self {
            parts,
            len: order.len(),
        }
    }
    // Approximate index payload, including mapped arrays; excludes the catalog and row permutation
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
    pub(crate) fn freeze(&mut self) {
        for part in &mut self.parts {
            part.freeze();
        }
    }
    /// Upper bound for choosing the smallest positive seed in a conjunction.
    pub(crate) fn estimate(&self, text: &str, pinyin: bool) -> usize {
        if text.is_empty() {
            return self.len;
        }
        let query = Needle::new(text, pinyin);
        self.parts
            .iter()
            .filter_map(|p| query.select(p))
            .map(|s| s.len)
            .sum()
    }
    /// Return a count only if the postings alone prove it on every shard.
    pub(crate) fn exact_count(&self, text: &str, pinyin: bool) -> Option<usize> {
        if text.is_empty() {
            return Some(self.len);
        }
        let query = Needle::new(text, pinyin);
        let mut total = 0;
        for shard in &self.parts {
            if let Some(sel) = query.select(shard) {
                if !sel.exact {
                    return None;
                }
                total += sel.len;
            }
        }
        Some(total)
    }
    /// Intersect (or subtract) a term against an already sorted candidate set.
    /// Only the matching rows are written back. No materialized right-hand side.
    pub(crate) fn retain(
        &self,
        dirs: &[Arc<Bucket>],
        order: &[Row],
        text: &str,
        pinyin: bool,
        negative: bool,
        rows: &mut Vec<u32>,
    ) {
        if text.is_empty() {
            if negative {
                rows.clear()
            }
            return;
        }
        let query = Needle::new(text, pinyin);
        let mut finder = None;
        let (mut start, mut write) = (0, 0);
        for shard in &self.parts {
            let end = shard.start + (shard.offsets.len() - 1) as u32;
            let stop = start + rows[start..].partition_point(|&id| id < end);
            if stop == start {
                continue;
            }
            if let Some(sel) = query.select(shard) {
                let mut primary = Membership::new(sel.primary);
                let mut alias = sel.alias.map(Membership::new);
                // If there are vastly more postings than candidates it is
                // cheaper to check the candidate names than to stream all IDs.
                let scan_names = sel.len > (stop - start).saturating_mul(96)
                    && !matches!(primary, Membership::Bits(_));
                for pos in start..stop {
                    let id = rows[pos];
                    let local = id - shard.start;
                    let matched = if scan_names && query.direct.is_none() {
                        matches_name(
                            shard,
                            local,
                            dirs,
                            order,
                            &query,
                            finder.get_or_insert_with(|| memchr::memmem::Finder::new(&query.bytes)),
                        )
                    } else {
                        (primary.contains(local)
                            || alias.as_mut().is_some_and(|a| a.contains(local)))
                            && (sel.exact
                                || matches_name(
                                    shard,
                                    local,
                                    dirs,
                                    order,
                                    &query,
                                    finder.get_or_insert_with(|| {
                                        memchr::memmem::Finder::new(&query.bytes)
                                    }),
                                ))
                    };
                    if matched != negative {
                        rows[write] = id;
                        write += 1;
                    }
                }
            } else if negative {
                rows.copy_within(start..stop, write);
                write += stop - start;
            }
            start = stop;
        }
        rows.truncate(write);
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
        let query = Needle::new(text, pinyin);
        // Only parallelize substantial verification work. Short exact lookups
        // stay on the query worker. For a deep page use the sequential cursor
        // instead of materializing a long prefix on each shard.
        if query.direct.is_none() && self.parts.len() > 1 && offset <= 2048 {
            let work = self
                .parts
                .iter()
                .filter_map(|part| query.select(part))
                .filter(|s| !s.exact)
                .map(|s| s.len)
                .sum::<usize>();
            if work >= 12000 && work <= 500000 {
                let prefix = offset.saturating_add(limit);
                let run = |part: &Part| {
                    Self::scan(std::slice::from_ref(part), dirs, order, &query, 0, prefix)
                };
                return thread::scope(|scope| {
                    let jobs: Vec<_> = self.parts[1..]
                        .iter()
                        .map(|part| scope.spawn(move || run(part)))
                        .collect();
                    let (mut total, mut ids) = run(&self.parts[0]);
                    for job in jobs {
                        let (n, rows) = job.join().unwrap();
                        total += n;
                        let take = rows.len().min(prefix - ids.len());
                        ids.extend_from_slice(&rows[..take]);
                    }
                    ids.drain(..offset.min(ids.len()));
                    (total, ids)
                });
            }
        }
        Self::scan(&self.parts, dirs, order, &query, offset, limit)
    }
    fn scan(
        parts: &[Part],
        dirs: &[Arc<Bucket>],
        order: &[Row],
        query: &Needle<'_>,
        offset: usize,
        limit: usize,
    ) -> (usize, Vec<u32>) {
        let mut finder = None;
        let mut result = Vec::new();
        let mut total = 0usize;
        for shard in parts {
            let Some(sel) = query.select(shard) else {
                continue;
            };
            let mut a = sel.primary.ids().peekable();
            let mut b = sel.alias.map(|p| p.ids().peekable());
            let ids = std::iter::from_fn(|| {
                let Some(b) = &mut b else { return a.next() };
                match (a.peek(), b.peek()) {
                    (Some(x), Some(y)) if x <= y => a.next(),
                    (Some(_), None) => a.next(),
                    _ => b.next(),
                }
            });
            if sel.exact {
                let skip = offset.saturating_sub(total).min(sel.len);
                let take = (sel.len - skip).min(limit - result.len());
                if take != 0 {
                    result.reserve(take);
                    result.extend(ids.skip(skip).take(take).map(|i| shard.start + i));
                }
                total += sel.len;
                continue;
            }
            // A second selective gram frequently eliminates almost every
            // numeric/hash candidate before any filename page is touched.
            let mut test = sel
                .secondary
                .filter(|other| {
                    matches!(other.data, Encoding::Bits(_))
                        || other.len as usize <= sel.len.saturating_mul(4)
                })
                .map(Membership::new);
            // Overlapping trigrams of serial numbers and hashes are often
            // strongly correlated. Intersect another selective gram before
            // fetching scattered filenames. An alias can satisfy a gram
            // without the name doing so, so never use that list alone.
            let mut third = if test.is_some() && sel.len >= 64 && query.keys.len() >= 3 {
                query
                    .keys
                    .iter()
                    .filter_map(|&key| {
                        let p = &shard.postings[shard.slot(key) as usize];
                        (!std::ptr::eq(p, sel.primary)
                            && !sel.secondary.is_some_and(|b| std::ptr::eq(p, b))
                            && !(query.pinyin && shard.phonetic.contains_key(&key))
                            && (matches!(p.data, Encoding::Bits(_))
                                || p.len as usize <= sel.len.saturating_mul(4)))
                        .then_some(p)
                    })
                    .min_by_key(|p| p.len)
                    .map(Membership::new)
            } else {
                None
            };
            let finder = finder.get_or_insert_with(|| memchr::memmem::Finder::new(&query.bytes));
            for local in ids {
                if test.as_mut().is_some_and(|p| !p.contains(local))
                    || third.as_mut().is_some_and(|p| !p.contains(local))
                {
                    continue;
                }
                if matches_name(shard, local, dirs, order, query, finder) {
                    if total >= offset && result.len() < limit {
                        result.push(shard.start + local)
                    }
                    total += 1;
                }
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
                        let item = dirs[d as usize].items.get(f as usize);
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
    fn conjunctions_match_full_search_before_and_after_mapping() {
        let (dirs, order) = dataset(16384);
        let mut idx = Accelerator::build(&dirs, &order);
        for mapped in [false, true] {
            if mapped {
                idx.freeze();
            }
            for py in [false, true] {
                for term in [
                    "", "a", "REPORT", "预算", "foo_", "BG", "bAogao", ".txt", "01000", "00001",
                    "zzzzz",
                ] {
                    let all = idx.search(&dirs, &order, term, py);
                    assert!(idx.estimate(term, py) >= all.len());
                    if let Some(n) = idx.exact_count(term, py) {
                        assert_eq!(n, all.len());
                    }
                    for negative in [false, true] {
                        for step in [1, 7, 1001] {
                            let mut seed: Vec<_> = (0..order.len() as u32).step_by(step).collect();
                            let mut expected = seed.clone();
                            expected.retain(|id| all.binary_search(id).is_ok() != negative);
                            idx.retain(&dirs, &order, term, py, negative, &mut seed);
                            assert_eq!(
                                seed, expected,
                                "{term}, pinyin={py}, exclude={negative}, step={step}"
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn large_offset_promotes_without_truncation() {
        let mut x = Offsets::with_capacity(3);
        x.push(0);
        x.push(u32::MAX as usize);
        x.push((u32::MAX as usize) + 8);
        assert_eq!(x.range(0), 0..u32::MAX as usize);
        assert_eq!(x.range(1), (u32::MAX as usize)..(u32::MAX as usize) + 8);
    }

    #[test]
    fn concurrent_verification_preserves_offsets_and_order() {
        let n = 32000;
        let dirs = vec![Arc::new(Bucket {
            path: "T:\\".into(),
            stamp: 0,
            items: (0..n)
                .map(|i| {
                    Item::new(
                        if i % 3 == 0 { "abc-bcd" } else { "abcd" }.into(),
                        false,
                        0,
                        0,
                    )
                })
                .collect(),
        })];
        let order: Vec<_> = (0..n as u32).map(|i| (0, i)).collect();
        let idx = Accelerator {
            len: n,
            parts: order
                .chunks(8000)
                .enumerate()
                .map(|(i, c)| Part::build(&dirs, c, 8000 * i as u32))
                .collect(),
        };
        let expected: Vec<_> = (0..n as u32).filter(|id| id % 3 != 0).collect();
        for (offset, limit) in [
            (0, 0),
            (0, 160),
            (137, 6000),
            (2000, usize::MAX),
            (8200, 100),
        ] {
            let (count, rows) = idx.search_page(&dirs, &order, "abcd", false, offset, limit);
            assert_eq!(count, expected.len());
            assert_eq!(
                rows,
                expected[offset..offset.saturating_add(limit).min(count)]
            );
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
                for &word in v.iter() {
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
            ..Default::default()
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
                Encoding::Bits(Array::owned(bits))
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
                Encoding::Deltas(Array::owned(data))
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
                has_phonetic: vec![0; n.div_ceil(64)],
                names: Array::owned(Vec::with_capacity(expected.min(n.saturating_mul(80)))),
                offsets: Offsets::with_capacity(n + 1),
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
            for (row, &(d, i)) in order[first..first + n].iter().enumerate() {
                let item = dirs[d as usize].items.get(i as usize);
                if item.phonetic.is_some() {
                    part.has_phonetic[row / 64] |= 1 << (row % 64);
                }
                let name = item.name;
                let at = part.names.len();
                part.offsets.push(at);
                part.names.as_mut_vec().extend_from_slice(name.as_bytes());
                part.names.as_mut_vec()[at..].make_ascii_lowercase();
            }
            check(part.names.len() == expected)?;
            part.offsets.push(expected);
            let count = r.count(UNICODE as usize + 0x110000, 23)?;
            part.postings.reserve_exact(count);
            for _ in 0..count {
                let mut posting = Posting::load(r, n, expected)?;
                posting.context.seal(&part.names);
                part.postings.push(posting);
            }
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
            // Retire the mutable buffers before decoding the next shard.
            // Calling freeze() on the finished accelerator remains a no-op.
            part.freeze();
            parts.push(part);
        }
        check(first == order.len())?;
        Ok(Self { parts, len: first })
    }
}

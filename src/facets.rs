//! Secondary lists keep the same descending date order as the filename index.
//! They can therefore be merged, intersected, or subtracted without re-sorting.
use crate::{
    index::Bucket,
    query::{Exclusions, Query},
    ranked::{literal, Ranked},
    storage::{Array, Builder},
};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    sync::{Arc, Mutex},
};

type List = Arc<Array<u32>>;

#[derive(Default)]
pub struct Facets {
    kinds: HashMap<&'static str, List>,
    // A folder may have a dotted name: '*.txt' includes it, 'ext:txt' does not.
    suffixes: HashMap<String, [List; 2]>,
    drives: HashMap<String, List>,
    excluded: Mutex<Option<(Exclusions, List)>>,
}

fn valid_ext(ext: &str) -> bool {
    !ext.is_empty()
        && ext.len() <= 12
        && ext
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

impl Facets {
    pub fn new(dirs: &[Arc<Bucket>], order: &[(u32, u32)]) -> Self {
        // Build with plain vectors. Wrapping each stream only once avoids
        // several atomic ownership checks per indexed file.
        let mut kinds = HashMap::<_, Vec<u32>>::new();
        let mut drives = HashMap::<_, Vec<u32>>::new();
        let mut suffixes = HashMap::<String, [Vec<u32>; 2]>::new();
        for (id, &(d, i)) in order.iter().enumerate() {
            let b = &dirs[d as usize];
            let f = b.items.get(i as usize);
            let id = id as u32;
            kinds.entry(f.kind).or_default().push(id);
            if let Some(drive) = b.path.get(..3).filter(|s| s.ends_with(":\\")) {
                drives.entry(drive).or_default().push(id);
            }
            let ext = f.ext();
            if valid_ext(ext) {
                let pair = if let Some(pair) = suffixes.get_mut(ext) {
                    pair
                } else {
                    suffixes.entry(ext.to_ascii_lowercase()).or_default()
                };
                pair[f.folder as usize].push(id);
            }
        }
        let empty = Arc::new(Array::default());
        let wrap = |v: Vec<u32>| {
            if v.is_empty() {
                empty.clone()
            } else {
                Arc::new(Array::owned(v))
            }
        };
        Self {
            kinds: kinds.into_iter().map(|(kind, v)| (kind, wrap(v))).collect(),
            drives: drives
                .into_iter()
                .map(|(drive, v)| (drive.to_owned(), wrap(v)))
                .collect(),
            suffixes: suffixes
                .into_iter()
                .map(|(ext, pair)| (ext, pair.map(wrap)))
                .collect(),
            ..Default::default()
        }
    }
    pub(crate) fn freeze(&mut self) {
        // All large, immutable ID streams share a single backing file. Keep
        // small or empty lists cheap and leave the originals intact on failure.
        let mut builder = Builder::default();
        let mut spans = Vec::new();
        for list in self
            .kinds
            .values_mut()
            .chain(self.drives.values_mut())
            .chain(self.suffixes.values_mut().flatten())
        {
            if list.len() >= 4096 {
                let span = builder.push(&list[..]);
                spans.push((list, span));
            }
        }
        if !spans.is_empty() {
            if let Some(map) = builder.finish() {
                for (list, span) in spans {
                    *list = Arc::new(Array::mapped(map.clone(), span));
                }
            }
        }
    }
    pub fn memory_bytes(&self) -> usize {
        self.kinds
            .values()
            .chain(self.drives.values())
            .chain(self.suffixes.values().flatten())
            .map(|v| v.capacity() * 4)
            .sum()
    }
    // This one-entry cache belongs to the immutable snapshot. The user's
    // settings stay outside the on-disk index. Changes are matched separately.
    fn excluded(&self, base: &Ranked, rules: &Exclusions) -> List {
        let mut cache = self.excluded.lock().unwrap();
        if let Some((cached, ids)) = &*cache {
            if cached == rules {
                return ids.clone();
            }
        }
        let mut hidden = vec![false; base.order.len()];
        let mut other = Exclusions {
            folders: rules.folders,
            ..Default::default()
        };
        for suffix in &rules.suffixes {
            if let Some(ext) = suffix.strip_prefix('.').filter(|e| valid_ext(e)) {
                if let Some(pair) = self.suffixes.get(&ext.to_ascii_lowercase()) {
                    for list in &pair[..=rules.folders as usize] {
                        for &id in list.iter() {
                            hidden[id as usize] = true;
                        }
                    }
                }
            } else {
                // Compound and non-ASCII suffixes need literal comparison.
                other.suffixes.push(suffix.clone());
            }
        }
        let dirs = if rules.folders {
            base.dirs
                .iter()
                .map(|b| rules.hides_dir(&b.path))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        if dirs.contains(&true) || !other.suffixes.is_empty() {
            for (i, &(d, j)) in base.order.iter().enumerate() {
                hidden[i] |= (rules.folders && dirs[d as usize])
                    || (!other.suffixes.is_empty()
                        && other.hides_item(&base.dirs[d as usize].items.get(j as usize)));
            }
        }
        let ids: List = Arc::new(Array::owned(
            hidden
                .iter()
                .enumerate()
                .filter_map(|(i, &v)| v.then_some(i as u32))
                .collect(),
        ));
        *cache = Some((rules.clone(), ids.clone()));
        ids
    }
    fn term(&self, base: &Arc<Ranked>, word: &str, py: bool) -> Option<Plan> {
        if literal(word) {
            return Some(Plan::Text(base.clone(), word.to_owned(), py));
        }
        let lower = word.to_ascii_lowercase();
        match lower.as_str() {
            "folder:" | "dir:" => {
                return Some(Plan::Lists(
                    self.kinds.get("folder").cloned().into_iter().collect(),
                ))
            }
            "file:" => {
                return Some(Plan::Lists(
                    self.kinds
                        .iter()
                        .filter(|(k, _)| **k != "folder")
                        .map(|(_, v)| v.clone())
                        .collect(),
                ))
            }
            _ => (),
        }
        if let Some(suffix) = lower.strip_prefix("*.") {
            if !valid_ext(suffix) || suffix.contains(['s', 'k']) {
                return None;
            }
            return Some(Plan::Lists(
                self.suffixes
                    .get(suffix)
                    .into_iter()
                    .flatten()
                    .filter(|ids| !ids.is_empty())
                    .cloned()
                    .collect(),
            ));
        }
        let mut exts: Vec<_> = lower
            .strip_prefix("ext:")?
            .split([',', ';'])
            .map(|s| s.trim_start_matches('.'))
            .collect();
        if !exts.iter().all(|s| valid_ext(s)) {
            return None;
        }
        exts.sort_unstable();
        exts.dedup();
        Some(Plan::Lists(
            exts.into_iter()
                .filter_map(|ext| self.suffixes.get(ext).map(|p| p[0].clone()))
                .collect(),
        ))
    }
}

pub enum Plan {
    All,
    Text(Arc<Ranked>, String, bool),
    Lists(Vec<List>),
    Combined(Vec<u32>),
    Except(List),
    Difference(Box<Plan>, Vec<u32>),
}

impl Plan {
    pub fn compile(base: &Arc<Ranked>, q: &Query) -> Option<Self> {
        if q.path || q.case || q.regex || q.text.contains(['|', '"']) {
            return None;
        }
        if q.drive.is_empty()
            && (q.mode.is_empty() || q.mode == "all")
            && q.exclude.suffixes.is_empty()
        {
            let word = q.text.trim();
            if word.is_empty() {
                return Some(Self::All);
            }
            if !word.starts_with('!') && !word.contains(char::is_whitespace) {
                return base.facets.term(base, word, q.pinyin);
            }
        }
        let mut conditions = Vec::new();
        let facets = &base.facets;
        if !q.drive.is_empty() {
            if q.drive.len() != 3 || !q.drive.ends_with(":\\") {
                return None;
            }
            conditions.push((
                false,
                Self::Lists(facets.drives.get(&q.drive).cloned().into_iter().collect()),
            ));
        }
        match q.mode.as_str() {
            "all" | "" => (),
            "recent" | "stars" => return None,
            mode => conditions.push((
                false,
                Self::Lists(facets.kinds.get(mode).cloned().into_iter().collect()),
            )),
        }
        // Subtracting a single folder list is cheaper than merging the lists
        // of all file kinds when another positive term already selects rows.
        let has_seed = !conditions.is_empty()
            || q.text
                .split_whitespace()
                .any(|word| !word.starts_with('!') && !word.eq_ignore_ascii_case("file:"));
        for word in q.text.split_whitespace() {
            let w = word.strip_prefix('!').unwrap_or(word);
            if w.is_empty() || w.starts_with('!') {
                return None;
            }
            if has_seed && w.eq_ignore_ascii_case("file:") {
                conditions.push((w == word, facets.term(base, "folder:", false)?))
            } else {
                conditions.push((w != word, facets.term(base, w, q.pinyin)?))
            }
        }
        if !q.exclude.suffixes.is_empty() {
            let hidden = facets.excluded(base, &q.exclude);
            if !hidden.is_empty() {
                if conditions.is_empty() {
                    return Some(Self::Except(hidden));
                }
                conditions.push((true, Self::Lists(vec![hidden])));
            }
        }
        if conditions.is_empty() {
            return Some(Self::All);
        }
        if conditions.len() == 1 && !conditions[0].0 {
            return Some(conditions.pop().unwrap().1);
        }
        // Seed with the shortest positive posting. Subsequent filters shrink
        // the same buffer, even when a negative term matches millions of rows.
        let seed = conditions
            .iter()
            .enumerate()
            .filter(|(_, (negative, _))| !negative)
            .min_by_key(|(_, (_, plan))| match plan {
                Self::Text(_, word, py) => base.terms.estimate(word, *py),
                Self::Lists(lists) => lists.iter().map(|list| list.len()).sum(),
                _ => unreachable!(),
            })?
            .0;
        let first = conditions.swap_remove(seed).1;
        // For a broad term with an exact posting and a short exclusion list,
        // intersect the exclusions only. A common prefix need not allocate
        // millions of IDs just to display one page with .git filtered out.
        if let (Self::Text(_, text, py), [(true, Self::Lists(lists))]) =
            (&first, conditions.as_slice())
        {
            if let [list] = lists.as_slice() {
                if base
                    .terms
                    .exact_count(text, *py)
                    .is_some_and(|n| list.len() < n / 2)
                {
                    let mut hidden = list.to_vec();
                    base.terms
                        .retain(&base.dirs, &base.order, text, *py, false, &mut hidden);
                    return Some(if hidden.is_empty() {
                        first
                    } else {
                        Self::Difference(Box::new(first), hidden)
                    });
                }
            }
        }
        let mut rows = first.fetch(base.order.len(), 0, usize::MAX).1;
        for (negative, plan) in conditions {
            if rows.is_empty() {
                break;
            }
            match plan {
                Self::Text(_, text, py) => {
                    base.terms
                        .retain(&base.dirs, &base.order, &text, py, negative, &mut rows);
                }
                Self::Lists(lists) => retain_lists(&mut rows, &lists, negative),
                _ => unreachable!(),
            }
        }
        Some(Self::Combined(rows))
    }
    pub fn fetch(&self, total: usize, offset: usize, limit: usize) -> (usize, Vec<u32>) {
        let slice = |ids: &[u32]| {
            (
                ids.len(),
                ids[offset.min(ids.len())..offset.saturating_add(limit).min(ids.len())].to_vec(),
            )
        };
        match self {
            Self::All => {
                let end = offset.saturating_add(limit).min(total);
                (total, (offset.min(end) as u32..end as u32).collect())
            }
            Self::Text(base, text, py) => {
                base.terms
                    .search_page(&base.dirs, &base.order, text, *py, offset, limit)
            }
            Self::Difference(positive, hidden) => {
                // Every hidden ID is in the positive stream. Hidden rows
                // before the raw offset must be compensated for too.
                let page = |extra| {
                    let (count, mut ids) =
                        positive.fetch(total, offset, limit.saturating_add(extra));
                    let before = ids
                        .first()
                        .map_or(0, |first| hidden.partition_point(|id| id < first));
                    let mut skip = hidden[before..].iter().copied().peekable();
                    ids.retain(|&id| skip.next_if_eq(&id).is_none());
                    ids.drain(..before.min(ids.len()));
                    ids.truncate(limit);
                    (count - hidden.len(), ids)
                };
                let (count, ids) = page(hidden.len().min(limit));
                if ids.len() < count.saturating_sub(offset).min(limit) {
                    page(hidden.len())
                } else {
                    (count, ids)
                }
            }
            Self::Except(hidden) => {
                // hidden[i] - i is the number of visible rows preceding that
                // entry. Seek straight to the requested page, even for an
                // empty search over millions of rows.
                let count = total - hidden.len();
                let offset = offset.min(count);
                let (mut lo, mut hi) = (0, hidden.len());
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    if hidden[mid] as usize - mid <= offset {
                        lo = mid + 1;
                    } else {
                        hi = mid;
                    }
                }
                let mut skip = hidden[lo..].iter().copied().peekable();
                let rows = ((offset + lo) as u32..total as u32)
                    .filter(|id| skip.next_if_eq(id).is_none())
                    .take(limit)
                    .collect();
                (count, rows)
            }
            Self::Combined(ids) => slice(ids),
            Self::Lists(lists) if lists.len() == 1 => slice(&lists[0]),
            Self::Lists(lists) if lists.len() == 2 => {
                merge_pair(&lists[0], &lists[1], offset, limit)
            }
            Self::Lists(lists) => {
                let count: usize = lists.iter().map(|l| l.len()).sum();
                let mut heap = BinaryHeap::new();
                for (i, list) in lists.iter().enumerate() {
                    if let Some(&first) = list.first() {
                        heap.push(Reverse((first, i, 0)))
                    }
                }
                let mut ids = Vec::with_capacity(count.saturating_sub(offset).min(limit));
                for pos in 0..count.min(offset.saturating_add(limit)) {
                    let Reverse((id, i, j)) = heap.pop().unwrap();
                    if pos >= offset {
                        ids.push(id)
                    }
                    if let Some(&next) = lists[i].get(j + 1) {
                        heap.push(Reverse((next, i, j + 1)))
                    }
                }
                (count, ids)
            }
        }
    }
}

fn retain_lists(rows: &mut Vec<u32>, lists: &[List], negative: bool) {
    // Keep one monotonic cursor per stream. For sparse candidate sets, use
    // binary search instead of paging through an entire broad category.
    if let [list] = lists {
        let ids = &list[..];
        if rows.len() < ids.len() / 32 {
            rows.retain(|id| ids.binary_search(id).is_ok() != negative);
        } else {
            let mut i = 0;
            rows.retain(|&id| {
                while i < ids.len() && ids[i] < id {
                    i += 1;
                }
                (ids.get(i) == Some(&id)) != negative
            });
        }
    } else {
        let mut streams: Vec<_> = lists.iter().map(|list| &list[..]).collect();
        let sparse = rows.len().saturating_mul(32);
        rows.retain(|&id| {
            streams.iter_mut().any(|ids| {
                if ids.len() > sparse {
                    ids.binary_search(&id).is_ok()
                } else {
                    while ids.first().is_some_and(|v| *v < id) {
                        *ids = &ids[1..];
                    }
                    ids.first() == Some(&id)
                }
            }) != negative
        });
    }
}

// Lists of different extensions are disjoint and sorted by the same row ID.
// Seek to the merged rank in logarithmic time, then merge only the requested page.
fn merge_pair(a: &[u32], b: &[u32], offset: usize, limit: usize) -> (usize, Vec<u32>) {
    let count = a.len() + b.len();
    let skip = offset.min(count);
    let mut lo = skip.saturating_sub(b.len());
    let mut hi = skip.min(a.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if a[mid] < b[skip - mid - 1] {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    let mut out = Vec::with_capacity(limit.min(count - skip));
    let (mut i, mut j) = (lo, skip - lo);
    while out.len() < limit && i < a.len() && j < b.len() {
        if a[i] < b[j] {
            out.push(a[i]);
            i += 1;
        } else {
            out.push(b[j]);
            j += 1;
        }
    }
    if out.len() < limit {
        let rest = if i < a.len() { &a[i..] } else { &b[j..] };
        out.extend_from_slice(&rest[..rest.len().min(limit - out.len())]);
    }
    (count, out)
}

impl Facets {
    pub(crate) fn save(&self, w: &mut crate::cache::Output) -> std::io::Result<()> {
        fn list(w: &mut crate::cache::Output, values: &[u32]) -> std::io::Result<()> {
            w.count(values.len())?;
            for &id in values {
                w.word(id)?;
            }
            Ok(())
        }
        w.count(self.kinds.len())?;
        for (&k, v) in &self.kinds {
            w.kind(k)?;
            list(w, v)?;
        }
        w.count(self.drives.len())?;
        for (k, v) in &self.drives {
            w.text(k)?;
            list(w, v)?;
        }
        w.count(self.suffixes.len())?;
        for (k, v) in &self.suffixes {
            w.text(k)?;
            list(w, &v[0])?;
            list(w, &v[1])?;
        }
        Ok(())
    }
    pub(crate) fn load(r: &mut crate::cache::Input, count: usize) -> std::io::Result<Self> {
        use crate::cache::check;
        fn list(r: &mut crate::cache::Input, count: usize) -> std::io::Result<List> {
            let n = r.count(count, 4)?;
            let mut v = Vec::with_capacity(n.min(65536));
            for _ in 0..n {
                let id = r.word()?;
                check((id as usize) < count && v.last().is_none_or(|prev| *prev < id))?;
                v.push(id);
            }
            Ok(Arc::new(Array::owned(v)))
        }
        let mut out = Self::default();
        for _ in 0..r.count(16, 5)? {
            let k = r.kind()?;
            check(out.kinds.insert(k, list(r, count)?).is_none())?;
        }
        check(out.kinds.values().map(|v| v.len()).sum::<usize>() == count)?;
        for _ in 0..r.count(52, 7)? {
            let k = r.text(3)?;
            check(k.ends_with(":\\") && out.drives.insert(k, list(r, count)?).is_none())?;
        }
        for _ in 0..r.count(count, 13)? {
            let k = r.text(12)?;
            check(
                valid_ext(&k)
                    && out
                        .suffixes
                        .insert(k, [list(r, count)?, list(r, count)?])
                        .is_none(),
            )?;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disjoint_postings_seek_and_filter() {
        for divisor in [1, 2, 5, 1999] {
            let (a, b): (Vec<u32>, Vec<u32>) = (0..1507).partition(|id| id % divisor == 0);
            let lists = [Arc::new(Array::owned(a)), Arc::new(Array::owned(b))];
            for start in [0, 1, 159, 160, 161, 1453, 1506, 1507, 2000] {
                for limit in [0, 1, 160, usize::MAX] {
                    let expected = (0..1507).skip(start).take(limit).collect::<Vec<_>>();
                    assert_eq!(
                        merge_pair(&lists[0], &lists[1], start, limit),
                        (1507, expected)
                    );
                }
            }
            for step in [1, 57, 99] {
                let candidate: Vec<_> = (0..1600).step_by(step).collect();
                for n in 0..=2 {
                    for negative in [false, true] {
                        let mut rows = candidate.clone();
                        retain_lists(&mut rows, &lists[..n], negative);
                        let expected: Vec<_> = candidate
                            .iter()
                            .copied()
                            .filter(|&id| {
                                (id < 1507 && (n == 2 || (n == 1 && id % divisor == 0))) != negative
                            })
                            .collect();
                        assert_eq!(rows, expected);
                    }
                }
            }
        }
    }

    #[test]
    fn excluded_ids_before_and_inside_result_pages() {
        let hidden = (0..3000)
            .filter(|i| *i < 500 || i % 7 == 3)
            .collect::<Vec<_>>();
        let kept = (0..3000)
            .filter(|i| hidden.binary_search(i).is_err())
            .collect::<Vec<_>>();
        let plan = Plan::Difference(Box::new(Plan::All), hidden);
        for offset in [0, 1, 120, 480, 820, 1900, 2700, 3500] {
            for limit in [0, 1, 160, usize::MAX] {
                let (count, ids) = plan.fetch(3000, offset, limit);
                assert_eq!(count, kept.len());
                assert_eq!(
                    ids,
                    kept.iter()
                        .copied()
                        .skip(offset)
                        .take(limit)
                        .collect::<Vec<_>>()
                );
            }
        }
    }
}

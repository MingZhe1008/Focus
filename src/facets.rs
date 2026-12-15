//! Secondary lists keep the same descending date order as the filename index.
//! They can therefore be merged, intersected, or subtracted without re-sorting.
use crate::{
    index::Bucket,
    query::{Exclusions, Query},
    ranked::{literal, Ranked},
};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    sync::{Arc, Mutex},
};

type List = Arc<Vec<u32>>;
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
        let mut out = Self::default();
        for (id, &(d, i)) in order.iter().enumerate() {
            let b = &dirs[d as usize];
            let f = &b.items[i as usize];
            let id = id as u32;
            Arc::get_mut(out.kinds.entry(f.kind).or_default())
                .unwrap()
                .push(id);
            if let Some(drive) = b.path.get(..3).filter(|s| s.ends_with(":\\")) {
                if !out.drives.contains_key(drive) {
                    out.drives.insert(drive.to_owned(), List::default());
                }
                Arc::get_mut(out.drives.get_mut(drive).unwrap())
                    .unwrap()
                    .push(id);
            }
            let ext = f.ext();
            if valid_ext(ext) {
                let pair = if let Some(pair) = out.suffixes.get_mut(ext) {
                    pair
                } else {
                    out.suffixes.entry(ext.to_ascii_lowercase()).or_default()
                };
                Arc::get_mut(&mut pair[f.folder as usize]).unwrap().push(id)
            }
        }
        out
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
                        && other.hides_item(&base.dirs[d as usize].items[j as usize]));
            }
        }
        let ids: List = Arc::new(
            hidden
                .iter()
                .enumerate()
                .filter_map(|(i, &v)| v.then_some(i as u32))
                .collect(),
        );
        *cache = Some((rules.clone(), ids.clone()));
        ids
    }
    fn term(&self, word: &str, py: bool) -> Option<Plan> {
        if literal(word) {
            return Some(Plan::Text(word.to_owned(), py));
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
    Text(String, bool),
    Lists(Vec<List>),
    Combined(Vec<u32>),
    Except(List),
}

impl Plan {
    pub fn compile(base: &Ranked, q: &Query) -> Option<Self> {
        if q.path || q.case || q.regex || q.text.contains(['|', '"']) {
            return None;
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
                conditions.push((w == word, facets.term("folder:", false)?))
            } else {
                conditions.push((w != word, facets.term(w, q.pinyin)?))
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
            return Some(Self::Text(String::new(), false));
        }
        if conditions.len() == 1 && !conditions[0].0 {
            return Some(conditions.pop().unwrap().1);
        }
        if conditions.iter().all(|(negative, _)| *negative) {
            return None;
        }
        // The same ID order permits a single linear pass, even for NOT filters.
        conditions.sort_by_key(|(negative, plan)| (*negative, matches!(plan, Self::Lists(_))));
        let mut it = conditions.into_iter();
        let mut rows = it.next()?.1.fetch(base, 0, usize::MAX).1;
        for (negative, plan) in it {
            if rows.is_empty() {
                break;
            }
            if let Self::Lists(ref lists) = plan {
                if lists.len() <= 16
                    && rows.len() < lists.iter().map(|list| list.len()).sum::<usize>() / 8
                {
                    rows.retain(|id| lists.iter().any(|l| l.binary_search(id).is_ok()) != negative);
                    continue;
                }
            }
            let rhs = plan.fetch(base, 0, usize::MAX).1;
            let mut i = 0;
            rows.retain(|&id| {
                while i < rhs.len() && rhs[i] < id {
                    i += 1
                }
                (rhs.get(i) == Some(&id)) != negative
            })
        }
        Some(Self::Combined(rows))
    }
    pub fn fetch(&self, base: &Ranked, offset: usize, limit: usize) -> (usize, Vec<u32>) {
        let slice = |ids: &[u32]| {
            (
                ids.len(),
                ids[offset.min(ids.len())..offset.saturating_add(limit).min(ids.len())].to_vec(),
            )
        };
        match self {
            Self::Text(text, py) => {
                base.terms
                    .search_page(&base.dirs, &base.order, text, *py, offset, limit)
            }
            Self::Except(hidden) => {
                // hidden[i] - i is the number of visible rows preceding that
                // entry. Seek straight to the requested page, even for an
                // empty search over millions of rows.
                let count = base.order.len() - hidden.len();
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
                let rows = ((offset + lo) as u32..base.order.len() as u32)
                    .filter(|id| skip.next_if_eq(id).is_none())
                    .take(limit)
                    .collect();
                (count, rows)
            }
            Self::Combined(ids) => slice(ids),
            Self::Lists(lists) if lists.len() == 1 => slice(&lists[0]),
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
            Ok(Arc::new(v))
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

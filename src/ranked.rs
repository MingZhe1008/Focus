//! An immutable, time-ordered index plus a journal of replaced directories.
//! A snapshot stays usable during both the background build and later edits.
use crate::{
    accelerator::{self, Accelerator},
    facets::{Facets, Plan},
    index::{Bucket, ItemRef, Shared},
    query::{Matcher, Query},
    storage::Array,
};
use std::{cmp::Reverse, collections::BTreeSet, sync::Arc, thread};

type Row = (u32, u32);
pub struct Ranked {
    pub dirs: Arc<Vec<Arc<Bucket>>>,
    pub order: Arc<Array<Row>>,
    pub terms: Accelerator,
    pub facets: Facets,
    pub(crate) delta: std::sync::Mutex<Option<Arc<Delta>>>,
    pub(crate) recent: Arc<crate::engine::RecentRows>,
}

impl Ranked {
    fn new(dirs: Vec<Arc<Bucket>>) -> Self {
        // Keep comparison keys local during the full sort. Many timestamps
        // coincide on actual disks, so order equal dates by folder then name.
        let mut entries = Vec::with_capacity(dirs.iter().map(|b| b.items.len()).sum());
        for (d, b) in dirs.iter().enumerate() {
            entries.extend(
                b.items
                    .iter()
                    .enumerate()
                    .map(|(i, f)| (Reverse(f.time), d as u32, i as u32)),
            );
        }
        entries.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| {
                let items = &dirs[a.1 as usize].items;
                items
                    .get(a.2 as usize)
                    .name
                    .cmp(items.get(b.2 as usize).name)
            })
        });
        let mut order: Vec<_> = entries.into_iter().map(|(_, d, i)| (d, i)).collect();
        // The in-place collect may retain the full 16-byte sort-key allocation.
        order.shrink_to_fit();
        let mut terms = Accelerator::build(&dirs, &order);
        terms.freeze();
        let mut facets = Facets::new(&dirs, &order);
        facets.freeze();
        Self {
            recent: crate::engine::RecentRows::build(&dirs, &order),
            dirs: Arc::new(dirs),
            order: Arc::new(Array::from(order)),
            terms,
            facets,
            delta: Default::default(),
        }
    }
    pub fn memory_bytes(&self) -> usize {
        self.order.capacity() * 8 + self.terms.memory_bytes() + self.facets.memory_bytes()
    }
}

fn claim(db: &Shared, force: bool) -> Option<Vec<Arc<Bucket>>> {
    let mut s = db.write().unwrap();
    if s.journal.is_some() || s.count >= u32::MAX as usize {
        return None;
    }
    if s.ranked.is_some() && (s.changes.is_empty() || (!force && s.changes.len() < 512)) {
        return None;
    }
    s.journal = Some(BTreeSet::new());
    Some(s.dirs.values().cloned().collect())
}

fn publish(db: &Shared, dirs: Vec<Arc<Bucket>>) {
    let mut new = Ranked::new(dirs);
    crate::index::freeze_catalog(db, Arc::get_mut(&mut new.dirs).unwrap().as_mut_slice());
    let new = Arc::new(new);
    let mut s = db.write().unwrap();
    s.changes = s.journal.take().unwrap_or_default();
    let old = s.ranked.replace(new);
    s.revision += 1;
    drop(s);
    drop(old);
}
pub fn build(db: &Shared) {
    if let Some(d) = claim(db, true) {
        publish(db, d)
    }
}
pub fn schedule(db: &Shared, force: bool) {
    if let Some(d) = claim(db, force) {
        let db = db.clone();
        thread::spawn(move || {
            publish(&db, d);
            // Coalesce writes made during a rebuild. The old index never
            // blocks a query or makes a newly changed filename invisible.
            if !db.read().unwrap().busy {
                schedule(&db, false);
            }
        });
    }
}

pub(crate) fn literal(s: &str) -> bool {
    !s.starts_with('!')
        && !s.contains(['*', '?', '"', '|', ':', '\\', '/'])
        && !s.chars().any(char::is_whitespace)
        && accelerator::supports(s)
}
// Other views may further narrow these candidates via the normal matcher.
// Only use a necessary condition, never a token taken from an OR or negation.
pub fn candidate(q: &Query) -> Option<&str> {
    if q.regex || q.path || q.text.contains(['|', '"']) {
        return None;
    }
    q.text
        .split_whitespace()
        .filter_map(|word| {
            if word.starts_with('!') {
                return None;
            }
            let value = if let Some(ext) = word.strip_prefix("ext:") {
                if ext.contains([',', ';']) || !ext.is_ascii() {
                    return None;
                }
                ext.trim_start_matches('.')
            } else if let Some(suffix) = word.strip_prefix("*.") {
                if !suffix.is_ascii() || suffix.contains(['K', 'k', 'S', 's']) {
                    return None;
                }
                suffix
            } else {
                word
            };
            if value.is_empty() || !literal(value) {
                return None;
            }
            Some(value)
        })
        .max_by_key(|s| s.len())
}

// Directory notifications replace a whole bucket even if only one item was
// edited. Compare immutable rows once per revision, outside the catalog lock.
// Ranges keep removal of a large directory inexpensive.
type Run = (u32, std::ops::Range<usize>);
#[derive(Default)]
pub(crate) struct Delta {
    revision: u64,
    removed: Vec<Run>,
    inserted: Vec<Run>,
    dirs: Vec<Arc<Bucket>>,
}

impl Delta {
    fn build(
        base: &Ranked,
        revision: u64,
        changes: Vec<(Option<usize>, Option<Arc<Bucket>>)>,
    ) -> Self {
        let mut out = Self {
            revision,
            ..Default::default()
        };
        for (index, current) in changes {
            let old = index.map(|d| &base.dirs[d].items);
            let new = current.as_ref().map(|b| &b.items);
            let d = index.unwrap_or_default() as u32;
            let e = out.dirs.len() as u32;
            let mut end_a = old.map_or(0, |v| v.len());
            let mut end_b = new.map_or(0, |v| v.len());
            let mut start = 0;
            if let (Some(a), Some(b)) = (old, new) {
                // Trim a shifted tail after a rename, insertion or deletion.
                while end_a > 0 && end_b > 0 && a.get(end_a - 1) == b.get(end_b - 1) {
                    end_a -= 1;
                    end_b -= 1;
                }
                for i in 0..end_a.min(end_b) {
                    if a.get(i) == b.get(i) {
                        if start < i {
                            out.removed.push((d, start..i));
                            out.inserted.push((e, start..i));
                        }
                        start = i + 1;
                    }
                }
            }
            if start < end_a {
                out.removed.push((d, start..end_a));
            }
            if start < end_b {
                out.inserted.push((e, start..end_b));
            }
            if let Some(b) = current {
                out.dirs.push(b);
            }
        }
        out
    }
    fn hides(&self, (d, i): Row) -> bool {
        let i = i as usize;
        let at = self
            .removed
            .partition_point(|(dir, run)| (*dir, run.start) <= (d, i));
        at > 0 && self.removed[at - 1].0 == d && i < self.removed[at - 1].1.end
    }
}

pub struct View {
    // Empty searches stay frozen across index rebuilds. Keep their positional
    // data, but allow the old accelerator and unrelated lists to be released.
    dirs: Arc<Vec<Arc<Bucket>>>,
    order: Arc<Array<Row>>,
    plan: Plan,
    pub(crate) recent: Arc<crate::engine::RecentRows>,
    removed: usize,
    changes: Option<Arc<Delta>>,
    extra: Vec<Row>,
}

impl View {
    pub fn try_new(db: &Shared, q: &Query) -> Option<(Self, u64)> {
        if !q.desc || q.sort != "time" {
            return None;
        }
        let s = db.read().unwrap();
        let base = s.ranked.as_ref()?.clone();
        let rev = s.revision;
        let changes = if s.changes.is_empty() {
            drop(s);
            None
        } else {
            let cached = base
                .delta
                .lock()
                .unwrap()
                .as_ref()
                .filter(|d| d.revision == rev)
                .cloned();
            if let Some(delta) = cached {
                drop(s);
                Some(delta)
            } else {
                // The BTreeSet of changed paths is ordered like the base directories.
                let pending = s
                    .changes
                    .iter()
                    .map(|key| {
                        let d = base
                            .dirs
                            .binary_search_by(|b| b.path.as_ref().cmp(key.as_str()))
                            .ok();
                        (d, s.dirs.get(key.as_str()).cloned())
                    })
                    .collect();
                drop(s);
                let delta = Arc::new(Delta::build(&base, rev, pending));
                *base.delta.lock().unwrap() = Some(delta.clone());
                Some(delta)
            }
        };
        let plan = Plan::compile(&base, q)?;
        let mut removed = 0;
        let mut extra = Vec::new();
        if let Some(delta) = &changes {
            let matcher = Matcher::compile(q).ok()?;
            let mut full = String::new();
            let mut matches = |b: &Bucket, f: &ItemRef<'_>| {
                (q.mode.is_empty() || q.mode == "all" || q.mode == f.kind)
                    && (q.drive.is_empty() || b.path.starts_with(&q.drive))
                    && !q.exclude.hides_item(f)
                    && matcher.check(b, f, &mut full)
            };
            for (d, run) in &delta.removed {
                let b = &base.dirs[*d as usize];
                if !q.exclude.hides_dir(&b.path) {
                    removed += run.clone().filter(|&i| matches(b, &b.items.get(i))).count()
                }
            }
            for (k, run) in &delta.inserted {
                let b = &delta.dirs[*k as usize];
                if q.exclude.hides_dir(&b.path) {
                    continue;
                }
                for i in run.clone() {
                    if matches(b, &b.items.get(i)) {
                        extra.push(((base.dirs.len() + *k as usize) as u32, i as u32))
                    }
                }
            }
        }
        let mut view = Self {
            recent: base.recent.clone(),
            dirs: base.dirs.clone(),
            order: base.order.clone(),
            plan,
            removed,
            changes,
            extra: Vec::new(),
        };
        extra.sort_unstable_by(|a, b| view.compare(*a, *b));
        view.extra = extra;
        Some((view, rev))
    }
    pub fn dir(&self, i: u32) -> &Bucket {
        let i = i as usize;
        if i < self.dirs.len() {
            &self.dirs[i]
        } else {
            &self.changes.as_ref().unwrap().dirs[i - self.dirs.len()]
        }
    }
    fn compare(&self, (d, i): Row, (e, j): Row) -> std::cmp::Ordering {
        let (a, b) = (self.dir(d), self.dir(e));
        let (x, y) = (a.items.get(i as usize), b.items.get(j as usize));
        y.time
            .cmp(&x.time)
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| x.name.cmp(y.name))
    }
    pub fn fetch(&self, start: usize, limit: usize) -> (usize, Vec<Row>) {
        let clean = self.removed == 0 && self.extra.is_empty();
        if clean && matches!(self.plan, Plan::All) {
            let end = start.saturating_add(limit).min(self.order.len());
            return (self.order.len(), self.order[start.min(end)..end].to_vec());
        }
        let (count, ids) = self.plan.fetch(
            self.order.len(),
            if clean { start } else { 0 },
            if clean {
                limit
            } else {
                start.saturating_add(limit).saturating_add(self.removed)
            },
        );
        let rows = ids.into_iter().map(|i| self.order[i as usize]);
        if clean {
            return (count, rows.collect());
        }
        let mut original = rows
            .filter(|&row| !self.changes.as_ref().unwrap().hides(row))
            .peekable();
        let mut delta = self.extra.iter().copied().peekable();
        let merged = std::iter::from_fn(|| match (original.peek(), delta.peek()) {
            (Some(a), Some(b)) if self.compare(*a, *b).is_le() => original.next(),
            (Some(_), None) => original.next(),
            _ => delta.next(),
        });
        (
            count.saturating_sub(self.removed) + self.extra.len(),
            merged.skip(start).take(limit).collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Item;

    #[test]
    fn changed_runs_match_rebuilt_pages_and_keep_previous_view() {
        let db = Shared::default();
        let make = |phase: usize| {
            let mut items: Vec<_> = (0..400)
                .map(|i| Item::new(format!("报告{i:04}.txt"), false, i, i))
                .collect();
            if phase > 0 {
                items[0].size += 1;
                items[21].time = 1001;
                items[159] = Item::new("other.jpg".into(), false, 19, 401);
                items.remove(203);
                items.insert(211, Item::new("报告新.txt".into(), false, 10, 500));
                items.remove(301);
            }
            Bucket {
                path: r"D:\library\".into(),
                stamp: phase as u64,
                items: items.into(),
            }
        };
        db.write().unwrap().put(make(0));
        build(&db);
        db.write().unwrap().put(make(1));
        let reference = Shared::default();
        reference.write().unwrap().put(make(1));
        build(&reference);
        let q = Query {
            sort: "time".into(),
            desc: true,
            pinyin: true,
            ..Default::default()
        };
        let first = View::try_new(&db, &q).unwrap().0;
        let rows = |v: &View, start| {
            let (total, ids) = v.fetch(start, 160);
            (
                total,
                ids.iter()
                    .map(|&(d, i)| {
                        let f = v.dir(d).items.get(i as usize);
                        (f.name.to_owned(), f.time, f.size)
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let stable = rows(&first, 0);
        for text in ["", "bg", "报告", "*.txt", "file: !other", "other"] {
            let q = Query {
                text: text.into(),
                ..q.clone()
            };
            let live = View::try_new(&db, &q).unwrap().0;
            let rebuilt = View::try_new(&reference, &q).unwrap().0;
            for start in [0, 159, 160, 320, 399, 450] {
                assert_eq!(rows(&live, start), rows(&rebuilt, start), "{text} {start}");
            }
        }
        db.write().unwrap().put(make(0));
        assert_eq!(rows(&first, 0), stable);
        let latest = View::try_new(&db, &q).unwrap().0;
        assert_eq!(latest.fetch(0, 1).0, 400);
        assert!(latest.extra.is_empty());
        assert_eq!(latest.removed, 0);
    }

    #[test]
    fn stable_empty_page_does_not_pin_old_search_index() {
        let db = Shared::default();
        let bucket = |n: usize| Bucket {
            stamp: 0,
            path: r"D:\library\".into(),
            items: (0..n)
                .map(|i| {
                    let ext = if i % 2 == 0 { "txt" } else { "jpg" };
                    Item::new(format!("{i}.{ext}"), false, 100, i as u64)
                })
                .collect(),
        };
        db.write().unwrap().put(bucket(530));
        build(&db);
        let old = Arc::downgrade(db.read().unwrap().ranked.as_ref().unwrap());
        let mut q = Query {
            sort: "time".into(),
            desc: true,
            ..Default::default()
        };
        let all = View::try_new(&db, &q).unwrap().0;
        q.mode = "doc".into();
        let docs = View::try_new(&db, &q).unwrap().0;
        q.mode.clear();
        q.exclude.suffixes.push(".jpg".into());
        let visible = View::try_new(&db, &q).unwrap().0;
        db.write().unwrap().put(bucket(2));
        build(&db);
        assert!(old.upgrade().is_none());
        assert_eq!(all.fetch(528, 5), (530, vec![(0, 1), (0, 0)]));
        assert_eq!(docs.fetch(160, 160), visible.fetch(160, 160));
        assert_eq!(docs.fetch(0, 1), (265, vec![(0, 528)]));
        assert_eq!(docs.dir(0).items.get(528).name, "528.txt");
        assert_eq!(View::try_new(&db, &q).unwrap().0.fetch(0, 1).0, 1);
    }
}

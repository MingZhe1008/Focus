//! An immutable, time-ordered index plus a journal of replaced directories.
//! A snapshot stays usable during both the background build and later edits.
use crate::{
    accelerator::{self, Accelerator},
    facets::{Facets, Plan},
    index::{Bucket, Shared},
    query::{Matcher, Query},
};
use std::{cmp::Reverse, collections::BTreeSet, sync::Arc, thread};

type Row = (u32, u32);
pub struct Ranked {
    pub dirs: Arc<Vec<Arc<Bucket>>>,
    pub order: Vec<Row>,
    pub terms: Accelerator,
    pub facets: Facets,
}

impl Ranked {
    fn new(dirs: Vec<Arc<Bucket>>) -> Self {
        // Keep comparison keys local during the full sort. Many timestamps
        // coincide on actual disks, so order equal dates by folder then name.
        let mut entries: Vec<_> = dirs
            .iter()
            .enumerate()
            .flat_map(|(d, b)| {
                b.items
                    .iter()
                    .enumerate()
                    .map(move |(i, f)| (Reverse(f.time), d as u32, i as u32))
            })
            .collect();
        entries.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| {
                let items = &dirs[a.1 as usize].items;
                items[a.2 as usize].name.cmp(&items[b.2 as usize].name)
            })
        });
        let order: Vec<_> = entries.into_iter().map(|(_, d, i)| (d, i)).collect();
        let terms = Accelerator::build(&dirs, &order);
        let facets = Facets::new(&dirs, &order);
        Self {
            dirs: Arc::new(dirs),
            order,
            terms,
            facets,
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
    let new = Arc::new(Ranked::new(dirs));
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

pub struct View {
    base: Arc<Ranked>,
    plan: Plan,
    removed: usize,
    replaced: Vec<u32>,
    additions: Vec<Arc<Bucket>>,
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
        // Directory keys share the same order as the BTreeMap in the snapshot.
        let mut replaced = Vec::new();
        let mut additions = Vec::new();
        for key in &s.changes {
            if let Ok(d) = base.dirs.binary_search_by(|b| b.path.cmp(key)) {
                replaced.push(d as u32)
            }
            if let Some(b) = s.dirs.get(key) {
                additions.push(b.clone())
            }
        }
        drop(s);
        let plan = Plan::compile(&base, q)?;
        let mut removed = 0;
        let mut extra = Vec::new();
        if !replaced.is_empty() || !additions.is_empty() {
            let matcher = Matcher::compile(q).ok()?;
            let mut full = String::new();
            let mut matches = |b: &Bucket, f: &crate::index::Item| {
                (q.mode.is_empty() || q.mode == "all" || q.mode == f.kind)
                    && (q.drive.is_empty() || b.path.starts_with(&q.drive))
                    && !q.exclude.hides_item(f)
                    && matcher.check(b, f, &mut full)
            };
            for &d in &replaced {
                let b = &base.dirs[d as usize];
                if !q.exclude.hides_dir(&b.path) {
                    removed += b.items.iter().filter(|f| matches(b, f)).count()
                }
            }
            for (k, b) in additions.iter().enumerate() {
                if q.exclude.hides_dir(&b.path) {
                    continue;
                }
                for (i, f) in b.items.iter().enumerate() {
                    if matches(b, f) {
                        extra.push(((base.dirs.len() + k) as u32, i as u32))
                    }
                }
            }
        }
        let mut view = Self {
            base,
            plan,
            removed,
            replaced,
            additions,
            extra: Vec::new(),
        };
        extra.sort_unstable_by(|a, b| view.compare(*a, *b));
        view.extra = extra;
        Some((view, rev))
    }
    pub fn dir(&self, i: u32) -> &Bucket {
        let i = i as usize;
        if i < self.base.dirs.len() {
            &self.base.dirs[i]
        } else {
            &self.additions[i - self.base.dirs.len()]
        }
    }
    fn compare(&self, (d, i): Row, (e, j): Row) -> std::cmp::Ordering {
        let (a, b) = (self.dir(d), self.dir(e));
        let (x, y) = (&a.items[i as usize], &b.items[j as usize]);
        y.time
            .cmp(&x.time)
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| x.name.cmp(&y.name))
    }
    pub fn fetch(&self, start: usize, limit: usize) -> (usize, Vec<Row>) {
        let base = &self.base;
        let clean = self.removed == 0 && self.extra.is_empty();
        let (count, ids) = self.plan.fetch(
            base,
            if clean { start } else { 0 },
            if clean {
                limit
            } else {
                start.saturating_add(limit).saturating_add(self.removed)
            },
        );
        let rows = ids.into_iter().map(|i| base.order[i as usize]);
        if clean {
            return (count, rows.collect());
        }
        let mut original = rows
            .filter(|(d, _)| self.replaced.binary_search(d).is_err())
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

use crate::{
    index::{Bucket, Shared},
    query::{Matcher, Query},
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    io::Write,
    sync::{
        mpsc::{self, RecvTimeoutError, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub enum Request {
    Search(Query),
    Page(u64, usize),
    Action(u64, usize, String, String),
}
pub enum Reply {
    Data(Value),
    // Already escaped by serde. Pass the same payload on to WebView2 or stdout.
    Page(String),
    Action(String, String),
}
// Store pre-escaped tuples for the newest rows in each immutable snapshot.
// These rows are shared by every query. A bounded contiguous buffer avoids
// faulting random directory pages for the first screen of broad searches.
#[derive(Default)]
pub(crate) struct RecentRows {
    by_row: std::collections::HashMap<(u32, u32), (u32, u32)>,
    json: Vec<u8>,
}
fn write_row(out: &mut Vec<u8>, b: &Bucket, i: u32) {
    let f = b.items.get(i as usize);
    serde_json::to_writer(out, &(f.name, b.path.as_ref(), f.kind, f.size, f.time)).unwrap();
}
impl RecentRows {
    pub(crate) fn build(dirs: &[Arc<Bucket>], order: &[(u32, u32)]) -> Arc<Self> {
        let mut recent = Self::default();
        let n = order.len().min(32768);
        recent.by_row.reserve(n);
        recent.json.reserve(n * 110);
        for &(d, i) in &order[..n] {
            let start = recent.json.len();
            if start >= 4 * 1024 * 1024 {
                break;
            }
            write_row(&mut recent.json, &dirs[d as usize], i);
            recent
                .by_row
                .insert((d, i), (start as u32, recent.json.len() as u32));
        }
        Arc::new(recent)
    }
    fn get(&self, row: (u32, u32)) -> Option<&[u8]> {
        let &(a, b) = self.by_row.get(&row)?;
        Some(&self.json[a as usize..b as usize])
    }
}

#[derive(Default)]
struct Results {
    id: u64,
    rev: u64,
    dirs: Arc<Vec<Arc<Bucket>>>,
    view: Option<crate::ranked::View>,
    rows: Vec<(u32, u32)>,
    sorted: BTreeSet<usize>,
    overlay: bool,
    sort: String,
    desc: bool,
}
impl Results {
    fn run(db: &Shared, q: &Query) -> Result<Self, String> {
        if let Some((view, rev)) = crate::ranked::View::try_new(db, q) {
            return Ok(Self {
                id: q.id,
                rev,
                view: Some(view),
                ..Default::default()
            });
        }
        let matcher = Matcher::compile(q)?;
        let (dirs, rev, snapshot, replaced) = {
            let state = db.read().unwrap();
            if let Some(s) = &state.ranked {
                let mut dirs = s.dirs.clone();
                let mut replaced = BTreeSet::new();
                if !state.changes.is_empty() {
                    let v = Arc::make_mut(&mut dirs);
                    for key in &state.changes {
                        if let Ok(d) = s
                            .dirs
                            .binary_search_by(|b| b.path.as_ref().cmp(key.as_str()))
                        {
                            replaced.insert(d);
                        }
                        if let Some(b) = state.dirs.get(key.as_str()) {
                            v.push(b.clone())
                        }
                    }
                }
                (dirs, state.revision, Some(s.clone()), replaced)
            } else {
                (
                    Arc::new(state.dirs.values().cloned().collect()),
                    state.revision,
                    None,
                    BTreeSet::new(),
                )
            }
        };
        let mut rows = Vec::new();
        if q.mode == "stars" && q.stars.is_empty() {
            return Ok(Self {
                id: q.id,
                rev,
                ..Self::default()
            });
        }
        let starred_dirs: std::collections::HashSet<&str> = q
            .stars
            .iter()
            .filter_map(|s| s.rfind('\\').map(|i| &s[..=i]))
            .collect();
        let mut full = String::new();
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .saturating_sub(604800);
        let valid_dir = |i: usize, b: &Bucket| {
            !replaced.contains(&i)
                && !q.exclude.hides_dir(&b.path)
                && (q.drive.is_empty() || b.path.starts_with(&q.drive))
                && (q.mode != "stars" || starred_dirs.contains(b.path.as_ref()))
        };
        let mut process = |i: usize, j: usize, b: &Bucket, f: &crate::index::ItemRef<'_>| {
            let include = match q.mode.as_str() {
                "" | "all" => true,
                "recent" => f.time >= since,
                "stars" => q.stars.contains(&format!("{}{}", b.path, f.name)),
                kind => kind == f.kind,
            };
            if include && !q.exclude.hides_item(f) && matcher.check(b, f, &mut full) {
                rows.push((i as u32, j as u32))
            }
        };
        let mut first = 0;
        if let (Some(s), Some(term)) = (&snapshot, crate::ranked::candidate(q)) {
            for id in s.terms.search(&s.dirs, &s.order, term, q.pinyin) {
                let (d, j) = s.order[id as usize];
                let b = &dirs[d as usize];
                if valid_dir(d as usize, b) {
                    process(d as usize, j as usize, b, &b.items.get(j as usize))
                }
            }
            first = s.dirs.len()
        }
        for (i, b) in dirs.iter().enumerate().skip(first) {
            if !valid_dir(i, b) {
                continue;
            }
            for (j, f) in b.items.iter().enumerate() {
                process(i, j, b, &f)
            }
        }
        Ok(Self {
            view: None,
            overlay: !replaced.is_empty() || snapshot.is_some_and(|s| s.dirs.len() < dirs.len()),
            id: q.id,
            rev,
            dirs,
            rows,
            sorted: BTreeSet::new(),
            sort: q.sort.clone(),
            desc: q.desc,
        })
    }
    // Partition around the requested block. Each visited block is fully ordered,
    // so future selections work only on the remaining unsorted intervals.
    fn prepare(&mut self, start: usize) {
        const BLOCK: usize = 160 * 8;
        let left = start / BLOCK * BLOCK;
        if left >= self.rows.len() || self.sorted.contains(&left) {
            return;
        }
        let right = (left + BLOCK).min(self.rows.len());
        let low = self
            .sorted
            .range(..left)
            .next_back()
            .map_or(0, |i| i + BLOCK);
        let high = self
            .sorted
            .range(left..)
            .next()
            .copied()
            .unwrap_or(self.rows.len());
        let dirs = &self.dirs;
        let cmp = |&(u, v): &(u32, u32), &(x, y): &(u32, u32)| {
            let (a, b) = (
                &dirs[u as usize].items.get(v as usize),
                &dirs[x as usize].items.get(y as usize),
            );
            let ord = match self.sort.as_str() {
                "name" => a.name.cmp(&b.name),
                "path" => dirs[u as usize].path.cmp(&dirs[x as usize].path),
                "size" => a.size.cmp(&b.size),
                "kind" => a.ext().cmp(b.ext()),
                _ => a.time.cmp(&b.time),
            };
            (if self.desc { ord.reverse() } else { ord })
                .then_with(|| {
                    if self.overlay {
                        dirs[u as usize].path.cmp(&dirs[x as usize].path)
                    } else {
                        u.cmp(&x)
                    }
                })
                .then_with(|| a.name.cmp(&b.name))
        };
        if left > low {
            self.rows[low..high].select_nth_unstable_by(left - low, cmp);
        }
        if right < high {
            self.rows[left..high].select_nth_unstable_by(right - left, cmp);
        }
        self.rows[left..right].sort_unstable_by(cmp);
        self.sorted.insert(left);
    }
    fn path(&self, index: usize) -> Option<String> {
        if let Some(view) = &self.view {
            let (u, v) = view.fetch(index, 1).1.first().copied()?;
            let b = view.dir(u);
            return Some(format!("{}{}", b.path, b.items.get(v as usize).name));
        }
        self.rows.get(index).map(|&(u, v)| {
            let b = &self.dirs[u as usize];
            format!("{}{}", b.path, b.items.get(v as usize).name)
        })
    }
    fn page(&mut self, start: usize, replace: bool) -> Reply {
        let mut start = start / 160 * 160;
        let (count, hits) = if let Some(view) = &self.view {
            let (count, mut hits) = view.fetch(start, 160);
            if start > 0 && start >= count {
                start = count.saturating_sub(1) / 160 * 160;
                hits = view.fetch(start, 160).1;
            }
            (count, hits)
        } else {
            start = start.min(self.rows.len().saturating_sub(1) / 160 * 160);
            self.prepare(start);
            (
                self.rows.len(),
                self.rows[start..self.rows.len().min(start + 160)].to_vec(),
            )
        };
        // All variable strings go through serde_json, including cached tuples.
        let mut out = Vec::with_capacity(128 + hits.len() * 144);
        write!(
            &mut out,
            r#"{{"type":"page","id":{},"rev":{},"count":{},"start":{},"reset":{},"rows":["#,
            self.id, self.rev, count, start, replace
        )
        .unwrap();
        for (pos, &(d, i)) in hits.iter().enumerate() {
            if pos != 0 {
                out.push(b',');
            }
            if let Some(view) = &self.view {
                if let Some(bytes) = view.recent.get((d, i)) {
                    out.extend_from_slice(bytes);
                } else {
                    write_row(&mut out, view.dir(d), i)
                }
            } else {
                write_row(&mut out, &self.dirs[d as usize], i)
            }
        }
        out.extend_from_slice(b"]}");
        Reply::Page(String::from_utf8(out).unwrap())
    }
}

pub fn status_snapshot(s: &crate::index::Catalog) -> serde_json::Value {
    json!({
        "type":"status", "busy":s.busy, "accelerated":s.accelerated(),
        "building":s.journal.is_some(), "count":s.count, "skipped":s.skipped,
        "scanned":s.scanned, "issues":s.issues, "cache":s.cached,
        "restoring":s.restoring, "checking":s.checking, "upgrading":s.upgrading
    })
}

pub fn worker(db: Shared, send: impl Fn(Reply) + Send + 'static) -> Sender<Request> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut result = Results::default();
        let mut current: Option<Query> = None;
        let mut page = 0;
        let mut last = Instant::now();
        let mut status = Instant::now() - Duration::from_secs(2);
        let mut refresh = false;
        let (mut restoring, mut scan_generation) = {
            let s = db.read().unwrap();
            (s.restoring, s.scan_generation)
        };
        loop {
            let msg = match rx.recv_timeout(Duration::from_millis(if restoring { 40 } else { 200 }))
            {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Disconnected) => return,
                _ => None,
            };
            for message in msg.into_iter().chain(rx.try_iter().take(200)) {
                match message {
                    Request::Search(q) => {
                        current = Some(q);
                        page = 0;
                        refresh = true;
                    }
                    Request::Page(id, start) if id == result.id => {
                        page = start;
                        send(result.page(start, false));
                    }
                    Request::Action(id, n, path, verb) => {
                        if id == result.id && result.path(n).as_deref() == Some(&path) {
                            send(Reply::Action(verb, path))
                        } else {
                            send(Reply::Data(
                                json!({"type":"toast","msg":"列表已更新，请重新选择文件"}),
                            ))
                        }
                    }
                    _ => (),
                }
            }
            if (restoring && !db.read().unwrap().restoring)
                || status.elapsed() > Duration::from_millis(480)
            {
                let s = db.read().unwrap();
                send(Reply::Data(status_snapshot(&s)));
                // A completed scan can fall entirely between two status polls.
                // Keep the same snapshot across ordinary filesystem events.
                if (restoring && !s.restoring) || scan_generation != s.scan_generation {
                    scan_generation = s.scan_generation;
                    refresh = true;
                }
                restoring = s.restoring;
                let delay = if s.busy {
                    1100
                } else if s.accelerated() {
                    350
                } else {
                    1100
                };
                if result.rev != s.revision
                    && current.as_ref().is_some_and(|q| !q.text.trim().is_empty())
                    && last.elapsed() > Duration::from_millis(delay)
                {
                    refresh = true
                }
                status = Instant::now();
            }
            if !refresh {
                continue;
            }
            refresh = false;
            let Some(q) = current.as_ref() else { continue };
            match Results::run(&db, q) {
                Ok(r) => {
                    result = r;
                    send(result.page(page, true))
                }
                Err(e) => {
                    send(Reply::Data(json!({"type":"error","id":q.id,"msg":e})));
                    current = None;
                    result = Results::default()
                }
            }
            last = Instant::now();
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::{Catalog, Item};
    use std::sync::RwLock;
    fn fixture(n: usize) -> Shared {
        let mut state = Catalog::default();
        for k in 0..n {
            let path = format!("D:\\test\\{k}\\");
            let items = (0..100)
                .map(|j| {
                    let i = k * 100 + j;
                    let value = (i * 7919 + 73) % (n * 100);
                    Item::new(format!("report_{i:08}.txt"), false, value as u64, 0)
                })
                .collect();
            state.dirs.insert(
                path.clone().into(),
                Arc::new(Bucket {
                    stamp: 0,
                    path: path.into(),
                    items,
                }),
            );
        }
        Arc::new(RwLock::new(state))
    }
    #[test]
    fn jump_between_pages() {
        let db = fixture(101);
        for desc in [true, false] {
            let q = Query {
                sort: "size".into(),
                desc,
                ..Default::default()
            };
            let mut r = Results::run(&db, &q).unwrap();
            for i in [5280, 9920, 0, 7680, 1280, 2880, 6400, 4000] {
                r.page(i, false);
            }
            for (i, &(d, f)) in r.rows.iter().enumerate() {
                assert_eq!(
                    r.dirs[d as usize].items.get(f as usize).size,
                    if desc { 10099 - i as u64 } else { i as u64 }
                );
            }
        }
    }
    #[test]
    fn million_entries() {
        let db = fixture(10_000);
        for (search, expect) in [
            ("", 1_000_000),
            ("report_0099", 10_000),
            ("ext:txt size:>999900", 99),
        ] {
            let q = Query {
                text: search.into(),
                sort: "size".into(),
                desc: true,
                ..Default::default()
            };
            let now = Instant::now();
            let mut r = Results::run(&db, &q).unwrap();
            r.page(0, true);
            eprintln!(
                "1M entries: {search:?}, search + first page {:?}",
                now.elapsed()
            );
            assert_eq!(r.rows.len(), expect)
        }
    }
}

#[cfg(test)]
mod parity {
    use super::*;
    use crate::{
        index::{Catalog, Item},
        ranked,
    };
    use std::sync::RwLock;

    fn bucket(name: &str, n: usize, shift: usize) -> Bucket {
        let mut items = Vec::new();
        for i in 0..n {
            let suffix = match (i + shift) % 6 {
                0 => "报告_设计.docx",
                1 => "Notes.txt",
                2 => "MY_REPORT.md",
                3 => "旅行照片.jpg",
                4 => "项目资料",
                _ => "user_settings.json",
            };
            items.push(Item::new(
                format!("{i:04}_{suffix}"),
                (i + shift) % 6 == 4,
                (i * 1132) as u64,
                ((i + shift) * 143 % 95) as u64,
            ));
        }
        Bucket {
            stamp: 0,
            path: name.into(),
            items: items.into(),
        }
    }
    fn create() -> Shared {
        let mut db = Catalog::default();
        for d in 0..17 {
            db.put(bucket(&format!("D:\\{d:02}\\"), 159, d))
        }
        Arc::new(RwLock::new(db))
    }
    fn alter(db: &Shared) {
        let mut w = db.write().unwrap();
        w.forget("D:\\03\\");
        w.put(bucket("D:\\14\\", 591, 17));
        w.put(bucket("D:\\01_A\\", 507, 22));
        w.put(bucket("E:\\新增\\", 27, 7));
    }
    fn verify(db: &Shared, reference: &Shared) {
        for text in [
            "",
            "rt",
            "rep",
            "REPORT",
            "settings",
            "0003",
            "报告",
            "bg",
            "sheji",
            "📚",
            "旅",
            "空结果",
            "*.txt",
            "*.json",
            "ext:jpg",
            "ext:docx;txt;md",
            "ext:txt;txt",
            "file:",
            "folder:",
            "report !md",
            "file: report",
            "file: !folder:",
            "项目 !file:",
            "file: ext:jpg",
            "docx 0000",
            "Design !rep",
            "!md file:",
            "folder: 项目",
            "*.docx | *.jpg",
            "re !user",
            "\"MY_REPORT\"",
            "size:>=50kb notes",
            "path:新增",
        ] {
            for (sort, desc, mode) in [
                ("time", true, "all"),
                ("time", true, "doc"),
                ("time", true, "folder"),
                ("size", false, "doc"),
                ("path", true, "all"),
                ("name", true, "folder"),
            ] {
                let q = Query {
                    sort: sort.into(),
                    desc,
                    mode: mode.into(),
                    pinyin: true,
                    text: text.to_string(),
                    ..Default::default()
                };
                let mut fast = Results::run(db, &q).unwrap();
                let mut slow = Results::run(reference, &q).unwrap();
                for start in [0, 160, 800, 320, 5000] {
                    let decode = |reply| match reply {
                        Reply::Page(s) => {
                            let mut v = serde_json::from_str::<Value>(&s).unwrap();
                            v["rev"] = json!(0);
                            v
                        }
                        _ => panic!("unexpected response"),
                    };
                    let a = decode(fast.page(start, true));
                    let b = decode(slow.page(start, true));
                    assert!(a==b,"different results for {text:?}/{sort}/{mode}, page {start} (counts {} and {})",a["count"],b["count"]);
                }
            }
        }
    }
    #[test]
    fn clean_and_changed_directory_parity() {
        let (db, reference) = (create(), create());
        ranked::build(&db);
        verify(&db, &reference);
        alter(&db);
        alter(&reference);
        verify(&db, &reference);
        ranked::build(&db);
        verify(&db, &reference);
    }
    #[test]
    fn drive_filter_survives_cross_drive_changes() {
        let (db, reference) = (create(), create());
        ranked::build(&db);
        alter(&db);
        alter(&reference);
        for drive in ["D:\\", "E:\\", "Y:\\"] {
            for text in ["", "file:", "folder:", "报告", "*.jpg", "file: report"] {
                let q = Query {
                    sort: "time".into(),
                    desc: true,
                    drive: drive.into(),
                    text: text.into(),
                    ..Default::default()
                };
                let page = |db: &Shared| {
                    let Reply::Page(s) = Results::run(db, &q).unwrap().page(0, true) else {
                        panic!("missing page")
                    };
                    let mut v = serde_json::from_str::<Value>(&s).unwrap();
                    v["rev"] = json!(0);
                    v
                };
                assert_eq!(page(&db), page(&reference), "{drive} {text}");
            }
        }
    }
    #[test]
    fn suffix_filter_keeps_counts_pages_and_live_results_consistent() {
        let (fast, slow) = (create(), create());
        let seed = |db: &Shared| {
            let mut w = db.write().unwrap();
            for (path, names) in [
                (
                    r"D:\repo\",
                    vec![
                        (".git", true),
                        (".gitignore", false),
                        ("x.Git", false),
                        ("keep.git.bak", false),
                        ("a.tar.GZ", false),
                        ("b.gz", false),
                        ("test.备份", false),
                    ],
                ),
                (r"D:\repo\.git\objects\", vec![("internal.txt", false)]),
                (r"D:\repo\.github\", vec![("workflow.yml", false)]),
            ] {
                w.put(Bucket {
                    path: path.into(),
                    stamp: 0,
                    items: names
                        .into_iter()
                        .map(|(name, folder)| Item::new(name.into(), folder, 1, 999))
                        .collect(),
                });
            }
        };
        seed(&fast);
        seed(&slow);
        ranked::build(&fast);
        let mut q = Query {
            sort: "time".into(),
            desc: true,
            ..Default::default()
        };
        let names = |q: &Query| {
            let mut result = Results::run(&fast, q).unwrap();
            let Reply::Page(s) = result.page(0, true) else {
                unreachable!()
            };
            serde_json::from_str::<Value>(&s).unwrap()["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r[0].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        q.exclude.suffixes = vec![".git".into(), ".tar.gz".into(), ".备份".into()];
        let found = names(&q);
        for keep in [
            ".git",
            ".gitignore",
            "keep.git.bak",
            "internal.txt",
            "workflow.yml",
            "b.gz",
        ] {
            assert!(found.iter().any(|x| x == keep), "{keep}");
        }
        for hidden in ["x.Git", "a.tar.GZ", "test.备份"] {
            assert!(!found.iter().any(|x| x == hidden), "{hidden}");
        }
        q.exclude.folders = true;
        let found = names(&q);
        assert!(!found.iter().any(|x| x == ".git" || x == "internal.txt"));
        assert!(found.iter().any(|x| x == "workflow.yml"));
        q.regex = true;
        q.text = r"^x\.Git$|^internal".into();
        assert!(names(&q).is_empty());
        q.regex = false;
        q.text = "ext:git | internal".into();
        assert!(names(&q).is_empty());
        q.text.clear();
        q.exclude
            .suffixes
            .extend([".TXT".into(), ".json".into(), ".jpg".into(), ".TXT".into()]);
        for phase in 0..3 {
            if phase == 1 {
                for db in [&fast, &slow] {
                    alter(db);
                    let mut w = db.write().unwrap();
                    w.put(bucket(r"D:\repo\.git\objects\", 527, 1));
                }
            }
            if phase == 2 {
                ranked::build(&fast);
            }
            for text in [
                "",
                "report",
                "file:",
                "folder:",
                "ext:txt;md",
                "*.txt",
                "!folder: report",
                "设计",
                "path:repo",
            ] {
                q.text = text.into();
                let mut a = Results::run(&fast, &q).unwrap();
                let mut b = Results::run(&slow, &q).unwrap();
                if text.is_empty() {
                    assert!(a.view.is_some());
                }
                for start in [0, 160, 960, 320, 50000] {
                    let decode = |r: Reply| {
                        let Reply::Page(s) = r else { unreachable!() };
                        let mut v = serde_json::from_str::<Value>(&s).unwrap();
                        v["rev"] = json!(0);
                        v
                    };
                    assert_eq!(
                        decode(a.page(start, true)),
                        decode(b.page(start, true)),
                        "{phase} {text} {start}"
                    );
                }
            }
        }
        q.exclude.suffixes.clear();
        q.text = "x.Git".into();
        assert_eq!(names(&q), ["x.Git"]);
    }

    #[test]
    fn actions_follow_the_snapshot_that_was_displayed() {
        let db = create();
        ranked::build(&db);
        let q = Query {
            sort: "time".into(),
            desc: true,
            text: "报告".into(),
            ..Default::default()
        };
        let stable = Results::run(&db, &q).unwrap();
        let before = stable.path(160).unwrap();
        db.write().unwrap().forget("D:\\");
        assert_eq!(stable.path(160).unwrap(), before);
        assert!(Results::run(&db, &q).unwrap().path(0).is_none());
    }
}

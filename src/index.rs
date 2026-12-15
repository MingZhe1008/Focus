//! Immutable directory snapshots. Search never waits on directory I/O.
use crate::query::category;
pub(crate) use crate::records::freeze_catalog;
pub use crate::records::{ItemRef, Items};
use pinyin::ToPinyin;
use std::{
    collections::{BTreeMap, BTreeSet, HashSet, VecDeque},
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Sender},
        Arc, RwLock,
    },
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};
use windows::{
    core::HSTRING,
    Win32::{Foundation::CloseHandle, Storage::FileSystem::*},
};

#[derive(PartialEq)]
pub struct Item {
    pub name: Box<str>,
    pub folder: bool,
    pub size: u64,
    pub time: u64,
    pub kind: &'static str,
    pub phonetic: Option<Box<str>>,
}
impl Item {
    pub fn new(name: String, folder: bool, size: u64, time: u64) -> Self {
        let kind = if folder {
            "folder"
        } else {
            category(
                &name
                    .rsplit_once('.')
                    .map(|x| x.1)
                    .unwrap_or("")
                    .to_ascii_lowercase(),
            )
        };
        let phonetic = if name.is_ascii() {
            None
        } else {
            let (mut full, mut initials) = (String::new(), String::new());
            for c in name.chars() {
                if let Some(py) = c.to_pinyin() {
                    let s = py.plain();
                    full.push_str(s);
                    initials.push(s.as_bytes()[0] as char)
                } else {
                    initials.push(c);
                    full.push(c)
                }
            }
            (full != name).then(|| format!("{full} {initials}").into_boxed_str())
        };
        Self {
            name: name.into(),
            folder,
            size,
            time,
            kind,
            phonetic,
        }
    }
    pub fn ext(&self) -> &str {
        self.name.rsplit_once('.').map(|p| p.1).unwrap_or("")
    }
}
pub struct Bucket {
    pub stamp: u64,
    pub path: Arc<str>,
    pub items: Items,
}
type Map = BTreeMap<Arc<str>, Arc<Bucket>>;
#[derive(Default)]
pub struct Catalog {
    pub dirs: Map,
    pub revision: u64,
    pub(crate) scan_generation: u64,
    pub count: usize,
    pub scanned: usize,
    pub busy: bool,
    pub skipped: usize,
    pub issues: Vec<String>,
    pub cached: bool,
    pub restoring: bool,
    pub upgrading: bool,
    pub checking: bool,
    pub(crate) ranked: Option<Arc<crate::ranked::Ranked>>,
    pub(crate) changes: BTreeSet<String>,
    // Collect concurrent writes while the next immutable index is being built.
    pub(crate) journal: Option<BTreeSet<String>>,
}
pub type Shared = Arc<RwLock<Catalog>>;
impl Catalog {
    fn changed(&mut self, path: &str) {
        if self.ranked.is_some() {
            self.changes.insert(path.to_owned());
        }
        if let Some(delta) = self.journal.as_mut() {
            delta.insert(path.to_owned());
        }
        self.revision += 1;
    }
    pub fn accelerated(&self) -> bool {
        self.ranked.is_some()
    }
    pub fn index_bytes(&self) -> usize {
        self.ranked.as_ref().map_or(0, |s| s.memory_bytes())
    }
    pub(crate) fn put(&mut self, b: Bucket) {
        if self
            .dirs
            .get(&b.path)
            .is_some_and(|old| old.stamp == b.stamp && old.items == b.items)
        {
            return;
        }
        self.changed(&b.path);
        self.count += b.items.len();
        if let Some(old) = self.dirs.insert(b.path.clone(), Arc::new(b)) {
            self.count -= old.items.len()
        }
    }
    pub(crate) fn forget(&mut self, prefix: &str) {
        let keys: Vec<_> = self
            .dirs
            .range::<str, _>((
                std::ops::Bound::Included(prefix),
                std::ops::Bound::Unbounded,
            ))
            .map(|x| x.0)
            .take_while(|k| k.starts_with(prefix))
            .cloned()
            .collect();
        for k in keys {
            self.count -= self.dirs.remove(&k).unwrap().items.len();
            self.changed(&k);
        }
    }
}
pub fn fixed_drives() -> Vec<PathBuf> {
    let bits = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| bits & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i as u8) as char)))
        .filter(|p| unsafe { GetDriveTypeW(&HSTRING::from(p.as_path())) == 3 })
        .collect()
}
pub(crate) fn key(dir: &Path) -> String {
    format!("{}\\", dir.display().to_string().trim_end_matches('\\'))
}
// Explorer's protected entries carry both bits. Hidden alone is common in
// ordinary user folders, so neither attribute is sufficient by itself.
fn protected(attributes: u32) -> bool {
    const MASK: u32 = FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0;
    attributes & MASK == MASK
}

fn read(dir: &Path, hidden: &Path) -> io::Result<(Bucket, Vec<PathBuf>)> {
    let metadata = fs::symlink_metadata(dir)?;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "reparse point"));
    }
    let mut next = Vec::new();
    let mut items = Items::default();
    for entry in fs::read_dir(dir)?.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        // Filter before enqueueing subdirectories or constructing search keys.
        // The selected root (including a drive root) is a traversal boundary.
        if protected(meta.file_attributes()) {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let folder = meta.is_dir();
        if folder {
            let p = entry.path();
            if p == hidden
                || name.eq_ignore_ascii_case("$Recycle.Bin")
                || name.eq_ignore_ascii_case("System Volume Information")
            {
                continue;
            }
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
                next.push(p)
            }
        }
        let time = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        items.push(Item::new(name, folder, meta.len(), time));
    }
    Ok((
        Bucket {
            stamp: metadata.last_write_time(),
            path: key(dir).into(),
            items,
        },
        next,
    ))
}

pub enum Event {
    Full,
    Dirty(PathBuf),
    WatchFailed(String),
}
fn watch(root: PathBuf, tx: Sender<Event>, hidden: PathBuf) -> windows::core::Result<()> {
    // One blocking handle per local volume. Never request write access.
    unsafe {
        let handle = CreateFileW(
            &HSTRING::from(root.as_path()),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )?;
        let mut storage = vec![0u32; 16384];
        loop {
            let mut read = 0;
            let r = ReadDirectoryChangesW(
                handle,
                storage.as_mut_ptr().cast(),
                65536,
                true,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_ATTRIBUTES
                    | FILE_NOTIFY_CHANGE_SIZE
                    | FILE_NOTIFY_CHANGE_LAST_WRITE,
                Some(&mut read),
                None,
                None,
            );
            if let Err(e) = r {
                let _ = CloseHandle(handle);
                return Err(e);
            }
            if read == 0 {
                let _ = tx.send(Event::Full);
                continue;
            }
            let mut at = 0;
            let mut batch = HashSet::new();
            while at + 12 <= read as usize {
                let bytes = storage[at / 4 + 2] as usize;
                if bytes % 2 != 0 || at + 12 + bytes > read as usize {
                    break;
                }
                let name = std::slice::from_raw_parts(
                    storage.as_ptr().add(at / 4 + 3).cast::<u16>(),
                    bytes / 2,
                );
                let file = root.join(String::from_utf16_lossy(name));
                if !file.starts_with(&hidden) {
                    if let Some(dir) = file.parent() {
                        batch.insert(dir.to_owned());
                    }
                }
                let next = storage[at / 4] as usize;
                if next == 0 || next % 4 != 0 {
                    break;
                }
                at += next;
            }
            for p in batch {
                if tx.send(Event::Dirty(p)).is_err() {
                    let _ = CloseHandle(handle);
                    return Ok(());
                }
            }
        }
    }
}

// A full pass keeps old results searchable until every root is accounted for.
fn scan(shared: &Shared, roots: &[PathBuf], hidden: &Path) {
    let mut pending = HashSet::new();
    {
        let mut state = shared.write().unwrap();
        state.busy = true;
        state.skipped = 0;
        state.scanned = 0;
        pending.extend(state.dirs.keys().cloned());
    }
    let (tx, rx) = mpsc::sync_channel(256);
    thread::scope(|s| {
        for r in roots {
            let tx = tx.clone();
            s.spawn(move || {
                let mut queue = VecDeque::from([r.clone()]);
                while let Some(p) = queue.pop_front() {
                    let b = read(&p, hidden).ok().map(|(bucket, children)| {
                        queue.extend(children);
                        bucket
                    });
                    if tx.send(b).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        for bucket in rx {
            let mut state = shared.write().unwrap();
            if let Some(b) = bucket {
                pending.remove(&b.path);
                state.scanned += b.items.len();
                state.put(b)
            } else {
                state.skipped += 1
            }
        }
    });
    let mut state = shared.write().unwrap();
    for p in pending {
        if let Some(b) = state.dirs.remove(&p) {
            state.changed(&p);
            state.count -= b.items.len()
        }
    }
    state.cached = false;
    state.revision += 1;
}

fn refresh(shared: &Shared, dir: PathBuf, hidden: &Path) {
    let mut todo = vec![dir];
    while let Some(p) = todo.pop() {
        let k = key(&p);
        let prior = shared.read().unwrap().dirs.get(k.as_str()).cloned();
        let Ok((b, children)) = read(&p, hidden) else {
            shared.write().unwrap().forget(&k);
            continue;
        };
        let mut state = shared.write().unwrap();
        let current: HashSet<_> = children.iter().map(|p| key(p)).collect();
        if let Some(old) = prior {
            for item in old.items.iter().filter(|f| f.folder) {
                let child = format!("{k}{}\\", item.name);
                if !current.contains(&child) {
                    state.forget(&child)
                }
            }
        }
        for child in children {
            if !state.dirs.contains_key(key(&child).as_str()) {
                todo.push(child)
            }
        }
        state.put(b);
    }
}
// Iterate by key instead of copying all directory names just to check metadata.
// Resolve only keys still present after a parent rename or permission change.
fn inspect_batch(
    db: &Shared,
    hidden: &Path,
    cursor: &mut String,
    limit: usize,
    audit: bool,
) -> bool {
    use std::ops::Bound::{Excluded, Unbounded};
    let entries: Vec<_> = db
        .read()
        .unwrap()
        .dirs
        .range::<str, _>((Excluded(cursor.as_str()), Unbounded))
        .take(limit)
        .map(|(_, b)| b.clone())
        .collect();
    let started = Instant::now();
    let done = entries.len() < limit;
    for b in entries {
        cursor.clear();
        cursor.push_str(&b.path);
        if !db
            .read()
            .unwrap()
            .dirs
            .get(&b.path)
            .is_some_and(|v| Arc::ptr_eq(v, &b))
        {
            continue;
        }
        let dir = Path::new(b.path.as_ref());
        let unchanged = !audit
            && fs::symlink_metadata(dir).is_ok_and(|meta| {
                meta.is_dir()
                    && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
                    && b.stamp != 0
                    && b.stamp == meta.last_write_time()
            });
        if !unchanged {
            refresh(db, dir.to_owned(), hidden)
        }
        if started.elapsed() >= Duration::from_millis(40) {
            return false;
        }
    }
    done
}
fn checkpoint(store: &mut crate::cache::Store, db: &Shared, roots: &[PathBuf]) -> u64 {
    let rev = db.read().unwrap().revision;
    const ERROR: &str = "无法保存本地索引，请检查可用空间与目录权限";
    let failed = store.save(db, roots).is_err();
    let mut s = db.write().unwrap();
    s.issues.retain(|v| v != ERROR);
    if failed {
        s.issues.push(ERROR.into());
        0
    } else {
        rev
    }
}

pub fn start(roots: Vec<PathBuf>, hidden: PathBuf) -> (Shared, Sender<Event>) {
    let mut store = crate::cache::Store::new(&hidden);
    // All profiles share the private scratch directory. Never feed temporary
    // mappings back into the index if the user scans an ancestor of it.
    let app_data = hidden
        .parent()
        .filter(|p| p.ends_with("FocusSearch"))
        .unwrap_or(&hidden)
        .to_owned();
    let legacy = [hidden.join("index-v2.dat"), hidden.join("index-v1.dat")];
    let restoring = store.exists() || legacy.iter().any(|p| p.is_file());
    let shared = Arc::new(RwLock::new(Catalog {
        busy: !restoring,
        restoring,
        ..Default::default()
    }));
    let (tx, rx) = mpsc::channel();
    // Queue notifications even while the snapshot is loading.
    for root in roots.clone() {
        let (tx, hidden) = (tx.clone(), app_data.clone());
        thread::spawn(move || {
            if watch(root.clone(), tx.clone(), hidden).is_err() {
                let _ = tx.send(Event::WatchFailed(root.display().to_string()));
            }
        });
    }
    let db = shared.clone();
    let bookmark = hidden.join("index-v3.cursor");
    let hidden = app_data;
    thread::spawn(move || {
        let mut full = true;
        let mut checking = false;
        let mut cursor = String::new();
        if let Ok(mut snapshot) = store.load(&roots) {
            snapshot.checking = true;
            *db.write().unwrap() = snapshot;
            checking = true;
            full = false;
            for root in &roots {
                if !db.read().unwrap().dirs.contains_key(key(root).as_str()) {
                    refresh(&db, root.clone(), &hidden)
                }
            }
        } else {
            // Older snapshots lack attributes. Serve only freshly verified
            // entries during migration, even if a v1/v2 file is still present.
            let mut s = db.write().unwrap();
            s.restoring = false;
            s.upgrading = restoring;
            s.busy = true;
        }
        let mut dirty = HashSet::new();
        let mut saved = Instant::now();
        let mut saved_revision = db.read().unwrap().revision;
        let mut checkpoint_delay = Duration::from_secs(30);
        let mut pending_since: Option<Instant> = None;
        // The parent directory's timestamp may survive an in-place edit to
        // an existing file while Focus was closed. Independently rotate a
        // small, resumable metadata audit. No whole-tree walk at each launch.
        let mut audit_cursor = fs::metadata(&bookmark)
            .ok()
            .filter(|m| m.len() <= 131072)
            .and_then(|_| fs::read_to_string(&bookmark).ok())
            .unwrap_or_default();
        let mut audit_at = Instant::now() + Duration::from_secs(3);
        let mut bookmarked = Instant::now();
        loop {
            if full {
                checking = false;
                db.write().unwrap().checking = false;
                scan(&db, &roots, &hidden);
                crate::ranked::build(&db);
                saved_revision = checkpoint(&mut store, &db, &roots);
                {
                    let mut state = db.write().unwrap();
                    state.upgrading = false;
                    state.busy = false;
                    state.scan_generation += 1;
                }
                full = false;
                saved = Instant::now();
            }
            let delay = if checking {
                Duration::from_millis(3)
            } else {
                Duration::from_millis(200)
            };
            let first = match rx.recv_timeout(delay) {
                Ok(event) => Some(event),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            for ev in first.into_iter().chain(rx.try_iter().take(50000)) {
                match ev {
                    Event::Full => full = true,
                    Event::WatchFailed(p) => db
                        .write()
                        .unwrap()
                        .issues
                        .push(format!("{p} 无法监听，请手动刷新")),
                    Event::Dirty(p) => {
                        dirty.insert(p);
                        pending_since.get_or_insert_with(Instant::now);
                    }
                }
            }
            if full {
                dirty.clear();
                pending_since = None;
                continue;
            }
            if pending_since.is_some_and(|since| since.elapsed() >= Duration::from_millis(300)) {
                pending_since = None;
                for p in dirty.drain() {
                    if db.read().unwrap().dirs.contains_key(key(&p).as_str()) {
                        refresh(&db, p, &hidden)
                    }
                }
            }
            if checking && inspect_batch(&db, &hidden, &mut cursor, 512, false) {
                checking = false;
                db.write().unwrap().checking = false;
            }
            if Instant::now() >= audit_at {
                let done = inspect_batch(&db, &hidden, &mut audit_cursor, 64, true);
                if done {
                    audit_cursor.clear();
                }
                if done || bookmarked.elapsed() >= Duration::from_secs(20) {
                    let _ = fs::write(&bookmark, &audit_cursor);
                    bookmarked = Instant::now();
                }
                audit_at = Instant::now()
                    + if done {
                        Duration::from_secs(300)
                    } else {
                        Duration::from_millis(500)
                    };
            }
            if !checking {
                crate::ranked::schedule(&db, false);
            }
            let changed = db.read().unwrap().revision != saved_revision;
            if changed && saved.elapsed() >= checkpoint_delay {
                let before = store.current(&db);
                saved_revision = checkpoint(&mut store, &db, &roots);
                saved = Instant::now();
                checkpoint_delay = if before {
                    Duration::from_secs(30)
                } else {
                    Duration::from_secs(600)
                };
            }
        }
    });
    (shared, tx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_hidden_system_entries_are_protected() {
        let h = FILE_ATTRIBUTE_HIDDEN.0;
        let s = FILE_ATTRIBUTE_SYSTEM.0;
        for extra in [0, FILE_ATTRIBUTE_ARCHIVE.0, FILE_ATTRIBUTE_DIRECTORY.0] {
            assert!(!protected(extra));
            assert!(!protected(extra | h));
            assert!(!protected(extra | s));
            assert!(protected(extra | h | s));
        }
    }

    #[test]
    fn offline_changes_and_in_place_edit_without_rebuild() {
        let dir = std::env::temp_dir().join(format!(
            "focus-check-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = dir.join("root");
        let a = root.join("folder");
        let original = a.join("test.txt");
        fs::create_dir_all(&a).unwrap();
        fs::write(&original, b"before").unwrap();
        let db = Shared::default();
        let roots = [root.clone()];
        scan(&db, &roots, &dir);
        crate::ranked::build(&db);
        let mut store = crate::cache::Store::new(&dir);
        store.save(&db, &roots).unwrap();
        let new_folder = a.join("new");
        let extra = new_folder.join("extra.jpg");
        fs::create_dir(&new_folder).unwrap();
        fs::write(&extra, b"image").unwrap();
        let db = Arc::new(RwLock::new(store.load(&roots).unwrap()));
        let mut cursor = String::new();
        while !inspect_batch(&db, &dir, &mut cursor, 1, false) {}
        assert_eq!(db.read().unwrap().count, 4);
        fs::write(&original, b"changed").unwrap();
        cursor.clear();
        while !inspect_batch(&db, &dir, &mut cursor, 2, true) {}
        assert!(db
            .read()
            .unwrap()
            .dirs
            .get(key(&a).as_str())
            .unwrap()
            .items
            .iter()
            .any(|item| item.name == "test.txt" && item.size == 7));
        assert!(store.current(&db));
        fs::remove_file(extra).unwrap();
        fs::remove_dir(new_folder).unwrap();
        fs::remove_file(original).unwrap();
        fs::remove_dir(a).unwrap();
        fs::remove_dir(root).unwrap();
        fs::remove_file(dir.join("index-v3.dat")).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn directory_move() {
        let dir = std::env::temp_dir().join(format!(
            "focus-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let files = dir.join("资料");
        let sub = files.join("草稿");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("报告.pdf"), b"test").unwrap();
        let db = Shared::default();
        let hidden = dir.join("data");
        let roots = [files.clone()];
        scan(&db, &roots, &hidden);
        assert_eq!(db.read().unwrap().count, 2);
        let dest = files.join("归档");
        fs::rename(&sub, &dest).unwrap();
        refresh(&db, files.clone(), &hidden);
        let state = db.read().unwrap();
        assert_eq!(state.count, 2);
        assert!(
            state.dirs.contains_key(key(&dest).as_str())
                && !state.dirs.contains_key(key(&sub).as_str())
        );
        drop(state);
        fs::remove_file(dest.join("报告.pdf")).unwrap();
        fs::remove_dir(dest).unwrap();
        fs::remove_dir(files).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

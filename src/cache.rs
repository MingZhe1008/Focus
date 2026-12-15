//! Versioned on-disk snapshots of the immutable index. A separately replaceable
//! overlay stores only the folders changed since that particular snapshot.
//! Numeric fields are little endian; no native Rust object is memory-mapped.
use crate::{
    accelerator::Accelerator,
    facets::Facets,
    index::{key, Bucket, Catalog, Items, Shared},
    ranked::Ranked,
};
use std::{
    collections::hash_map::DefaultHasher,
    fs::{self, File},
    hash::Hasher,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Weak},
    time::{SystemTime, UNIX_EPOCH},
};

const BLOCK: usize = 1 << 20;
// 3.1 indexed protected entries without storing the attributes needed to filter them.
const MAGIC: &[u8; 8] = b"FOCUS3.2";
pub(crate) const KINDS: &[&str] = &[
    "folder", "doc", "image", "video", "music", "archive", "app", "code", "other",
];
pub(crate) fn check(ok: bool) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

// Each frame is checked before any of its bytes are interpreted as lengths.
// This is corruption detection, not authentication. All decoded ranges are
// still checked independently. Bind the ordinal to prevent block reordering.
fn checksum(index: u64, buf: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    h.write_u64(index);
    h.write(buf);
    h.finish()
}
pub(crate) struct Output {
    file: File,
    buf: Vec<u8>,
    frame: u64,
}
impl Output {
    fn frame(&mut self) -> io::Result<()> {
        self.file
            .write_all(&(self.buf.len() as u32).to_le_bytes())?;
        self.file
            .write_all(&checksum(self.frame, &self.buf).to_le_bytes())?;
        self.file.write_all(&self.buf)?;
        self.buf.clear();
        self.frame += 1;
        Ok(())
    }
    pub fn bytes(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            if self.buf.len() == BLOCK {
                self.frame()?
            }
            let n = (BLOCK - self.buf.len()).min(bytes.len());
            self.buf.extend_from_slice(&bytes[..n]);
            bytes = &bytes[n..];
        }
        Ok(())
    }
    pub fn byte(&mut self, v: u8) -> io::Result<()> {
        if self.buf.len() == BLOCK {
            self.frame()?
        }
        self.buf.push(v);
        Ok(())
    }
    pub fn word(&mut self, v: u32) -> io::Result<()> {
        self.bytes(&v.to_le_bytes())
    }
    pub fn wide(&mut self, v: u64) -> io::Result<()> {
        self.bytes(&v.to_le_bytes())
    }
    pub fn count(&mut self, n: usize) -> io::Result<()> {
        check(n <= u32::MAX as usize)?;
        self.word(n as u32)
    }
    pub fn text(&mut self, v: &str) -> io::Result<()> {
        self.count(v.len())?;
        self.bytes(v.as_bytes())
    }
    pub fn kind(&mut self, kind: &str) -> io::Result<()> {
        let i = KINDS
            .iter()
            .position(|v| *v == kind)
            .ok_or(io::ErrorKind::InvalidData)?;
        self.byte(i as u8)
    }
    fn bucket(&mut self, b: &Bucket) -> io::Result<()> {
        self.text(&b.path)?;
        self.wide(b.stamp)?;
        self.count(b.items.len())?;
        for f in b.items.iter() {
            self.kind(f.kind)?;
            self.wide(f.size)?;
            self.wide(f.time)?;
            self.text(f.name)?;
            self.text(f.phonetic.unwrap_or(""))?;
        }
        Ok(())
    }
}
pub(crate) struct Input {
    file: File,
    buf: Vec<u8>,
    at: usize,
    frame: u64,
    remaining: u64,
}
impl Input {
    fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let remaining = file.metadata()?.len();
        Ok(Self {
            file,
            remaining,
            buf: Vec::with_capacity(BLOCK),
            at: 0,
            frame: 0,
        })
    }
    fn fill(&mut self) -> io::Result<()> {
        let mut header = [0; 12];
        self.file.read_exact(&mut header)?;
        let n = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
        check(n != 0 && n <= BLOCK && self.remaining >= 12 + n as u64)?;
        self.buf.resize(n, 0);
        self.file.read_exact(&mut self.buf)?;
        check(checksum(self.frame, &self.buf).to_le_bytes() == header[4..])?;
        self.frame += 1;
        self.remaining -= 12 + n as u64;
        self.at = 0;
        Ok(())
    }
    fn end(self) -> io::Result<()> {
        check(self.remaining == 0 && self.at == self.buf.len())
    }
    fn read_into(&mut self, mut out: &mut [u8]) -> io::Result<()> {
        while !out.is_empty() {
            if self.at == self.buf.len() {
                self.fill()?
            }
            let n = (self.buf.len() - self.at).min(out.len());
            out[..n].copy_from_slice(&self.buf[self.at..self.at + n]);
            self.at += n;
            out = &mut out[n..];
        }
        Ok(())
    }
    #[inline]
    fn read<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        if self.at + N <= self.buf.len() {
            let i = self.at;
            self.at += N;
            Ok(self.buf[i..self.at].try_into().unwrap())
        } else {
            let mut out = [0; N];
            self.read_into(&mut out)?;
            Ok(out)
        }
    }
    pub fn byte(&mut self) -> io::Result<u8> {
        Ok(self.read::<1>()?[0])
    }
    pub fn word(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.read()?))
    }
    pub fn wide(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.read()?))
    }
    pub fn count(&mut self, max: usize, min_bytes: usize) -> io::Result<usize> {
        let n = self.word()? as usize;
        let left = self.remaining + (self.buf.len() - self.at) as u64;
        check(n <= max && (n as u64).saturating_mul(min_bytes as u64) <= left)?;
        Ok(n)
    }
    pub fn bytes(&mut self, n: usize) -> io::Result<Vec<u8>> {
        let mut data = Vec::with_capacity(n.min(BLOCK));
        while data.len() < n {
            if self.at == self.buf.len() {
                self.fill()?
            }
            let take = (n - data.len()).min(self.buf.len() - self.at);
            data.extend_from_slice(&self.buf[self.at..self.at + take]);
            self.at += take;
        }
        Ok(data)
    }
    pub fn text(&mut self, max: usize) -> io::Result<String> {
        let n = self.count(max, 1)?;
        String::from_utf8(self.bytes(n)?).map_err(|_| io::ErrorKind::InvalidData.into())
    }
    pub fn kind(&mut self) -> io::Result<&'static str> {
        KINDS
            .get(self.byte()? as usize)
            .copied()
            .ok_or(io::ErrorKind::InvalidData.into())
    }
    fn path(&mut self, roots: &[PathBuf]) -> io::Result<String> {
        let path = self.text(131072)?;
        let p = Path::new(&path);
        check(
            path.ends_with('\\')
                && !path.contains('\0')
                && roots.iter().any(|root| p.starts_with(root))
                && !p
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir)),
        )?;
        Ok(path)
    }
    fn bucket(&mut self, roots: &[PathBuf]) -> io::Result<Bucket> {
        let path = self.path(roots)?;
        let stamp = self.wide()?;
        let n = self.count(u32::MAX as usize, 26)?;
        let mut items = Items::with_capacity(n.min(65536));
        for _ in 0..n {
            let kind = self.kind()?;
            let size = self.wide()?;
            let time = self.wide()?;
            let name = self.text(4096)?;
            check(
                !name.is_empty()
                    && name != "."
                    && name != ".."
                    && !name.contains(['\\', '/', ':', '\0']),
            )?;
            let phonetic = self.text(32768)?;
            items.append(&name, &phonetic, kind, size, time);
        }
        Ok(Bucket {
            path: path.into(),
            stamp,
            items,
        })
    }
}

fn replace(path: &Path, action: impl FnOnce(&mut Output) -> io::Result<()>) -> io::Result<()> {
    // One index writer per profile. Reusing this name bounds leftover space
    // if the process was closed mid-write.
    let tmp = path.with_extension("tmp");
    let result = (|| {
        let mut out = Output {
            file: File::create(&tmp)?,
            frame: 0,
            buf: Vec::with_capacity(BLOCK),
        };
        action(&mut out)?;
        out.frame()?;
        out.file.sync_all()?;
        drop(out);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub(crate) struct Store {
    path: PathBuf,
    generation: Weak<Ranked>,
    token: u64,
}
impl Store {
    pub fn new(home: &Path) -> Self {
        Self {
            path: home.join("index-v3.dat"),
            generation: Weak::new(),
            token: 0,
        }
    }
    pub fn exists(&self) -> bool {
        self.path.is_file()
    }
    pub fn current(&self, db: &Shared) -> bool {
        db.read()
            .unwrap()
            .ranked
            .as_ref()
            .is_some_and(|base| self.generation.ptr_eq(&Arc::downgrade(base)))
    }
    pub fn save(&mut self, db: &Shared, roots: &[PathBuf]) -> io::Result<()> {
        let s = db.read().unwrap();
        let Some(base) = s.ranked.clone() else {
            return Err(io::ErrorKind::WouldBlock.into());
        };
        let updates: Vec<_> = s
            .changes
            .iter()
            .map(|p| (p.clone(), s.dirs.get(p.as_str()).cloned()))
            .collect();
        drop(s);
        let new = !self.generation.ptr_eq(&Arc::downgrade(&base)) || !self.exists();
        if new {
            let token = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64;
            replace(&self.path, |w| {
                w.bytes(MAGIC)?;
                w.wide(token)?;
                w.count(roots.len())?;
                for root in roots {
                    w.text(&key(root))?;
                }
                w.count(base.dirs.len())?;
                for b in base.dirs.iter() {
                    w.bucket(b)?;
                }
                w.count(base.order.len())?;
                for &(d, i) in base.order.iter() {
                    w.word(d)?;
                    w.word(i)?;
                }
                base.facets.save(w)?;
                base.terms.save(w)
            })?;
            self.token = token;
            self.generation = Arc::downgrade(&base);
        }
        let delta = self.path.with_extension("delta");
        if updates.is_empty() {
            // A prior overlay carries the previous token and will be ignored.
            if delta.is_file() {
                fs::remove_file(delta)?;
            }
            return Ok(());
        }
        replace(&delta, |w| {
            w.bytes(MAGIC)?;
            w.wide(self.token)?;
            w.count(updates.len())?;
            for (p, v) in updates {
                if let Some(b) = v {
                    w.byte(1)?;
                    w.bucket(&b)?;
                } else {
                    w.byte(0)?;
                    w.text(&p)?;
                }
            }
            Ok(())
        })
    }
    fn overlay(&self, roots: &[PathBuf], data: &mut Catalog) -> io::Result<()> {
        let mut r = Input::open(&self.path.with_extension("delta"))?;
        check(&r.read::<8>()? == MAGIC && r.wide()? == self.token)?;
        let n = r.count(u32::MAX as usize, 6)?;
        let mut updates = Vec::new();
        for _ in 0..n {
            let (p, b) = match r.byte()? {
                0 => (r.path(roots)?, None),
                1 => {
                    let b = r.bucket(roots)?;
                    (b.path.to_string(), Some(b))
                }
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            updates.push((p, b));
        }
        r.end()?;
        for (p, b) in updates {
            if let Some(b) = b {
                data.put(b)
            } else if let Some(old) = data.dirs.remove(p.as_str()) {
                data.changes.insert(p);
                data.count -= old.items.len();
            }
        }
        Ok(())
    }
    pub fn load(&mut self, roots: &[PathBuf]) -> io::Result<Catalog> {
        let mut r = Input::open(&self.path)?;
        check(&r.read::<8>()? == MAGIC)?;
        let token = r.wide()?;
        check(r.count(roots.len(), 4)? == roots.len())?;
        for root in roots {
            check(r.text(131072)? == key(root))?;
        }
        let n = r.count(u32::MAX as usize, 17)?;
        let mut dirs = Vec::with_capacity(n.min(65536));
        let mut count = 0usize;
        for _ in 0..n {
            let b = Arc::new(r.bucket(roots)?);
            count += b.items.len();
            check(
                count < u32::MAX as usize
                    && dirs
                        .last()
                        .is_none_or(|prev: &Arc<Bucket>| prev.path < b.path),
            )?;
            dirs.push(b);
        }
        check(r.count(count, 8)? == count)?;
        let mut order = Vec::with_capacity(count);
        for _ in 0..count {
            let d = r.word()?;
            let i = r.word()?;
            check(
                dirs.get(d as usize)
                    .is_some_and(|b| (i as usize) < b.items.len()),
            )?;
            order.push((d, i));
        }
        let mut facets = Facets::load(&mut r, count)?;
        facets.freeze();
        let mut terms = Accelerator::load(&mut r, &dirs, &order)?;
        r.end()?;
        terms.freeze();
        let recent = crate::engine::RecentRows::build(&dirs, &order);
        crate::records::freeze_loaded(&mut dirs);
        let mut data = Catalog {
            count,
            dirs: dirs.iter().map(|b| (b.path.clone(), b.clone())).collect(),
            cached: true,
            revision: 1,
            ..Default::default()
        };
        let base = Arc::new(Ranked {
            delta: Default::default(),
            recent,
            dirs: Arc::new(dirs),
            order: Arc::new(order.into()),
            facets,
            terms,
        });
        self.generation = Arc::downgrade(&base);
        self.token = token;
        data.ranked = Some(base);
        // A missing or damaged overlay is recoverable using the original
        // directory timestamps. Never apply a partially read delta.
        let _ = self.overlay(roots, &mut data);
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{query::Query, ranked};
    use std::sync::RwLock;

    fn fixture() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "focus-cache-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        path
    }
    fn pages(db: &Shared) -> Vec<(usize, Vec<String>)> {
        let mut pages = Vec::new();
        for text in [
            "",
            "a",
            "pho",
            "REPORT",
            "报告",
            "bg",
            "baogao",
            "文件夹",
            "*.jpg",
            "ext:docx;txt",
            "file: report",
            "报告 !txt",
        ] {
            let q = Query {
                text: text.into(),
                desc: true,
                sort: "time".into(),
                pinyin: true,
                ..Default::default()
            };
            let (view, _) = ranked::View::try_new(db, &q).unwrap();
            for offset in [0, 160, 8000] {
                let (n, hits) = view.fetch(offset, 160);
                pages.push((
                    n,
                    hits.into_iter()
                        .map(|(d, i)| {
                            let b = view.dir(d);
                            format!("{}{}", b.path, b.items.get(i as usize).name)
                        })
                        .collect(),
                ))
            }
        }
        pages
    }
    /// Set FOCUS_TEST_EFU to the Z: sample from bench/corpus.py, then run
    /// cargo test --lib large_snapshot --release -- --ignored --nocapture
    #[test]
    #[ignore = "requires a synthetic EFU fixture"]
    fn large_snapshot() {
        use std::time::Instant;
        let path = PathBuf::from(std::env::var_os("FOCUS_TEST_EFU").unwrap());
        let db = crate::efu::load(&path).unwrap();
        {
            // On a drive, there is no synthetic directory containing the
            // drive itself. Remove the pseudo-root used by the EFU reader.
            let mut s = db.write().unwrap();
            s.ranked = None;
            let root = s.dirs.remove("").unwrap();
            s.count -= root.items.len();
        }
        let start = Instant::now();
        ranked::build(&db);
        eprintln!("build from loaded catalog {:?}", start.elapsed());
        let dir = fixture();
        let roots = [PathBuf::from("Z:\\")];
        let mut store = Store::new(&dir);
        let start = Instant::now();
        store.save(&db, &roots).unwrap();
        eprintln!(
            "save {:?} ({} bytes)",
            start.elapsed(),
            fs::metadata(&store.path).unwrap().len()
        );
        let expected = pages(&db);
        drop(db);
        let start = Instant::now();
        let data = store.load(&roots).unwrap();
        eprintln!("restore {:?} ({} rows)", start.elapsed(), data.count);
        let db = Arc::new(RwLock::new(data));
        assert_eq!(expected, pages(&db));
        fs::remove_file(store.path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn snapshot_and_overlay_restore_the_search_index() {
        let dir = fixture();
        let roots = [dir.join("index")];
        let mut store = Store::new(&dir);
        let mut data = Catalog::default();
        let bucket = |name: &str, n| Bucket {
            stamp: 1234,
            path: key(&roots[0].join(name)).into(),
            items: (0..n)
                .map(|i| {
                    let suffix = ["report.txt", "Photo.jpg", "文件夹", "报告.docx"][i % 4];
                    crate::index::Item::new(
                        format!("entry-{i:05}_{suffix}"),
                        i % 4 == 2,
                        i as u64,
                        (i % 10007) as u64,
                    )
                })
                .collect(),
        };
        data.put(bucket("a", 12000));
        data.put(bucket("b", 12000));
        let db = Arc::new(RwLock::new(data));
        ranked::build(&db);
        store.save(&db, &roots).unwrap();
        let original = fs::read(&store.path).unwrap();
        assert!(original.len() > BLOCK);
        let restored = Arc::new(RwLock::new(store.load(&roots).unwrap()));
        assert!(restored.read().unwrap().accelerated());
        assert!(restored.read().unwrap().cached);
        assert_eq!(pages(&restored), pages(&db));
        {
            let mut w = restored.write().unwrap();
            w.forget(&key(&roots[0].join("b")));
            w.put(bucket("中文", 54));
        }
        store.save(&restored, &roots).unwrap();
        assert_eq!(original, fs::read(&store.path).unwrap());
        let replay = Arc::new(RwLock::new(store.load(&roots).unwrap()));
        assert_eq!(pages(&restored), pages(&replay));
        assert_eq!(replay.read().unwrap().count, 12054);
        let delta = store.path.with_extension("delta");
        fs::write(&delta, [0; 24]).unwrap();
        assert_eq!(store.load(&roots).unwrap().count, 24000);
        assert!(store.load(&[dir.join("different")]).is_err());
        fs::write(&store.path, &original[..original.len() - 1]).unwrap();
        assert!(store.load(&roots).is_err());
        let mut corrupted = original;
        corrupted[35] ^= 128;
        fs::write(&store.path, corrupted).unwrap();
        assert!(store.load(&roots).is_err());
        fs::write(&store.path, [255u8; 16]).unwrap();
        assert!(store.load(&roots).is_err());
        fs::remove_file(&delta).unwrap();
        fs::remove_file(&store.path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

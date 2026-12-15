//! Read a UTF-8 Everything file list into the same Catalog used by disk scans.
//! This importer supports absolute drive paths and numeric FILETIME fields.
//! It does not open any paths named by the file list.
use crate::{
    index::{Bucket, Catalog, Item, Items, Shared},
    ranked,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, BufRead, BufReader},
    path::Path,
    sync::{Arc, RwLock},
};

fn invalid(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m)
}
fn split(s: &str) -> (&str, &str) {
    match s.rfind('\\') {
        Some(i) => s.split_at(i + 1),
        None => ("", s),
    }
}
pub fn load(path: &Path) -> io::Result<Shared> {
    let mut r = BufReader::with_capacity(1024 * 1024, File::open(path)?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let h = line
        .trim_start_matches('\u{feff}')
        .trim_end()
        .to_lowercase();
    if h != "filename,size,date modified,date created,attributes" {
        return Err(invalid(
            "Expected Filename,Size,Date Modified,Date Created,Attributes",
        ));
    }
    let mut dirs: BTreeMap<String, Items> = BTreeMap::new();
    let mut implicit = BTreeSet::new();
    let mut explicit = BTreeSet::new();
    loop {
        line.clear();
        if r.read_line(&mut line)? == 0 {
            break;
        }
        let s = line.trim_end_matches(['\r', '\n']);
        if s.is_empty() {
            continue;
        }
        let mut parts = s.rsplitn(5, ',');
        let attr = parts
            .next()
            .unwrap()
            .parse::<u32>()
            .map_err(|_| invalid("Expected decimal attributes"))?;
        let _created = parts.next();
        let date = parts.next().ok_or_else(|| invalid("No date"))?;
        let bytes = parts.next().ok_or_else(|| invalid("No size"))?;
        let name = parts
            .next()
            .ok_or_else(|| invalid("No path"))?
            .trim_matches('"')
            .trim_end_matches('\\');
        if name.as_bytes().get(1) != Some(&b':')
            || (name.len() > 2 && name.as_bytes().get(2) != Some(&b'\\'))
        {
            return Err(invalid("Only absolute drive paths are supported"));
        }
        let folder = attr & 16 != 0;
        let size = if folder || bytes.is_empty() {
            0
        } else {
            bytes.parse().map_err(|_| invalid("Expected byte length"))?
        };
        let time = if date.is_empty() {
            0
        } else {
            (date
                .parse::<u64>()
                .map_err(|_| invalid("Expected FILETIME"))?
                / 10_000_000)
                .saturating_sub(11_644_473_600)
        };
        let (parent, n) = split(name);
        if n.len() > u16::MAX as usize {
            return Err(invalid("Filename too long"));
        }
        if folder {
            explicit.insert(name.to_string());
        }
        if !dirs.contains_key(parent) {
            let mut p = parent.trim_end_matches('\\');
            while !p.is_empty() && implicit.insert(p.to_string()) {
                p = split(p).0.trim_end_matches('\\');
            }
            dirs.insert(parent.to_owned(), Items::default());
        }
        dirs.get_mut(parent)
            .unwrap()
            .push(Item::new(n.into(), folder, size, time));
    }
    for path in implicit.difference(&explicit) {
        let (d, n) = split(path);
        dirs.entry(d.to_owned())
            .or_default()
            .push(Item::new(n.into(), true, 0, 0));
    }
    let mut catalog = Catalog::default();
    for (path, mut items) in dirs {
        items.compact();
        catalog.put(Bucket {
            stamp: 0,
            path: path.into(),
            items,
        });
    }
    let db = Arc::new(RwLock::new(catalog));
    ranked::build(&db);
    Ok(db)
}

/// A list is treated strictly as a snapshot. No disk watcher, cache or file
/// activation is needed. F5 reloads the same list without closing the window.
pub fn open_readonly(
    file: std::path::PathBuf,
) -> (Shared, std::sync::mpsc::Sender<crate::index::Event>) {
    let shared = Arc::new(RwLock::new(Catalog {
        busy: true,
        ..Default::default()
    }));
    let db = shared.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || loop {
        db.write().unwrap().busy = true;
        match load(&file) {
            Ok(new) => {
                let mut next = std::mem::take(&mut *new.write().unwrap());
                let mut state = db.write().unwrap();
                next.revision = state.revision + 1;
                next.scan_generation = state.scan_generation + 1;
                std::mem::swap(&mut *state, &mut next);
            }
            Err(e) => {
                let mut state = db.write().unwrap();
                state.issues = vec![format!("无法读取文件清单：{e}")];
                state.busy = false;
            }
        }
        if rx.recv().is_err() {
            return;
        }
    });
    (shared, tx)
}

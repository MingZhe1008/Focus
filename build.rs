//! Embed a Windows icon without making a resource compiler a prerequisite.
use std::{env, fs, path::PathBuf};

fn resource(buf: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
    buf.extend_from_slice(&32u32.to_le_bytes());
    for word in [
        0xffff,
        kind,
        0xffff,
        id,
        0,
        0,
        if kind == 0 { 0 } else { 0x0804 },
        0,
        0,
        0,
        0,
        0,
    ] {
        buf.extend_from_slice(&word.to_le_bytes());
    }
    buf.extend_from_slice(data);
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}
// VERSIONINFO is a tree of DWORD-aligned blocks. Keep Explorer and the
// installer in sync with the package version without depending on rc.exe.
fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain(Some(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}
fn block(key: &str, text: bool, val: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    let len = if text { val.len() / 2 } else { val.len() };
    out.extend_from_slice(&(len as u16).to_le_bytes());
    out.extend_from_slice(&u16::from(text).to_le_bytes());
    out.extend(utf16(key));
    out.resize(out.len().next_multiple_of(4), 0);
    out.extend_from_slice(val);
    for c in children {
        out.resize(out.len().next_multiple_of(4), 0);
        out.extend_from_slice(c)
    }
    let total = out.len() as u16;
    out[..2].copy_from_slice(&total.to_le_bytes());
    out
}
fn version_info() -> Vec<u8> {
    let version = env!("CARGO_PKG_VERSION");
    let hi = (env!("CARGO_PKG_VERSION_MAJOR").parse::<u32>().unwrap() << 16)
        | env!("CARGO_PKG_VERSION_MINOR").parse::<u32>().unwrap();
    let lo = env!("CARGO_PKG_VERSION_PATCH").parse::<u32>().unwrap() << 16;
    let fixed: Vec<u8> = [
        0xfeef04bd, 0x10000, hi, lo, hi, lo, 0x3f, 0, 0x40004, 1, 0, 0, 0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let fields = [
        ("ProductName", "Focus"),
        ("ProductVersion", version),
        ("FileDescription", "Focus 本地文件搜索"),
        ("FileVersion", version),
        ("OriginalFilename", "Focus.exe"),
        ("InternalName", "Focus"),
    ]
    .map(|(k, v)| block(k, true, &utf16(v), &[]));
    let strings = block(
        "StringFileInfo",
        true,
        &[],
        &[block("080404B0", true, &[], &fields)],
    );
    let vars = block(
        "VarFileInfo",
        true,
        &[],
        &[block("Translation", false, &[4, 8, 176, 4], &[])],
    );
    block("VS_VERSION_INFO", false, &fixed, &[strings, vars])
}

fn main() {
    println!("cargo:rerun-if-changed=ui/focus.ico");
    println!("cargo:rerun-if-env-changed=FOCUS_LLD");
    // MSVC link.exe and lld can consume .res directly. With GNU ld the
    // application still sets the icon dynamically when registering its class.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
        && env::var_os("FOCUS_LLD").is_none()
    {
        return;
    }
    let ico = fs::read("ui/focus.ico").unwrap();
    let count = u16::from_le_bytes(ico[4..6].try_into().unwrap()) as usize;
    let mut res = vec![];
    resource(&mut res, 0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        let entry = &ico[6 + i * 16..][..16];
        let len = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        let id = (i + 1) as u16;
        resource(&mut res, 3, id, &ico[offset..offset + len]);
        group.extend_from_slice(&entry[..12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    resource(&mut res, 14, 1, &group);
    resource(&mut res, 16, 1, &version_info());
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("focus.res");
    fs::write(&path, res).unwrap();
    println!("cargo:rustc-link-arg-bin=focus={}", path.display());
}

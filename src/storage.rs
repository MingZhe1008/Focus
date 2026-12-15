//! Immutable backing for bulk index arrays. Only the builder can write the
//! scratch file. A view keeps its section alive, and Windows deletes the file
//! on last close, including process exit. No persistent binary structs/ABI.
use std::{
    ffi::c_void,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    marker::PhantomData,
    mem::{align_of, size_of, size_of_val},
    ops::Deref,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    ptr::NonNull,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

const MIN_BYTES: usize = 256 * 1024;

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileMappingW(
        file: *mut c_void,
        sa: *const c_void,
        protect: u32,
        high: u32,
        low: u32,
        name: *const u16,
    ) -> *mut c_void;
    fn MapViewOfFile(
        section: *mut c_void,
        access: u32,
        high: u32,
        low: u32,
        bytes: usize,
    ) -> *mut u8;
    fn UnmapViewOfFile(view: *const c_void) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
}

/// # Safety
/// Values must contain no padding or pointers and accept every bit pattern.
/// This module only round-trips bytes produced by this same Rust process.
pub(crate) unsafe trait Plain: Copy + Send + Sync + 'static {}
unsafe impl Plain for u8 {}
unsafe impl Plain for u32 {}
unsafe impl Plain for u64 {}
unsafe impl Plain for usize {}
const _: () = assert!(size_of::<(u32, u32)>() == 8);
unsafe impl Plain for (u32, u32) {}

struct Region {
    ptr: NonNull<u8>,
    bytes: usize,
    _file: File,
}
// SAFETY: The section is read-only. Its sole file handle is private, opened
// with no sharing. There is no writer or resizer after Builder::finish.
unsafe impl Send for Region {}
unsafe impl Sync for Region {}
impl Drop for Region {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(self.ptr.as_ptr().cast());
        }
    }
}
#[derive(Clone)]
pub(crate) struct Mapping(Arc<Region>);

#[derive(Clone, Copy)]
pub(crate) struct Span<T> {
    at: usize,
    len: usize,
    marker: PhantomData<T>,
}
impl Mapping {
    fn open(file: File, bytes: usize) -> Option<Self> {
        if file.metadata().ok()?.len() != bytes as u64 || bytes > isize::MAX as usize {
            return None;
        }
        // PAGE_READONLY, FILE_MAP_READ. Closing the section handle leaves
        // the view valid until UnmapViewOfFile.
        let ptr = unsafe {
            let h = CreateFileMappingW(
                file.as_raw_handle(),
                std::ptr::null(),
                2,
                0,
                0,
                std::ptr::null(),
            );
            if h.is_null() {
                return None;
            }
            let p = MapViewOfFile(h, 4, 0, 0, bytes);
            CloseHandle(h);
            NonNull::new(p)?
        };
        Some(Self(Arc::new(Region {
            ptr,
            bytes,
            _file: file,
        })))
    }
    #[inline]
    pub(crate) fn get<T: Plain>(&self, span: Span<T>) -> &[T] {
        // Span can only be constructed by push(), which aligns its offset.
        assert!(span.at <= self.0.bytes && span.len <= (self.0.bytes - span.at) / size_of::<T>());
        unsafe {
            std::slice::from_raw_parts(self.0.ptr.as_ptr().add(span.at).cast::<T>(), span.len)
        }
    }
}
fn temporary() -> io::Result<File> {
    static SERIAL: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("FocusSearch")
        .join("scratch");
    fs::create_dir_all(&dir)?;
    let name = format!(
        "{}-{}.tmp",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    );
    OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .attributes(0x100) // FILE_ATTRIBUTE_TEMPORARY
        .custom_flags(0x0400_0000) // FILE_FLAG_DELETE_ON_CLOSE
        .open(dir.join(name))
}

#[derive(Default)]
pub(crate) struct Builder {
    prefix: Vec<u8>,
    out: Option<BufWriter<File>>,
    len: usize,
    failed: bool,
}
impl Builder {
    fn write(&mut self, buf: &[u8]) -> io::Result<()> {
        if self.out.is_none() {
            if self.len + buf.len() < MIN_BYTES {
                self.prefix.extend_from_slice(buf);
                return Ok(());
            }
            let mut out = BufWriter::with_capacity(MIN_BYTES, temporary()?);
            out.write_all(&self.prefix)?;
            self.prefix = Vec::new();
            self.out = Some(out);
        }
        self.out.as_mut().unwrap().write_all(buf)
    }
    pub(crate) fn push<T: Plain>(&mut self, values: &[T]) -> Span<T> {
        let pad = self.len.wrapping_neg() & (align_of::<T>() - 1);
        let at = self.len + pad;
        if !self.failed {
            let data = unsafe {
                std::slice::from_raw_parts(values.as_ptr().cast::<u8>(), size_of_val(values))
            };
            if (pad > 0 && self.write(&[0; 8][..pad]).is_err()) || self.write(data).is_err() {
                self.failed = true;
                self.out = None;
            }
        }
        self.len = at + size_of_val(values);
        Span {
            at,
            len: values.len(),
            marker: PhantomData,
        }
    }
    pub(crate) fn finish(self) -> Option<Mapping> {
        if self.failed {
            return None;
        }
        let file = self.out?.into_inner().ok()?;
        Mapping::open(file, self.len)
    }
}

pub(crate) enum Array<T: Plain> {
    Owned(Vec<T>),
    View(Mapping, Span<T>),
}
impl<T: Plain> Default for Array<T> {
    fn default() -> Self {
        Self::Owned(Vec::new())
    }
}
impl<T: Plain> Array<T> {
    pub fn owned(v: Vec<T>) -> Self {
        Self::Owned(v)
    }
    pub fn mapped(map: Mapping, span: Span<T>) -> Self {
        Self::View(map, span)
    }
    pub fn capacity(&self) -> usize {
        match self {
            Self::Owned(v) => v.capacity(),
            Self::View(_, span) => span.len,
        }
    }
    pub fn as_mut_vec(&mut self) -> &mut Vec<T> {
        match self {
            Self::Owned(v) => v,
            Self::View(..) => panic!("immutable array"),
        }
    }
    pub fn push(&mut self, item: T) {
        self.as_mut_vec().push(item)
    }
}
impl<T: Plain> From<Vec<T>> for Array<T> {
    fn from(v: Vec<T>) -> Self {
        if size_of_val(v.as_slice()) >= MIN_BYTES {
            let mut w = Builder::default();
            let span = w.push(&v);
            if let Some(map) = w.finish() {
                return Self::mapped(map, span);
            }
        }
        Self::Owned(v)
    }
}
impl<T: Plain> Deref for Array<T> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        match self {
            Self::Owned(v) => v,
            Self::View(map, span) => map.get(*span),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple_arrays_and_last_reader() {
        let mut builder = Builder::default();
        let a = builder.push(&[1u8, 2, 3]);
        let b = builder.push(&vec![u64::MAX; 50000]);
        let c = builder.push(&[4u32, 5]);
        let map = builder.finish().unwrap();
        assert_eq!(map.get(a), [1, 2, 3]);
        assert_eq!(map.get(c), [4, 5]);
        let array = Array::mapped(map.clone(), b);
        drop(map);
        assert_eq!(array[49999], u64::MAX);
        assert!(matches!(Array::from(vec![2u32; 1]), Array::Owned(_)));
    }
}

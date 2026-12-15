"""Compare ICO vs. EXE resource data. Does not execute any of the targets.
Run in project root: python bench/verifyicon.py [EXE ...]
"""
import ctypes as C
import hashlib, struct, sys, re
from pathlib import Path
K = C.WinDLL("kernel32", use_last_error=True)
P = C.c_void_p
def function(name, ret, *args):
    f = getattr(K, name)
    f.argtypes, f.restype = args, ret
    return f

load = function("LoadLibraryExW", P, C.c_wchar_p, P, C.c_uint)
release = function("FreeLibrary", C.c_int, P)
callback = C.WINFUNCTYPE(C.c_int, P, P, P, C.c_ssize_t)
enum = function("EnumResourceNamesW", C.c_int, P, P, callback, C.c_ssize_t)
find = function("FindResourceW", P, P, P, P)
size = function("SizeofResource", C.c_uint, P, P)
openres = function("LoadResource", P, P, P)
lock = function("LockResource", P, P)
def ok(x):
    if not x: raise C.WinError(C.get_last_error())
    return x

def images(directory, fetch=None):
    z, kind, n = struct.unpack_from("<HHH", directory)
    assert z==0 and kind==1
    result = {}
    for i in range(n):
        off = 6 + (14 if fetch else 16) * i
        w,h,palette,zero,planes,bpp,length,ref = struct.unpack_from("<BBBBHHI" + ("H" if fetch else "I"), directory, off)
        assert w==h and (w or 256) not in result
        data = fetch(3,ref) if fetch else directory[ref:ref+length]
        assert len(data)==length
        dim = (w or 256)
        if data.startswith(b"\x89PNG"):
            assert struct.unpack_from(">II",data,16)==(dim,dim)
        else:
            assert struct.unpack_from("<II",data,4)==(dim,dim*2)
        result[dim]=data
    return result

def resources(path):
    # LOAD_LIBRARY_AS_DATAFILE only; Win32 treats this as resource data.
    h = ok(load(str(path.resolve(strict=True)), None, 2))
    try:
        groups=[]
        def collect(_,kind,name,unused):
            groups.append(name)
            return 1
        ok(enum(h,14,callback(collect),0))
        def get(kind,name):
            r=ok(find(h,name,kind))
            return C.string_at(ok(lock(ok(openres(h,r)))),ok(size(h,r)))
        return groups,images(get(14,groups[0]),get)
    finally:
        release(h)

ico = images(Path("ui/focus.ico").read_bytes())
assert sorted(ico)==[16,20,24,28,32,36,40,48,56,64,72,80,96,128,256]
assert ico[256]==Path("ui/focus.png").read_bytes()
print("ICO",sorted(ico),"PNG256 sha256:",hashlib.sha256(ico[256]).hexdigest())
version=re.search(r'(?m)^version\s*=\s*"([\d.]+)"', Path("Cargo.toml").read_text(encoding="utf-8"))[1]
paths=sys.argv[1:] or ["dist/Focus.exe",f"installer/out/Focus-{version}-Setup.exe"]
passed=True
for item in paths:
    path=Path(item)
    ids, entries=resources(path)
    bad=sorted(n for n in set(ico)|set(entries) if ico.get(n)!=entries.get(n))
    print(path, "groups",ids,"primary",ids[0],"sizes",len(entries),"mismatched",bad)
    passed &= not bad
sys.exit(0 if passed else 1)

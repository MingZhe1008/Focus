"""Exercise the editable install path of a private Focus NSIS test build."""
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import re, subprocess, sys, time

def check(test, detail):
    if not test:
        raise RuntimeError(detail)

def nested(folder, root):
    return folder != root and root in folder.parents

def validate():
    check(len(sys.argv) == 3, 'Usage: setupui.py <absolute Test-X.Y.Z.exe> <absolute custom folder>')
    exe, dst = map(Path,sys.argv[1:3])
    check(exe.is_absolute() and dst.is_absolute(), 'Absolute paths required')
    root = exe.parent.resolve(strict=True)
    check(re.fullmatch(r'Focus-setup-test-[0-9a-fA-F]{32}', root.name), 'Refusing non-test folder')
    check(exe.parent == root and exe.resolve(strict=True) == exe and exe.is_file(), 'No redirects allowed')
    check(re.fullmatch(r'Test-[0-9]+[.][0-9]+[.][0-9]+[.]exe',exe.name), 'Refusing non-test executable')
    check(dst.resolve() == dst and nested(dst,root), 'Custom path must be strictly inside test folder')
    check(dst.name == 'Focus' and nested(dst.parent,root) and dst.parent.name.lower() != 'focus',
          'Expected a test subdirectory followed by Focus')
    check(not (dst/'Focus.exe').exists(), 'Only a new test install is allowed')
    return exe, dst, root

U=c.WinDLL('user32',use_last_error=True)
H,I,D,B=w.HWND,c.c_int,w.DWORD,w.BOOL
CB=c.WINFUNCTYPE(B,H,w.LPARAM)
def f(lib,name,ret,*args):
    proc=getattr(lib,name)
    proc.argtypes=args; proc.restype=ret
    return proc

enum=f(U,'EnumWindows',B,CB,w.LPARAM)
children=f(U,'EnumChildWindows',B,H,CB,w.LPARAM)
pidof=f(U,'GetWindowThreadProcessId',D,H,c.POINTER(D))
klass=f(U,'GetClassNameW',I,H,w.LPWSTR,I)
style=f(U,'GetWindowLongW',w.LONG,H,I)
enabled=f(U,'IsWindowEnabled',B,H)
ctrlid=f(U,'GetDlgCtrlID',I,H)
send=f(U,'SendMessageTimeoutW',c.c_ssize_t,H,w.UINT,w.WPARAM,w.LPARAM,w.UINT,w.UINT,c.POINTER(c.c_size_t))
post=f(U,'PostMessageW',B,H,w.UINT,w.WPARAM,w.LPARAM)
position=f(U,'SetWindowPos',B,H,H,I,I,I,I,w.UINT)
def owned(h):
    procid=D()
    pidof(h,c.byref(procid))
    return procid.value==pid and proc.poll() is None

def message(h,msg,wp=0,lp=0):
    check(owned(h), 'Lost own NSIS handle')
    value=c.c_size_t()
    check(send(h,msg,wp,lp,2,3000,c.byref(value)), f'SendMessageTimeoutW failed on {msg}')
    return value.value

def text(h):
    buf=c.create_unicode_buffer(2048)
    message(h,0xD,len(buf),c.addressof(buf))
    return buf.value

def cls(h):
    buf=c.create_unicode_buffer(128)
    klass(h,buf,len(buf))
    return buf.value.lower()

def windows(top=None):
    found=[]
    @CB
    def collect(h,_):
        if owned(h):
            found.append(h)
        return True
    if top: children(top,collect,0)
    else: enum(collect,0)
    return found

def usable(h):
    return h and owned(h) and bool(style(h,-16)&0x10000000) and bool(enabled(h))

def browse_folder(main, browse, edit, destination=None):
    confirm = destination is not None
    before = text(edit)
    check(usable(browse) and owned(main), 'Lost own wizard controls')
    parent = f(U, 'GetParent', H, H)(browse)
    check(owned(parent) and post(parent, 0x111, ctrlid(browse), browse), 'Browse command failed')
    deadline = time.monotonic() + 15
    action = 1 if confirm else 2  # IDOK or IDCANCEL
    while time.monotonic() < deadline:
        for picker in windows():
            if picker == main or cls(picker) != '#32770' or not usable(picker):
                continue
            button = f(U, 'GetDlgItem', H, H, I)(picker, action)
            if not usable(button) or enabled(main):
                continue
            position(picker, None, -22000, -22000, 0, 0, 0x15)
            # NSIS seeds the shell tree from the path in its edit box. Let
            # initialization finish before accepting that existing directory.
            if confirm:
                time.sleep(0.5)
                message(picker, 0)  # WM_NULL drains pending initialization
            check(owned(picker) and usable(button) and post(picker, 0x111, action, button),
                  'Could not send command to folder picker')
            expected = str(destination) if confirm else before
            while time.monotonic() < deadline:
                if owned(main) and enabled(main) and not owned(picker) and text(edit) == expected:
                    print('PASS native folder picker', 'OK' if confirm else 'Cancel', before, '->', expected)
                    return
                time.sleep(0.05)
            raise RuntimeError(f'Folder picker action {action}, selected {before!r}, '
                               f'expected {expected!r}, got {text(edit)!r}')
        time.sleep(0.05)
    raise RuntimeError('Folder picker did not open')

def set_directory(edit, directory):
    buf = c.create_unicode_buffer(str(directory))
    check(message(edit, 0xC, 0, c.addressof(buf)) and text(edit) == str(directory),
          'Directory did not roundtrip')
    message(edit, 0xB1, 0, 0)

def wizard():
    deadline=time.monotonic()+18
    options=[]
    while time.monotonic()<deadline:
        check(proc.poll() is None,f'Unexpected setup exit {proc.returncode}')
        for h in windows():
            if cls(h)!='#32770' or 'Focus' not in text(h): continue
            all_controls=windows(h)
            options=[(ctrlid(item),cls(item),text(item),item) for item in all_controls
                     if cls(item) in ('button','edit') and usable(item)]
            edit=next((v for i,k,t,v in options if k=='edit'),None)
            browse=next((v for i,k,t,v in options if k=='button' and '浏览' in t),None)
            run=next((v for i,k,t,v in options if k=='button' and '启动' in t),None)
            install=next((v for i,k,t,v in options if i==1 and k=='button' and '安装' in t),None)
            if edit and browse and run and install:
                return h,edit,browse,run,install
        time.sleep(0.1)
    raise RuntimeError('Missing native controls '+repr(options))

if __name__=='__main__':
    exe,dst,root=validate()
    U.SetProcessDpiAwarenessContext(c.c_void_p(-4))
    si=subprocess.STARTUPINFO()
    si.dwFlags=subprocess.STARTF_USESHOWWINDOW
    si.wShowWindow=subprocess.SW_HIDE
    proc=subprocess.Popen([str(exe)],cwd=root,startupinfo=si)
    pid=proc.pid
    try:
        main,edit,browse,run,install=wizard()
        check(owned(main),'Lost installer process')
        position(main,None,-22000,-22000,0,0,0x15)
        initial=text(edit)
        check(nested(Path(initial).resolve(),root),'Not an isolated test installer')
        check(usable(edit) and not (style(edit,-16)&0x800) and usable(browse),'Disabled directory controls')
        print('Directory edit, enabled Browse, install controls found',text(browse),initial)
        message(run,0xF1,0) # BM_SETCHECK / BST_UNCHECKED
        check(message(run,0xF0)==0,'Auto-launch still selected')
        parent = root / 'Program Files'
        parent.mkdir()
        set_directory(edit, parent)
        browse_folder(main, browse, edit)  # Cancel preserves the edited path
        browse_folder(main, browse, edit, parent / 'Focus')
        check(not (parent / 'Focus').exists(), 'Picker created a directory before install')
        (parent / 'Focus').mkdir()
        browse_folder(main, browse, edit, parent / 'Focus')  # Must not duplicate Focus
        dst.parent.mkdir(parents=True, exist_ok=True)
        set_directory(edit, dst.parent)
        browse_folder(main, browse, edit, dst)  # Append Focus to a Unicode path
        # Leave the picker-generated value untouched for installation.
        check(text(edit)==str(dst),'Unexpected final install directory')
        check(usable(install) and owned(main) and message(run,0xF0)==0,'Setup changed state')
        check(post(main,0x111,ctrlid(install),install),'Could not post install')
        try: code=proc.wait(timeout=25)
        except subprocess.TimeoutExpired:
            print('Installer did not finish',[(cls(h),text(h)[:120]) for h in windows() if cls(h)=='#32770'])
            raise
        check(code==0,f'NSIS exited with {code}')
        for name in ['Focus.exe','WebView2Loader.dll','Uninstall-Focus.exe','THIRD-PARTY-NOTICES.txt']:
            check((dst/name).is_file(),f'Not installed: {dst/name}')
        print('PASS interactive directory selection and installation at',dst)
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=10)

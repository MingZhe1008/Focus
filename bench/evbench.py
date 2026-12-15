"""Measure an isolated Everything 1.4 index via the public QUERY2W IPC protocol.

No SDK DLL or Python packages required. The client window and server live across
queries. https://www.voidtools.com/support/everything/sdk/ -- ipc/everything_ipc.h
"""
from __future__ import annotations

import ctypes as C
from ctypes import wintypes as W
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import time

u32 = C.WinDLL('user32', use_last_error=True)
k32 = C.WinDLL('kernel32', use_last_error=True)
LRESULT = C.c_ssize_t
WNDPROC = C.WINFUNCTYPE(LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM)


class WNDCLASS(C.Structure):
    _fields_ = [('style', W.UINT), ('lpfnWndProc', WNDPROC), ('cbClsExtra', C.c_int),
                ('cbWndExtra', C.c_int), ('hInstance', W.HINSTANCE), ('hIcon', W.HICON),
                ('hCursor', W.HANDLE), ('hbrBackground', W.HBRUSH),
                ('lpszMenuName', W.LPCWSTR), ('lpszClassName', W.LPCWSTR)]


class COPYDATASTRUCT(C.Structure):
    _fields_ = [('dwData', W.WPARAM), ('cbData', W.DWORD), ('lpData', W.LPVOID)]


def fn(lib, name, ret, *args):
    f = getattr(lib, name)
    f.restype = ret
    f.argtypes = args
    return f


find = fn(u32, 'FindWindowW', W.HWND, W.LPCWSTR, W.LPCWSTR)
pid_for = fn(u32, 'GetWindowThreadProcessId', W.DWORD, W.HWND, C.POINTER(W.DWORD))
default = fn(u32, 'DefWindowProcW', LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM)
register = fn(u32, 'RegisterClassW', W.ATOM, C.POINTER(WNDCLASS))
unregister = fn(u32, 'UnregisterClassW', W.BOOL, W.LPCWSTR, W.HINSTANCE)
create = fn(u32, 'CreateWindowExW', W.HWND, W.DWORD, W.LPCWSTR, W.LPCWSTR,
            W.DWORD, C.c_int, C.c_int, C.c_int, C.c_int, W.HWND, W.HMENU, W.HINSTANCE, W.LPVOID)
destroy = fn(u32, 'DestroyWindow', W.BOOL, W.HWND)
send = fn(u32, 'SendMessageTimeoutW', LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM,
          W.UINT, W.UINT, C.POINTER(C.c_size_t))
peek = fn(u32, 'PeekMessageW', W.BOOL, C.POINTER(W.MSG), W.HWND, W.UINT, W.UINT, W.UINT)
dispatch = fn(u32, 'DispatchMessageW', LRESULT, C.POINTER(W.MSG))
wait = fn(u32, 'MsgWaitForMultipleObjectsEx', W.DWORD,
          W.DWORD, W.LPVOID, W.DWORD, W.DWORD, W.DWORD)
module = fn(k32, 'GetModuleHandleW', W.HMODULE, W.LPCWSTR)(None)
clock = time.perf_counter_ns
WM_COPYDATA = 0x4A
WM_USER = 0x400
FLAGS = 0x4 | 0x10 | 0x40  # Full path, size, date modified.
SORT = {'time': 14, 'name': 1}
INSTANCE = 'FocusBench'
SERVER_CLASS = f'EVERYTHING_TASKBAR_NOTIFICATION_({INSTANCE.upper()})'


def find_exe(exe=None):
    if exe:
        return Path(exe).resolve(strict=True)
    choices = [os.environ.get('EVERYTHING_EXE'), shutil.which('Everything.exe'),
               r'D:\develop\Everything\Everything.exe',
               r'C:\Program Files\Everything\Everything.exe',
               r'C:\Program Files (x86)\Everything\Everything.exe']
    for f in choices:
        if f and Path(f).is_file():
            return Path(f).resolve()
    raise FileNotFoundError('Set EVERYTHING_EXE to your local Everything 1.4 executable.')


class Everything:
    """Context manager; enter, query and exit must be on the same thread."""
    def __init__(self, efu_path, exe=None, timeout=120):
        self.efu = Path(efu_path).resolve(strict=True)
        self.exe = find_exe(exe)
        self.timeout = float(timeout)
        self.server = self.client = self.proc = self.temp = self.wc = None
        self.reply_id = 0x741A0000
        self.reply = None

    def _message(self, hwnd, msg, wp, lp):
        if msg == WM_COPYDATA and lp:
            c = COPYDATASTRUCT.from_address(lp)
            if c.dwData == self.reply_id and c.lpData and 20 <= c.cbData <= 256 * 1024 * 1024:
                self.reply = C.string_at(c.lpData, c.cbData)
                self.arrived_ns = clock()
                return 1
        return default(hwnd, msg, wp, lp)

    def _ipc(self, action, value=0, timeout=5000):
        out = C.c_size_t()
        if not send(self.server, WM_USER, action, value, 2, timeout, C.byref(out)):
            raise OSError(f'Everything IPC {action} failed or timed out')
        return out.value

    def __enter__(self):
        if find(SERVER_CLASS, None):
            raise RuntimeError('FocusBench instance already running, refusing to touch it')
        if ';' in str(self.efu) or '\n' in str(self.efu) or '\r' in str(self.efu):
            raise ValueError('Use a simple path for the EFU file')
        try:
            self.classname = f'FocusBenchReply-{os.getpid()}-{id(self)}'
            self._callback = WNDPROC(self._message)
            wc = WNDCLASS(lpfnWndProc=self._callback, hInstance=module, lpszClassName=self.classname)
            if not register(C.byref(wc)):
                raise C.WinError(C.get_last_error())
            self.wc = wc
            self.client = create(0, self.classname, '', 0, 0, 0, 0, 0, None, None, module, None)
            if not self.client:
                raise C.WinError(C.get_last_error())
            # Isolate all settings and database files from the user's installation.
            self.temp = tempfile.TemporaryDirectory(prefix='focus-ev-', dir=self.efu.parent)
            d = Path(self.temp.name)
            app = d / 'Everything.exe'
            shutil.copyfile(self.exe, app)
            config = d / 'Everything-FOCUSBENCH.ini'
            config.write_text(f"""[Everything]
app_data=0
run_as_admin=0
run_in_background=1
check_for_updates_on_startup=0
show_tray_icon=0
run_history_enabled=0
search_history_enabled=0
auto_include_fixed_volumes=0
auto_include_removable_volumes=0
auto_include_fixed_refs_volumes=0
auto_include_removable_refs_volumes=0
index_size=1
index_date_modified=1
fast_date_modified_sort=1
fast_size_sort=1
fast_ascii_search=1
filelists={self.efu}
filelist_monitor_changes=0
""", encoding='utf-8')
            args = [str(app), '-instance', INSTANCE, '-config', str(config),
                    '-db', str(d / 'benchmark.db'), '-startup']
            startup = subprocess.STARTUPINFO()
            startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
            startup.wShowWindow = subprocess.SW_HIDE
            start = clock()
            self.proc = subprocess.Popen(args, cwd=d, startupinfo=startup)
            self.pid = self.proc.pid
            while True:
                if self.proc.poll() is not None:
                    raise RuntimeError(f'Everything exited early ({self.proc.returncode})')
                if (clock() - start) / 1e9 > self.timeout:
                    raise TimeoutError('Everything did not load its isolated database')
                if not self.server:
                    target = find(SERVER_CLASS, None)
                    if target:
                        pid = W.DWORD()
                        pid_for(target, C.byref(pid))
                        if pid.value != self.pid:
                            raise RuntimeError('Unexpected server PID')
                        self.server = target
                if self.server and self._ipc(401,timeout=int(self.timeout*1000)):
                    break
                time.sleep(.002)
            self.startup_ns = clock() - start
            self.version = '.'.join(str(self._ipc(i)) for i in range(4))
            self.fast_date_modified_sort = bool(self._ipc(410, 14))
            self.index_size = bool(self._ipc(411, 1))
            self.index_date_modified = bool(self._ipc(411, 4))
            if any(self._ipc(400,i) for i in range(26)):
                raise RuntimeError('Unexpected local NTFS index in benchmark instance')
            return self
        except BaseException:
            self.close()
            raise

    def query(self, text, sort='time', limit=160, files_only=True):
        # The server expands parent folders and drive roots implicitly, even
        # for an EFU containing files only. Exclude them from this workload.
        if files_only:
            text = 'file: ' + text
        mode = SORT[sort]
        self.reply_id += 1
        self.reply = None
        wire = struct.pack('<7I', self.client & 0xffffffff, self.reply_id, 0,
                           0, limit, FLAGS, mode) + (text+'\0').encode('utf-16le')
        buf = C.create_string_buffer(wire)
        data = COPYDATASTRUCT(18, len(wire), C.addressof(buf))
        result = C.c_size_t()
        msg = W.MSG()
        ref = C.byref(msg)
        start = clock()
        if not send(self.server, WM_COPYDATA, self.client, C.addressof(data),
                    2, 30000, C.byref(result)) or not result.value:
            raise RuntimeError('Everything refused QUERY2W')
        while self.reply is None:
            if peek(ref, None, 0, 0, 1):
                dispatch(ref)
            elif self.reply is None:
                if (clock() - start) > 30_000_000_000:
                    raise TimeoutError('No reply from Everything')
                wait(0, None, 1000, 0x04ff, 4)
        raw = self.reply
        total, num, offset, flags, actual = struct.unpack_from('<5I', raw)
        if flags != FLAGS or actual != mode or offset != 0 or num != min(total,limit):
            raise ValueError(f'Unexpected IPC reply {total, num, offset, flags, actual}')
        rows = []
        for i in range(num):
            at = struct.unpack_from('<I', raw, 24 + i*8)[0]
            units = struct.unpack_from('<I', raw, at)[0]
            a, b = at+4, at+4+units*2
            name = raw[a:b].decode('utf-16le')
            size, ft = struct.unpack_from('<qQ', raw, b+2)
            # For directories implicitly added by EFU import, Everything
            # reports -1 size and FILETIME(-1), meaning unavailable.
            unix = 0 if ft in (0, 0xffffffffffffffff) else ft // 10_000_000 - 11_644_473_600
            rows.append([name, size, unix])
        return {'total':total, 'rows':rows, 'ns':self.arrived_ns-start,
                'parsed_ns':clock()-start}

    def close(self):
        if self.proc and self.proc.poll() is None:
            if self.server:
                try:
                    self._ipc(4)
                except OSError:
                    pass
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.terminate()
                self.proc.wait(5)
        if self.client:
            destroy(self.client)
            self.client = None
        if self.wc:
            unregister(self.classname, module)
            self.wc = None
        if self.temp:
            self.temp.cleanup()
            self.temp = None

    def __exit__(self,*exc):
        self.close()

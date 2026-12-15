"""Smoke-test Focus's notification icon on an interactive Windows desktop.

Run: python bench/tray.py [path/to/Focus.exe]
The test uses a temporary workspace and profile. Shell_NotifyIconGetRect checks
registration, including icons Windows puts in overflow. Only the launched Focus
HWND receives messages. Click/keyboard are simulated via the version 4 callback;
the script neither clicks Explorer nor changes taskbar preferences.
"""
import ctypes as c
from ctypes import wintypes as w
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

USER = c.WinDLL("user32", use_last_error=True)
SHELL = c.WinDLL("shell32", use_last_error=True)
CLASS_PREFIX = "Focus.Search.Desktop.v3."
ICON_ID = 1
TRAY_CALLBACK = 0x8000 + 3
NIN_SELECT, NIN_KEYSELECT = 0x0400, 0x0401
WM_SYSCOMMAND, SC_MINIMIZE, WM_CLOSE = 0x0112, 0xF020, 0x0010
ENUM_PROC = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)


class Identifier(c.Structure):
    _fields_ = [("cbSize", w.DWORD), ("hWnd", w.HWND), ("uID", w.UINT),
                ("guidItem", c.c_ubyte * 16)]


def bind(func, result, *args):
    func.restype = result
    func.argtypes = args
    return func


enum = bind(USER.EnumWindows, w.BOOL, ENUM_PROC, w.LPARAM)
get_pid = bind(USER.GetWindowThreadProcessId, w.DWORD, w.HWND, c.POINTER(w.DWORD))
get_class = bind(USER.GetClassNameW, c.c_int, w.HWND, w.LPWSTR, c.c_int)
visible = bind(USER.IsWindowVisible, w.BOOL, w.HWND)
iconic = bind(USER.IsIconic, w.BOOL, w.HWND)
post = bind(USER.PostMessageW, w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)
get_rect = bind(SHELL.Shell_NotifyIconGetRect, c.c_long, c.POINTER(Identifier), c.POINTER(w.RECT))


def belongs_to(hwnd, process):
    pid = w.DWORD()
    name = c.create_unicode_buffer(160)
    return (process.poll() is None and get_pid(hwnd, c.byref(pid)) and pid.value == process.pid
            and get_class(hwnd, name, len(name)) and name.value.startswith(CLASS_PREFIX))


def find_window(process):
    match = None

    @ENUM_PROC
    def callback(hwnd, _):
        nonlocal match
        if belongs_to(hwnd, process):
            match = hwnd
            return False
        return True

    enum(callback, 0)
    return match


def wait_for(test, description, process=None, seconds=6):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        result = test()
        if result:
            return result
        if process is not None and process.poll() is not None:
            raise RuntimeError(f"Focus exited ({process.returncode}) while waiting for {description}")
        time.sleep(.04)
    raise TimeoutError(description)


def message(hwnd, process, msg, wp=0, lp=0):
    if not belongs_to(hwnd, process):
        raise RuntimeError("Lost the test window")
    if not post(hwnd, msg, wp, lp):
        raise c.WinError(c.get_last_error())


def icon_location(hwnd, icon_id=ICON_ID):
    identity = Identifier(c.sizeof(Identifier), hwnd, icon_id)
    rect = w.RECT()
    hr = get_rect(c.byref(identity), c.byref(rect))
    return hr, (rect.left, rect.top, rect.right, rect.bottom)


def check(process, hwnd):
    def restored():
        return visible(hwnd) and not iconic(hwnd)

    def current_rect():
        hr, rect = icon_location(hwnd)
        return rect if hr >= 0 and rect[2] > rect[0] and rect[3] > rect[1] else None

    def sample(stage):
        # Repeat after short delays so a transient icon alone cannot pass.
        for _ in range(4):
            time.sleep(.075)
            if not belongs_to(hwnd, process) or not current_rect():
                raise RuntimeError(f"Missing icon at {stage}: {icon_location(hwnd)}")
        return current_rect()

    wait_for(restored, "first visible frame", process, 35)
    try:
        wait_for(current_rect, "registered icon", process)
    except TimeoutError as exc:
        raise RuntimeError(f"Shell_NotifyIconGetRect failed: {icon_location(hwnd)}") from exc
    if icon_location(hwnd, ICON_ID + 100)[0] >= 0:
        raise RuntimeError("Unregistered icon ID unexpectedly found")
    results = {"pid": process.pid, "hwnd": hex(hwnd), "running": sample("running")}
    for name, event in [("click", NIN_SELECT), ("keyboard", NIN_KEYSELECT)]:
        message(hwnd, process, WM_SYSCOMMAND, SC_MINIMIZE)
        wait_for(lambda: not restored(), "minimize", process)
        rect = sample(name + " minimized")
        if restored():
            raise RuntimeError("Window did not remain minimized")
        results[name + "_minimized"] = rect
        x, y = (rect[0] + rect[2]) // 2, (rect[1] + rect[3]) // 2
        # NOTIFYICON_VERSION_4 packs screen coordinates in wParam, uID and
        # event in lParam. No physical pointer or keystrokes are generated.
        coords = (x & 0xFFFF) | ((y & 0xFFFF) << 16)
        message(hwnd, process, TRAY_CALLBACK, coords, (ICON_ID << 16) | event)
        wait_for(restored, name + " restore", process)
        results[name + "_restored"] = sample(name + " restored")
        if not restored():
            raise RuntimeError("Window did not remain restored")
    message(hwnd, process, WM_CLOSE)
    code = process.wait(timeout=15)
    if code:
        raise RuntimeError(f"Focus exited with {code}")
    wait_for(lambda: icon_location(hwnd)[0] < 0, "notification icon removal")
    results["removed"] = True
    print(json.dumps(results))


def run(exe, home):
    root = home / "library"
    root.mkdir()
    (root / "test.txt").write_text("Focus tray smoke test", encoding="utf-8")
    local = home / "profile"
    local.mkdir()
    env = dict(os.environ, LOCALAPPDATA=str(local), WEBVIEW2_USER_DATA_FOLDER=str(home / "webview"))
    env.pop("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", None)
    process = subprocess.Popen([str(exe), "--root", str(root)], cwd=home, env=env,
                               creationflags=subprocess.CREATE_NO_WINDOW)
    hwnd = None
    try:
        hwnd = wait_for(lambda: find_window(process), "Focus HWND", process, 20)
        check(process, hwnd)
    finally:
        if process.poll() is None:
            if hwnd and belongs_to(hwnd, process):
                post(hwnd, WM_CLOSE, 0, 0)
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.terminate()  # Only the child process handle we own.
                process.wait(timeout=5)


if __name__ == "__main__":
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[1] / "dist" / "Focus.exe"
    temp = tempfile.TemporaryDirectory(prefix="focus-tray-")
    try:
        run(target.resolve(strict=True), Path(temp.name))
    finally:
        # WebView2 may keep handles open briefly after the host exits.
        for attempt in range(20):
            try:
                temp.cleanup()
                break
            except OSError:
                if attempt == 19:
                    raise
                time.sleep(.25)

"""Sample only the Focus test window created by startup.cjs during startup."""
import ctypes as c
from ctypes import wintypes as w
import json
import sys
import time

user = c.WinDLL("user32", use_last_error=True)
user.SetProcessDpiAwarenessContext(c.c_void_p(-4))
wanted = int(sys.argv[1])
callback = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
target = None


@callback
def find(hwnd, unused):
    global target
    owner = w.DWORD()
    user.GetWindowThreadProcessId(w.HWND(hwnd), c.byref(owner))
    if owner.value == wanted:
        name = c.create_unicode_buffer(200)
        user.GetClassNameW(w.HWND(hwnd), name, len(name))
        if name.value.startswith("Focus.Search.Desktop.v3."):
            target = w.HWND(hwnd)
            return False
    return True


start = time.monotonic()
while target is None and time.monotonic() - start < 12:
    user.EnumWindows(find, 0)
    time.sleep(0.005)
if not target:
    sys.exit("No matching native test window")
styles, insets = set(), set()
shown = False
count = 0
until = time.monotonic() + 3
while time.monotonic() < until and user.IsWindow(target):
    style = user.GetWindowLongW(target, -16) & 0xffffffff
    styles.add(style)
    if style & 0x00c00000 == 0x00c00000:
        sys.exit("Unexpected WS_CAPTION")
    rect, origin = w.RECT(), w.POINT()
    if user.GetWindowRect(target, c.byref(rect)) and user.ClientToScreen(target, c.byref(origin)):
        insets.add(origin.y - rect.top)
    shown |= bool(user.IsWindowVisible(target))
    count += 1
    time.sleep(0.006)
print(json.dumps(dict(samples=count, styles=[hex(s) for s in styles],
                      top_insets=sorted(insets), shown=shown, dpi=user.GetDpiForWindow(target))))
if count < 10 or not insets or max(insets) > 2:
    sys.exit("Unexpected frame or insufficient samples")


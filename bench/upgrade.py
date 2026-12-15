"""Exercise the actual upgrade wizard with an isolated, running Focus."""
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager

import setupui as ui
import tray


@contextmanager
def running(exe, home, minimized):
    library = home / "library"
    library.mkdir(parents=True)
    (library / "sample.txt").write_text("test")
    env = dict(os.environ, LOCALAPPDATA=str(home), WEBVIEW2_USER_DATA_FOLDER=str(home / "webview"))
    child = subprocess.Popen([exe, "--root", library], cwd=home, env=env)
    try:
        hwnd = tray.wait_for(lambda: tray.find_window(child), "Focus window", child, 20)
        tray.wait_for(lambda: tray.visible(hwnd) and tray.icon_location(hwnd)[0] >= 0,
                      "Focus notification icon", child, 30)
        if minimized:
            tray.message(hwnd, child, tray.WM_SYSCOMMAND, tray.SC_MINIMIZE)
            tray.wait_for(lambda: tray.iconic(hwnd), "minimized Focus", child)
        yield child
    finally:
        if child.poll() is None:
            hwnd = tray.find_window(child)
            if hwnd:
                tray.message(hwnd, child, tray.WM_CLOSE)
            child.wait(timeout=12)


def retry_button(main):
    for dialog in ui.windows():
        if dialog == main or ui.cls(dialog) != "#32770" or not ui.usable(dialog):
            continue
        controls = ui.windows(dialog)
        if not any("THIRD-PARTY-NOTICES.txt" in ui.text(h) for h in controls):
            continue
        for h in controls:
            if ui.ctrlid(h) == 4 and ui.usable(h):  # IDRETRY
                return dialog, h


def upgrade(setup, app, child, locked):
    si = subprocess.STARTUPINFO()
    si.dwFlags = subprocess.STARTF_USESHOWWINDOW
    si.wShowWindow = subprocess.SW_HIDE
    ui.proc = subprocess.Popen([setup], cwd=setup.parent, startupinfo=si)
    ui.pid = ui.proc.pid
    try:
        main, edit, _, run, install = ui.wizard()
        ui.position(main, None, -22000, -22000, 0, 0, 0x15)
        ui.check(Path(ui.text(edit)) == app, "Unexpected upgrade path")
        ui.message(run, 0xF1, 0)
        ui.check(ui.message(run, 0xF0) == 0, "Auto-launch still selected")
        ui.check(child.poll() is None, "Focus closed before Install")
        ui.check(ui.owned(main) and ui.post(main, 0x111, ui.ctrlid(install), install), "Install failed")
        if locked:
            dialog, button = tray.wait_for(lambda: retry_button(main), "Retry dialog", ui.proc, 20)
            locked.close()
            ui.check(ui.owned(dialog) and ui.post(dialog, 0x111, 4, button), "Retry failed")
        ui.check(ui.proc.wait(timeout=20) == 0, "Installation failed")
        ui.check(child.wait(timeout=5) == 0, "Focus did not exit normally")
    finally:
        if ui.proc.poll() is None:
            ui.proc.terminate()
            ui.proc.wait(timeout=10)


def test(setup, app):
    root = setup.parent
    ui.check(root.resolve(strict=True) == root and
             re.fullmatch(r"Focus-setup-test-[a-f0-9]{32}", root.name), "Private folder required")
    ui.check(re.fullmatch(r"Test-\d+\.\d+\.\d+\.exe", setup.name) and
             setup.resolve(strict=True) == setup, "Private installer required")
    exe = app / "Focus.exe"
    ui.check(root in app.parents and exe.resolve(strict=True) == exe, "Private installation required")
    temp = tempfile.TemporaryDirectory(dir=root)
    try:
        home = Path(temp.name)
        other = Path(__file__).resolve().parents[1] / "dist" / "Focus.exe"
        with running(other, home / "other", False) as control:
            with running(exe, home / "minimized", True) as child:
                upgrade(setup, app, child, None)
                print("PASS upgrade with minimized Focus, clean exit without prompts")
            with running(exe, home / "visible", False) as child:
                with (app / "THIRD-PARTY-NOTICES.txt").open("rb") as locked:
                    upgrade(setup, app, child, locked)
                print("PASS visible Focus closed, external lock released and Retry resumed installation")
            ui.check(control.poll() is None, "Another installation was closed")
            print("PASS other installation still running")
    finally:
        # The WebView2 subprocess can briefly retain profile handles after WM_CLOSE.
        for attempt in range(25):
            try:
                temp.cleanup()
                break
            except OSError as exc:
                # WebView2 can also create a final profile entry between
                # enumeration and rmdir (ERROR_DIR_NOT_EMPTY).
                if attempt == 24 or (not isinstance(exc, PermissionError)
                                     and getattr(exc, "winerror", None) != 145):
                    raise
                time.sleep(.25)


if __name__ == "__main__":
    test(*map(Path, sys.argv[1:]))

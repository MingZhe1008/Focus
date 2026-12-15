//! Explorer owns the tray entry, while the existing main window owns its icon.
use std::{mem::size_of, sync::OnceLock};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

pub const CALLBACK: u32 = WM_APP + 3;
pub const RETRY: usize = CALLBACK as usize;
const ID: u32 = 1;
const OPEN: usize = 1;
const QUIT: usize = 2;
static TASKBAR: OnceLock<u32> = OnceLock::new();

pub fn taskbar_created(msg: u32) -> bool {
    msg != 0 && TASKBAR.get() == Some(&msg)
}

fn identity(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ID,
        ..Default::default()
    }
}

pub unsafe fn install(hwnd: HWND) {
    TASKBAR.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
    update(hwnd);
}

pub unsafe fn update(hwnd: HWND) {
    if TASKBAR.get().is_none() {
        return;
    }
    let small = SendMessageW(hwnd, WM_GETICON, Some(WPARAM(ICON_SMALL as usize)), None);
    let mut data = identity(hwnd);
    data.hIcon = if small.0 != 0 {
        HICON(small.0 as _)
    } else {
        HICON(GetClassLongPtrW(hwnd, GCLP_HICON) as _)
    };
    data.uCallbackMessage = CALLBACK;
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    for (unit, src) in data.szTip.iter_mut().zip("Focus".encode_utf16()) {
        *unit = src;
    }
    if Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() || Shell_NotifyIconW(NIM_ADD, &data).as_bool()
    {
        let _ = KillTimer(Some(hwnd), RETRY);
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
    } else {
        // Explorer may be starting up or restarting after a crash.
        SetTimer(Some(hwnd), RETRY, 3000, None);
    }
}

pub unsafe fn remove(hwnd: HWND) {
    let _ = KillTimer(Some(hwnd), RETRY);
    let _ = Shell_NotifyIconW(NIM_DELETE, &identity(hwnd));
}

pub unsafe fn on_event(hwnd: HWND, w: WPARAM, l: LPARAM) {
    const KEY_SELECT: u32 = NIN_SELECT | NINF_KEY;
    let id = (l.0 as u32) >> 16;
    let code = (l.0 as u32) & 0xffff;
    let action = match (id, code) {
        (ID, NIN_SELECT | KEY_SELECT) => OPEN,
        (ID, WM_CONTEXTMENU) => menu(hwnd),
        // Older Shell callback format if NIM_SETVERSION was rejected.
        (0, WM_LBUTTONUP) if w.0 == ID as usize => OPEN,
        (0, WM_RBUTTONUP) if w.0 == ID as usize => menu(hwnd),
        _ => return,
    };
    let msg = match action {
        OPEN => WM_APP, // Same restore and search focus path as a second launch.
        QUIT => WM_CLOSE,
        _ => {
            let _ = Shell_NotifyIconW(NIM_SETFOCUS, &identity(hwnd));
            return;
        }
    };
    let _ = PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0));
}

unsafe fn menu(hwnd: HWND) -> usize {
    let Ok(menu) = CreatePopupMenu() else {
        return 0;
    };
    let _ = AppendMenuW(menu, MF_STRING, OPEN, w!("打开 Focus"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, QUIT, w!("退出"));
    let _ = SetMenuDefaultItem(menu, OPEN as u32, 0);
    let mut at = POINT::default();
    let _ = GetCursorPos(&mut at);
    // Anchor a keyboard invocation to the icon instead of the mouse pointer.
    let identifier = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: hwnd,
        uID: ID,
        ..Default::default()
    };
    if let Ok(r) = Shell_NotifyIconGetRect(&identifier) {
        if at.x < r.left || at.x >= r.right || at.y < r.top || at.y >= r.bottom {
            at.x = (r.left + r.right) / 2;
            at.y = r.top;
        }
    }
    let _ = SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_WORKAREA,
        at.x,
        at.y,
        None,
        hwnd,
        None,
    );
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    command.0 as usize
}

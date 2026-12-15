use std::cell::{Cell, RefCell};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller;
use windows::{
    core::{w, Interface, Result, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::ReleaseCapture, WindowsAndMessaging::*},
    },
};
thread_local! {static VIEW:RefCell<Option<ICoreWebView2Controller>>=const{RefCell::new(None)};}
unsafe fn resize(hwnd: HWND) {
    let mut r = RECT::default();
    if GetClientRect(hwnd, &mut r).is_ok() {
        VIEW.with(|v| {
            if let Some(view) = v.borrow().as_ref() {
                let _ = view.SetBounds(r);
            }
        });
    }
}
pub unsafe fn bind(hwnd: HWND, c: ICoreWebView2Controller) {
    if let Ok(physical) =
        c.cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller3>()
    {
        let _ = physical.SetShouldDetectMonitorScaleChanges(true);
        let _ = physical.SetBoundsMode(
            webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_BOUNDS_MODE_USE_RAW_PIXELS,
        );
    }
    let _ = c.SetIsVisible(true);
    VIEW.with(|v| *v.borrow_mut() = Some(c));
    resize(hwnd)
}
pub unsafe fn dpi_awareness() {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
}

pub unsafe fn set_icons(hwnd: HWND) {
    let Ok(module) = GetModuleHandleW(None) else {
        return;
    };
    let dpi = GetDpiForWindow(hwnd);
    for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
        let side = GetSystemMetricsForDpi(metric, dpi);
        if let Ok(icon) = LoadImageW(
            Some(HINSTANCE(module.0)),
            PCWSTR(1usize as *const u16),
            IMAGE_ICON,
            side,
            side,
            LR_DEFAULTCOLOR,
        ) {
            let old = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(kind as usize)),
                Some(LPARAM(icon.0 as isize)),
            );
            if old.0 != 0 {
                let _ = DestroyIcon(HICON(old.0 as _));
            }
        }
    }
}
pub unsafe fn create(profile: &std::path::Path) -> Result<HWND> {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    profile.hash(&mut hash);
    let class_id = HSTRING::from(format!("Focus.Search.Desktop.v3.{:016x}", hash.finish()));
    let class = PCWSTR(class_id.as_ptr());
    if let Ok(prev) = FindWindowW(class, PCWSTR::null()) {
        let _ = PostMessageW(Some(prev), WM_APP, WPARAM(0), LPARAM(0));
        return Ok(HWND::default());
    }
    let instance = HINSTANCE(GetModuleHandleW(None)?.0);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        lpszClassName: class,
        hInstance: instance,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hIcon: CreateIconFromResourceEx(
            include_bytes!("../ui/focus.png"),
            true,
            0x30000,
            64,
            64,
            LR_DEFAULTCOLOR,
        )
        .unwrap_or_default(),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let scale = GetDpiForSystem() as i32;
    let mut r = RECT::default();
    SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        Some((&mut r as *mut RECT).cast()),
        Default::default(),
    )?;
    let w = (1140 * scale / 96).min(r.right - r.left - 32);
    let h = (728 * scale / 96).min(r.bottom - r.top - 32);
    let hwnd = CreateWindowExW(
        WS_EX_APPWINDOW,
        class,
        w!("Focus"),
        // No WS_CAPTION, even during creation and the first non-client paint.
        WS_POPUP | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_CLIPCHILDREN,
        (r.left + r.right - w) / 2,
        (r.top + r.bottom - h) / 2,
        w,
        h,
        None,
        None,
        Some(instance),
        None,
    )?;
    set_icons(hwnd);
    SetWindowPos(
        hwnd,
        None,
        0,
        0,
        0,
        0,
        SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
    )?;
    Ok(hwnd)
}
// Only the UI thread owns the main HWND. Keep the pre-snap placement
// across changes between zones and across a minimize/restore cycle.
thread_local! {
    static BEFORE_SNAP: Cell<Option<RECT>> = const { Cell::new(None) };
    static LAST_CAPTION: Cell<Option<(bool, bool)>> = const { Cell::new(None) };
}
pub const CAPTION_CHANGED: u32 = WM_APP + 4;

pub unsafe fn caption(hwnd: HWND) -> (bool, bool) {
    (IsZoomed(hwnd).as_bool(), BEFORE_SNAP.get().is_some())
}

unsafe fn notify_caption(hwnd: HWND) {
    if IsIconic(hwnd).as_bool() {
        return;
    }
    let current = Some(caption(hwnd));
    if LAST_CAPTION.replace(current) != current {
        let _ = PostMessageW(Some(hwnd), CAPTION_CHANGED, WPARAM(0), LPARAM(0));
    }
}

unsafe fn place(hwnd: HWND, r: RECT) -> bool {
    SetWindowPos(
        hwnd,
        None,
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
    )
    .is_ok()
}

unsafe fn snap(hwnd: HWND, zone: usize) {
    // The UI sends the start and width in sixths. Only these zones are legal.
    if !matches!(zone, 3 | 33 | 4 | 42 | 2 | 24 | 22) {
        return;
    }
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
        return;
    }
    let area = mi.rcWork;
    let width = area.right - area.left;
    let start = (zone / 10) as i32;
    let end = start + (zone % 10) as i32;
    let min = (360 * GetDpiForWindow(hwnd) as i32 / 96).min(width);
    let span = (width * end / 6 - width * start / 6).max(min);
    let x = (width * start / 6).min(width - span);
    let target = RECT {
        left: area.left + x,
        right: area.left + x + span,
        ..area
    };
    if IsZoomed(hwnd).as_bool() {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }
    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect).is_err() {
        return;
    }
    let previous = BEFORE_SNAP.get();
    BEFORE_SNAP.set(previous.or(Some(rect)));
    if !place(hwnd, target) {
        BEFORE_SNAP.set(previous);
    }
    notify_caption(hwnd);
}

pub unsafe fn command(hwnd: HWND, op: &str, edge: usize) {
    if op == "snap" {
        snap(hwnd, edge);
        return;
    }
    if matches!(op, "max" | "restore") && !IsZoomed(hwnd).as_bool() {
        if let Some(r) = BEFORE_SNAP.take() {
            if !place(hwnd, r) {
                BEFORE_SNAP.set(Some(r));
            }
            notify_caption(hwnd);
            return;
        }
    }
    let (msg, param) = match op {
        "full" => (WM_SYSCOMMAND, SC_MAXIMIZE as usize),
        "restore" => (WM_SYSCOMMAND, SC_RESTORE as usize),
        "close" => (WM_CLOSE, 0),
        "min" => (WM_SYSCOMMAND, SC_MINIMIZE as usize),
        "max" => (
            WM_SYSCOMMAND,
            if IsZoomed(hwnd).as_bool() {
                SC_RESTORE
            } else {
                SC_MAXIMIZE
            } as usize,
        ),
        "move" => {
            let _ = ReleaseCapture();
            (WM_NCLBUTTONDOWN, HTCAPTION as usize)
        }
        "resize" if (10..=17).contains(&edge) && !IsZoomed(hwnd).as_bool() => {
            let _ = ReleaseCapture();
            (WM_NCLBUTTONDOWN, edge)
        }
        _ => return,
    };
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let _ = PostMessageW(
        Some(hwnd),
        msg,
        WPARAM(param),
        LPARAM((((p.y as u32) << 16) | (p.x as u32 & 65535)) as isize),
    );
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        crate::tray::CALLBACK => crate::tray::on_event(hwnd, w, l),
        WM_TIMER if w.0 == crate::tray::RETRY => crate::tray::install(hwnd),
        _ if crate::tray::taskbar_created(msg) => crate::tray::install(hwnd),
        WM_NCCALCSIZE => {
            if IsZoomed(hwnd).as_bool() {
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi)
                    .as_bool()
                {
                    // For wParam == 0 lParam points to RECT directly. Otherwise
                    // the first member of NCCALCSIZE_PARAMS is also this RECT.
                    *(l.0 as *mut RECT) = mi.rcWork;
                }
            }
        }
        WM_DPICHANGED => {
            set_icons(hwnd);
            crate::tray::update(hwnd);
            let r = &*(l.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            resize(hwnd);
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(l.0 as *mut MINMAXINFO);
            let scale = GetDpiForWindow(hwnd) as i32;
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let min_width = if BEFORE_SNAP.get().is_some() {
                360
            } else {
                560
            };
            let (mut x, mut y) = (min_width * scale / 96, 360 * scale / 96);
            if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool()
            {
                x = x.min(mi.rcWork.right - mi.rcWork.left);
                y = y.min(mi.rcWork.bottom - mi.rcWork.top);
            }
            info.ptMinTrackSize = POINT { x, y };
        }
        WM_MOVING | WM_SIZING => {
            BEFORE_SNAP.set(None);
            notify_caption(hwnd);
            return DefWindowProcW(hwnd, msg, w, l);
        }
        WM_SIZE => {
            if IsZoomed(hwnd).as_bool() {
                BEFORE_SNAP.set(None);
            }
            resize(hwnd);
            notify_caption(hwnd);
        }
        WM_MOVE => VIEW.with(|v| {
            if let Some(c) = v.borrow().as_ref() {
                let _ = c.NotifyParentWindowPositionChanged();
            }
        }),
        WM_DESTROY => {
            crate::tray::remove(hwnd);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    LRESULT(0)
}

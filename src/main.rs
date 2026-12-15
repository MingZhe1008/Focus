#![windows_subsystem = "windows"]
use focus::{engine, index};
mod tray;
mod window;
use engine::{Reply, Request};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{E_POINTER, HWND, LPARAM, WPARAM},
        System::Com::*,
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn main() {
    unsafe {
        window::dpi_awareness();
    }
    if let Err(e) = run() {
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(format!(
                    "Focus 启动失败\n{e}\n请确认已安装 Microsoft Edge WebView2 运行时。"
                )),
                w!("Focus"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn webview(hwnd: HWND, profile: &Path) -> Result<ICoreWebView2Controller> {
    let data = HSTRING::from(profile);
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &data, None, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |error, env| {
            error?;
            let _ = tx.send(env);
            Ok(())
        }),
    )?;
    let env = rx.recv()?.ok_or(windows::core::Error::from(E_POINTER))?;
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            env.CreateCoreWebView2Controller(hwnd, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |error, ctrl| {
            error?;
            let _ = tx.send(ctrl);
            Ok(())
        }),
    )?;
    Ok(rx.recv()?.ok_or(windows::core::Error::from(E_POINTER))?)
}

fn push(view: &ICoreWebView2, data: Value) {
    unsafe {
        let _ = view.PostWebMessageAsJson(&HSTRING::from(data.to_string()));
    }
}
fn action(hwnd: HWND, verb: &str, path: &str) -> bool {
    if !Path::new(path).exists() {
        return false;
    }
    let file = HSTRING::from(path);
    unsafe {
        match verb {
            "reveal" => {
                let pidl = ILCreateFromPathW(&file);
                if pidl.is_null() {
                    return false;
                }
                let ok = SHOpenFolderAndSelectItems(pidl, None, 0).is_ok();
                ILFree(Some(pidl));
                ok
            }
            "open" => {
                ShellExecuteW(
                    Some(hwnd),
                    w!("open"),
                    &file,
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                )
                .0 as usize
                    > 32
            }
            _ => false,
        }
    }
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    let offline = args
        .windows(2)
        .find(|p| p[0] == "--efu")
        .map(|p| PathBuf::from(&p[1]));
    let readonly = offline.is_some();
    let custom = args
        .windows(2)
        .find(|p| p[0] == "--root")
        .map(|p| PathBuf::from(&p[1]));
    let home = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("未找到本地应用数据目录")?)
        .join("FocusSearch");
    let (roots, home) = if let Some(path) = &offline {
        if !path.is_file() {
            return Err("未找到 EFU 文件".into());
        }
        use std::hash::{Hash, Hasher};
        let p = std::path::absolute(path)?;
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        p.hash(&mut hash);
        (vec![p], home.join(format!("list-{:016x}", hash.finish())))
    } else if let Some(path) = custom {
        let p = std::path::absolute(path)?;
        if !p.is_dir() {
            return Err("搜索目录不存在".into());
        }
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        p.hash(&mut hash);
        (vec![p], home.join(format!("scope-{:016x}", hash.finish())))
    } else {
        (index::fixed_drives(), home)
    };
    if roots.is_empty() {
        return Err("未找到可索引的本地磁盘".into());
    }
    fs::create_dir_all(&home)?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let hwnd = window::create(&home)?;
        if hwnd.0.is_null() {
            return Ok(());
        }
        let drives = roots
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>();
        let (db, scan) = if let Some(file) = offline {
            focus::efu::open_readonly(file)
        } else {
            index::start(roots, home.clone())
        };
        let controller = webview(hwnd, &home.join("WebView-v3"))?;
        let view = controller.CoreWebView2()?;
        window::bind(hwnd, controller.clone());
        let config = view.Settings()?;
        config.SetAreDefaultContextMenusEnabled(false)?;
        config.SetAreDevToolsEnabled(false)?;
        config.SetIsZoomControlEnabled(false)?;
        config.SetIsStatusBarEnabled(false)?;
        config.SetAreHostObjectsAllowed(false)?;
        let mut token = 0;
        let first_navigation = std::cell::Cell::new(true);
        view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, e| {
                if let Some(e) = e {
                    let mut uri = PWSTR::null();
                    e.Uri(&mut uri)?;
                    let url = CoTaskMemPWSTR::from(uri).to_string();
                    if !first_navigation.replace(false)
                        || !(url == "about:blank" || url.starts_with("data:text/html"))
                    {
                        e.SetCancel(true)?
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(arg) = args {
                    arg.SetHandled(true)?
                }
                Ok(())
            })),
            &mut token,
        )?;

        let shortcut = RegisterHotKey(
            Some(hwnd),
            1,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            VK_SPACE.0 as u32,
        )
        .is_ok();
        let settings = home.join("settings-v2.json");
        let previous_settings = home.join("settings.json");
        let (tx, rx) = mpsc::channel();
        let target = hwnd.0 as usize;
        let search = engine::worker(db.clone(), move |r| {
            if tx.send(r).is_ok() {
                let _ = PostMessageW(Some(HWND(target as _)), WM_APP + 1, WPARAM(0), LPARAM(0));
            }
        });
        let first_frame = std::cell::Cell::new(true);
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |sender, args| {
                let (Some(sender), Some(args)) = (sender, args) else {
                    return Ok(());
                };
                let mut src = PWSTR::null();
                args.Source(&mut src)?;
                if CoTaskMemPWSTR::from(src).to_string() != "about:blank" {
                    return Ok(());
                }
                let mut msg = PWSTR::null();
                args.WebMessageAsJson(&mut msg)?;
                let raw = CoTaskMemPWSTR::from(msg).to_string();
                let Ok(v) = serde_json::from_str::<Value>(&raw) else {
                    return Ok(());
                };
                let cmd = v["cmd"].as_str().unwrap_or_default();
                let id = v["id"].as_u64().unwrap_or_default();
                let row = v["row"].as_u64().unwrap_or_default() as usize;
                match cmd {
                    "init" => {
                        let prefs = fs::read(&settings).or_else(|_|fs::read(&previous_settings))
                            .ok()
                            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
                        push(
                            &sender,
                            json!({"type":"init","drives":drives,"hotkey":shortcut,"prefs":prefs,"readonly":readonly,
                                "status":engine::status_snapshot(&db.read().unwrap()),"version":env!("CARGO_PKG_VERSION")}),
                        );
                    }
                    "present" if first_frame.replace(false) => {
                        let _ = PostMessageW(Some(hwnd), WM_APP + 2, WPARAM(0), LPARAM(0));
                    }
                    "save" if raw.len() < 2_000_000 => {
                        if fs::write(&settings, v["prefs"].to_string()).is_err() {
                            push(&sender, json!({"type":"toast","msg":"无法保存偏好设置"}))
                        }
                    }
                    "search" => {
                        if let Ok(q) = serde_json::from_value(v) {
                            let _ = search.send(Request::Search(q));
                        }
                    }
                    "page" => {
                        let _ = search.send(Request::Page(id, row));
                    }
                    "open" | "reveal" if readonly =>push(&sender,json!({"type":"toast","msg":"离线清单只允许查询和复制路径"})),
                    "open" | "reveal" => {
                        if let Some(p) = v["path"].as_str() {
                            let _ = search.send(Request::Action(id, row, p.into(), cmd.into()));
                        }
                    }
                    "refresh" => {
                        let _ = scan.send(index::Event::Full);
                    }
                    _ => window::command(hwnd, cmd, row),
                }
                Ok(())
            })),
            &mut token,
        )?;
        let html = include_str!("../ui/index.html")
            .replace("<!--APP_ICON-->", include_str!("../ui/focus.svg"))
            .replace("/*STYLE*/", include_str!("../ui/style.css"))
            .replace("/*SCRIPT*/", include_str!("../ui/app.js"));
        view.NavigateToString(&HSTRING::from(html))?;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            match msg.message {
                // The WebView has its theme, title controls and initial state.
                m if m == WM_APP + 2 => {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    // Refresh the taskbar button once Explorer has seen the window.
                    window::set_icons(hwnd);
                    tray::install(hwnd);
                }
                window::CAPTION_CHANGED => {
                    let (maximized, snapped) = window::caption(hwnd);
                    push(
                        &view,
                        json!({"type":"window", "maximized":maximized, "snapped":snapped}),
                    );
                }
                m if m == WM_APP + 1 => {
                    for reply in rx.try_iter() {
                        match reply {
                            Reply::Data(data) => push(&view, data),
                            Reply::Page(raw) => {
                                let _ = view.PostWebMessageAsJson(&HSTRING::from(raw));
                            }
                            Reply::Action(verb, path) => {
                                if !action(hwnd, &verb, &path) {
                                    push(
                                        &view,
                                        json!({"type":"toast","msg":"无法打开，文件可能已移动或无权访问"}),
                                    )
                                }
                            }
                        }
                    }
                }
                WM_HOTKEY | WM_APP => {
                    if msg.message == WM_HOTKEY
                        && GetForegroundWindow() == hwnd
                        && !IsIconic(hwnd).as_bool()
                    {
                        let _ = ShowWindow(hwnd, SW_MINIMIZE);
                    } else {
                        if IsIconic(hwnd).as_bool() {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                        } else if !IsWindowVisible(hwnd).as_bool() {
                            let _ = ShowWindow(hwnd, SW_SHOW);
                        }
                        let _ = SetForegroundWindow(hwnd);
                        let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                        push(&view, json!({"type":"focus"}));
                    }
                }
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        let _ = UnregisterHotKey(Some(hwnd), 1);
        let _ = controller.Close();
    }
    Ok(())
}

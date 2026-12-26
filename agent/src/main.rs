#![windows_subsystem = "windows"]
mod manager;
mod model;
mod native;
use manager::*;
use native::wide;
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicIsize, AtomicU32, Ordering},
        mpsc, Mutex, OnceLock,
    },
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    NetworkManagement::IpHelper::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};
const CLASS: &str = "WebDAVDrive3.Tray";
const TRAY: u32 = WM_APP + 1;
const SHOW: u32 = WM_APP + 2;
const LANGUAGE_CHANGED: u32 = WM_APP + 3;
static OWNER: OnceLock<Shared> = OnceLock::new();
static SIGNAL: OnceLock<mpsc::Sender<Wake>> = OnceLock::new();
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static RESTART: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
struct UiLifecycle {
    pid: u32,
    cleaning: bool,
    reopen_after_clean: bool,
}
static UI_STATE: Mutex<UiLifecycle> = Mutex::new(UiLifecycle {
    pid: 0,
    cleaning: false,
    reopen_after_clean: false,
});

fn ui_lock() -> std::sync::MutexGuard<'static, UiLifecycle> {
    UI_STATE.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn is_cache_cleaning() -> bool {
    ui_lock().cleaning
}
fn message(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            wide("WebDAV Drive").as_ptr(),
            MB_ICONERROR,
        );
    }
}
fn signal(full: Wake) {
    if let Some(s) = SIGNAL.get() {
        let _ = s.send(full);
    }
}
unsafe extern "system" fn changed(
    _: *const std::ffi::c_void,
    _: *const MIB_IPINTERFACE_ROW,
    _: MIB_NOTIFICATION_TYPE,
) {
    signal(Wake::Network);
}
unsafe extern "system" fn activate(h: HWND, pid: LPARAM) -> i32 {
    let mut p = 0;
    GetWindowThreadProcessId(h, &mut p);
    if p == pid as u32 && IsWindowVisible(h) != 0 {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
        return 0;
    }
    1
}
static CLOSE_TICKS: AtomicU32 = AtomicU32::new(0);
static CLOSING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
unsafe extern "system" fn close_ui(h: HWND, pid: LPARAM) -> i32 {
    let mut p = 0;
    GetWindowThreadProcessId(h, &mut p);
    if p == pid as u32 && IsWindowVisible(h) != 0 {
        let mut title = [0u16; 64];
        let n = GetWindowTextW(h, title.as_mut_ptr(), 64);
        if n > 0 && String::from_utf16_lossy(&title[..n as usize]) == "WebDAV Drive" {
            PostMessageW(h, WM_CLOSE, 0, 0);
            return 0;
        }
    }
    1
}
// Bound each kind of slow Windows/network call separately. A stuck browse
// must leave capacity for status checks. Mutations are never queued or replayed.
static WRITES: AtomicU32 = AtomicU32::new(0);
struct RequestSlot(&'static AtomicU32);

impl RequestSlot {
    fn acquire(op: &str) -> Option<Self> {
        static LIST: AtomicU32 = AtomicU32::new(0);
        static DIAGNOSTICS: AtomicU32 = AtomicU32::new(0);
        static NETWORK: AtomicU32 = AtomicU32::new(0);
        let (counter, limit) = match op {
            "list" => (&LIST, 2),
            "diagnostics" => (&DIAGNOSTICS, 2),
            "browse" | "probe" => (&NETWORK, 3),
            _ => (&WRITES, 1),
        };
        counter
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < limit).then_some(n + 1)
            })
            .ok()
            .map(|_| Self(counter))
    }
}

impl Drop for RequestSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[test]
fn slow_requests_are_bounded_and_writes_exclusive() {
    let _a = RequestSlot::acquire("list").unwrap();
    let _b = RequestSlot::acquire("list").unwrap();
    assert!(RequestSlot::acquire("list").is_none());
    let write = RequestSlot::acquire("save_server").unwrap();
    assert!(RequestSlot::acquire("disconnect").is_none());
    assert!(RequestSlot::acquire("diagnostics").is_some());
    drop(write);
    assert!(RequestSlot::acquire("disconnect").is_some());
}

fn show() {
    if CLOSING.load(Ordering::SeqCst) {
        return;
    }
    let mut ui = ui_lock();
    if ui.pid != 0 {
        let pid = ui.pid;
        drop(ui);
        unsafe {
            EnumWindows(Some(activate), pid as isize);
        }
        return;
    }
    if ui.cleaning {
        ui.reopen_after_clean = true;
        return;
    }
    let Some(owner) = OWNER.get().cloned() else {
        return;
    };
    let exe = std::env::current_exe()
        .unwrap()
        .with_file_name("webdav-ui.exe");
    let mut cmd = Command::new(exe);
    cmd.arg("--child")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            drop(ui);
            return message(&e.to_string());
        }
    };
    ui.pid = child.id();
    drop(ui);
    let writer = std::sync::Arc::new(Mutex::new(child.stdin.take().unwrap()));
    let send = move |result: serde_json::Value| {
        let mut out = writer.lock().unwrap();
        writeln!(out, "{result}").and_then(|_| out.flush()).is_ok()
    };
    let reader = BufReader::new(child.stdout.take().unwrap());
    let owner_exit = owner.clone();
    thread::spawn(move || {
        let exited = child.wait();
        let do_clean = {
            let mut ui = ui_lock();
            ui.pid = 0;
            let clean = take_pending_cache_clear(&owner_exit);
            if clean {
                ui.cleaning = true;
            }
            clean
        };
        if !exited.is_ok_and(|s| s.success()) && !CLOSING.load(Ordering::SeqCst) {
            message(tray_language().text(
                "The window closed unexpectedly. Check that WebView2 Runtime is installed.",
                "管理窗口异常退出，请检查 WebView2 Runtime 是否已安装。",
            ));
        }
        if do_clean {
            thread::sleep(Duration::from_millis(500));
            let res = native::clear_cache_dir();
            invalidate_cache_stats(&owner_exit);
            {
                let mut m = lock(&owner_exit);
                match res {
                    Ok(msg) => m.log(msg),
                    Err(e) => m.log(format!("WebView2 缓存清理失败：{e}")),
                }
            }
            let reopen = {
                let mut ui = ui_lock();
                ui.cleaning = false;
                std::mem::take(&mut ui.reopen_after_clean)
            };
            if reopen && !CLOSING.load(Ordering::SeqCst) {
                let hwnd = TRAY_HWND.load(Ordering::SeqCst) as HWND;
                if !hwnd.is_null() {
                    unsafe {
                        PostMessageW(hwnd, SHOW, 0, 0);
                    }
                }
            }
        }
    });
    thread::spawn(move || {
        let mut reader = reader;
        loop {
            // Allocate per-iteration Zeroizing buffer and drop immediately after parsing
            // so raw IPC JSON containing passwords is wiped from heap memory on every request (R2-M05).
            let parsed = {
                let mut line = zeroize::Zeroizing::new(String::new());
                let Ok(n) = reader.read_line(&mut line) else {
                    break;
                };
                if n == 0 {
                    break;
                }
                serde_json::from_str::<serde_json::Value>(line.trim_end())
            };
            let Ok(v) = parsed else {
                continue;
            };
            let id = v["requestId"].as_u64();
            let op = v["op"].as_str().unwrap_or_default();
            let Some(slot) = RequestSlot::acquire(op) else {
                if !send(json!({"requestId":id,"error":"后台忙，请稍后重试"})) {
                    break;
                }
                continue;
            };
            let update = matches!(
                op,
                "save_server"
                    | "delete_server"
                    | "delete_mount"
                    | "connect"
                    | "disconnect"
                    | "connect_server"
                    | "disconnect_server"
                    | "cleanup"
                    | "save_settings"
                    | "sync_startup"
                    | "toggle_auto"
            );
            let saving_settings = op == "save_settings";
            let shared = owner.clone();
            let respond = send.clone();
            let worker = thread::Builder::new().spawn(move || {
                let mut result = if CLOSING.load(Ordering::SeqCst) {
                    json!({"error":"后台正在退出，请稍候"})
                } else {
                    let result = handle(&shared, v).unwrap_or_else(|e| json!({"error":e}));
                    if saving_settings && result.get("error").is_none() {
                        let hwnd = TRAY_HWND.load(Ordering::SeqCst) as HWND;
                        if !hwnd.is_null() {
                            unsafe {
                                PostMessageW(hwnd, LANGUAGE_CHANGED, 0, 0);
                            }
                        }
                    }
                    if update {
                        signal(Wake::Update);
                    }
                    result
                };
                result["requestId"] = json!(id);
                drop(slot);
                respond(result);
            });
            if worker.is_err() && !send(json!({"requestId":id,"error":"后台忙，请稍后重试"}))
            {
                break;
            }
        }
    });
}
struct TrayIconState {
    handle: isize,
    w: i32,
    h: i32,
    owned: bool,
}
static TRAY_ICON: Mutex<TrayIconState> = Mutex::new(TrayIconState {
    handle: 0,
    w: 0,
    h: 0,
    owned: false,
});
unsafe fn tray_icon() -> HICON {
    let w = GetSystemMetrics(SM_CXSMICON).max(16);
    let h = GetSystemMetrics(SM_CYSMICON).max(16);
    let mut slot = TRAY_ICON.lock().unwrap_or_else(|e| e.into_inner());
    if slot.handle != 0 && slot.w == w && slot.h == h {
        return slot.handle as HICON;
    }
    let mut owned = true;
    let mut handle = LoadImageW(
        GetModuleHandleW(null()),
        1usize as _,
        IMAGE_ICON,
        w,
        h,
        LR_DEFAULTCOLOR,
    ) as HICON;
    if handle.is_null() {
        owned = false;
        handle = LoadIconW(GetModuleHandleW(null()), 1usize as _);
    }
    if handle.is_null() {
        owned = false;
        handle = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    if slot.owned && slot.handle != 0 {
        DestroyIcon(slot.handle as HICON);
    }
    slot.handle = handle as isize;
    slot.w = w;
    slot.h = h;
    slot.owned = owned;
    handle
}
unsafe fn destroy_tray_icon() {
    let mut slot = TRAY_ICON.lock().unwrap_or_else(|e| e.into_inner());
    if slot.owned && slot.handle != 0 {
        DestroyIcon(slot.handle as HICON);
    }
    slot.handle = 0;
    slot.w = 0;
    slot.h = 0;
    slot.owned = false;
}
fn tray_language() -> model::Language {
    OWNER.get().map(agent_language).unwrap_or_default()
}

fn menu_labels(lang: model::Language, auto_on: bool) -> [&'static str; 3] {
    [
        lang.text("Manage drives", "管理连接"),
        if auto_on {
            lang.text("Resume auto-connect", "恢复自动连接")
        } else {
            lang.text("Auto-connect is off", "自动连接已关闭")
        },
        lang.text("Exit", "退出后台"),
    ]
}

#[test]
fn tray_menu_uses_one_language() {
    use model::Language::*;
    assert_eq!(
        menu_labels(Chinese, true),
        ["管理连接", "恢复自动连接", "退出后台"]
    );
    assert_eq!(
        menu_labels(English, true),
        ["Manage drives", "Resume auto-connect", "Exit"]
    );
    assert_eq!(menu_labels(Chinese, false)[1], "自动连接已关闭");
    assert_eq!(menu_labels(English, false)[1], "Auto-connect is off");
}

unsafe fn icon(h: HWND, op: u32) -> bool {
    let mut n = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: tray_icon(),
        ..Default::default()
    };
    let label = wide(tray_language().text(
        "WebDAV Drive · Double-click to manage drives",
        "WebDAV Drive · 双击管理连接",
    ));
    n.szTip[..label.len()].copy_from_slice(&label);
    Shell_NotifyIconW(op, &n) != 0
}
unsafe fn add_icon(h: HWND) {
    if icon(h, NIM_ADD) || icon(h, NIM_MODIFY) {
        KillTimer(h, 1);
    } else {
        SetTimer(h, 1, 3000, None);
    }
}
unsafe extern "system" fn window(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        SHOW => show(),
        TRAY if l == WM_LBUTTONDBLCLK as isize => show(),
        TRAY if l == WM_RBUTTONUP as isize => {
            let menu = CreatePopupMenu();
            let auto_on = OWNER.get().is_none_or(is_auto_reconnect_enabled);
            let [manage, reconnect, exit] = menu_labels(tray_language(), auto_on);
            AppendMenuW(menu, MF_STRING, 1, wide(manage).as_ptr());
            let flags = if auto_on {
                MF_STRING
            } else {
                MF_STRING | MF_GRAYED
            };
            AppendMenuW(menu, flags, 2, wide(reconnect).as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, 3, wide(exit).as_ptr());
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            SetForegroundWindow(h);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                h,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(h, WM_NULL, 0, 0);
            match id {
                1 => show(),
                2 => {
                    if let Some(owner) = OWNER.get() {
                        let _ = resume_all(owner);
                    }
                }
                3 => {
                    PostMessageW(h, WM_CLOSE, 0, 0);
                }
                _ => {}
            }
        }
        WM_SETTINGCHANGE | WM_DISPLAYCHANGE | LANGUAGE_CHANGED => {
            icon(h, NIM_MODIFY);
        }
        WM_POWERBROADCAST if w == 18 || w == 7 => {
            signal(Wake::Network);
            return 1;
        }
        WM_TIMER if w == 1 => add_icon(h),
        WM_CLOSE | WM_TIMER if msg == WM_CLOSE || w == 2 => {
            if !CLOSING.swap(true, Ordering::SeqCst) {
                CLOSE_TICKS.store(0, Ordering::SeqCst);
            }
            if CLOSE_TICKS.fetch_add(1, Ordering::SeqCst) >= 40 {
                // Do not interrupt a save or a Windows mapping in progress.
                KillTimer(h, 2);
                CLOSING.store(false, Ordering::SeqCst);
                signal(Wake::Update);
                let mut note = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: h,
                    uID: 1,
                    uFlags: NIF_INFO,
                    ..Default::default()
                };
                let msg = wide(tray_language().text(
                    "The agent is still running. Try again when the current task finishes.",
                    "退出超时，后台已继续运行。请等当前操作完成后重试。",
                ));
                note.szInfo[..msg.len()].copy_from_slice(&msg);
                Shell_NotifyIconW(NIM_MODIFY, &note);
                return 0;
            }
            let pid = ui_lock().pid;
            if pid != 0 {
                EnumWindows(Some(close_ui), pid as isize);
            }
            if pid == 0
                && WRITES.load(Ordering::SeqCst) == 0
                && !is_cache_cleaning()
                && OWNER
                    .get()
                    .is_none_or(|m| m.try_lock().is_ok_and(|g| !g.working()))
            {
                KillTimer(h, 2);
                DestroyWindow(h);
            } else {
                SetTimer(h, 2, 250, None);
            }
        }
        WM_DESTROY => {
            icon(h, NIM_DELETE);
            destroy_tray_icon();
            PostQuitMessage(0);
        }
        _ if msg != 0 && msg == RESTART.load(Ordering::Relaxed) => {
            add_icon(h);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
// Only request shutdown of the installed copy in this directory.
unsafe fn shutdown_installed(class: *const u16) -> i32 {
    let h = FindWindowW(class, null());
    if h.is_null() {
        return 0;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    let proc = OpenProcess(
        PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
        0,
        pid,
    );
    if proc.is_null() {
        return 1;
    }
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    let known = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut len) != 0;
    let same = known
        && std::env::current_exe().is_ok_and(|p| {
            p.to_string_lossy()
                .eq_ignore_ascii_case(&String::from_utf16_lossy(&buf[..len as usize]))
        });
    let mut result = if known {
        if same {
            0
        } else {
            2
        }
    } else {
        1
    };
    if same {
        PostMessageW(h, WM_CLOSE, 0, 0);
        if WaitForSingleObject(proc, 12000) != WAIT_OBJECT_0 {
            result = 1;
        }
    }
    CloseHandle(proc);
    result
}
fn main() {
    unsafe {
        let class = wide(CLASS);
        if std::env::args().any(|a| a == "--shutdown-installed") {
            std::process::exit(shutdown_installed(class.as_ptr()))
        }
        let mutex = CreateMutexW(null(), 0, class.as_ptr());
        if mutex.is_null() {
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let h = FindWindowW(class.as_ptr(), null());
            if !h.is_null() {
                let mut pid = 0;
                GetWindowThreadProcessId(h, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(h, SHOW, 0, 0);
            }
            return;
        }
        let owner = match Manager::init() {
            Ok(m) => m,
            Err(e) => return message(&e),
        };
        let _ = OWNER.set(owner.clone());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        if h.is_null() {
            return message(
                tray_language().text("Could not initialize the tray icon.", "托盘初始化失败"),
            );
        }
        TRAY_HWND.store(h as isize, Ordering::SeqCst);
        RESTART.store(
            RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            Ordering::Relaxed,
        );
        add_icon(h);
        let (tx, rx) = mpsc::channel();
        let _ = SIGNAL.set(tx);
        let mut notify = null_mut();
        NotifyIpInterfaceChange(0, Some(changed), null(), false, &mut notify);
        let tray = std::env::args().any(|s| s == "--tray");
        let autostart = tray || std::env::args().any(|s| s == "--autostart");
        thread::spawn(move || {
            if autostart {
                recover(&owner, Wake::Tick)
            }
            loop {
                let event = if let Some(delay) = next_delay(&owner) {
                    rx.recv_timeout(delay).unwrap_or(Wake::Tick)
                } else {
                    match rx.recv() {
                        Ok(b) => b,
                        Err(_) => break,
                    }
                };
                if CLOSING.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(250));
                    continue;
                }
                if event != Wake::Update {
                    thread::sleep(Duration::from_millis(400));
                    let event = rx.try_iter().fold(event, Wake::max);
                    if !CLOSING.load(Ordering::SeqCst) {
                        recover(&owner, event)
                    }
                }
            }
        });
        if !tray {
            show()
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !notify.is_null() {
            CancelMibChangeNotify2(notify);
        }
        CloseHandle(mutex);
    }
}

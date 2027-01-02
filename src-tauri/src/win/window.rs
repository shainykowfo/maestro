//! Windows overlay window management:
//! - Top-center on `main` or `cursor` monitor
//! - Never steals focus (`WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`), hidden from Alt+Tab and taskbar
//! - Click-through outside the island: `WS_EX_TRANSPARENT` is dropped only while the cursor is over it.
//!   (`SetWindowRgn` would be event-free, but it turns off transparency: white edges and jagged corners.)
//! - Keyboard focus only in `mode open`, restored to previous foreground window when closing
//! - Fullscreen hiding on the island's own monitor
//! - System event watcher window for `WM_DISPLAYCHANGE`, `WM_POWERBROADCAST`, and `TaskbarCreated`
use crate::shape::IslandShape;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::thread;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::RegisterPowerSettingNotification;
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetWindowLongPtrW, GetWindowRect, IsWindow, RegisterClassW,
    RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    TranslateMessage, DEVICE_NOTIFY_WINDOW_HANDLE, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, HWND_TOPMOST, MSG, OBJID_WINDOW, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_DISPLAYCHANGE, WM_POWERBROADCAST,
    IsIconic, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_OVERLAPPED,
};

pub const OVERLAY_LOGICAL_W: f64 = 752.0;
pub const OVERLAY_LOGICAL_H: f64 = 480.0;

static OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
static PREV_HWND: AtomicIsize = AtomicIsize::new(0);
/// Стиль окна меняют два потока: читаем и пишем его только под замком.
static STYLE: Mutex<()> = Mutex::new(());
static OPEN_FOCUS: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED_MSG: Mutex<u32> = Mutex::new(0);

#[derive(Debug, Clone, Copy)]
pub struct MonitorMetrics {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f64,
}

/// Полоса заголовка в цвет окна: на Windows 11, на прежних остаётся системная.
pub fn dark_caption(hwnd: isize, rgb: u32) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
    let (dark, color) = (1i32, (rgb & 0xFF) << 16 | (rgb & 0xFF00) | rgb >> 16);
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(hwnd as *mut _), DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(HWND(hwnd as *mut _), DWMWA_CAPTION_COLOR, &color as *const _ as *const _, 4);
    }
}

pub fn init_overlay(hwnd: isize) {
    OVERLAY_HWND.store(hwnd, Ordering::SeqCst);
    unsafe {
        let h = HWND(hwnd as *mut _);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(
            h,
            GWL_EXSTYLE,
            ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0 | WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize,
        );
        let _ = SetWindowPos(
            h,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

pub fn position_overlay(hwnd: isize, screen_mode: &str, scale_hint: f64) -> MonitorMetrics {
    let m = target_monitor_metrics(screen_mode, scale_hint);
    let win_w = (OVERLAY_LOGICAL_W * m.scale).round() as i32;
    let win_h = (OVERLAY_LOGICAL_H * m.scale).round() as i32;
    let x = m.x + (m.w - win_w) / 2;
    let y = m.y;
    unsafe {
        let h = HWND(hwnd as *mut _);
        let _ = SetWindowPos(
            h,
            Some(HWND_TOPMOST),
            x,
            y,
            win_w,
            win_h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    m
}

/// Следит за курсором: над островом окно ловит мышь, в остальных местах клики проходят насквозь.
/// `state` отдаёт форму и масштаб, пока остров на экране; `on_change` — курсор вошёл или вышел.
pub fn watch_pointer(
    hwnd: isize,
    state: impl Fn() -> Option<(IslandShape, f64)> + Send + 'static,
    on_change: impl Fn(bool) + Send + 'static,
) {
    thread::spawn(move || {
        let mut inside = false;
        loop {
            let (over, near) = match state() {
                None => (false, false),
                Some((shape, scale)) => pointer_over(hwnd, shape, scale),
            };
            if over != inside {
                inside = over;
                set_through(hwnd, !over);
                on_change(over);
            }
            // Рядом с островом — чаще, иначе реже: в покое это доли процента одного ядра.
            thread::sleep(std::time::Duration::from_millis(if near { 16 } else { 80 }));
        }
    });
}

/// Ждёт, пока процесс, рисующий экран, не исчезнет (сбой видеокарты), и один раз зовёт `on_crash`.
pub fn watch_dwm(on_crash: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        let painters = processes("dwm.exe");
        while painters.iter().all(|p| exists(*p)) {
            thread::sleep(std::time::Duration::from_secs(2));
        }
        on_crash();
    });
}

/// Номера всех процессов с таким именем. Чей это сеанс Windows, у системных процессов не узнать.
pub(super) fn processes(name: &str) -> Vec<u32> {
    let mut found = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let len = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(name) {
                found.push(e.th32ProcessID);
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    found
}

/// Закрывает другие запущенные копии этого же файла: перед удалением программы. Копии из других папок не трогает.
pub fn stop_twins() {
    let Ok(me) = std::env::current_exe() else { return };
    let Some(name) = me.file_name().map(|n| n.to_string_lossy().into_owned()) else { return };
    for pid in processes(&name).into_iter().filter(|p| *p != std::process::id()) {
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) else { continue };
            let (mut buf, mut len) = ([0u16; 1024], 1024u32);
            let same = QueryFullProcessImageNameW(h, PROCESS_NAME_FORMAT(0), windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok()
                && String::from_utf16_lossy(&buf[..len as usize]).eq_ignore_ascii_case(&me.to_string_lossy());
            if same && TerminateProcess(h, 0).is_ok() {
                WaitForSingleObject(h, 3000);
            }
            let _ = CloseHandle(h);
        }
    }
}

/// Есть ли ещё такой процесс. Чужой системный процесс открыть нельзя, но отказ в доступе — тоже ответ «есть».
fn exists(pid: u32) -> bool {
    unsafe {
        match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(h) => {
                let mut code = 0;
                let alive = GetExitCodeProcess(h, &mut code).is_err() || code == 259;
                let _ = CloseHandle(h);
                alive
            }
            Err(e) => e.code() != ERROR_INVALID_PARAMETER.to_hresult(),
        }
    }
}

fn pointer_over(hwnd: isize, shape: IslandShape, scale: f64) -> (bool, bool) {
    let (mut p, mut rc) = (POINT::default(), RECT::default());
    unsafe {
        if GetCursorPos(&mut p).is_err() || GetWindowRect(HWND(hwnd as *mut _), &mut rc).is_err() {
            return (false, false);
        }
    }
    let near = p.x >= rc.left - 60 && p.x <= rc.right + 60 && p.y >= rc.top && p.y <= rc.bottom + 60;
    let scale = scale.max(0.5);
    let (x, y) = ((p.x - rc.left) as f64 / scale, (p.y - rc.top) as f64 / scale);
    (near && shape.contains(x, y, (rc.right - rc.left) as f64 / scale), near)
}

fn set_through(hwnd: isize, through: bool) {
    let _guard = STYLE.lock().unwrap();
    unsafe {
        let h = HWND(hwnd as *mut _);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let bit = WS_EX_TRANSPARENT.0 as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, if through { ex | bit } else { ex & !bit });
    }
}

fn set_noactivate(h: HWND, on: bool) {
    let _guard = STYLE.lock().unwrap();
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let bit = WS_EX_NOACTIVATE.0 as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, if on { ex | bit } else { ex & !bit });
    }
}

pub fn set_mode_focus(hwnd: isize, open_keyboard: bool) {
    let was_open = OPEN_FOCUS.swap(open_keyboard, Ordering::SeqCst);
    unsafe {
        let h = HWND(hwnd as *mut _);
        if open_keyboard && !was_open {
            let fg = GetForegroundWindow();
            if !fg.0.is_null() && fg != h {
                PREV_HWND.store(fg.0 as isize, Ordering::SeqCst);
            }
            set_noactivate(h, false);
            let _ = SetWindowPos(
                h,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED,
            );
            let _ = SetForegroundWindow(h);
        } else if !open_keyboard && was_open {
            set_noactivate(h, true);
            let _ = SetWindowPos(
                h,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            let prev = PREV_HWND.swap(0, Ordering::SeqCst);
            if prev != 0 {
                let ph = HWND(prev as *mut _);
                if IsWindow(Some(ph)).as_bool() {
                    let _ = SetForegroundWindow(ph);
                }
            }
        }
    }
}

pub fn show_noactivate(hwnd: isize) {
    unsafe {
        let h = HWND(hwnd as *mut _);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn hide(hwnd: isize) {
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_HIDE);
    }
}

/// True if the foreground window covers the entire monitor where the island lives.
pub fn fullscreen_on_island_monitor(hwnd: isize) -> bool {
    unsafe {
        let our = HWND(hwnd as *mut _);
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == our {
            return false;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(fg, &mut cls) as usize;
        let class = String::from_utf16_lossy(&cls[..n]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        let our_mon: HMONITOR = MonitorFromWindow(our, MONITOR_DEFAULTTOPRIMARY);
        let fg_mon: HMONITOR = MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY);
        if our_mon != fg_mon {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(fg_mon, &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

/// Масштаб самого экрана. Масштаб окна после подключения монитора какое-то время старый,
/// и остров получал размер не от того экрана: содержимое обрезалось по краям.
fn monitor_scale(mon: HMONITOR, hint: f64) -> f64 {
    let (mut x, mut y) = (0u32, 0u32);
    let known = unsafe { GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y) }.is_ok() && x > 0;
    if known {
        x as f64 / 96.0
    } else if hint > 0.5 {
        hint
    } else {
        1.0
    }
}

pub fn target_monitor_metrics(screen_mode: &str, scale_hint: f64) -> MonitorMetrics {
    unsafe {
        let pt = if screen_mode == "cursor" {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            p
        } else {
            POINT { x: 0, y: 0 }
        };
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let m = mi.rcMonitor;
            MonitorMetrics {
                x: m.left,
                y: m.top,
                w: (m.right - m.left).max(640),
                h: (m.bottom - m.top).max(480),
                scale: monitor_scale(mon, scale_hint),
            }
        } else {
            MonitorMetrics { x: 0, y: 0, w: 1920, h: 1080, scale: if scale_hint > 0.5 { scale_hint } else { 1.0 } }
        }
    }
}

/// Starts a lightweight hidden window listening for display changes, power/battery events,
/// Explorer restarts (`TaskbarCreated`), and foreground/fullscreen changes (`SetWinEventHook`).
/// Zero polling timers.
pub fn spawn_system_watcher(
    on_display_change: impl Fn() + Send + Sync + 'static,
    on_fullscreen_change: impl Fn(bool) + Send + Sync + 'static,
) {
    let cb = std::sync::Arc::new(on_display_change);
    let _ = WATCHER_CB.set(cb);
    let fs_cb = std::sync::Arc::new(on_fullscreen_change);
    let _ = FULLSCREEN_CB.set(fs_cb);
    thread::spawn(|| unsafe {
        let class_name: Vec<u16> = "MaestroSystemWatcher\0".encode_utf16().collect();
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let tb_msg = RegisterWindowMessageW(PCWSTR("TaskbarCreated\0".encode_utf16().collect::<Vec<u16>>().as_ptr()));
        *TASKBAR_CREATED_MSG.lock().unwrap() = tb_msg;

        let wc = WNDCLASSW {
            lpfnWndProc: Some(watcher_proc),
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let Ok(hwnd) = CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst.into()),
            None,
        ) else {
            return;
        };

        // Subscribe to battery percentage changes (no polling!)
        let _ = RegisterPowerSettingNotification(
            hwnd.into(),
            &crate::platform::hud::GUID_BATTERY_PERCENTAGE_REMAINING,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        );

        // Event-driven fullscreen detection (zero timers!)
        let hook_fg = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let hook_loc = SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !hook_fg.is_invalid() {
            let _ = UnhookWinEvent(hook_fg);
        }
        if !hook_loc.is_invalid() {
            let _ = UnhookWinEvent(hook_loc);
        }
    });
}

static WATCHER_CB: std::sync::OnceLock<std::sync::Arc<dyn Fn() + Send + Sync>> =
    std::sync::OnceLock::new();
static FULLSCREEN_CB: std::sync::OnceLock<std::sync::Arc<dyn Fn(bool) + Send + Sync>> =
    std::sync::OnceLock::new();
static LAST_FULLSCREEN: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    if event == EVENT_OBJECT_LOCATIONCHANGE {
        if id_object != OBJID_WINDOW.0 || hwnd != GetForegroundWindow() {
            return;
        }
    }
    let ov = OVERLAY_HWND.load(Ordering::SeqCst);
    if ov == 0 {
        return;
    }
    // «Свернуть все окна» сворачивает и остров, а развернуть его некому.
    if IsIconic(HWND(ov as *mut _)).as_bool() {
        show_noactivate(ov);
    }
    let is_fs = fullscreen_on_island_monitor(ov);
    let prev = LAST_FULLSCREEN.swap(is_fs, Ordering::SeqCst);
    if prev != is_fs {
        if let Some(cb) = FULLSCREEN_CB.get() {
            cb(is_fs);
        }
    }
}

unsafe extern "system" fn watcher_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let tb_msg = *TASKBAR_CREATED_MSG.lock().unwrap();
    if msg == WM_DISPLAYCHANGE || (tb_msg != 0 && msg == tb_msg) {
        let ov = OVERLAY_HWND.load(Ordering::SeqCst);
        if ov != 0 {
            show_noactivate(ov);
        }
        if let Some(cb) = WATCHER_CB.get() {
            cb();
        }
    } else if msg == WM_POWERBROADCAST {
        crate::platform::hud::on_power_broadcast(wparam.0, lparam.0);
        if wparam.0 == 0x0007 /* PBT_APMRESUMEAUTOMATIC */ {
            if let Some(cb) = WATCHER_CB.get() {
                cb();
            }
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_when_a_process_is_gone() {
        let painters = processes("dwm.exe");
        assert!(!painters.is_empty() && painters.iter().all(|p| exists(*p)));
        let mut child = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(exists(child.id()));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!exists(child.id()));
    }
}

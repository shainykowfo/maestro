//! Volume and brightness levels: who shows them, Maestro or Windows.
//! Brightness and charger are event-driven (WMI and `WM_POWERBROADCAST`), nothing is polled.
//! While Maestro shows a level itself, the matching Windows flyout is hidden through a window event hook.
//! Nothing is written to the registry and Explorer is never touched: without the hook Windows shows its flyout again.
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, BSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, EOAC_NONE,
    RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{
    IWbemLocator, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetClassNameW, GetMessageW, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsWindowVisible, PeekMessageW, PostThreadMessageW, ShowWindowAsync, EVENT_OBJECT_SHOW,
    EVENT_OBJECT_UNCLOAKED, GWL_EXSTYLE, MSG, OBJID_WINDOW, PM_NOREMOVE, SW_HIDE, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
    WM_QUIT,
};

/// Показ Windows и смена уровня приходят в любом порядке, но почти вместе.
const TOGETHER: Duration = Duration::from_millis(300);
/// После смены питания Windows сама меняет яркость: это не человек.
const POWER_QUIET: Duration = Duration::from_secs(2);
/// Стиль окна показателя: поверх всех, без фокуса, не в списке окон.
const FLYOUT_STYLE: u32 = 0x0820_0088;

static MAESTRO: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
static SHOWN: AtomicBool = AtomicBool::new(true);
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
/// Растёт с каждым переключением: поток перехвата живёт, пока его номер последний.
static TURN: AtomicU32 = AtomicU32::new(0);
static AC: AtomicI32 = AtomicI32::new(-1);
static MOMENTS: Mutex<Moments> = Mutex::new(Moments { level: None, flyout: None, power: None });

struct Moments {
    level: Option<Instant>,
    flyout: Option<(isize, Instant)>,
    power: Option<Instant>,
}

/// Уровни показывает Maestro (`true`) или Windows. В режиме Windows перехвата нет вовсе.
pub fn set_maestro(on: bool) {
    if MAESTRO.swap(on, Ordering::SeqCst) == on {
        return;
    }
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    if on {
        std::thread::spawn(move || hook_loop(turn));
    } else {
        let id = HOOK_THREAD.swap(0, Ordering::SeqCst);
        if id != 0 {
            unsafe {
                let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Интерфейс сообщает, покажет ли он уровень прямо сейчас (нет вопроса, тихих часов, раскрытого острова).
pub fn set_ready(on: bool) {
    READY.store(on, Ordering::SeqCst);
}

pub fn set_shown(on: bool) {
    SHOWN.store(on, Ordering::SeqCst);
}

pub fn maestro() -> bool {
    MAESTRO.load(Ordering::SeqCst)
}

fn may_hide() -> bool {
    maestro() && READY.load(Ordering::SeqCst) && SHOWN.load(Ordering::SeqCst)
}

/// Изменилась громкость, звук или яркость. Показатель Windows мог появиться чуть раньше.
pub fn level_changed() {
    let now = Instant::now();
    let flyout = {
        let mut m = MOMENTS.lock().unwrap();
        m.level = Some(now);
        m.flyout.filter(|f| together(Some(f.1), now)).map(|f| f.0)
    };
    if let (Some(h), true) = (flyout, may_hide()) {
        hide(HWND(h as *mut _));
    }
}

fn together(other: Option<Instant>, now: Instant) -> bool {
    other.is_some_and(|t| now.saturating_duration_since(t) <= TOGETHER)
}

fn hide(h: HWND) {
    unsafe {
        if IsWindowVisible(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_HIDE);
        }
    }
}

/// Окно похоже на показатель громкости или яркости. Тем же классом Windows рисует переключение окон и раскладки.
struct Look {
    title: bool,
    style: u32,
    rect: RECT,
    screen: RECT,
}

fn is_flyout(l: &Look) -> bool {
    let (sw, sh) = (l.screen.right - l.screen.left, l.screen.bottom - l.screen.top);
    let (w, h) = (l.rect.right - l.rect.left, l.rect.bottom - l.rect.top);
    let off = ((l.rect.left + l.rect.right) - (l.screen.left + l.screen.right)).abs() / 2;
    !l.title
        && l.style & FLYOUT_STYLE == FLYOUT_STYLE
        && w >= 120
        && w <= sw * 35 / 100
        && h >= 32
        && h <= sh * 18 / 100
        && w > h * 2
        && off <= sw / 25
        && l.rect.top >= l.screen.top + sh * 6 / 10
}

unsafe fn look(h: HWND) -> Option<Look> {
    let mut cls = [0u16; 64];
    let n = GetClassNameW(h, &mut cls).max(0) as usize;
    if String::from_utf16_lossy(&cls[..n]) != "XamlExplorerHostIslandWindow" || !from_explorer(h) {
        return None;
    }
    let (mut rect, mut mi) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
    GetWindowRect(h, &mut rect).ok()?;
    if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
        return None;
    }
    Some(Look {
        title: GetWindowTextLengthW(h) > 0,
        style: GetWindowLongPtrW(h, GWL_EXSTYLE) as u32,
        rect,
        screen: mi.rcMonitor,
    })
}

unsafe fn from_explorer(h: HWND) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    super::window::processes("explorer.exe").contains(&pid)
}

unsafe extern "system" fn on_show(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || h.0.is_null() || !look(h).is_some_and(|l| is_flyout(&l)) {
        return;
    }
    let now = Instant::now();
    let level = {
        let mut m = MOMENTS.lock().unwrap();
        m.flyout = Some((h.0 as isize, now));
        m.level
    };
    if together(level, now) && may_hide() {
        hide(h);
    }
}

fn hook_loop(turn: u32) {
    unsafe {
        let mut msg = MSG::default();
        // очередь сообщений должна появиться раньше, чем нас попросят остановиться
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let listen = |event| SetWinEventHook(event, event, None, Some(on_show), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        let hooks = [listen(EVENT_OBJECT_SHOW), listen(EVENT_OBJECT_UNCLOAKED)];
        HOOK_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        // Настройку могли переключить обратно, пока поток запускался.
        while TURN.load(Ordering::SeqCst) == turn && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
        for h in hooks.into_iter().filter(|h| !h.is_invalid()) {
            let _ = UnhookWinEvent(h);
        }
    }
}

/// Питание: 1 — от сети, 0 — от батареи; вместе с процентом батареи.
fn power() -> Option<(i32, f64)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    // 128 — батареи нет: настольный компьютер, показывать нечего.
    if s.ACLineStatus > 1 || s.BatteryFlag & 128 != 0 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some((s.ACLineStatus as i32, s.BatteryLifePercent as f64 / 100.0))
}

/// Зовётся на каждое сообщение о питании и перед показом яркости: событие яркости иногда приходит первым.
pub fn power_changed() {
    let Some((ac, charge)) = power() else { return };
    let was = AC.swap(ac, Ordering::SeqCst);
    if was != -1 && was != ac {
        MOMENTS.lock().unwrap().power = Some(Instant::now());
        super::hud::emit(json!({ "type": "hud", "kind": "charger", "value": charge, "on": ac == 1 }));
    }
}

/// Показывать ли новую яркость: мелкие шаги и смену питания делает сама Windows.
fn worth_showing(was: Option<u8>, now: u8, since_power: Option<Duration>) -> bool {
    was.is_some_and(|w| w.abs_diff(now) >= 3) && since_power.is_none_or(|d| d > POWER_QUIET)
}

pub fn start() {
    power_changed();
    std::thread::spawn(|| {
        // Нет такого экрана (настольный монитор) или WMI выключен — молча остаёмся без яркости.
        if let Err(e) = unsafe { watch_brightness() } {
            crate::log::log(&format!("brightness is not available: {e}"));
        }
    });
}

unsafe fn watch_brightness() -> windows::core::Result<()> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
    let none = BSTR::new();
    let wmi = locator.ConnectServer(&BSTR::from("root\\WMI"), &none, &none, &none, 0, &none, None)?;
    // 10 — вход Windows (RPC_C_AUTHN_WINNT), 0 — без отдельной проверки прав.
    CoSetProxyBlanket(&wmi, 10, 0, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
    let ask = |text: &str| (BSTR::from("WQL"), BSTR::from(text));
    let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;

    let (wql, now) = ask("SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active = TRUE");
    let rows = wmi.ExecQuery(&wql, &now, flags, None)?;
    let mut last = next(&rows, w!("CurrentBrightness"), 5000)?;
    let (wql, change) = ask("SELECT * FROM WmiMonitorBrightnessEvent");
    let events = wmi.ExecNotificationQuery(&wql, &change, flags, None)?;
    while let Some(b) = next(&events, w!("Brightness"), WBEM_INFINITE)? {
        power_changed();
        let since = MOMENTS.lock().unwrap().power.map(|t| t.elapsed());
        if worth_showing(last, b, since) && maestro() {
            level_changed();
            super::hud::emit(json!({ "type": "hud", "kind": "brightness", "value": b as f64 / 100.0 }));
        }
        last = Some(b);
    }
    Ok(())
}

unsafe fn next(
    rows: &windows::Win32::System::Wmi::IEnumWbemClassObject,
    field: windows::core::PCWSTR,
    wait: i32,
) -> windows::core::Result<Option<u8>> {
    let (mut row, mut got) = ([None], 0u32);
    rows.Next(wait, &mut row, &mut got).ok()?;
    let Some(row) = row[0].take().filter(|_| got > 0) else { return Ok(None) };
    let mut v = VARIANT::default();
    row.Get(field, 0, &mut v, None, None)?;
    Ok(Some(v.Anonymous.Anonymous.Anonymous.bVal))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn volume() -> Look {
        // снято с живого показателя громкости Windows 11 при масштабе 125 %
        Look { title: false, style: 0x8200088, rect: RECT { left: 814, top: 920, right: 1106, bottom: 997 }, screen: SCREEN }
    }

    #[test]
    fn only_the_level_flyout_is_recognised() {
        assert!(is_flyout(&volume()));
        let other = |rect| Look { rect, ..volume() };
        assert!(!is_flyout(&other(SCREEN)), "переключение окон на весь экран");
        assert!(!is_flyout(&other(RECT { left: 1500, top: 920, right: 1792, bottom: 997 })), "сбоку");
        assert!(!is_flyout(&other(RECT { left: 814, top: 20, right: 1106, bottom: 97 })), "сверху");
        assert!(!is_flyout(&other(RECT { left: 400, top: 700, right: 1520, bottom: 1000 })), "раскладки");
        assert!(!is_flyout(&Look { style: 0x200088, ..volume() }), "другой стиль");
        assert!(!is_flyout(&Look { title: true, ..volume() }), "с заголовком");
        let second = RECT { left: 1920, top: 0, right: 4480, bottom: 1440 };
        assert!(is_flyout(&Look { rect: RECT { left: 3054, top: 1280, right: 3346, bottom: 1357 }, screen: second, ..volume() }));
    }

    #[test]
    fn flyout_and_level_must_come_together() {
        let now = Instant::now();
        assert!(!together(None, now));
        assert!(together(Some(now), now) && together(Some(now), now + Duration::from_millis(250)));
        assert!(!together(Some(now), now + Duration::from_millis(400)));
    }

    #[test]
    fn brightness_changed_by_windows_is_not_shown() {
        assert!(worth_showing(Some(50), 60, None));
        assert!(worth_showing(Some(50), 60, Some(Duration::from_secs(3))));
        assert!(!worth_showing(Some(50), 60, Some(Duration::from_secs(1))), "сразу после смены питания");
        assert!(!worth_showing(Some(50), 52, None), "датчик света двигает понемногу");
        assert!(!worth_showing(None, 60, None), "прежней яркости не знаем");
    }
}

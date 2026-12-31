//! Volume and brightness levels: who shows them, Maestro or Windows.
//! Brightness and charger are event-driven (WMI and `WM_POWERBROADCAST`), nothing is polled.
//! While Maestro shows levels itself, the flyout window of Windows is kept fully transparent, so not a single frame
//! of it is drawn. Hiding it after it appears is too late: it blinks. Any other notice in that window (airplane mode,
//! camera) becomes visible again. Nothing is written to the registry. If Maestro dies, `maestro-hook guard` gives
//! the window back.
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, BSTR, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, EOAC_NONE,
    RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{
    IWbemLocator, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW, GetClassNameW, GetMessageW, GetPropW,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindow, IsWindowVisible, KillTimer,
    PostMessageW, RegisterClassW, RegisterShellHookWindow, RegisterWindowMessageW, RemovePropW, SetLayeredWindowAttributes,
    SetPropW, SetTimer, SetWindowLongPtrW, ShowWindowAsync, EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE, EVENT_OBJECT_SHOW,
    EVENT_OBJECT_UNCLOAKED, GWL_EXSTYLE, LWA_ALPHA, MSG, OBJID_WINDOW, SW_HIDE, WINDOW_EX_STYLE, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_POPUP,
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
/// Невидимое окно потока перехвата: сюда приходят клавиши, таймеры и просьбы пересмотреть прозрачность.
static LISTENER: AtomicIsize = AtomicIsize::new(0);
/// Окно показателя Windows. Оно одно, живёт вместе с Explorer.
static FLYOUT: AtomicIsize = AtomicIsize::new(0);
/// В окне показателя сейчас не уровень (режим «в самолёте», камера): оно должно быть видно.
static OTHER: AtomicBool = AtomicBool::new(false);
/// Сторож запущен: без него окно прозрачным не делаем, чтобы сбой Maestro не оставил Windows без показателя.
static GUARDED: AtomicBool = AtomicBool::new(false);
static SHELL_MSG: AtomicU32 = AtomicU32::new(0);
/// Растёт с каждым переключением: поток перехвата живёт, пока его номер последний.
static TURN: AtomicU32 = AtomicU32::new(0);
static AC: AtomicI32 = AtomicI32::new(-1);
static MOMENTS: Mutex<Moments> = Mutex::new(Moments { level: None, flyout: None, power: None });

/// Последние известные уровни: у края шкалы клавиша ничего не меняет, а показать уровень надо.
static KNOWN: Mutex<Known> = Mutex::new(Known { volume: None, brightness: None, pressed: [None; 2], shown: [None; 2] });

struct Known {
    volume: Option<(f64, bool)>,
    brightness: Option<u8>,
    pressed: [Option<Instant>; 2],
    shown: [Option<Instant>; 2],
}

/// Класс окна показателя.
const FLYOUT_CLASS: PCWSTR = w!("XamlExplorerHostIslandWindow");
/// Метка на прозрачном окне: чей Maestro его спрятал. То же имя знает `maestro-hook guard`.
const VEIL: PCWSTR = w!("Maestro.Veil");
const VOLUME: usize = 0;
const BRIGHTNESS: usize = 1;
/// Номера таймеров: 0 и 1 — «клавиша ничего не изменила», 2 — «в окне не уровень».
const NOT_A_LEVEL: usize = 2;
const REFRESH: u32 = WM_APP + 1;
const STOP: u32 = WM_APP + 2;
/// Сколько ждём новый уровень после клавиши.
const ANSWER_MS: u32 = 150;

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
        ask(STOP);
        // не ждём поток: программа может закрываться прямо сейчас
        release();
    }
}

/// Интерфейс сообщает, покажет ли он уровень прямо сейчас (нет вопроса, тихих часов, раскрытого острова).
pub fn set_ready(on: bool) {
    READY.store(on, Ordering::SeqCst);
    ask(REFRESH);
}

pub fn set_shown(on: bool) {
    SHOWN.store(on, Ordering::SeqCst);
    ask(REFRESH);
}

pub fn maestro() -> bool {
    MAESTRO.load(Ordering::SeqCst)
}

fn may_hide() -> bool {
    maestro() && READY.load(Ordering::SeqCst) && SHOWN.load(Ordering::SeqCst)
}

fn ask(what: u32) {
    let h = LISTENER.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), what, WPARAM(0), LPARAM(0));
        }
    }
}

/// Возвращает показатель Windows: выход, удаление, выбор «показывает Windows».
pub fn release() {
    unsafe {
        for h in flyouts() {
            veil(h, false);
        }
    }
}

/// Делает окно полностью прозрачным или возвращает как было.
unsafe fn veil(h: HWND, on: bool) {
    let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
    let bit = WS_EX_LAYERED.0 as isize;
    let ours = !GetPropW(h, VEIL).is_invalid();
    if on {
        let _ = SetPropW(h, VEIL, Some(HANDLE(std::process::id() as usize as *mut _)));
        if ex & bit == 0 {
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex | bit);
        }
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
    } else if ours {
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex & !bit);
        let _ = RemovePropW(h, VEIL);
    }
}

/// Похоже ли окно на показатель ещё до показа, когда размера у него нет.
unsafe fn flyout_window(h: HWND) -> bool {
    class_is_flyout(h)
        && GetWindowTextLengthW(h) == 0
        && GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & FLYOUT_STYLE == FLYOUT_STYLE
        && from_explorer(h)
}

unsafe fn flyouts() -> Vec<HWND> {
    let (mut all, mut last) = (Vec::new(), None);
    // EnumWindows такие окна не отдаёт, FindWindowEx — отдаёт.
    while let Ok(h) = FindWindowExW(None, last, FLYOUT_CLASS, None) {
        if h.0.is_null() || all.len() > 50 {
            break;
        }
        all.push(h);
        last = Some(h);
    }
    all.retain(|h| flyout_window(*h));
    all
}

/// Прозрачно ли окно показателя сейчас — решается здесь и только в потоке перехвата.
unsafe fn refresh() {
    let mut h = HWND(FLYOUT.load(Ordering::SeqCst) as *mut _);
    if h.0.is_null() || !IsWindow(Some(h)).as_bool() {
        let Some(found) = flyouts().first().copied() else { return };
        h = found;
        FLYOUT.store(h.0 as isize, Ordering::SeqCst);
    }
    veil(h, may_hide() && GUARDED.load(Ordering::SeqCst) && !OTHER.load(Ordering::SeqCst));
}

/// Сторож ждёт конца нашего процесса и возвращает окно Windows, даже если Maestro закрыли силой.
fn start_guard() {
    if GUARDED.load(Ordering::SeqCst) {
        return;
    }
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let started = std::process::Command::new(exe.with_file_name("maestro-hook.exe"))
        .args(["guard", &std::process::id().to_string()])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn();
    match started {
        Ok(_) => GUARDED.store(true, Ordering::SeqCst),
        Err(e) => crate::log::log(&format!("the level guard did not start: {e}")),
    }
}

/// Громкость стала известна: `show` — показать её на острове.
pub fn volume(now: Option<(f64, bool)>, show: bool) {
    KNOWN.lock().unwrap().volume = now;
    if show && maestro() {
        level_changed();
        show_known(VOLUME);
    }
}

fn show_known(kind: usize) {
    let event = {
        let mut k = KNOWN.lock().unwrap();
        k.shown[kind] = Some(Instant::now());
        if kind == VOLUME {
            k.volume.map(|(v, muted)| json!({ "type": "hud", "kind": if muted { "mute" } else { "volume" }, "value": if muted { 0.0 } else { v } }))
        } else {
            k.brightness.map(|b| json!({ "type": "hud", "kind": "brightness", "value": b as f64 / 100.0 }))
        }
    };
    if let Some(e) = event {
        super::hud::emit(e);
    }
}

/// Какая клавиша нажата: сообщения оболочки Windows. 55 — яркость, 12 — мультимедийные клавиши.
fn key_of(code: usize, data: isize) -> Option<usize> {
    match code & 0x7fff {
        55 => Some(BRIGHTNESS),
        12 if matches!((data >> 16) & 0xfff, 8..=10) => Some(VOLUME),
        _ => None,
    }
}

unsafe fn key_pressed(listener: HWND, kind: usize) {
    {
        let mut k = KNOWN.lock().unwrap();
        // Уровня не знаем (нет звука или экран без яркости) — пусть показывает Windows.
        if if kind == VOLUME { k.volume.is_none() } else { k.brightness.is_none() } {
            return;
        }
        k.pressed[kind] = Some(Instant::now());
    }
    level_changed();
    SetTimer(Some(listener), kind, ANSWER_MS, None);
}

/// Клавиша была, а нового уровня нет: шкала уже у края.
fn unanswered(pressed: Option<Instant>, shown: Option<Instant>) -> bool {
    pressed.is_some_and(|p| shown.is_none_or(|s| s < p))
}

unsafe extern "system" fn listener_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        m if m != 0 && m == SHELL_MSG.load(Ordering::SeqCst) => {
            if let Some(kind) = key_of(wp.0, lp.0) {
                key_pressed(h, kind);
            }
        }
        REFRESH => refresh(),
        WM_TIMER => {
            let _ = KillTimer(Some(h), wp.0);
            if wp.0 == NOT_A_LEVEL {
                let level = {
                    let m = MOMENTS.lock().unwrap();
                    m.flyout.is_none_or(|(_, shown)| m.level.is_some_and(|l| near(l, shown)))
                };
                let flyout = HWND(FLYOUT.load(Ordering::SeqCst) as *mut _);
                if level {
                } else if KNOWN.lock().unwrap().brightness.is_some() && look(flyout).is_some_and(|l| brightness_shape(&l.rect)) {
                    // Клавиша яркости у края шкалы, о которой Windows нам не сообщила.
                    level_changed();
                    show_known(BRIGHTNESS);
                } else {
                    if let Some(l) = look(flyout) {
                        crate::log::log(&format!("levels: another Windows notice, {}x{}", l.rect.right - l.rect.left, l.rect.bottom - l.rect.top));
                    }
                    OTHER.store(true, Ordering::SeqCst);
                    refresh();
                }
            } else if wp.0 <= BRIGHTNESS {
                let silent = {
                    let k = KNOWN.lock().unwrap();
                    unanswered(k.pressed[wp.0], k.shown[wp.0])
                };
                if silent {
                    show_known(wp.0);
                }
            }
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    LRESULT(0)
}

fn near(a: Instant, b: Instant) -> bool {
    a.max(b) - a.min(b) <= TOGETHER
}

/// Изменилась громкость, звук или яркость. Показатель Windows мог появиться чуть раньше.
pub fn level_changed() {
    let now = Instant::now();
    let flyout = {
        let mut m = MOMENTS.lock().unwrap();
        m.level = Some(now);
        m.flyout.filter(|f| together(Some(f.1), now)).map(|f| f.0)
    };
    if OTHER.swap(false, Ordering::SeqCst) {
        ask(REFRESH);
    }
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

/// Показатель яркости — самый узкий: значок и шкала, без числа и без слов (266×76 при масштабе 125 %).
fn brightness_shape(r: &RECT) -> bool {
    let (w, h) = ((r.right - r.left) as f64, (r.bottom - r.top) as f64);
    h > 0.0 && (3.4..=3.6).contains(&(w / h))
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

unsafe fn class_is_flyout(h: HWND) -> bool {
    let mut cls = [0u16; 64];
    let n = GetClassNameW(h, &mut cls).max(0) as usize;
    cls[..n] == *FLYOUT_CLASS.as_wide()
}

unsafe fn look(h: HWND) -> Option<Look> {
    if !class_is_flyout(h) || !from_explorer(h) {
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

unsafe extern "system" fn on_window(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || h.0.is_null() {
        return;
    }
    let known = FLYOUT.load(Ordering::SeqCst) == h.0 as isize;
    if event == EVENT_OBJECT_CREATE {
        // Explorer перезапустился или создал показатель впервые: прячем до первого показа.
        if flyout_window(h) {
            FLYOUT.store(h.0 as isize, Ordering::SeqCst);
            refresh();
        }
        return;
    }
    if event == EVENT_OBJECT_HIDE {
        if known && OTHER.swap(false, Ordering::SeqCst) {
            refresh();
        }
        return;
    }
    if !look(h).is_some_and(|l| is_flyout(&l)) {
        // В этом же окне что-то другого вида: оно должно быть видно.
        if known && !OTHER.swap(true, Ordering::SeqCst) {
            refresh();
        }
        return;
    }
    if !known {
        FLYOUT.store(h.0 as isize, Ordering::SeqCst);
        refresh();
    }
    let now = Instant::now();
    let level = {
        let mut m = MOMENTS.lock().unwrap();
        m.flyout = Some((h.0 as isize, now));
        m.level
    };
    if together(level, now) {
        if may_hide() {
            hide(h);
        }
    } else {
        let listener = HWND(LISTENER.load(Ordering::SeqCst) as *mut _);
        SetTimer(Some(listener), NOT_A_LEVEL, TOGETHER.as_millis() as u32, None);
    }
}

fn hook_loop(turn: u32) {
    start_guard();
    unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(listener_proc), lpszClassName: w!("MaestroLevels"), ..Default::default() };
        RegisterClassW(&class);
        // Обычное окно, а не «только для сообщений»: таким Windows не рассылает клавиши.
        let Ok(me) = CreateWindowExW(WINDOW_EX_STYLE(0), class.lpszClassName, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) else {
            crate::log::log("levels: no window for keys");
            return;
        };
        SHELL_MSG.store(RegisterWindowMessageW(w!("SHELLHOOK")), Ordering::SeqCst);
        let _ = RegisterShellHookWindow(me);
        let listen = |from, to| SetWinEventHook(from, to, None, Some(on_window), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        let hooks = [listen(EVENT_OBJECT_CREATE, EVENT_OBJECT_CREATE), listen(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE), listen(EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED)];
        LISTENER.store(me.0 as isize, Ordering::SeqCst);
        // Настройку могли переключить обратно, пока поток запускался.
        let mut msg = MSG::default();
        if TURN.load(Ordering::SeqCst) == turn {
            refresh();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() && msg.message != STOP {
                DispatchMessageW(&msg);
            }
        }
        for h in hooks.into_iter().filter(|h| !h.is_invalid()) {
            let _ = UnhookWinEvent(h);
        }
        let _ = LISTENER.compare_exchange(me.0 as isize, 0, Ordering::SeqCst, Ordering::SeqCst);
        let _ = DestroyWindow(me);
        if !maestro() {
            release();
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
fn worth_showing(was: Option<u8>, now: u8, since_power: Option<Duration>, by_key: bool) -> bool {
    by_key || was.is_some_and(|w| w.abs_diff(now) >= 3) && since_power.is_none_or(|d| d > POWER_QUIET)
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
    KNOWN.lock().unwrap().brightness = last;
    let (wql, change) = ask("SELECT * FROM WmiMonitorBrightnessEvent");
    let events = wmi.ExecNotificationQuery(&wql, &change, flags, None)?;
    while let Some(b) = next(&events, w!("Brightness"), WBEM_INFINITE)? {
        power_changed();
        let since = MOMENTS.lock().unwrap().power.map(|t| t.elapsed());
        let by_key = {
            let mut k = KNOWN.lock().unwrap();
            k.brightness = Some(b);
            k.pressed[BRIGHTNESS].is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        };
        if worth_showing(last, b, since, by_key) && maestro() {
            level_changed();
            show_known(BRIGHTNESS);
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
    fn brightness_is_told_from_volume_by_shape() {
        assert!(brightness_shape(&RECT { left: 827, top: 944, right: 1093, bottom: 1020 }));
        assert!(!brightness_shape(&volume().rect) && !brightness_shape(&RECT::default()));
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
        assert!(worth_showing(Some(50), 60, None, false));
        assert!(worth_showing(Some(50), 60, Some(Duration::from_secs(3)), false));
        assert!(!worth_showing(Some(50), 60, Some(Duration::from_secs(1)), false), "сразу после смены питания");
        assert!(!worth_showing(Some(50), 52, None, false), "датчик света двигает понемногу");
        assert!(!worth_showing(None, 60, None, false), "прежней яркости не знаем");
        assert!(worth_showing(Some(1), 2, None, true), "нажали клавишу — показываем любой шаг");
    }

    #[test]
    fn keys_of_levels_are_recognised() {
        assert_eq!(key_of(55, 0), Some(BRIGHTNESS));
        assert_eq!([0x80000, 0x90000, 0xa0000].map(|d| key_of(12, d)), [Some(VOLUME); 3]);
        assert_eq!(key_of(12, 0xe0000), None, "пауза музыки");
        assert_eq!(key_of(4, 0x90000), None, "смена окна");
    }

    #[test]
    fn a_key_at_the_edge_is_still_answered() {
        let now = Instant::now();
        assert!(unanswered(Some(now), None) && unanswered(Some(now), Some(now - Duration::from_secs(1))));
        assert!(!unanswered(Some(now), Some(now + Duration::from_millis(10))) && !unanswered(None, None));
    }
}

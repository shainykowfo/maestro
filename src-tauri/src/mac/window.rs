//! macOS overlay window:
//! - top center of the main screen or the one with the pointer, above the menu bar, on every Space
//! - clicks outside the island go to the window below: the window takes the mouse only under the island
//! - keyboard focus only while the island is open, then the previous app gets it back
//! - on a MacBook with a camera notch the island grows out of the notch (see `notch`)
use super::on_main;
use crate::shape::IslandShape;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSRect, NSSize};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub const OVERLAY_LOGICAL_W: f64 = 752.0;
pub const OVERLAY_LOGICAL_H: f64 = 520.0;

static OPEN_FOCUS: AtomicBool = AtomicBool::new(false);
static OVER_FULLSCREEN: AtomicBool = AtomicBool::new(false);
/// The app that had the keyboard before the island took it.
static PREV_APP: AtomicI32 = AtomicI32::new(0);
/// Frame of the overlay in Cocoa coordinates: x, y from the bottom, width, height.
static FRAME: Mutex<(f64, f64, f64, f64)> = Mutex::new((0.0, 0.0, 0.0, 0.0));
static MODE: Mutex<String> = Mutex::new(String::new());

/// Pixels, like on Windows: the caller divides them by `scale`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorMetrics {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f64,
    /// Camera notch in points: width and height, zero without one.
    pub notch: (f64, f64),
}

struct Screen {
    frame: NSRect,
    scale: f64,
    notch: (f64, f64),
}

fn inside(r: &NSRect, p: NSPoint) -> bool {
    p.x >= r.origin.x && p.x <= r.origin.x + r.size.width && p.y >= r.origin.y && p.y <= r.origin.y + r.size.height
}

fn mouse() -> NSPoint {
    // SAFETY: a class method without arguments.
    unsafe { msg_send![class!(NSEvent), mouseLocation] }
}

/// Main thread only.
unsafe fn screen(mode: &str) -> Option<Screen> {
    let all: Retained<AnyObject> = msg_send![class!(NSScreen), screens];
    let count: usize = msg_send![&*all, count];
    let mut picked: Option<Retained<AnyObject>> = None;
    for i in 0..count {
        let s: Retained<AnyObject> = msg_send![&*all, objectAtIndex: i];
        let frame: NSRect = msg_send![&*s, frame];
        // the first screen is the one with the menu bar
        if picked.is_none() || mode == "cursor" && inside(&frame, mouse()) {
            picked = Some(s);
        }
    }
    let s = picked?;
    let frame: NSRect = msg_send![&*s, frame];
    let scale: f64 = msg_send![&*s, backingScaleFactor];
    let insets: NSEdgeInsets = msg_send![&*s, safeAreaInsets];
    let mut notch = (0.0, 0.0);
    if insets.top > 0.0 {
        let left: NSRect = msg_send![&*s, auxiliaryTopLeftArea];
        let right: NSRect = msg_send![&*s, auxiliaryTopRightArea];
        let w = frame.size.width - left.size.width - right.size.width;
        if w > 40.0 && w < frame.size.width / 2.0 {
            notch = (w, insets.top);
        }
    }
    // for tests on a Mac without a notch: MAESTRO_NOTCH=185x32
    if let Some((w, h)) = std::env::var("MAESTRO_NOTCH").ok().as_deref().and_then(|v| v.split_once('x')) {
        notch = (w.parse().unwrap_or(0.0), h.parse().unwrap_or(0.0));
    }
    Some(Screen { frame, scale, notch })
}

fn metrics(s: &Screen) -> MonitorMetrics {
    let px = |v: f64| (v * s.scale).round() as i32;
    MonitorMetrics {
        x: px(s.frame.origin.x),
        y: px(s.frame.origin.y),
        w: px(s.frame.size.width),
        h: px(s.frame.size.height),
        scale: s.scale,
        notch: s.notch,
    }
}

const NOWHERE: MonitorMetrics = MonitorMetrics { x: 0, y: 0, w: 2880, h: 1800, scale: 2.0, notch: (0.0, 0.0) };

pub fn target_monitor_metrics(screen_mode: &str, _scale_hint: f64) -> MonitorMetrics {
    let mode = screen_mode.to_string();
    on_main(move || unsafe { screen(&mode) }.map_or(NOWHERE, |s| metrics(&s)))
}

pub fn dark_caption(_window: isize, _rgb: u32) {}

unsafe fn set_spaces(w: *mut AnyObject) {
    // canJoinAllSpaces | stationary | ignoresCycle; fullScreenAuxiliary also lets it over fullscreen apps
    let over = if OVER_FULLSCREEN.load(Ordering::SeqCst) { 1usize << 8 } else { 1 << 9 };
    let _: () = msg_send![w, setCollectionBehavior: (1usize << 0) | (1 << 4) | (1 << 6) | over];
}

/// Should the island stay above fullscreen games and videos.
pub fn set_over_fullscreen(window: isize, over: bool) {
    OVER_FULLSCREEN.store(over, Ordering::SeqCst);
    on_main(move || unsafe { set_spaces(window as *mut AnyObject) });
}

pub fn init_overlay(window: isize) {
    on_main(move || unsafe {
        let w = window as *mut AnyObject;
        set_spaces(w);
        // one above the menu bar icons
        let _: () = msg_send![w, setLevel: 26isize];
        let _: () = msg_send![w, setHidesOnDeactivate: false];
        let _: () = msg_send![w, setMovable: false];
        let _: () = msg_send![w, setHasShadow: false];
        let _: () = msg_send![w, setIgnoresMouseEvents: true];
    });
}

pub fn position_overlay(window: isize, screen_mode: &str, _scale_hint: f64) -> MonitorMetrics {
    *MODE.lock().unwrap() = screen_mode.to_string();
    let mode = screen_mode.to_string();
    on_main(move || unsafe {
        let Some(s) = screen(&mode) else { return NOWHERE };
        let f = NSRect {
            origin: NSPoint {
                x: s.frame.origin.x + ((s.frame.size.width - OVERLAY_LOGICAL_W) / 2.0).round(),
                y: s.frame.origin.y + s.frame.size.height - OVERLAY_LOGICAL_H,
            },
            size: NSSize { width: OVERLAY_LOGICAL_W, height: OVERLAY_LOGICAL_H },
        };
        let _: () = msg_send![window as *mut AnyObject, setFrame: f, display: true];
        *FRAME.lock().unwrap() = (f.origin.x, f.origin.y, f.size.width, f.size.height);
        metrics(&s)
    })
}

/// Same job as on Windows: over the island the window takes the mouse, elsewhere clicks pass through.
pub fn watch_pointer(
    window: isize,
    state: impl Fn() -> Option<(IslandShape, f64)> + Send + 'static,
    on_change: impl Fn(bool) + Send + 'static,
) {
    std::thread::spawn(move || {
        let mut over = false;
        loop {
            let p = objc2::rc::autoreleasepool(|_| mouse());
            let (x, y, w, h) = *FRAME.lock().unwrap();
            let near = p.x >= x - 60.0 && p.x <= x + w + 60.0 && p.y >= y - 60.0;
            // the pointer on the very top row reports the height of the screen itself
            let now = near && state().is_some_and(|(shape, _)| shape.contains(p.x - x, (y + h - p.y).max(0.0), w));
            if now != over {
                over = now;
                on_main(move || unsafe {
                    let _: () = msg_send![window as *mut AnyObject, setIgnoresMouseEvents: !over];
                    if over {
                        remember_front();
                    } else if !OPEN_FOCUS.load(Ordering::SeqCst) {
                        // a click on a button made the island active: the keyboard goes back
                        give_back(window as *mut AnyObject);
                    }
                });
                on_change(over);
            }
            std::thread::sleep(Duration::from_millis(if near { 16 } else { 80 }));
        }
    });
}

unsafe fn remember_front() {
    let ws: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
    let front: Option<Retained<AnyObject>> = msg_send![&*ws, frontmostApplication];
    if let Some(app) = front {
        let pid: i32 = msg_send![&*app, processIdentifier];
        if pid != std::process::id() as i32 {
            PREV_APP.store(pid, Ordering::SeqCst);
        }
    }
}

/// Only when the island itself holds the keyboard: a window the person has just chosen is left alone.
unsafe fn give_back(w: *mut AnyObject) {
    let key: bool = msg_send![w, isKeyWindow];
    let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
    let active: bool = msg_send![&*app, isActive];
    let pid = PREV_APP.swap(0, Ordering::SeqCst);
    if !key || !active || pid == 0 {
        return;
    }
    let prev: Option<Retained<AnyObject>> =
        msg_send![class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid];
    if let Some(prev) = prev {
        // activateIgnoringOtherApps: needed before macOS 14, ignored after
        let _: bool = msg_send![&*prev, activateWithOptions: 2usize];
    }
}

pub fn set_mode_focus(window: isize, open_keyboard: bool) {
    let was = OPEN_FOCUS.swap(open_keyboard, Ordering::SeqCst);
    if was == open_keyboard {
        return;
    }
    on_main(move || unsafe {
        let w = window as *mut AnyObject;
        if open_keyboard {
            remember_front();
            let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![&*app, activateIgnoringOtherApps: true];
            let _: () = msg_send![w, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
        } else {
            give_back(w);
        }
    });
}

pub fn show_noactivate(window: isize) {
    on_main(move || unsafe {
        let _: () = msg_send![window as *mut AnyObject, orderFrontRegardless];
    });
}

pub fn hide(window: isize) {
    on_main(move || unsafe {
        let _: () = msg_send![window as *mut AnyObject, orderOut: std::ptr::null::<AnyObject>()];
    });
}

/// Looks every two seconds whether the screens have changed. Fullscreen is handled by macOS itself, see `set_spaces`.
pub fn spawn_system_watcher(
    on_display_change: impl Fn() + Send + Sync + 'static,
    _on_fullscreen_change: impl Fn(bool) + Send + Sync + 'static,
) {
    std::thread::spawn(move || {
        let mode = || MODE.lock().unwrap().clone();
        let mut last = target_monitor_metrics(&mode(), 0.0);
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let now = target_monitor_metrics(&mode(), 0.0);
            if now != last {
                last = now;
                on_display_change();
            }
        }
    });
}

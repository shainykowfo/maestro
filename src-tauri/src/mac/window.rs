//! macOS overlay window management modeled after Voxly (`mac/winutil.rs`).
use crate::shape::IslandShape;
use objc2::msg_send;
use objc2::runtime::AnyObject;

pub const OVERLAY_LOGICAL_W: f64 = 752.0;
pub const OVERLAY_LOGICAL_H: f64 = 480.0;

#[derive(Debug, Clone, Copy)]
pub struct MonitorMetrics {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f64,
}

fn on_main(window: isize, f: impl FnOnce(*mut AnyObject) + Send + 'static) {
    if window != 0 {
        dispatch2::DispatchQueue::main().exec_async(move || f(window as *mut AnyObject));
    }
}

pub fn dark_caption(_window: isize, _rgb: u32) {}

pub fn init_overlay(window: isize) {
    on_main(window, |w| unsafe {
        // canJoinAllSpaces | stationary | ignoresCycle | fullScreenAuxiliary
        let _: () = msg_send![w, setCollectionBehavior: (1usize << 0) | (1 << 4) | (1 << 6) | (1 << 8)];
        let _: () = msg_send![w, setLevel: 25isize];
        let _: () = msg_send![w, setHidesOnDeactivate: false];
    });
}

pub fn position_overlay(_window: isize, _screen_mode: &str, scale_hint: f64) -> MonitorMetrics {
    MonitorMetrics { x: 0, y: 0, w: 1440, h: 900, scale: if scale_hint > 0.5 { scale_hint } else { 2.0 } }
}

pub fn watch_pointer(
    _window: isize,
    _state: impl Fn() -> Option<(IslandShape, f64)> + Send + 'static,
    _on_change: impl Fn(bool) + Send + 'static,
) {
}
pub fn set_mode_focus(_window: isize, _open_keyboard: bool) {}

pub fn show_noactivate(window: isize) {
    on_main(window, |w| unsafe {
        let _: () = msg_send![w, orderFrontRegardless];
    });
}

pub fn hide(window: isize) {
    on_main(window, |w| unsafe {
        let _: () = msg_send![w, orderOut: std::ptr::null::<AnyObject>()];
    });
}

pub fn fullscreen_on_island_monitor(_window: isize) -> bool {
    false
}

pub fn spawn_system_watcher(
    _on_display_change: impl Fn() + Send + Sync + 'static,
    _on_fullscreen_change: impl Fn(bool) + Send + Sync + 'static,
) {}

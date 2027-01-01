pub mod audio;
pub mod autostart;
pub mod hotkey;
pub mod hud;
pub mod levels;
pub mod media;
pub mod shelf_os;
pub mod window;

extern "C" {
    fn pthread_main_np() -> i32;
}

/// Runs `f` on the main thread and waits for the answer: AppKit answers only there.
pub(crate) fn on_main<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    // SAFETY: the call only asks which thread this is.
    if unsafe { pthread_main_np() } != 0 {
        return f();
    }
    let mut out = None;
    dispatch2::DispatchQueue::main().exec_sync(|| out = Some(f()));
    out.expect("main thread answered")
}

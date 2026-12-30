//! macOS hotkey registration placeholder (not testable on Windows build host).
pub type Press = Box<dyn Fn() + Send>;

pub fn register(_keys: Vec<(String, Press)>, _lang: &str) -> Vec<String> {
    vec![]
}

pub fn unregister() {}

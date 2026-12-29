//! macOS HUD listener placeholder (not testable on Windows build host).
use serde_json::Value;

pub fn start(_on_hud: impl Fn(Value) + Send + Sync + 'static) {}

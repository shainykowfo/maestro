//! macOS audio spectrum capture placeholder (requires ScreenCaptureKit/AudioTap on macOS).
use serde_json::Value;

pub fn init(_on_bands: impl Fn(Value) + Send + Sync + 'static) {}
pub fn set_wanted(_on: bool) {}
pub fn set_playback(_playing: bool, _pid: Option<u32>) {}
pub fn set_visible(_visible: bool) {}

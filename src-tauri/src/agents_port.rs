//! Соединение с библиотекой `crates/agents` по `docs/CONTRACT.md`.
pub use agents::{Config, Hub};

pub fn is_agent_command(name: &str) -> bool {
    name.starts_with("agent.")
        || name.starts_with("ask.")
        || name.starts_with("mode.")
        || name.starts_with("run.")
        || name.starts_with("card.")
        || name.starts_with("board.")
        || name.starts_with("claude.")
}

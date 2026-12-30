//! macOS autostart via LaunchAgent plist.
use std::path::{Path, PathBuf};

fn agent_file() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
        .join("Library/LaunchAgents/io.github.shainykowfo.maestro.autostart.plist")
}

pub fn set_autostart(on: bool, _lang: &str) -> Result<(), String> {
    let file = agent_file();
    if !on {
        let _ = std::fs::remove_file(file);
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key><string>io.github.shainykowfo.maestro.autostart</string>\n  <key>ProgramArguments</key><array><string>{exe}</string><string>--autostart</string></array>\n  <key>RunAtLoad</key><true/>\n  <key>ProcessType</key><string>Interactive</string>\n</dict>\n</plist>\n"
    );
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))
        .and_then(|_| std::fs::write(&file, plist))
        .map_err(|e| e.to_string())
}

pub fn autostart_enabled() -> bool {
    agent_file().is_file()
}

//! macOS shelf helpers.
use std::process::Command;

pub fn file_icon_data_url(_path: &str) -> Option<String> {
    None
}

pub fn copy_files(paths: &[String]) -> Result<(), String> {
    copy_path(&paths.join("\n"))
}

pub fn copy_path(path: &str) -> Result<(), String> {
    let mut child = Command::new("/usr/bin/pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(stdin) = child.stdin.as_mut() {
        use std::io::Write;
        stdin.write_all(path.as_bytes()).map_err(|e| e.to_string())?;
    }
    let _ = child.wait();
    Ok(())
}

pub fn drag_out(_path: &str) -> Result<(), String> {
    Err("Drag-out на macOS ещё не реализован".into())
}

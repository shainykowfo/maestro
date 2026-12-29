//! Цепочка родительских процессов хука: по ней программа находит окно сеанса.

use crate::Proc;

#[cfg(windows)]
pub fn ancestors() -> Vec<Proc> {
    use std::collections::HashMap;
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    fn started(pid: u32) -> Option<u64> {
        // SAFETY: дескриптор проверяется и закрывается, структуры заполняет система.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut created, mut exit, mut kernel, mut user) = (zero, zero, zero, zero);
            let ok = GetProcessTimes(h, &mut created, &mut exit, &mut kernel, &mut user);
            CloseHandle(h);
            (ok != 0).then(|| (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
        }
    }

    let mut all: HashMap<u32, (u32, String)> = HashMap::new();
    // SAFETY: снимок процессов читается по документации, дескриптор закрывается.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Vec::new();
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            all.insert(e.th32ProcessID, (e.th32ParentProcessID, name));
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }

    let mut out = Vec::new();
    let mut child = std::process::id();
    let mut child_start = started(child);
    while out.len() < 12 {
        let Some(&(parent, _)) = all.get(&child) else { break };
        let Some((_, name)) = all.get(&parent) else { break };
        let parent_start = started(parent);
        // Номер родителя мог достаться новому процессу: тот моложе ребёнка.
        if let (Some(p), Some(c)) = (parent_start, child_start) {
            if p > c {
                break;
            }
        }
        let lower = name.to_lowercase();
        if matches!(lower.as_str(), "explorer.exe" | "services.exe" | "wininit.exe" | "winlogon.exe" | "svchost.exe") {
            break;
        }
        out.push(Proc { pid: parent, name: name.clone() });
        child = parent;
        child_start = parent_start;
    }
    out
}

#[cfg(unix)]
pub fn ancestors() -> Vec<Proc> {
    let Ok(run) = std::process::Command::new("ps").args(["-axo", "pid=,ppid=,comm="]).output() else {
        return Vec::new();
    };
    let mut all = std::collections::HashMap::new();
    for line in String::from_utf8_lossy(&run.stdout).lines() {
        let mut it = line.split_whitespace();
        let (Some(pid), Some(ppid)) = (it.next(), it.next()) else { continue };
        let (Ok(pid), Ok(ppid)) = (pid.parse::<u32>(), ppid.parse::<u32>()) else { continue };
        all.insert(pid, (ppid, it.collect::<Vec<_>>().join(" ")));
    }
    let mut out = Vec::new();
    let mut child = std::process::id();
    while out.len() < 12 {
        let Some(&(parent, _)) = all.get(&child) else { break };
        let Some((_, name)) = all.get(&parent) else { break };
        if parent <= 1 {
            break;
        }
        out.push(Proc { pid: parent, name: name.clone() });
        child = parent;
    }
    out
}

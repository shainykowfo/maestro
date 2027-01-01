//! Всё, что касается системы: окна, процессы, буфер, открытие файлов, дата.

use maestro_hook::Proc;
use std::io;
use std::path::Path;
use std::process::Child;

/// Местная дата `ГГГГ-ММ-ДД`.
pub fn today() -> String {
    let (y, m, d) = local_date();
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(windows)]
pub use win::{alive, copy, local_date, open, windows, Tree};
#[cfg(windows)]
use win::{away, back_to, front_window};
#[cfg(unix)]
pub use unix::{alive, copy, local_date, open, windows, Tree};
#[cfg(unix)]
use unix::{away, back_to, front_window};

/// Окна, по которым ищем сеанс: (процесс, номер окна, заголовок).
pub struct Window {
    pub pid: u32,
    pub handle: isize,
    pub title: String,
}

/// Окно сеанса по цепочке родителей. Сомневаемся — не выбираем никакое.
pub fn pick<'a>(procs: &[Proc], project: &str, windows: &'a [Window]) -> Option<&'a Window> {
    for p in procs {
        let own: Vec<&Window> = windows.iter().filter(|w| w.pid == p.pid).collect();
        match own.len() {
            0 => continue,
            1 => return Some(own[0]),
            _ => {
                let project = project.to_lowercase();
                let named: Vec<&&Window> =
                    own.iter().filter(|w| !project.is_empty() && titled(&w.title, &project)).collect();
                return match named.len() {
                    1 => Some(named[0]),
                    _ => None,
                };
            }
        }
    }
    None
}

/// Имя проекта — отдельная часть заголовка («файл - проект - программа»),
/// а не кусок другого слова.
fn titled(title: &str, project: &str) -> bool {
    title.to_lowercase().replace(" — ", " - ").replace(" – ", " - ").split(" - ").any(|part| {
        part.trim()
            .strip_prefix(project)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '[', '(']))
    })
}

/// Поднимает окно сеанса.
pub fn focus(procs: &[Proc], project: &str) -> bool {
    let list = windows(procs);
    pick(procs, project, &list).is_some_and(raise)
}

/// Окно этого сеанса уже на переднем плане.
pub fn in_front(procs: &[Proc], project: &str) -> bool {
    let list = windows(procs);
    is_front(front_window(), pick(procs, project, &list))
}

fn is_front(front: isize, picked: Option<&Window>) -> bool {
    front != 0 && picked.is_some_and(|w| w.handle == front)
}

#[cfg(windows)]
use win::raise;
#[cfg(unix)]
use unix::raise;

/// Запуск дочернего процесса так, чтобы потом убить его вместе с потомками.
pub fn spawn_tree(cmd: &mut std::process::Command) -> io::Result<(Child, Tree)> {
    Tree::spawn(cmd)
}

#[cfg(windows)]
mod win {
    use super::{Proc, Window};
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::{Child, Command};
    use windows_sys::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HWND, LPARAM, SYSTEMTIME};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, CREATE_NO_WINDOW,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, ShellExecuteW, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        SetForegroundWindow, ShowWindow, GW_OWNER, SW_RESTORE, SW_SHOWNORMAL,
    };

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain([0]).collect()
    }

    pub fn alive(pid: u32) -> bool {
        // SAFETY: дескриптор проверяется и закрывается.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return false;
            }
            let mut code = 0;
            let ok = GetExitCodeProcess(h, &mut code);
            CloseHandle(h);
            // 259 — STILL_ACTIVE.
            ok != 0 && code == 259
        }
    }

    fn image_name(pid: u32) -> Option<String> {
        // SAFETY: размер буфера передаётся системе.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(h);
            (ok != 0).then(|| crate::text::file_name(&String::from_utf16_lossy(&buf[..len as usize])))
        }
    }

    struct Search {
        wanted: Vec<u32>,
        found: Vec<Window>,
    }

    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> i32 {
        // SAFETY: data — указатель на `Search` из `windows`, жив во время EnumWindows.
        unsafe {
            let search = &mut *(data as *mut Search);
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            // Заголовок читаем только у окон цепочки: чтение своего окна ждало бы
            // поток интерфейса, а он может ждать нас.
            if !search.wanted.contains(&pid) {
                return 1;
            }
            if IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
                let mut title = [0u16; 256];
                let n = GetWindowTextW(hwnd, title.as_mut_ptr(), 256);
                if n > 0 {
                    search.found.push(Window {
                        pid,
                        handle: hwnd as isize,
                        title: String::from_utf16_lossy(&title[..n as usize]),
                    });
                }
            }
        }
        1
    }

    /// Видимые окна процессов цепочки; номер, доставшийся другой программе, отсеян.
    pub fn windows(procs: &[Proc]) -> Vec<Window> {
        let own = std::process::id();
        let wanted: Vec<u32> = procs.iter().map(|p| p.pid).filter(|p| *p != own).collect();
        let mut search = Search { wanted, found: Vec::new() };
        if search.wanted.is_empty() {
            return search.found;
        }
        // SAFETY: структура переживает вызов.
        unsafe {
            EnumWindows(Some(collect), &mut search as *mut Search as LPARAM);
        }
        let mut list = search.found;
        list.retain(|w| {
            procs
                .iter()
                .any(|p| p.pid == w.pid && image_name(p.pid).is_some_and(|n| n.eq_ignore_ascii_case(&p.name)))
        });
        list
    }

    pub(super) fn raise(w: &Window) -> bool {
        let hwnd = w.handle as HWND;
        // SAFETY: система сама проверяет, что окно ещё есть.
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd) != 0
        }
    }

    pub fn copy(text: &str) -> io::Result<()> {
        let data: Vec<u16> = text.encode_utf16().chain([0]).collect();
        // SAFETY: память под буфер обмена выделяется по правилам системы и
        // переходит ей только после успешного SetClipboardData.
        unsafe {
            let mut tries = 0;
            while OpenClipboard(std::ptr::null_mut()) == 0 {
                tries += 1;
                if tries > 20 {
                    return Err(io::Error::last_os_error());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let result = (|| {
                EmptyClipboard();
                let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
                if mem.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let p = GlobalLock(mem).cast::<u16>();
                if p.is_null() {
                    GlobalFree(mem);
                    return Err(io::Error::last_os_error());
                }
                std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
                GlobalUnlock(mem);
                if SetClipboardData(u32::from(CF_UNICODETEXT), mem as HANDLE).is_null() {
                    GlobalFree(mem);
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            })();
            CloseClipboard();
            result
        }
    }

    fn shell_execute(file: &std::ffi::OsStr) -> io::Result<()> {
        let file = wide(file);
        // SAFETY: все строки заканчиваются нулём и живут до конца вызова.
        let r = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                std::ptr::null(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if r as isize > 32 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn open(path: &Path) -> io::Result<()> {
        shell_execute(path.as_os_str())
    }

    /// Человек пару секунд не трогает мышь и клавиши, и полный экран ничем не занят.
    pub fn away() -> bool {
        let mut last = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let mut busy = 0;
        // SAFETY: обе структуры свои и живут до конца вызова.
        unsafe {
            GetLastInputInfo(&mut last) != 0
                && GetTickCount().wrapping_sub(last.dwTime) >= 2500
                && SHQueryUserNotificationState(&mut busy) == 0
                && !matches!(busy, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
        }
    }

    pub fn front_window() -> isize {
        // SAFETY: вызов без аргументов.
        unsafe { GetForegroundWindow() as isize }
    }

    pub fn back_to(window: isize) {
        // SAFETY: система сама проверяет, что окно ещё есть.
        unsafe {
            if window != 0 && GetForegroundWindow() as isize != window {
                SetForegroundWindow(window as HWND);
            }
        }
    }

    pub fn local_date() -> (u16, u16, u16) {
        let mut t = SYSTEMTIME {
            wYear: 0,
            wMonth: 0,
            wDayOfWeek: 0,
            wDay: 0,
            wHour: 0,
            wMinute: 0,
            wSecond: 0,
            wMilliseconds: 0,
        };
        // SAFETY: система только заполняет структуру.
        unsafe { GetLocalTime(&mut t) };
        (t.wYear, t.wMonth, t.wDay)
    }

    /// Объект задания: закрыли — умерли все потомки, даже если упала программа.
    pub struct Tree(isize);

    impl Tree {
        pub(super) fn spawn(cmd: &mut Command) -> io::Result<(Child, Tree)> {
            // SAFETY: задание создаётся и настраивается по документации.
            let job = unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if job.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    std::ptr::from_ref(&info).cast(),
                    std::mem::size_of_val(&info) as u32,
                );
                job
            };
            let tree = Tree(job as isize);
            let mut child = cmd.creation_flags(CREATE_NO_WINDOW).spawn()?;
            // SAFETY: оба дескриптора открыты.
            if unsafe { AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE) } == 0 {
                let e = io::Error::last_os_error();
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
            Ok((child, tree))
        }

        pub fn kill(&self) {
            // SAFETY: дескриптор жив, пока жив self.
            unsafe { TerminateJobObject(self.0 as HANDLE, 1) };
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            // SAFETY: закрываем ровно один раз.
            unsafe { CloseHandle(self.0 as HANDLE) };
        }
    }
}

#[cfg(unix)]
mod unix {
    use super::{Proc, Window};
    use std::io::{self, Write};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::{Child, Command, Stdio};

    pub fn alive(pid: u32) -> bool {
        // SAFETY: сигнал 0 только проверяет процесс.
        unsafe { libc::kill(pid as i32, 0) == 0 }
    }

    /// На Mac окно — это приложение из цепочки (`….app/Contents/…`).
    pub fn windows(procs: &[Proc]) -> Vec<Window> {
        procs
            .iter()
            .filter_map(|p| {
                let app = p.name.split(".app/").next().filter(|_| p.name.contains(".app/"))?;
                Some(Window { pid: p.pid, handle: 0, title: crate::text::file_name(app) })
            })
            .collect()
    }

    pub(super) fn raise(w: &Window) -> bool {
        Command::new("open").args(["-a", &w.title]).status().is_ok_and(|s| s.success())
    }

    pub fn copy(text: &str) -> io::Result<()> {
        let mut child = Command::new("pbcopy").env("LANG", "en_US.UTF-8").stdin(Stdio::piped()).spawn()?;
        if let Some(mut pipe) = child.stdin.take() {
            pipe.write_all(text.as_bytes())?;
        }
        child.wait().map(|_| ())
    }

    pub fn open(path: &Path) -> io::Result<()> {
        Command::new("open").arg(path).spawn().map(|_| ())
    }

    #[cfg(target_os = "macos")]
    pub fn away() -> bool {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGEventSourceSecondsSinceLastEventType(state: i32, kind: u32) -> f64;
        }
        // SAFETY: читает счётчик системы; !0 — любое действие мышью или клавиатурой.
        unsafe { CGEventSourceSecondsSinceLastEventType(0, !0) >= 2.5 }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn away() -> bool {
        true
    }

    /// Открыть, не выводя программу вперёд.
    pub fn open_behind(url: &str) -> io::Result<()> {
        Command::new("open").args(["-g", url]).spawn().map(|_| ())
    }

    pub fn front_window() -> isize {
        0
    }

    pub fn back_to(_: isize) {}

    pub fn local_date() -> (u16, u16, u16) {
        // SAFETY: localtime_r заполняет переданную структуру.
        unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&now, &mut tm);
            ((tm.tm_year + 1900) as u16, (tm.tm_mon + 1) as u16, tm.tm_mday as u16)
        }
    }

    pub struct Tree(i32);

    impl Tree {
        pub(super) fn spawn(cmd: &mut Command) -> io::Result<(Child, Tree)> {
            let child = cmd.process_group(0).spawn()?;
            let group = child.id() as i32;
            Ok((child, Tree(group)))
        }

        pub fn kill(&self) {
            // SAFETY: отрицательный номер — вся группа нашего же дочернего процесса.
            unsafe { libc::kill(-self.0, libc::SIGKILL) };
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            self.kill();
        }
    }
}

/// Открывает чат в приложении Claude. Номер проверяем: в ссылку не должно попасть ничего другого.
pub fn open_chat(id: &str) -> io::Result<()> {
    if id.len() != 36 || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    open(Path::new(&format!("claude://resume?session={id}")))
}

/// Открывает чат сам, но не под руку: ждёт, пока человек на пару секунд остановится
/// и на экране нет игры или видео, а потом возвращает прежнее окно вперёд.
pub fn open_chat_quietly(id: &str, cancelled: impl Fn() -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(3600);
    while std::time::Instant::now() < end {
        if cancelled() {
            return;
        }
        if away() {
            #[cfg(unix)]
            if id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                let _ = unix::open_behind(&format!("claude://resume?session={id}"));
                return;
            }
            let front = front_window();
            if open_chat(id).is_ok() {
                std::thread::sleep(std::time::Duration::from_secs(4));
                if away() {
                    back_to(front);
                }
            }
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// Открыть может не получиться — это не повод падать.
pub fn open_checked(path: &Path) -> io::Result<()> {
    if !path.exists() {
        return Err(io::Error::from(io::ErrorKind::NotFound));
    }
    open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(pid: u32, title: &str) -> Window {
        Window { pid, handle: pid as isize, title: title.into() }
    }

    #[test]
    fn never_a_stranger_window() {
        let chain = [Proc { pid: 1, name: "claude.exe".into() }, Proc { pid: 2, name: "Code.exe".into() }];
        let one = [w(2, "a - Code")];
        assert_eq!(pick(&chain, "Voxly", &one).map(|x| x.pid), Some(2));
        let many = [w(2, "a.rs - Other - Code"), w(2, "b.rs - Voxly - Code")];
        assert!(pick(&chain, "Voxly", &many).is_some_and(|x| x.title.contains("Voxly")));
        assert!(pick(&chain, "Nothing", &many).is_none());
        assert!(pick(&chain, "Voxly", &[w(9, "Voxly")]).is_none());
        let close = [w(2, "a.rs - myapp - Code"), w(2, "b.rs - other - Code")];
        assert!(pick(&chain, "app", &close).is_none());
    }

    #[test]
    fn front_window_must_be_the_picked_session_window() {
        let chain = [Proc { pid: 1, name: "claude.exe".into() }, Proc { pid: 2, name: "Code.exe".into() }];
        let list = [w(2, "a - Code")];
        let picked = pick(&chain, "Voxly", &list);
        assert!(is_front(picked.unwrap().handle, picked));
        assert!(!is_front(0, picked));
        assert!(!is_front(99, picked));
        assert!(!is_front(2, None));
    }
}

//! Канал между хуком и программой: named pipe в Windows, unix socket на Mac.
//! Доступ только у текущего пользователя, обе стороны это проверяют.

use std::io;

#[cfg(windows)]
pub use win::{connect, default_name, Conn, Listener};
#[cfg(unix)]
pub use unix::{connect, default_name, Conn, Listener};

#[cfg(windows)]
mod win {
    use super::*;
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows_sys::Win32::Foundation::{
        CloseHandle, LocalFree, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
        SDDL_REVISION_1, SE_KERNEL_OBJECT,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenUser, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
        SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
        SECURITY_SQOS_PRESENT,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PeekNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain([0]).collect()
    }

    fn sid_text(sid: PSID) -> Option<String> {
        // SAFETY: строку выделяет система, читаем до нуля и освобождаем.
        unsafe {
            let mut p: *mut u16 = std::ptr::null_mut();
            if ConvertSidToStringSidW(sid, &mut p) == 0 {
                return None;
            }
            let mut len = 0;
            while *p.add(len) != 0 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            LocalFree(p.cast());
            Some(s)
        }
    }

    fn user_sid() -> Option<String> {
        // SAFETY: буфер выровнен под TOKEN_USER и достаточен для любого SID.
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut buf = [0u64; 32];
            let mut len = 0;
            let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), 256, &mut len);
            CloseHandle(token);
            if ok == 0 {
                return None;
            }
            sid_text((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid)
        }
    }

    pub fn default_name() -> String {
        format!("maestro-agents-{}", user_sid().unwrap_or_else(|| "user".into()))
    }

    fn path(name: &str) -> String {
        format!(r"\\.\pipe\{name}")
    }

    pub struct Conn(File);

    impl Read for Conn {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.0.read(b)
        }
    }
    impl Write for Conn {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Conn {
        /// Другая сторона ещё на линии.
        pub fn alive(&self) -> bool {
            // SAFETY: только проверка состояния своего канала, ничего не читает.
            unsafe {
                PeekNamedPipe(
                    self.0.as_raw_handle() as HANDLE,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                ) != 0
            }
        }

        /// Дождаться, пока клиент прочитает ответ.
        pub fn finish(self) {
            // SAFETY: дескриптор открыт, пока жив self.
            unsafe {
                FlushFileBuffers(self.0.as_raw_handle() as HANDLE);
            }
        }
    }

    pub fn connect(name: &str) -> io::Result<Conn> {
        let p = path(name);
        let open = || {
            OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
                .open(&p)
        };
        // Все экземпляры заняты другими хуками — ждём свой недолго.
        // Нет канала вовсе — Maestro закрыт, выходим сразу.
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(400);
        let file = loop {
            match open() {
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                    && std::time::Instant::now() < deadline =>
                {
                    // SAFETY: имя заканчивается нулём.
                    unsafe { WaitNamedPipeW(wide(&p).as_ptr(), 20) };
                }
                other => break other?,
            }
        };
        // Канал с таким именем мог создать другой пользователь — проверяем владельца.
        // SAFETY: указатель на SID живёт внутри дескриптора, освобождаем после чтения.
        let owner = unsafe {
            let mut sid: PSID = std::ptr::null_mut();
            let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
            let code = GetSecurityInfo(
                file.as_raw_handle() as HANDLE,
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut sid,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut sd,
            );
            let owner = if code == 0 { sid_text(sid) } else { None };
            if !sd.is_null() {
                LocalFree(sd);
            }
            owner
        };
        if owner.is_none() || owner != user_sid() {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "channel belongs to another user"));
        }
        Ok(Conn(file))
    }

    pub struct Listener {
        name: Vec<u16>,
        sddl: Vec<u16>,
        /// Свободный экземпляр, заготовленный заранее: клиент не ждёт.
        next: std::sync::Mutex<Option<File>>,
        closed: AtomicBool,
        plain_name: String,
    }

    impl Listener {
        pub fn bind(name: &str) -> io::Result<Listener> {
            let sid = user_sid().ok_or_else(io::Error::last_os_error)?;
            let listener = Listener {
                name: wide(&path(name)),
                sddl: wide(&format!("O:{sid}D:P(A;;GA;;;{sid})")),
                next: std::sync::Mutex::new(None),
                closed: AtomicBool::new(false),
                plain_name: name.to_string(),
            };
            let first = listener.instance(true)?;
            *listener.next.lock().unwrap_or_else(|e| e.into_inner()) = Some(first);
            Ok(listener)
        }

        fn instance(&self, first: bool) -> io::Result<File> {
            // SAFETY: дескриптор безопасности живёт до конца CreateNamedPipeW.
            unsafe {
                let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
                if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    self.sddl.as_ptr(),
                    SDDL_REVISION_1,
                    &mut sd,
                    std::ptr::null_mut(),
                ) == 0
                {
                    return Err(io::Error::last_os_error());
                }
                let attrs = SECURITY_ATTRIBUTES {
                    nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: sd,
                    bInheritHandle: 0,
                };
                let flags = if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
                let h = CreateNamedPipeW(
                    self.name.as_ptr(),
                    PIPE_ACCESS_DUPLEX | flags,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    PIPE_UNLIMITED_INSTANCES,
                    65536,
                    65536,
                    0,
                    &attrs,
                );
                let err = io::Error::last_os_error();
                LocalFree(sd);
                if h == INVALID_HANDLE_VALUE {
                    return Err(err);
                }
                Ok(File::from_raw_handle(h as _))
            }
        }

        /// Ждёт следующего клиента. `None` — канал закрыт.
        pub fn accept(&self) -> io::Result<Option<Conn>> {
            let ready = self.next.lock().unwrap_or_else(|e| e.into_inner()).take();
            let pipe = match ready {
                Some(p) => p,
                None => self.instance(false)?,
            };
            // SAFETY: синхронное ожидание на своём дескрипторе.
            let ok = unsafe { ConnectNamedPipe(pipe.as_raw_handle() as HANDLE, std::ptr::null_mut()) };
            if ok == 0 {
                let e = io::Error::last_os_error();
                // Клиент успел подключиться раньше — это тоже успех.
                if e.raw_os_error() != Some(ERROR_PIPE_CONNECTED as i32) {
                    return Err(e);
                }
            }
            if self.closed.load(Ordering::SeqCst) {
                return Ok(None);
            }
            // Запасной экземпляр кладём только в пустое место: закрыть чужой,
            // к которому уже подключился клиент, нельзя.
            let mut spare = self.next.lock().unwrap_or_else(|e| e.into_inner());
            if spare.is_none() {
                *spare = self.instance(false).ok();
            }
            drop(spare);
            Ok(Some(Conn(pipe)))
        }

        pub fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
            let _ = connect(&self.plain_name);
        }
    }
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::os::unix::io::AsRawFd;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn uid() -> u32 {
        // SAFETY: getuid не имеет условий.
        unsafe { libc::getuid() }
    }

    pub fn default_name() -> String {
        format!("maestro-agents-{}", uid())
    }

    fn path(name: &str) -> PathBuf {
        // На Mac у программы и у Claude Code переменная TMPDIR может различаться, а папка нужна одна.
        let base = if cfg!(target_os = "macos") { PathBuf::from("/private/tmp") } else { std::env::temp_dir() };
        base.join(format!("maestro-{}", uid())).join(format!("{name}.sock"))
    }

    /// Папка сокета должна быть нашей и закрытой для остальных.
    fn own_private(dir: &std::path::Path) -> bool {
        std::fs::symlink_metadata(dir)
            .is_ok_and(|m| m.is_dir() && m.uid() == uid() && m.permissions().mode() & 0o077 == 0)
    }

    pub struct Conn(UnixStream);

    impl Read for Conn {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.0.read(b)
        }
    }
    impl Write for Conn {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Conn {
        pub fn alive(&self) -> bool {
            let mut b = [0u8; 1];
            // SAFETY: подглядываем один байт без ожидания в свой сокет.
            let n = unsafe {
                libc::recv(self.0.as_raw_fd(), b.as_mut_ptr().cast(), 1, libc::MSG_PEEK | libc::MSG_DONTWAIT)
            };
            n > 0 || (n < 0 && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock)
        }

        pub fn finish(self) {}
    }

    pub fn connect(name: &str) -> io::Result<Conn> {
        let p = path(name);
        if !p.parent().is_some_and(own_private) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "channel belongs to another user"));
        }
        Ok(Conn(UnixStream::connect(p)?))
    }

    pub struct Listener {
        inner: UnixListener,
        closed: AtomicBool,
        name: String,
    }

    impl Listener {
        pub fn bind(name: &str) -> io::Result<Listener> {
            let p = path(name);
            let dir = p.parent().map(PathBuf::from).unwrap_or_default();
            let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
            if !own_private(&dir) {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "channel folder belongs to another user"));
            }
            if UnixStream::connect(&p).is_ok() {
                return Err(io::Error::new(io::ErrorKind::AddrInUse, "channel is busy"));
            }
            let _ = std::fs::remove_file(&p);
            Ok(Listener { inner: UnixListener::bind(p)?, closed: AtomicBool::new(false), name: name.into() })
        }

        pub fn accept(&self) -> io::Result<Option<Conn>> {
            let (stream, _) = self.inner.accept()?;
            Ok((!self.closed.load(Ordering::SeqCst)).then(|| Conn(stream)))
        }

        pub fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
            let _ = connect(&self.name);
        }
    }
}

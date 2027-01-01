//! Small everyday tools of the island: keep the PC awake, a quick note, processor and memory load.
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Приписывает строку к файлу заметок под заголовком сегодняшнего дня. `day` — `2026-12-29`, `time` — `14:05`.
pub fn append_note(file: &Path, text: &str, day: &str, time: &str, lang: &str) -> Result<(), String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err(crate::tr(lang, "Пустая заметка", "Empty note").into());
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let old = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    let head = format!("## {day}");
    let mut add = String::new();
    if !old.is_empty() && !old.ends_with('\n') {
        add.push('\n');
    }
    // сегодняшний день уже последний — просто новая строка под ним
    if old.lines().rev().find(|l| l.starts_with("## ")).map(str::trim) != Some(head.as_str()) {
        if !old.is_empty() {
            add.push('\n');
        }
        add.push_str(&head);
        add.push('\n');
    }
    add.push_str(&format!("- {time} {text}\n"));
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).map_err(|e| e.to_string())?;
    f.write_all(add.as_bytes()).map_err(|e| e.to_string())
}

/// Папка примеров режимов: `Documents/Maestro modes`.
pub fn examples_dir() -> PathBuf {
    documents().join("Maestro modes")
}

/// Три примера режимов. Свои файлы человека не трогаем: пишем только то, чего ещё нет.
pub fn write_examples(dir: &Path, lang: &str) -> Result<(), String> {
    // имя файла, значок, цвет, минуты, фраза на карточке, задание
    type Example = (&'static str, &'static str, &'static str, u32, &'static str, &'static str);
    const EN: [Example; 3] = [
        ("Project review", "loupe", "#53d18c", 15, "Goes through the project like a new user and names three fixes",
            "Go through this project as someone who opens it for the first time. Read only, change nothing.\n\n1. Read the README and write down what it promises.\n2. Check each promise against the code and tests: works, partly works, does not work.\n3. Return three suggestions: the problem people notice first, the missing feature, and one thing to remove. For each, name the file, the reason and how to check it."),
        ("What next", "compass", "#ffb45c", 10, "Looks at recent work and picks the most useful next step",
            "Look at the last 20 commits, open TODO comments and failing or missing tests in this project. Read only.\n\nPick the one task that helps most right now. Explain in plain words why it comes first, what exactly to change, and how to check that it worked. Then name two tasks that can wait."),
        ("Explain the changes", "eye", "#7c9cff", 10, "Tells you in plain words what changed since yesterday",
            "Read the git log and diff of this project for the last day. Read only.\n\nExplain what changed for the person who uses the project, not file by file. Point out anything risky or unfinished, and say which change deserves a second look."),
    ];
    const RU: [Example; 3] = [
        ("Ревизия проекта", "loupe", "#53d18c", 15, "Проходит проект глазами новичка и называет три главные правки",
            "Пройди проект глазами человека, который открыл его впервые. Только читай, ничего не меняй.\n\n1. Прочитай README и выпиши, что он обещает.\n2. Проверь каждое обещание по коду и тестам: работает, работает частично, не работает.\n3. Верни три предложения: ошибка, которую заметят первой; недостающая функция; одна вещь на удаление. У каждого — файл, причина и как проверить."),
        ("Что дальше", "compass", "#ffb45c", 10, "Смотрит последние дела и выбирает самый полезный шаг",
            "Посмотри последние 20 коммитов, заметки TODO и упавшие или недостающие тесты этого проекта. Только читай.\n\nВыбери одно дело, которое сейчас поможет больше всего. Объясни простыми словами, почему оно первое, что именно изменить и как проверить. Потом назови два дела, которые подождут."),
        ("Что изменилось", "eye", "#7c9cff", 10, "Простыми словами рассказывает, что поменялось со вчера",
            "Прочитай журнал git и правки этого проекта за последний день. Только читай.\n\nОбъясни, что изменилось для человека, который пользуется проектом, а не по файлам. Отметь рискованное и незаконченное и скажи, какую правку стоит посмотреть ещё раз."),
    ];
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for (name, icon, color, minutes, about, task) in if lang == "ru" { RU } else { EN } {
        let file = dir.join(format!("{name}.md"));
        if file.exists() {
            continue;
        }
        let text = format!("---\nname: {name}\nabout: {about}\nicon: {icon}\ncolor: \"{color}\"\naccess: read\nminutes: {minutes}\n---\n{task}\n");
        std::fs::write(&file, text).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn documents() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    PathBuf::from(home).join("Documents")
}

/// Куда писать: файл из настроек или `Documents/Maestro notes.md`.
pub fn notes_file(setting: &str) -> PathBuf {
    if !setting.trim().is_empty() {
        return PathBuf::from(setting.trim());
    }
    documents().join("Maestro notes.md")
}

#[cfg(windows)]
mod os {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Mutex;
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
    use windows::Win32::System::SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::GetSystemTimes;

    static AWAKE: AtomicU32 = AtomicU32::new(0);
    static LAST: Mutex<(u64, u64)> = Mutex::new((0, 0));

    /// Windows помнит просьбу, пока жив поток, который её подал, поэтому держим отдельный поток.
    pub fn awake(on: bool) {
        let turn = AWAKE.fetch_add(1, Ordering::SeqCst) + 1;
        if !on {
            return;
        }
        std::thread::spawn(move || {
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
            while AWAKE.load(Ordering::SeqCst) == turn {
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        });
    }

    /// Процессор и память в процентах; процессор — среднее с прошлого вызова.
    pub fn load() -> (Option<u32>, Option<u32>) {
        let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        let mut cpu = None;
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_ok() {
            // время ядра уже включает простой
            let (i, all) = (n(idle), n(kernel) + n(user));
            let mut last = LAST.lock().unwrap();
            let (di, da) = (i.saturating_sub(last.0), all.saturating_sub(last.1));
            if last.1 > 0 && da > 0 {
                cpu = Some((100 - (di * 100 / da).min(100)) as u32);
            }
            *last = (i, all);
        }
        let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let mem = unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok().then_some(m.dwMemoryLoad);
        (cpu, mem)
    }

    pub fn now() -> (String, String) {
        let t = unsafe { GetLocalTime() };
        (format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay), format!("{:02}:{:02}", t.wHour, t.wMinute))
    }
}

#[cfg(not(windows))]
mod os {
    use std::process::{Child, Command};
    use std::sync::Mutex;

    extern "C" {
        fn mach_host_self() -> u32;
        fn host_statistics64(host: u32, flavor: i32, info: *mut i32, count: *mut u32) -> i32;
        fn sysctlbyname(name: *const i8, old: *mut std::ffi::c_void, len: *mut usize, new: *mut std::ffi::c_void, new_len: usize) -> i32;
    }
    static LAST: Mutex<(u64, u64)> = Mutex::new((0, 0));

    fn sysctl(name: &std::ffi::CStr) -> u64 {
        let (mut v, mut len) = (0u64, 8usize);
        // SAFETY: the buffer is eight bytes and its size is given.
        unsafe { sysctlbyname(name.as_ptr().cast(), (&mut v as *mut u64).cast(), &mut len, std::ptr::null_mut(), 0) };
        v
    }

    static AWAKE: Mutex<Option<Child>> = Mutex::new(None);

    pub fn awake(on: bool) {
        let mut held = AWAKE.lock().unwrap();
        if let Some(mut c) = held.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if on {
            // -w: caffeinate уйдёт сам, если программа закроется
            *held = Command::new("caffeinate").args(["-di", "-w", &std::process::id().to_string()]).spawn().ok();
        }
    }

    /// Процессор — среднее с прошлого вызова; память — занятая программами и системой, без кэша файлов.
    pub fn load() -> (Option<u32>, Option<u32>) {
        let host = unsafe { mach_host_self() };
        let (mut cpu, mut mem) = (None, None);
        // HOST_CPU_LOAD_INFO: user, system, idle, nice
        let (mut ticks, mut n) = ([0i32; 4], 4u32);
        // SAFETY: the system writes no more than `n` numbers.
        if unsafe { host_statistics64(host, 3, ticks.as_mut_ptr(), &mut n) } == 0 {
            let t = ticks.map(|v| v as u32 as u64);
            let (idle, all) = (t[2], t.iter().sum::<u64>());
            let mut last = LAST.lock().unwrap();
            let (di, da) = (idle.saturating_sub(last.0), all.saturating_sub(last.1));
            if last.1 > 0 && da > 0 {
                cpu = Some((100 - (di * 100 / da).min(100)) as u32);
            }
            *last = (idle, all);
        }
        // HOST_VM_INFO64; the first four numbers: free, active, inactive, wired pages; compressed ones at 32
        let (mut vm, mut n) = ([0i32; 64], 38u32);
        if unsafe { host_statistics64(host, 4, vm.as_mut_ptr(), &mut n) } == 0 && n > 32 {
            let used = [1, 3, 32].map(|i| vm[i] as u32 as u64).iter().sum::<u64>() * sysctl(c"hw.pagesize");
            let all = sysctl(c"hw.memsize");
            if all > 0 {
                mem = Some((used * 100 / all).min(100) as u32);
            }
        }
        (cpu, mem)
    }

    pub fn now() -> (String, String) {
        let out = Command::new("date").arg("+%Y-%m-%d %H:%M").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let (d, t) = out.split_once(' ').unwrap_or(("", ""));
        (d.into(), t.into())
    }
}

pub fn awake(on: bool) {
    os::awake(on);
}

pub fn load() -> Value {
    let (cpu, mem) = os::load();
    json!({ "ok": true, "cpu": cpu, "mem": mem })
}

pub fn add_note(setting: &str, text: &str, lang: &str) -> Value {
    let (day, time) = os::now();
    match append_note(&notes_file(setting), text, &day, &time, lang) {
        Ok(()) => json!({ "ok": true }),
        Err(e) => json!({ "ok": false, "error": e }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_of_one_day_share_a_heading_and_keep_the_old_text() {
        let file = std::env::temp_dir().join(format!("maestro_note_{}.md", std::process::id()));
        std::fs::write(&file, "# Notes").unwrap();
        append_note(&file, "first\n line", "2026-12-29", "10:00", "ru").unwrap();
        append_note(&file, "second", "2026-12-29", "10:05", "ru").unwrap();
        append_note(&file, "third", "2026-12-30", "09:00", "ru").unwrap();
        assert!(append_note(&file, "  ", "2026-12-30", "09:01", "ru").is_err());
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, "# Notes\n\n## 2026-12-29\n- 10:00 first line\n- 10:05 second\n\n## 2026-12-30\n- 09:00 third\n");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn examples_do_not_overwrite_the_users_file() {
        let dir = std::env::temp_dir().join(format!("maestro_modes_{}", std::process::id()));
        write_examples(&dir, "en").unwrap();
        std::fs::write(dir.join("What next.md"), "mine").unwrap();
        write_examples(&dir, "en").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("What next.md")).unwrap(), "mine");
        let text = std::fs::read_to_string(dir.join("Project review.md")).unwrap();
        assert!(text.starts_with("---\nname: Project review\nabout: ") && text.contains("\naccess: read\n"));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_is_a_percentage() {
        let _ = os::load();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let (cpu, mem) = os::load();
        assert!(cpu.is_some_and(|v| v <= 100) && mem.is_some_and(|v| (1..=100).contains(&v)), "{cpu:?} {mem:?}");
    }

    #[test]
    fn empty_setting_means_documents() {
        assert!(notes_file(" ").ends_with("Documents/Maestro notes.md"));
        assert_eq!(notes_file("C:/x/n.md"), PathBuf::from("C:/x/n.md"));
    }
}

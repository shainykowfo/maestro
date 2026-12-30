//! Windows global hotkey registration via `RegisterHotKey` on a dedicated message thread.
//! Reports a clear human-readable message if another program already holds the combination.
use std::sync::mpsc;
use std::sync::Mutex;
use std::thread::{self, JoinHandle};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, PostThreadMessageW, MSG, WM_HOTKEY, WM_QUIT,
};

static THREAD: Mutex<Option<(u32, JoinHandle<()>)>> = Mutex::new(None);

pub fn parse_combo(combo: &str, lang: &str) -> Result<(HOT_KEY_MODIFIERS, u32), String> {
    let mut mods = MOD_NOREPEAT;
    let mut vk: Option<u32> = None;
    for part in combo.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "super" | "cmd" => mods |= MOD_WIN,
            k if k.len() == 1 => {
                let ch = k.as_bytes()[0].to_ascii_uppercase();
                if ch.is_ascii_alphanumeric() {
                    vk = Some(ch as u32);
                } else {
                    return Err(format!("{}: {part}", crate::tr(lang, "Неизвестная клавиша", "Unknown key")));
                }
            }
            "space" => vk = Some(0x20),
            "enter" => vk = Some(0x0D),
            "esc" | "escape" => vk = Some(0x1B),
            "tab" => vk = Some(0x09),
            f if f.starts_with('f') => {
                if let Ok(n) = f[1..].parse::<u32>() {
                    if (1..=12).contains(&n) {
                        vk = Some(0x6F + n);
                    }
                }
            }
            other => return Err(format!("{}: {other}", crate::tr(lang, "Неизвестная клавиша", "Unknown key"))),
        }
    }
    let Some(vk) = vk else {
        return Err(format!("{} {combo}", crate::tr(lang, "Не указана основная клавиша в", "Main key is missing in")));
    };
    Ok((mods, vk))
}

pub type Press = Box<dyn Fn() + Send>;

/// Заменяет все клавиши разом. Возвращает, что занять не удалось.
pub fn register(keys: Vec<(String, Press)>, lang: &str) -> Vec<String> {
    unregister();
    let lang = lang.to_string();
    let mut failed = vec![];
    let mut wanted = vec![];
    for (combo, press) in keys {
        match combo.trim() {
            "" => {}
            c => match parse_combo(c, &lang) {
                Ok(k) => wanted.push((c.to_string(), k, press)),
                Err(e) => failed.push(e),
            },
        }
    }
    if wanted.is_empty() {
        return failed;
    }
    let (tx, rx) = mpsc::channel();
    let thread = thread::spawn(move || unsafe {
        let mut busy = vec![];
        for (i, (combo, (mods, vk), _)) in wanted.iter().enumerate() {
            if RegisterHotKey(None, i as i32 + 1, *mods, *vk).is_err() {
                let line = crate::tr(&lang, "Клавиша уже занята другой программой", "Key is already used by another program");
                busy.push(format!("{line}: {combo}"));
            }
        }
        let _ = tx.send((GetCurrentThreadId(), busy));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_HOTKEY {
                if let Some(k) = wanted.get((msg.wParam.0 as usize).wrapping_sub(1)) {
                    (k.2)();
                }
            }
        }
        for i in 0..wanted.len() {
            let _ = UnregisterHotKey(None, i as i32 + 1);
        }
    });
    if let Ok((tid, busy)) = rx.recv() {
        failed.extend(busy);
        *THREAD.lock().unwrap() = Some((tid, thread));
    }
    failed
}

/// Ждёт, пока прежние клавиши освободятся: иначе новая запись той же клавиши получит отказ.
pub fn unregister() {
    let Some((tid, thread)) = THREAD.lock().unwrap().take() else {
        return;
    };
    let _ = unsafe { PostThreadMessageW(tid, WM_QUIT, Default::default(), Default::default()) };
    if thread.thread().id() != thread::current().id() {
        let _ = thread.join();
    }
}

//! macOS global hotkeys through Carbon `RegisterEventHotKey`: it needs no Accessibility permission.
use super::on_main;
use std::ffi::c_void;
use std::sync::{Mutex, Once};

pub type Press = Box<dyn Fn() + Send>;

#[repr(C)]
#[derive(Clone, Copy)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(target: *mut c_void, handler: Handler, count: usize, types: *const EventType, data: *mut c_void, out: *mut *mut c_void) -> i32;
    fn RegisterEventHotKey(code: u32, mods: u32, id: HotKeyId, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
    fn UnregisterEventHotKey(key: *mut c_void) -> i32;
    fn GetEventParameter(event: *mut c_void, name: u32, kind: u32, actual: *mut u32, size: usize, actual_size: *mut usize, data: *mut c_void) -> i32;
}

const fn four(s: &[u8; 4]) -> u32 {
    (s[0] as u32) << 24 | (s[1] as u32) << 16 | (s[2] as u32) << 8 | s[3] as u32
}

/// (number of the key, handle, what to do)
static KEYS: Mutex<Vec<(u32, usize, Press)>> = Mutex::new(Vec::new());
static INSTALL: Once = Once::new();

extern "C" fn pressed(_call: *mut c_void, event: *mut c_void, _data: *mut c_void) -> i32 {
    let mut id = HotKeyId { signature: 0, id: 0 };
    // SAFETY: the system fills a structure of exactly this size.
    let err = unsafe {
        GetEventParameter(event, four(b"----"), four(b"hkid"), std::ptr::null_mut(), std::mem::size_of::<HotKeyId>(), std::ptr::null_mut(), (&mut id as *mut HotKeyId).cast())
    };
    if err == 0 {
        if let Some((_, _, press)) = KEYS.lock().unwrap().iter().find(|k| k.0 == id.id) {
            press();
        }
    }
    0
}

/// Key positions of a US keyboard, the way macOS numbers them.
fn code(key: &str) -> Option<u32> {
    const LETTERS: [(&str, u32); 36] = [
        ("a", 0), ("s", 1), ("d", 2), ("f", 3), ("h", 4), ("g", 5), ("z", 6), ("x", 7), ("c", 8), ("v", 9), ("b", 11), ("q", 12),
        ("w", 13), ("e", 14), ("r", 15), ("y", 16), ("t", 17), ("1", 18), ("2", 19), ("3", 20), ("4", 21), ("6", 22), ("5", 23),
        ("9", 25), ("7", 26), ("8", 28), ("0", 29), ("o", 31), ("u", 32), ("i", 34), ("p", 35), ("l", 37), ("j", 38), ("k", 40),
        ("n", 45), ("m", 46),
    ];
    const F: [u32; 12] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111];
    match key {
        "space" => Some(49),
        "enter" => Some(36),
        "tab" => Some(48),
        "esc" | "escape" => Some(53),
        k => LETTERS.iter().find(|l| l.0 == k).map(|l| l.1).or_else(|| {
            let n: usize = k.strip_prefix('f')?.parse().ok()?;
            F.get(n.checked_sub(1)?).copied()
        }),
    }
}

pub fn parse_combo(combo: &str, lang: &str) -> Result<(u32, u32), String> {
    let (mut mods, mut key) = (0, None);
    for part in combo.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => mods |= 0x1000,
            "alt" | "option" => mods |= 0x0800,
            "shift" => mods |= 0x0200,
            "cmd" | "win" | "super" => mods |= 0x0100,
            k => key = Some(code(k).ok_or_else(|| format!("{}: {part}", crate::tr(lang, "Неизвестная клавиша", "Unknown key")))?),
        }
    }
    let key = key.ok_or_else(|| format!("{} {combo}", crate::tr(lang, "Не указана основная клавиша в", "Main key is missing in")))?;
    Ok((key, mods))
}

/// Replaces all keys at once and returns what could not be taken.
pub fn register(keys: Vec<(String, Press)>, lang: &str) -> Vec<String> {
    unregister();
    let lang = lang.to_string();
    on_main(move || {
        INSTALL.call_once(|| {
            let kind = EventType { class: four(b"keyb"), kind: 5 };
            // SAFETY: the handler lives as long as the program.
            unsafe { InstallEventHandler(GetApplicationEventTarget(), pressed, 1, &kind, std::ptr::null_mut(), std::ptr::null_mut()) };
        });
        let mut failed = vec![];
        for (i, (combo, press)) in keys.into_iter().enumerate().filter(|(_, k)| !k.0.trim().is_empty()) {
            let (key, mods) = match parse_combo(&combo, &lang) {
                Ok(k) => k,
                Err(e) => {
                    failed.push(e);
                    continue;
                }
            };
            let (id, mut handle) = (i as u32 + 1, std::ptr::null_mut());
            // SAFETY: main thread, the handle is kept until `unregister`.
            let err = unsafe { RegisterEventHotKey(key, mods, HotKeyId { signature: four(b"MSTR"), id }, GetApplicationEventTarget(), 0, &mut handle) };
            if err == 0 {
                KEYS.lock().unwrap().push((id, handle as usize, press));
            } else {
                failed.push(format!("{}: {combo}", crate::tr(&lang, "Клавиша уже занята другой программой", "Key is already used by another program")));
            }
        }
        failed
    })
}

pub fn unregister() {
    let old = std::mem::take(&mut *KEYS.lock().unwrap());
    on_main(move || {
        for (_, handle, _) in &old {
            // SAFETY: the handle came from RegisterEventHotKey and is released once.
            unsafe { UnregisterEventHotKey(*handle as *mut c_void) };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::parse_combo;

    #[test]
    fn reads_shortcuts() {
        assert_eq!(parse_combo("Ctrl+Alt+N", "en"), Ok((45, 0x1800)));
        assert_eq!(parse_combo("Cmd+F5", "en"), Ok((96, 0x0100)));
        assert!(parse_combo("Ctrl+Alt", "en").is_err() && parse_combo("Ctrl+Ж", "en").is_err());
    }
}

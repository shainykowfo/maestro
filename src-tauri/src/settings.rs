//! Maestro settings matching `docs/CONTRACT.md`.
//! Atomic save via `.tmp` + rename; corrupt JSON is backed up to `.broken` and falls back to defaults.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::Path;

pub const SETTINGS_VERSION: u32 = 4;
pub const SETTINGS_FILE: &str = "settings.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub language: String,
    pub skin: String,
    pub screen: String,
    pub autostart: bool,
    pub hide_fullscreen: bool,
    pub quiet_from: String,
    pub quiet_to: String,
    pub hotkey_toggle: String,
    pub hotkey_allow: String,
    pub hotkey_deny: String,
    pub sounds: bool,
    pub music: bool,
    pub agents: bool,
    pub modes_dir: String,
    pub board_dir: String,
    pub shelf: bool,
    pub hud: bool,
    /// Кто показывает громкость и яркость: `maestro` или `windows`.
    pub levels: String,
    pub reduced_motion: String,
    pub claude_connected: bool,
    /// Открывать чат режима в приложении Claude, когда тот закончил.
    pub open_chat: bool,
    /// Не раскрывать остров с просьбой, если окно чата уже на переднем плане.
    pub hide_in_front: bool,
    /// Разделы «Режимы» и «Задания» в острове.
    pub modes: bool,
    /// Куда пишется быстрая заметка; пусто — `Documents/Maestro notes.md`.
    pub notes_file: String,
    // Legacy v1 fields accepted silently during migration
    #[serde(skip_serializing)]
    pub theme: Option<String>,
    #[serde(skip_serializing)]
    pub hotkey: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            language: "ru".into(),
            skin: "black".into(),
            screen: "main".into(),
            autostart: false,
            hide_fullscreen: true,
            quiet_from: String::new(),
            quiet_to: String::new(),
            hotkey_toggle: "Ctrl+Alt+N".into(),
            hotkey_allow: String::new(),
            hotkey_deny: String::new(),
            sounds: true,
            music: true,
            agents: true,
            modes_dir: String::new(),
            board_dir: String::new(),
            shelf: true,
            hud: true,
            levels: "maestro".into(),
            reduced_motion: "system".into(),
            claude_connected: false,
            open_chat: true,
            hide_in_front: true,
            modes: true,
            notes_file: String::new(),
            theme: None,
            hotkey: None,
        }
    }
}

/// Первый запуск: русский — если Windows на русском, иначе английский.
fn system_language() -> &'static str {
    #[cfg(windows)]
    if unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff == 0x19 {
        return "ru";
    }
    #[cfg(target_os = "macos")]
    if std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).split('"').nth(1).is_some_and(|l| l.starts_with("ru")))
    {
        return "ru";
    }
    "en"
}

impl Settings {
    pub fn migrate_and_sanitize(&mut self) {
        if self.version < 2 {
            // Migrate removed "glass" or legacy "theme" field to allowed skins
            if let Some(t) = self.theme.take() {
                if t == "cover" {
                    self.skin = "cover".into();
                } else {
                    self.skin = "black".into();
                }
            }
            if let Some(hk) = self.hotkey.take() {
                if !hk.trim().is_empty() {
                    self.hotkey_toggle = hk;
                }
            }
        }
        if self.version < 3 {
            // во второй версии режимы и задания были спрятаны
            self.modes = true;
        }
        if self.version < 4 && !self.hud {
            self.levels = "windows".into();
        }
        self.version = SETTINGS_VERSION;
        self.sanitize();
    }

    pub fn sanitize(&mut self) {
        if !matches!(self.language.as_str(), "ru" | "en") {
            self.language = "ru".into();
        }
        if !matches!(self.levels.as_str(), "maestro" | "windows") {
            self.levels = "maestro".into();
        }
        // Only "black" and "cover" skins are allowed; glass was removed by design.
        if !matches!(self.skin.as_str(), "black" | "cover") {
            self.skin = "black".into();
        }
        if !matches!(self.screen.as_str(), "main" | "cursor") {
            self.screen = "main".into();
        }
        if !matches!(self.reduced_motion.as_str(), "system" | "on" | "off") {
            self.reduced_motion = "system".into();
        }
        self.quiet_from = sanitize_hhmm(&self.quiet_from);
        self.quiet_to = sanitize_hhmm(&self.quiet_to);
        self.hotkey_toggle = self.hotkey_toggle.trim().to_string();
        self.hotkey_allow = self.hotkey_allow.trim().to_string();
        self.hotkey_deny = self.hotkey_deny.trim().to_string();
    }

    /// Update a single setting by contract camelCase key. Returns `Ok(())` or human-readable error.
    pub fn set_key(&mut self, key: &str, value: Value) -> Result<(), String> {
        self.set_key_lang(key, value, "ru")
    }

    pub fn set_key_lang(&mut self, key: &str, value: Value, lang: &str) -> Result<(), String> {
        let mut obj = serde_json::to_value(&*self).map_err(|e| e.to_string())?;
        let map = obj.as_object_mut().ok_or("internal settings error")?;
        if !map.contains_key(key) {
            return Err(format!("{}: {key}", crate::tr(lang, "Неизвестная настройка", "Unknown setting")));
        }
        if key == "version" {
            return Err(crate::tr(lang, "Версию настроек менять нельзя", "The settings version cannot be changed").into());
        }
        map.insert(key.to_string(), value);
        let mut next: Settings = serde_json::from_value(obj)
            .map_err(|e| format!("{} {key}: {e}", crate::tr(lang, "Некорректное значение для", "Invalid value for")))?;
        next.version = SETTINGS_VERSION;
        next.sanitize();
        *self = next;
        Ok(())
    }

    pub fn load_from(dir: &Path) -> Self {
        let path = dir.join(SETTINGS_FILE);
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self { language: system_language().into(), ..Self::default() };
        };
        let cleaned = raw.trim_start_matches('\u{feff}');
        match serde_json::from_str::<Settings>(cleaned) {
            Ok(mut s) => {
                // в старом файле версии нет: без этого он принял бы нынешнюю и перенос не сработал бы
                if serde_json::from_str::<Value>(cleaned).is_ok_and(|v| v.get("version").is_none()) {
                    s.version = 0;
                }
                s.migrate_and_sanitize();
                s
            }
            Err(e) => {
                crate::log::log(&format!("settings.json corrupt: {e}; backing up"));
                let _ = fs::copy(&path, dir.join(format!("{SETTINGS_FILE}.broken")));
                Self::default()
            }
        }
    }

    pub fn save_to(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!("{SETTINGS_FILE}.tmp"));
        let target = dir.join(SETTINGS_FILE);
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&tmp, &data).map_err(|e| e.to_string())?;
        // Atomic replace on Unix; on Windows remove target only if rename fails.
        if fs::rename(&tmp, &target).is_err() {
            let _ = fs::remove_file(&target);
            fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn to_contract_value(&self) -> Value {
        let mut v = serde_json::to_value(self).unwrap_or_else(|_| Value::Object(Default::default()));
        if let Some(m) = v.as_object_mut() {
            m.remove("version");
        }
        v
    }
}

fn sanitize_hhmm(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        return String::new();
    }
    let Some((h, m)) = t.split_once(':') else {
        return String::new();
    };
    let (Ok(hh), Ok(mm)) = (h.parse::<u8>(), m.parse::<u8>()) else {
        return String::new();
    };
    if hh < 24 && mm < 60 {
        format!("{hh:02}:{mm:02}")
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_dir(name: &str) -> std::path::PathBuf {
        let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("maestro_settings_{name}_{n}"));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn corrupt_file_backs_up_and_returns_defaults() {
        let d = tmp_dir("corrupt");
        let p = d.join(SETTINGS_FILE);
        fs::write(&p, "{not valid json!!!").unwrap();
        let s = Settings::load_from(&d);
        assert_eq!(s, Settings::default());
        assert!(d.join("settings.json.broken").is_file());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn migrates_old_version_and_strips_glass_skin() {
        let d = tmp_dir("migrate");
        fs::write(
            d.join(SETTINGS_FILE),
            r#"{"theme":"cover","hotkey":"Ctrl+Shift+M","language":"en","skin":"glass"}"#,
        )
        .unwrap();
        let s = Settings::load_from(&d);
        assert_eq!(s.version, SETTINGS_VERSION);
        assert_eq!(s.skin, "cover");
        assert_eq!(s.hotkey_toggle, "Ctrl+Shift+M");
        assert_eq!(s.language, "en");

        // Unknown/glass skin falls back to black
        let mut s2 = s.clone();
        s2.set_key("skin", Value::String("glass".into())).unwrap();
        assert_eq!(s2.skin, "black");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn atomic_save_and_reload() {
        let d = tmp_dir("atomic");
        let mut s = Settings::default();
        s.set_key("skin", Value::String("cover".into())).unwrap();
        s.set_key("quietFrom", Value::String("23:30".into())).unwrap();
        s.set_key("quietTo", Value::String("08:00".into())).unwrap();
        s.save_to(&d).unwrap();
        assert!(!d.join("settings.json.tmp").exists());
        let loaded = Settings::load_from(&d);
        assert_eq!(loaded, s);
        let contract = loaded.to_contract_value();
        assert!(contract.get("version").is_none());
        assert_eq!(contract.get("skin").and_then(|v| v.as_str()), Some("cover"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn rejects_unknown_key_and_bad_type() {
        let mut s = Settings::default();
        assert!(s.set_key("doesNotExist", Value::Bool(true)).is_err());
        assert!(s.set_key("music", Value::String("yes".into())).is_err());
    }

    #[test]
    fn hide_in_front_defaults_on_and_can_be_toggled() {
        let d = tmp_dir("front");
        fs::write(d.join(SETTINGS_FILE), r#"{"language":"en","version":3}"#).unwrap();
        let mut s = Settings::load_from(&d);
        assert!(s.hide_in_front);
        s.set_key("hideInFront", Value::Bool(false)).unwrap();
        assert!(!s.hide_in_front);
        let _ = fs::remove_dir_all(&d);
    }
}

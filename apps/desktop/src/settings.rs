//! Settings (JSON in the OS config directory) and paths.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: String,
    pub hotkey: String,
    pub sounds: bool,
    pub space_after: bool,
    pub autostart: bool,
    /// Punctuation mask (bits of `PunctOptions`, 63 = as recognised).
    pub punct_bits: u32,
    /// "Language of the file": "auto" or a model language code.
    pub file_lang: String,
    /// Transcript format: txt, md, srt, vtt, json.
    pub file_format: String,
    pub file_timestamps: bool,
    /// Interface language: "auto", "ru" or "en".
    pub ui_lang: String,
    /// Check for updates (at start and after dictation, at most once in 24 h).
    pub auto_update: bool,
    /// Unix time of the last finished check (seconds).
    pub last_update_check: u64,
    /// Version the user chose to skip.
    pub skip_version: String,
}

impl Default for Settings {
    fn default() -> Self {
        let lang = if crate::i18n::is_ru() { "ru" } else { "en" };
        Settings { lang: lang.into(), hotkey: "F6".into(), sounds: true, space_after: true, autostart: false,
                   punct_bits: 63, file_lang: "auto".into(), file_format: "txt".into(), file_timestamps: false, ui_lang: "auto".into(),
                   auto_update: true, last_update_check: 0, skip_version: String::new() }
    }
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("Dictator")
}
pub fn data_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("Dictator")
}
pub fn log_path() -> PathBuf { data_dir().join("dictator.log") }
pub fn models_dir() -> PathBuf {
    std::env::var_os("DICTATOR_MODELS").map(PathBuf::from).unwrap_or_else(|| data_dir().join("models"))
}
/// Directories with models shipped inside the package (checked after the user directory).
pub fn bundled_model_dirs() -> Vec<PathBuf> {
    let mut v = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            v.push(d.join("models"));
            v.push(d.join("../share/dictator/models"));
        }
    }
    v.push(PathBuf::from("/usr/share/dictator/models"));
    v
}

impl Settings {
    fn path() -> PathBuf { config_dir().join("settings.json") }
    pub fn load() -> Settings {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let p = Self::path();
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, s).is_ok() { let _ = std::fs::rename(tmp, p); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_files_keep_working() {
        let s: Settings = serde_json::from_str(r#"{"lang":"en","hotkey":"F6","sounds":false,"space_after":true,"autostart":false}"#).unwrap();
        assert_eq!(s.lang, "en");
        assert!(!s.sounds);
        assert_eq!((s.punct_bits, s.file_lang.as_str(), s.file_format.as_str()), (63, "auto", "txt"));
        assert!(s.auto_update && s.skip_version.is_empty());
    }
}

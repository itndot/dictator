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
}

impl Default for Settings {
    fn default() -> Self {
        let lang = if crate::i18n::is_ru() { "ru" } else { "en" };
        Settings { lang: lang.into(), hotkey: "F6".into(), sounds: true, space_after: true, autostart: false }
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

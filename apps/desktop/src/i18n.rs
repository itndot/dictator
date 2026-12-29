//! UI strings, Russian and English. The language follows the system locale.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static RU: AtomicBool = AtomicBool::new(false);

pub fn init(forced: Option<&str>) {
    let loc = forced.map(str::to_string).or_else(sys_locale::get_locale).unwrap_or_default().to_lowercase();
    RU.store(loc.starts_with("ru") || loc.starts_with("uk") || loc.starts_with("be"), Relaxed);
}

pub fn is_ru() -> bool { RU.load(Relaxed) }

/// (key, ru, en)
static S: &[(&str, &str, &str)] = &[
    ("processing", "Разбираю…", "Transcribing…"),
    ("success", "Вставлено", "Inserted"),
    ("focusChanged", "Фокус сменился — скопировано", "Focus changed — copied"),
    ("copiedOnly", "Скопировано — вставь Ctrl+V", "Copied — press Ctrl+V"),
    ("errMic", "Нет доступа к микрофону", "No microphone access"),
    ("errAccess", "Не удалось вставить текст", "Could not insert text"),
    ("errNoSpeech", "Речь не распознана", "No speech recognised"),
    ("errGeneric", "Не вышло. Попробуй ещё раз", "Failed. Try again"),
    ("loading", "Готовлю модель…", "Preparing the model…"),
    ("downloading", "Скачиваю модель…", "Downloading the model…"),
    ("downloadFailed", "Не удалось скачать модель — язык не изменён", "Model download failed — language unchanged"),
    ("cancelled", "Отменено", "Cancelled"),
    ("secureField", "Скопировано", "Copied"),
    ("menuStart", "Начать диктовку", "Start dictation"),
    ("menuStop", "Остановить и вставить", "Stop and insert"),
    ("menuBusy", "Обработка…", "Working…"),
    ("menuLoading", "Готовлю модель…", "Preparing the model…"),
    ("menuLanguage", "Язык", "Language"),
    ("menuOtherLanguages", "Другие языки", "Other languages"),
    ("menuRecents", "Последние", "Recent"),
    ("menuEmpty", "История пуста", "History is empty"),
    ("menuClear", "Очистить историю", "Clear history"),
    ("menuSpace", "Пробел после текста", "Space after text"),
    ("menuSounds", "Звуки", "Sounds"),
    ("menuLogin", "Запускать при входе", "Start at login"),
    ("menuAssignKey", "Назначить клавишу…", "Assign key…"),
    ("menuShowLog", "Показать лог", "Show log"),
    ("menuAbout", "О Dictator", "About Dictator"),
    ("menuQuit", "Выйти из Dictator", "Quit Dictator"),
    ("regionEurope", "Европа", "Europe"),
    ("regionAsia", "Азия", "Asia"),
    ("regionMEA", "Ближний Восток и Африка", "Middle East & Africa"),
    ("regionAmericas", "Америка и Океания", "Americas & Oceania"),
    ("menuMode", "Режим: ", "Mode: "),
    ("modeFull", "вставка в активное окно", "paste into the active window"),
    ("modeCopyOnly", "только копирование в буфер", "copy to clipboard only"),
    ("modeWayland", "Wayland: хоткей через портал, вставка через wtype/ydotool", "Wayland: hotkey via portal, paste via wtype/ydotool"),
    ("learnPrompt", "Нажми клавишу для диктовки · Esc — отмена", "Press the dictation key · Esc to cancel"),
    ("learnDone", "Клавиша назначена", "Key assigned"),
    ("learnReject", "Эта клавиша печатает текст — добавь Ctrl, Alt или Win или выбери другую", "This key types text — add Ctrl, Alt or Win, or pick another"),
    ("learnFail", "Эту клавишу не удалось занять — выбери другую", "Could not grab this key — pick another"),
    ("aboutText", "Dictator by it&. — локальная диктовка. Аудио и текст не покидают компьютер.", "Dictator by it&. — local dictation. Audio and text never leave this computer."),
    ("keyPortal", "Клавиша: задаётся системой (портал Wayland)", "Key: managed by the system (Wayland portal)"),
    ("toggleHint", "Wayland: привяжи в системных настройках комбинацию к команде «dictator --toggle»", "Wayland: bind a shortcut to the command “dictator --toggle” in system settings"),
];

pub fn t(key: &str) -> &'static str {
    let ru = is_ru();
    S.iter().find(|s| s.0 == key).map(|s| if ru { s.1 } else { s.2 }).unwrap_or("?")
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_keys_filled() {
        for (k, ru, en) in super::S { assert!(!ru.is_empty() && !en.is_empty(), "{k}"); }
    }
}

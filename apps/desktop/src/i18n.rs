//! UI strings, Russian and English. The language follows the system locale.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static RU: AtomicBool = AtomicBool::new(false);

/// `forced`: "ru" / "en" (from the settings) or None to follow the system locale.
pub fn init(forced: Option<&str>) {
    let loc = forced.map(str::to_string).or_else(sys_locale::get_locale).unwrap_or_default().to_lowercase();
    RU.store(loc.starts_with("ru") || loc.starts_with("uk") || loc.starts_with("be"), Relaxed);
}

/// Applies the "Interface language" setting: "auto", "ru" or "en".
pub fn apply_setting(v: &str) {
    init(if v == "ru" || v == "en" { Some(v) } else { None });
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
    ("menuCancelFile", "Отменить расшифровку", "Cancel transcription"),
    ("menuLastResult", "Показать последний результат", "Show last result"),
    ("menuFileLang", "Язык файла", "File language"),
    ("menuFileFormat", "Формат расшифровки", "Transcript format"),
    ("menuAutoCheck", "Проверять обновления автоматически", "Check for updates automatically"),
    ("fileReading", "Читаю файл…", "Reading the file…"),
    ("fileDoneTitle", "Расшифровка готова", "Transcription done"),
    ("fileLangChosen", "Язык файла: {lang}", "File language: {lang}"),
    ("fileLangDetected", "Язык файла: {lang} (определён автоматически)", "File language: {lang} (detected automatically)"),
    ("fileLangFallback", "Язык файла: {lang} — язык диктовки, определить не удалось", "File language: {lang} — your dictation language, couldn't detect"),
    ("fileNoDialog", "Не удалось открыть окно выбора файла. Можно так: dictator --transcribe <файл>", "Couldn't open the file dialog. You can run: dictator --transcribe <file>"),
    ("fileBadPath", "Не удалось открыть файл", "Couldn't open the file"),
    ("updAvailable", "Доступна версия {v}", "Version {v} is available"),
    ("updInstallRestart", "Установить и перезапустить", "Install and restart"),
    ("updInstall", "Установить обновление", "Install the update"),
    ("updDownloadDeb", "Скачать обновление (.deb)", "Download the update (.deb)"),
    ("updWhatsNew", "Что нового", "What's new"),
    ("updSkip", "Пропустить эту версию", "Skip this version"),
    ("updLater", "Позже", "Later"),
    ("updChecking", "Проверяю обновления…", "Checking for updates…"),
    ("updUpToDate", "Установлена последняя версия", "You have the latest version"),
    ("updCheckFailed", "Не удалось проверить обновления", "Couldn't check for updates"),
    ("updDownloading", "Скачиваю обновление…", "Downloading the update…"),
    ("updBadSignature", "Обновление не прошло проверку подписи — не установлено", "The update failed the signature check — not installed"),
    ("updFailed", "Не удалось скачать обновление", "Couldn't download the update"),
    ("updNoWrite", "Нет прав заменить файл — открываю страницу релиза", "No permission to replace the file — opening the release page"),
    ("updRestart", "Перезапустить и завершить обновление", "Restart to finish the update"),
    ("updDebReady", "Скачано — открыть установщик", "Downloaded — open the installer"),
    ("updDebBody", "Файл сохранён: {path}", "Saved to: {path}"),
    ("updManualOnly", "Эта копия обновляется вручную — открываю страницу релиза", "This copy is updated by hand — opening the release page"),
    ("reportDone", "Отчёт сохранён: {path}", "Report saved: {path}"),
    ("toggleHint", "Wayland: привяжи в системных настройках комбинацию к команде «dictator --toggle»", "Wayland: bind a shortcut to the command “dictator --toggle” in system settings"),
];

/// Own strings first, then the shared ones from design/tokens.json.
pub fn t(key: &str) -> &'static str {
    let ru = is_ru();
    S.iter().find(|s| s.0 == key).map(|s| if ru { s.1 } else { s.2 })
        .or_else(|| crate::tokens::string(if ru { "ru" } else { "en" }, key))
        .unwrap_or("?")
}

/// `{name}` placeholders.
pub fn fmt(key: &str, args: &[(&str, &str)]) -> String {
    let mut s = t(key).to_string();
    for (k, v) in args { s = s.replace(&format!("{{{k}}}"), v); }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_keys_filled() {
        for (k, ru, en) in super::S { assert!(!ru.is_empty() && !en.is_empty(), "{k}"); }
    }

    #[test]
    fn shared_strings_resolve_in_both_languages() {
        for k in ["menuTranscribe", "menuPunct", "punctAsIs", "punctNoFinal", "punctNone", "punctCustom", "punctFinal", "punctInner", "punctCommas", "punctQE", "punctDash", "punctCapital",
                  "tfFmtTxt", "tfFmtMd", "tfFmtSrt", "tfFmtVtt", "tfFmtJson", "tfTimestamps", "tfLangAuto", "tfDetecting", "tfLoadingModel", "tfProgress", "tfDone", "tfEmpty", "tfCancelled",
                  "tfErrNoAudio", "tfErrUnreadable", "tfErrNoModel", "tfErrFailed", "tfErrSave", "tfBusyDictation", "tfBusyAlready", "tfBusyRecording", "menuSettings", "menuUpdates",
                  "menuUILanguage", "uiAuto", "uiRu", "uiEn", "menuReport", "reportFailed"] {
            for ru in [false, true] {
                super::RU.store(ru, std::sync::atomic::Ordering::Relaxed);
                assert!(super::t(k) != "?" && !super::t(k).is_empty(), "{k} ru={ru}");
            }
        }
        super::RU.store(false, std::sync::atomic::Ordering::Relaxed);
    }

    #[test]
    fn placeholders_are_replaced() {
        super::RU.store(false, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(super::fmt("updAvailable", &[("v", "1.2.3")]), "Version 1.2.3 is available");
    }
}

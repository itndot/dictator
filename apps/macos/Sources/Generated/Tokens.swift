// СГЕНЕРИРОВАНО scripts/gen-tokens.py из design/tokens.json — не править руками.
import Foundation

enum T {
    enum Overlay {
        static let height: Double = 48.0
        static let widthListening: Double = 184.0
        static let widthMin: Double = 120.0
        static let widthMax: Double = 340.0
        static let bottomInset: Double = 16.0
        static let radius: Double = 16.0
        static let padding: Double = 16.0
        static let fill = "#121318D9"
        static let border = "#FFFFFF1F"
        static let shadow = "#00000059"
        static let shadowBlur: Double = 24.0
        static let shadowY: Double = -4.0
        static let text = "#F7F7F8F2"
        static let fontSize: Double = 13.0
        static let iconSize: Double = 14.0
        static let iconGap: Double = 8.0
        static let recordDot: Double = 6.0
        static let recordDotPulseMs: Double = 1400.0
    }
    enum Accent {
        static let record = "#FF5A47"
        static let success = "#67D391"
        static let warning = "#F4B860"
        static let info = "#72A7FF"
        static let error = "#FF665C"
        static let muted = "#A8ABB4"
    }
    enum Wave {
        static let bars: Double = 17.0
        static let barWidth: Double = 3.0
        static let gap: Double = 4.0
        static let minHeight: Double = 4.0
        static let maxHeight: Double = 26.0
        static let radius: Double = 1.5
        static let gradientBottom = "#FF6B52"
        static let gradientTop = "#FFB06A"
        static let dbFloor: Double = 52.0
        static let dbRange: Double = 40.0
        static let gamma: Double = 0.65
        static let attackMs: Double = 45.0
        static let releaseMs: Double = 220.0
        static let delayPerBarMs: Double = 7.0
        static let fps: Double = 60.0
        static let idleBreathMs: Double = 1800.0
        static let idleMinHeight: Double = 4.0
        static let idleMaxHeight: Double = 7.0
        static let idleOpacityMin: Double = 0.55
        static let idleOpacityMax: Double = 0.8
    }
    enum Motion {
        static let enterMs: Double = 160.0
        static let enterCurve: [Double] = [0.2, 0.8, 0.2, 1.0]
        static let enterRise: Double = 8.0
        static let resizeMs: Double = 180.0
        static let resizeCurve: [Double] = [0.25, 0.85, 0.25, 1.0]
        static let exitMs: Double = 120.0
        static let exitCurve: [Double] = [0.4, 0.0, 1.0, 1.0]
        static let exitDrop: Double = 6.0
        static let processingBarMs: Double = 140.0
    }
    enum Hold {
        static let successMs: Double = 650.0
        static let focusMs: Double = 1800.0
        static let errorMs: Double = 2200.0
        static let cancelMs: Double = 500.0
        static let loadingMs: Double = 1500.0
    }
    enum Limits {
        static let maxRecordingSeconds: Double = 900.0
        static let minRecordingMs: Double = 300.0
        static let unloadAfterIdleSeconds: Double = 600.0
        static let unloadMaxColdLoadSeconds: Double = 0.3
        static let startSoundDelayMs: Double = 90.0
        static let pauseWaitSeconds: Double = 8.0
        static let restoreMs: Double = 700.0
        static let modifierWaitMs: Double = 500.0
        static let learnTimeoutSeconds: Double = 10.0
    }
    enum Strings {
        static var processing: String { Loc.pick(ru: "Разбираю…", en: "Processing…") }
        static var success: String { Loc.pick(ru: "Вставлено", en: "Inserted") }
        static var focusChanged: String { Loc.pick(ru: "Фокус сменился — скопировано", en: "Focus changed — copied") }
        static var errMic: String { Loc.pick(ru: "Нет доступа к микрофону", en: "No microphone access") }
        static var errAccess: String { Loc.pick(ru: "Нужен Универсальный доступ", en: "Accessibility access needed") }
        static var errNoSpeech: String { Loc.pick(ru: "Речь не распознана", en: "No speech recognized") }
        static var errGeneric: String { Loc.pick(ru: "Не вышло. Попробуй ещё раз", en: "Something went wrong. Try again") }
        static var loading: String { Loc.pick(ru: "Готовлю модель…", en: "Preparing the model…") }
        static var cancelled: String { Loc.pick(ru: "Отменено", en: "Cancelled") }
        static var menuStart: String { Loc.pick(ru: "Начать диктовку", en: "Start dictation") }
        static var menuStop: String { Loc.pick(ru: "Остановить и вставить", en: "Stop and insert") }
        static var menuBusy: String { Loc.pick(ru: "Обработка…", en: "Processing…") }
        static var menuLoading: String { Loc.pick(ru: "Готовлю модель…", en: "Preparing the model…") }
        static var menuLanguage: String { Loc.pick(ru: "Язык", en: "Language") }
        static var menuOtherLanguages: String { Loc.pick(ru: "Другие языки", en: "Other languages") }
        static var menuRecents: String { Loc.pick(ru: "Последние", en: "Recent") }
        static var menuEmpty: String { Loc.pick(ru: "История пуста", en: "History is empty") }
        static var menuClear: String { Loc.pick(ru: "Очистить историю", en: "Clear history") }
        static var menuCopied: String { Loc.pick(ru: "Скопировано", en: "Copied") }
        static var menuSpace: String { Loc.pick(ru: "Пробел после текста", en: "Space after text") }
        static var menuSounds: String { Loc.pick(ru: "Звуки", en: "Sounds") }
        static var menuLogin: String { Loc.pick(ru: "Запускать при входе", en: "Open at login") }
        static var menuPermissions: String { Loc.pick(ru: "Права доступа…", en: "Permissions…") }
        static var menuReport: String { Loc.pick(ru: "Собрать отчёт…", en: "Collect a report…") }
        static var menuShowLog: String { Loc.pick(ru: "Показать лог в Finder", en: "Show log in Finder") }
        static var menuAbout: String { Loc.pick(ru: "О Dictator", en: "About Dictator") }
        static var aboutBrand: String { Loc.pick(ru: "Dictator by it&.", en: "Dictator by it&.") }
        static var menuQuit: String { Loc.pick(ru: "Выйти из Dictator", en: "Quit Dictator") }
        static var regionEurope: String { Loc.pick(ru: "Европа", en: "Europe") }
        static var regionAsia: String { Loc.pick(ru: "Азия", en: "Asia") }
        static var regionMEA: String { Loc.pick(ru: "Ближний Восток и Африка", en: "Middle East & Africa") }
        static var regionAmericas: String { Loc.pick(ru: "Америка и Океания", en: "Americas & Oceania") }
        static var onbTitle: String { Loc.pick(ru: "Два разрешения — и можно диктовать", en: "Two permissions and you can dictate") }
        static var onbSubtitle: String { Loc.pick(ru: "Dictator работает локально. Аудио и текст не покидают этот Mac.", en: "Dictator runs locally. Audio and text never leave this Mac.") }
        static var onbMicTitle: String { Loc.pick(ru: "Микрофон", en: "Microphone") }
        static var onbMicText: String { Loc.pick(ru: "Чтобы слышать твою речь.", en: "To hear your speech.") }
        static var onbAxTitle: String { Loc.pick(ru: "Универсальный доступ", en: "Accessibility") }
        static var onbAxText: String { Loc.pick(ru: "Чтобы ловить F6 и вставлять текст в активное поле.", en: "To catch the hotkey and insert text into the active field.") }
        static var onbAllow: String { Loc.pick(ru: "Разрешить…", en: "Allow…") }
        static var onbDone: String { Loc.pick(ru: "Готово", en: "Done") }
        static var onbReadyTitle: String { Loc.pick(ru: "Всё готово", en: "All set") }
        static var onbReadyText: String { Loc.pick(ru: "Нажми клавишу, которой будешь диктовать, затем говори и нажми её ещё раз.", en: "Press the key you want to dictate with, speak, then press it again.") }
        static var onbStart: String { Loc.pick(ru: "Начать", en: "Start") }
        static var onbLogin: String { Loc.pick(ru: "Открыть Dictator при входе", en: "Open Dictator at login") }
        static var secureField: String { Loc.pick(ru: "Поле пароля — скопировано", en: "Password field — copied") }
        static var secureBlockedApp: String { Loc.pick(ru: "Клавиши заблокированы: защищённый ввод в программе «{app}»", en: "Keys are blocked: secure input in “{app}”") }
        static var secureBlockedOther: String { Loc.pick(ru: "Клавиши заблокированы: защищённый ввод в другой программе", en: "Keys are blocked: secure input in another app") }
        static var secureBlockedHint: String { Loc.pick(ru: "Закрой поле пароля или эту программу — клавиши вернутся сами", en: "Close the password field or that app — the keys will come back on their own") }
        static var learnRejectText: String { Loc.pick(ru: "Эта клавиша печатает текст — добавь ⌃, ⌥ или ⌘ или выбери другую", en: "This key types text — add ⌃, ⌥ or ⌘, or pick another one") }
        static var learnRareTitle: String { Loc.pick(ru: "Назначить эту клавишу?", en: "Assign this key?") }
        static var learnRareText: String { Loc.pick(ru: "Эта клавиша перестанет печатать свой символ (ё/`). Пока Dictator запущен, она будет только включать диктовку.", en: "This key will stop typing its character (ё/`). While Dictator is running, it will only toggle dictation.") }
        static var learnRareOK: String { Loc.pick(ru: "Назначить", en: "Assign") }
        static var learnCancel: String { Loc.pick(ru: "Отмена", en: "Cancel") }
        static var learnNeedAxTitle: String { Loc.pick(ru: "Нужен Универсальный доступ", en: "Accessibility access needed") }
        static var learnNeedAxText: String { Loc.pick(ru: "Без него Dictator не видит нажатия клавиш. Открой Системные настройки → Конфиденциальность и безопасность → Универсальный доступ и включи Dictator.", en: "Without it Dictator cannot see key presses. Open System Settings → Privacy & Security → Accessibility and turn Dictator on.") }
        static var learnNeedInputTitle: String { Loc.pick(ru: "Нужен Мониторинг ввода", en: "Input Monitoring needed") }
        static var learnNeedInputText: String { Loc.pick(ru: "Доступ выдан, но клавиатуру приложение всё равно не слышит. Включи Dictator в разделе «Мониторинг ввода», потом перезапусти Dictator.", en: "Access is granted, but the app still cannot hear the keyboard. Turn Dictator on in “Input Monitoring”, then restart Dictator.") }
        static var learnNeedRestartTitle: String { Loc.pick(ru: "Нужен перезапуск", en: "Restart needed") }
        static var learnNeedRestartText: String { Loc.pick(ru: "Доступ уже выдан, но Dictator запущен до этого и не подхватил его. Перезапусти приложение — кнопка ниже.", en: "Access is already granted, but Dictator was launched before that and has not picked it up. Restart the app with the button below.") }
        static var openAccessSettings: String { Loc.pick(ru: "Открыть Универсальный доступ", en: "Open Accessibility") }
        static var openInputSettings: String { Loc.pick(ru: "Открыть Мониторинг ввода", en: "Open Input Monitoring") }
        static var restartApp: String { Loc.pick(ru: "Перезапустить Dictator", en: "Restart Dictator") }
        static var reportDoneTitle: String { Loc.pick(ru: "Отчёт готов", en: "Report is ready") }
        static var reportDoneText: String { Loc.pick(ru: "Отправь этот файл разработчику. Он лежит на Рабочем столе и сейчас откроется в Finder. В нём только технические данные: без текста диктовки и без содержимого буфера обмена.", en: "Send this file to the developer. It is on your Desktop and will open in Finder now. It contains technical data only: no dictated text and no clipboard contents.") }
        static var reportFailed: String { Loc.pick(ru: "Не удалось собрать отчёт", en: "Could not collect the report") }
        static var menuAssignKey: String { Loc.pick(ru: "Назначить клавишу…", en: "Assign key…") }
        static var learnPrompt: String { Loc.pick(ru: "Нажми клавишу для диктовки · Esc — отмена", en: "Press the dictation key · Esc to cancel") }
        static var learnDone: String { Loc.pick(ru: "Клавиша назначена", en: "Key assigned") }
        static var learnFailTitle: String { Loc.pick(ru: "Не увидел нажатия", en: "No key press detected") }
        static var learnFailText: String { Loc.pick(ru: "Нажми клавишу ещё раз. Если это F5/F6 на MacBook, включи «Использовать клавиши F1, F2 как стандартные» в настройках клавиатуры, либо выбери другую клавишу или сочетание, например ⌥+`.\n\nТекущая клавиша осталась прежней: {key}.", en: "Press the key again. If it is F5/F6 on a MacBook, turn on “Use F1, F2, etc. keys as standard function keys” in Keyboard settings, or pick another key or a combination such as ⌥+`.\n\nThe current key is unchanged: {key}.") }
        static var learnOpenSettings: String { Loc.pick(ru: "Открыть настройки клавиатуры", en: "Open Keyboard settings") }
        static var onbKeyAssign: String { Loc.pick(ru: "Назначить клавишу…", en: "Assign key…") }
        static var downloading: String { Loc.pick(ru: "Скачиваю модель…", en: "Downloading the model…") }
        static var downloadFailed: String { Loc.pick(ru: "Не удалось скачать модель — язык не изменён", en: "Could not download the model — language unchanged") }
        static var menuUpdates: String { Loc.pick(ru: "Проверить обновления…", en: "Check for updates…") }
        static var menuAutoUpdate: String { Loc.pick(ru: "Обновляться автоматически", en: "Update automatically") }
        static var updatesNotConfigured: String { Loc.pick(ru: "Сервер обновлений не настроен", en: "Update server is not configured") }
        static var updatesNotConfiguredInfo: String { Loc.pick(ru: "Адрес сервера обновлений ещё не задан (apps/macos/update.conf).", en: "The update server address is not set yet (apps/macos/update.conf).") }
        static var menuUILanguage: String { Loc.pick(ru: "Язык интерфейса", en: "Interface language") }
        static var uiAuto: String { Loc.pick(ru: "Авто", en: "Auto") }
        static var uiRu: String { Loc.pick(ru: "Русский", en: "Русский") }
        static var uiEn: String { Loc.pick(ru: "English", en: "English") }
        static var menuSound: String { Loc.pick(ru: "Звук", en: "Sound") }
        static var soundDefault: String { Loc.pick(ru: "Стандартный", en: "Default") }
        static var soundWalkie: String { Loc.pick(ru: "Рация", en: "Walkie-talkie") }
        static var soundClick: String { Loc.pick(ru: "Щелчок", en: "Click") }
        static var soundGlass: String { Loc.pick(ru: "Стекло", en: "Glass") }
        static var soundOff: String { Loc.pick(ru: "Без звука", en: "Off") }
        static var menuRestartForLang: String { Loc.pick(ru: "Язык интерфейса изменён", en: "Interface language changed") }
        static var keyRightOpt: String { Loc.pick(ru: "правый ⌥", en: "right ⌥") }
        static var keyRightCmd: String { Loc.pick(ru: "правый ⌘", en: "right ⌘") }
        static var keyFmt: String { Loc.pick(ru: "клавиша {n}", en: "key {n}") }
        static var keySystemFmt: String { Loc.pick(ru: "Системная клавиша №{n}", en: "System key #{n}") }
        static var aboutBody: String { Loc.pick(ru: "Лицензия: GPL-3.0\nЛокальная диктовка: всё работает на этом Mac, без сети.\n\nБлагодарности:\n• tinyasr и модели TinyASR — Telegram (данные YODAS v3, CC BY 3.0)\n• Silero VAD — Silero Team (MIT)\n• Sparkle — Sparkle Project (MIT)\n\nИсходный код: https://github.com/itndot/dictator\nСайт команды: https://itndot.ru\nПодробнее — файл NOTICE в репозитории.", en: "License: GPL-3.0\nLocal dictation: everything runs on this Mac, no network.\n\nAcknowledgements:\n• tinyasr and TinyASR models — Telegram (YODAS v3 data, CC BY 3.0)\n• Silero VAD — Silero Team (MIT)\n• Sparkle — Sparkle Project (MIT)\n\nSource code: https://github.com/itndot/dictator\nTeam site: https://itndot.ru\nSee the NOTICE file in the repository for details.") }
        static var learnWaiting: String { Loc.pick(ru: "Жду нажатия…", en: "Waiting for a key press…") }
        static var menuPunct: String { Loc.pick(ru: "Знаки препинания", en: "Punctuation") }
        static var punctAsIs: String { Loc.pick(ru: "Как распознано", en: "As recognized") }
        static var punctNoFinal: String { Loc.pick(ru: "Без точки в конце", en: "No period at the end") }
        static var punctNone: String { Loc.pick(ru: "Без знаков", en: "No punctuation") }
        static var punctCustom: String { Loc.pick(ru: "Свой набор", en: "Custom") }
        static var punctFinal: String { Loc.pick(ru: "Точка в конце сообщения", en: "Period at the end of the message") }
        static var punctInner: String { Loc.pick(ru: "Точки между предложениями", en: "Periods between sentences") }
        static var punctCommas: String { Loc.pick(ru: "Запятые", en: "Commas") }
        static var punctQE: String { Loc.pick(ru: "Вопросительный и восклицательный", en: "Question and exclamation marks") }
        static var punctDash: String { Loc.pick(ru: "Тире и двоеточия", en: "Dashes and colons") }
        static var punctCapital: String { Loc.pick(ru: "Заглавная буква в начале", en: "Capital letter at the start") }
        static var menuTranscribe: String { Loc.pick(ru: "Расшифровать файл…", en: "Transcribe file…") }
        static var tfTitle: String { Loc.pick(ru: "Расшифровка файла", en: "Transcribe file") }
        static var tfPanelMessage: String { Loc.pick(ru: "Выбери аудио или видео для расшифровки", en: "Choose an audio or video file to transcribe") }
        static var tfLanguage: String { Loc.pick(ru: "Язык", en: "Language") }
        static var tfReading: String { Loc.pick(ru: "Читаю файл…", en: "Reading the file…") }
        static var tfLoadingModel: String { Loc.pick(ru: "Готовлю модель…", en: "Getting the model ready…") }
        static var tfProgress: String { Loc.pick(ru: "Расшифровываю…", en: "Transcribing…") }
        static var tfCancel: String { Loc.pick(ru: "Отмена", en: "Cancel") }
        static var tfCancelled: String { Loc.pick(ru: "Расшифровка отменена", en: "Transcription cancelled") }
        static var tfDone: String { Loc.pick(ru: "Готово", en: "Done") }
        static var tfEmpty: String { Loc.pick(ru: "В файле не нашлось речи", en: "No speech found in the file") }
        static var tfFormat: String { Loc.pick(ru: "Формат:", en: "Format:") }
        static var tfFmtTxt: String { Loc.pick(ru: "Текст (.txt)", en: "Plain text (.txt)") }
        static var tfFmtMd: String { Loc.pick(ru: "Markdown (.md)", en: "Markdown (.md)") }
        static var tfFmtSrt: String { Loc.pick(ru: "Субтитры SRT (.srt)", en: "SRT subtitles (.srt)") }
        static var tfFmtVtt: String { Loc.pick(ru: "Субтитры WebVTT (.vtt)", en: "WebVTT subtitles (.vtt)") }
        static var tfFmtJson: String { Loc.pick(ru: "JSON (.json)", en: "JSON (.json)") }
        static var tfTimestamps: String { Loc.pick(ru: "С таймкодами", en: "With timestamps") }
        static var tfLangLabel: String { Loc.pick(ru: "Язык файла:", en: "File language:") }
        static var tfLangAuto: String { Loc.pick(ru: "Авто", en: "Auto") }
        static var tfLangAutoTip: String { Loc.pick(ru: "Авто выбирает среди языков, модели которых скачаны", en: "Auto picks among the languages whose models are downloaded") }
        static var tfDetecting: String { Loc.pick(ru: "Определяю язык…", en: "Detecting the language…") }
        static var tfLangDetected: String { Loc.pick(ru: "определён автоматически", en: "detected automatically") }
        static var tfLangFallback: String { Loc.pick(ru: "язык диктовки, определить не удалось", en: "dictation language, couldn't detect") }
        static var tfRedo: String { Loc.pick(ru: "Расшифровать заново", en: "Transcribe again") }
        static var tfCopy: String { Loc.pick(ru: "Скопировать", en: "Copy") }
        static var tfCopied: String { Loc.pick(ru: "Скопировано", en: "Copied") }
        static var tfSave: String { Loc.pick(ru: "Сохранить…", en: "Save…") }
        static var tfErrNoAudio: String { Loc.pick(ru: "В файле нет звуковой дорожки", en: "The file has no audio track") }
        static var tfErrUnreadable: String { Loc.pick(ru: "Не удалось прочитать файл: формат не поддерживается или файл повреждён", en: "Couldn't read the file: the format isn't supported or the file is damaged") }
        static var tfErrNoModel: String { Loc.pick(ru: "Нет модели для выбранного языка. Выбери язык в меню Dictator — модель докачается", en: "No model for the selected language. Pick the language in the Dictator menu and it will download") }
        static var tfErrFailed: String { Loc.pick(ru: "Не удалось расшифровать файл", en: "Couldn't transcribe the file") }
        static var tfErrSave: String { Loc.pick(ru: "Не удалось сохранить файл", en: "Couldn't save the file") }
        static var tfPaused: String { Loc.pick(ru: "Пауза: идёт диктовка", en: "Paused while you dictate") }
        static var tfMenuWorking: String { Loc.pick(ru: "Расшифровка файла", en: "Transcribing a file") }
        static var tfMenuPaused: String { Loc.pick(ru: "Расшифровка файла: пауза, идёт диктовка", en: "Transcribing a file: paused while you dictate") }
        static var tfBusyAlready: String { Loc.pick(ru: "Уже идёт расшифровка другого файла", en: "Another file is already being transcribed") }
        static var tfBusyRecording: String { Loc.pick(ru: "Сначала закончи диктовку — потом расшифровка файла", en: "Finish dictation first, then transcribe the file") }
        static var menuSettings: String { Loc.pick(ru: "Настройки", en: "Settings") }
        static var tfDropTitle: String { Loc.pick(ru: "Перетащите аудио или видео", en: "Drop an audio or video file") }
        static var tfDropHint: String { Loc.pick(ru: "wav, mp3, m4a, flac, mp4, mov и другие. Всё остаётся на этом Маке", en: "wav, mp3, m4a, flac, mp4, mov and more. Everything stays on this Mac") }
        static var tfChoose: String { Loc.pick(ru: "Выбрать файл…", en: "Choose file…") }
        static var tfRemaining: String { Loc.pick(ru: "осталось", en: "left") }
        static var tfNewTitle: String { Loc.pick(ru: "Начать новую расшифровку?", en: "Start a new transcription?") }
        static var tfNewBody: String { Loc.pick(ru: "Текущий результат не сохранён и пропадёт.", en: "The current result is not saved and will be lost.") }
        static var tfNewGo: String { Loc.pick(ru: "Начать новую", en: "Start new") }
        static var tfSegTxt: String { Loc.pick(ru: "Текст", en: "Text") }
        static var tfSegMd: String { Loc.pick(ru: "Markdown", en: "Markdown") }
        static var tfSegSrt: String { Loc.pick(ru: "SRT", en: "SRT") }
        static var tfSegVtt: String { Loc.pick(ru: "VTT", en: "VTT") }
        static var tfSegJson: String { Loc.pick(ru: "JSON", en: "JSON") }
        static var tfDropHere: String { Loc.pick(ru: "Отпустите, чтобы расшифровать", en: "Release to transcribe") }
    }
    enum Onboarding {
        static let width: Double = 560.0
        static let height: Double = 440.0
        static let radius: Double = 18.0
        static let margin: Double = 32.0
        static let cardWidth: Double = 496.0
        static let cardHeight: Double = 88.0
        static let cardRadius: Double = 12.0
        static let pollMs: Double = 500.0
    }
    enum Sounds {
        enum Start {
            static let from: Double = 520.0
            static let to: Double = 720.0
            static let ms: Double = 70.0
            static let db: Double = -20.0
        }
        enum Stop {
            static let from: Double = 680.0
            static let to: Double = 480.0
            static let ms: Double = 80.0
            static let db: Double = -20.0
        }
        enum Error {
            static let freq: Double = 220.0
            static let pulses: Double = 2.0
            static let ms: Double = 180.0
            static let db: Double = -17.0
        }
        static let fadeMs: Double = 5.0
    }
}

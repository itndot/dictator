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
        static let restoreMs: Double = 700.0
        static let modifierWaitMs: Double = 500.0
        static let learnTimeoutSeconds: Double = 10.0
    }
    enum Strings {
        static let processing = "Разбираю…"
        static let success = "Вставлено"
        static let focusChanged = "Фокус сменился — скопировано"
        static let errMic = "Нет доступа к микрофону"
        static let errAccess = "Нужен Универсальный доступ"
        static let errNoSpeech = "Речь не распознана"
        static let errGeneric = "Не вышло. Попробуй ещё раз"
        static let loading = "Готовлю модель…"
        static let cancelled = "Отменено"
        static let menuStart = "Начать диктовку"
        static let menuStop = "Остановить и вставить"
        static let menuBusy = "Обработка…"
        static let menuLoading = "Готовлю модель…"
        static let menuLanguage = "Язык"
        static let menuOtherLanguages = "Другие языки"
        static let menuRecents = "Последние"
        static let menuEmpty = "История пуста"
        static let menuClear = "Очистить историю"
        static let menuCopied = "Скопировано"
        static let menuSpace = "Пробел после текста"
        static let menuSounds = "Звуки"
        static let menuLogin = "Запускать при входе"
        static let menuPermissions = "Права доступа…"
        static let menuReport = "Собрать отчёт…"
        static let menuShowLog = "Показать лог в Finder"
        static let menuAbout = "О Dictator"
        static let aboutBrand = "Dictator by it&."
        static let menuQuit = "Выйти из Dictator"
        static let regionEurope = "Европа"
        static let regionAsia = "Азия"
        static let regionMEA = "Ближний Восток и Африка"
        static let regionAmericas = "Америка и Океания"
        static let onbTitle = "Два разрешения — и можно диктовать"
        static let onbSubtitle = "Dictator работает локально. Аудио и текст не покидают этот Mac."
        static let onbMicTitle = "Микрофон"
        static let onbMicText = "Чтобы слышать твою речь."
        static let onbAxTitle = "Универсальный доступ"
        static let onbAxText = "Чтобы ловить F6 и вставлять текст в активное поле."
        static let onbAllow = "Разрешить…"
        static let onbDone = "Готово"
        static let onbReadyTitle = "Всё готово"
        static let onbReadyText = "Нажми клавишу, которой будешь диктовать, затем говори и нажми её ещё раз."
        static let onbStart = "Начать"
        static let onbLogin = "Открыть Dictator при входе"
        static let secureField = "Поле пароля — скопировано"
        static let secureBlockedApp = "Клавиши заблокированы: защищённый ввод в программе «{app}»"
        static let secureBlockedOther = "Клавиши заблокированы: защищённый ввод в другой программе"
        static let secureBlockedHint = "Закрой поле пароля или эту программу — клавиши вернутся сами"
        static let learnRejectText = "Эта клавиша печатает текст — добавь ⌃, ⌥ или ⌘ или выбери другую"
        static let learnRareTitle = "Назначить эту клавишу?"
        static let learnRareText = "Эта клавиша перестанет печатать свой символ (ё/`). Пока Dictator запущен, она будет только включать диктовку."
        static let learnRareOK = "Назначить"
        static let learnCancel = "Отмена"
        static let learnNeedAxTitle = "Нужен Универсальный доступ"
        static let learnNeedAxText = "Без него Dictator не видит нажатия клавиш. Открой Системные настройки → Конфиденциальность и безопасность → Универсальный доступ и включи Dictator."
        static let learnNeedInputTitle = "Нужен Мониторинг ввода"
        static let learnNeedInputText = "Доступ выдан, но клавиатуру приложение всё равно не слышит. Включи Dictator в разделе «Мониторинг ввода», потом перезапусти Dictator."
        static let learnNeedRestartTitle = "Нужен перезапуск"
        static let learnNeedRestartText = "Доступ уже выдан, но Dictator запущен до этого и не подхватил его. Перезапусти приложение — кнопка ниже."
        static let openAccessSettings = "Открыть Универсальный доступ"
        static let openInputSettings = "Открыть Мониторинг ввода"
        static let restartApp = "Перезапустить Dictator"
        static let reportDoneTitle = "Отчёт готов"
        static let reportDoneText = "Отправь этот файл разработчику. Он лежит на Рабочем столе и сейчас откроется в Finder. В нём только технические данные: без текста диктовки и без содержимого буфера обмена."
        static let reportFailed = "Не удалось собрать отчёт"
        static let menuAssignKey = "Назначить клавишу…"
        static let learnPrompt = "Нажми клавишу для диктовки · Esc — отмена"
        static let learnDone = "Клавиша назначена"
        static let learnFailTitle = "Эта клавиша не перехватывается"
        static let learnFailText = "Эту клавишу система оставляет себе. Выбери другую или сочетание, например ⌥+`. Если это F5/F6 на MacBook: включи «Использовать клавиши F1, F2 как стандартные» в настройках клавиатуры."
        static let learnOpenSettings = "Открыть настройки клавиатуры"
        static let onbKeyAssign = "Назначить клавишу…"
        static let downloading = "Скачиваю модель…"
        static let downloadFailed = "Не удалось скачать модель — язык не изменён"
        static let menuUpdates = "Проверить обновления…"
        static let menuAutoUpdate = "Обновляться автоматически"
        static let updatesNotConfigured = "Сервер обновлений не настроен"
        static let updatesNotConfiguredInfo = "Адрес сервера обновлений ещё не задан (apps/macos/update.conf)."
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

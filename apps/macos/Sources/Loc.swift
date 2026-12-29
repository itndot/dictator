import Foundation

/// Язык интерфейса и выбор языка диктовки по умолчанию. Чистые функции — покрыты тестами.
enum UILang: String { case ru, en }

enum Loc {
    /// Языки, для которых интерфейс по умолчанию русский.
    static let russianFamily: Set<String> = ["ru", "uk", "be", "kk"]

    /// "ru-RU" / "zh-Hans-CN" / "pt_BR" → "ru" / "zh" / "pt".
    static func base(_ tag: String) -> String {
        String(tag.lowercased().split(whereSeparator: { $0 == "-" || $0 == "_" }).first ?? "")
    }

    /// Язык интерфейса по системным предпочтениям (решает первый язык списка).
    static func systemUILang(preferred: [String]) -> UILang {
        guard let first = preferred.first else { return .en }
        return russianFamily.contains(base(first)) ? .ru : .en
    }

    /// pref: "auto" | "ru" | "en".
    static func resolve(pref: String, preferred: [String]) -> UILang {
        if let l = UILang(rawValue: pref) { return l }
        return systemUILang(preferred: preferred)
    }

    /// Язык диктовки при первом запуске: первый из системных языков, для которого есть модель; иначе "en".
    static func defaultDictationCode(preferred: [String], supported: (String) -> Bool) -> String {
        for tag in preferred {
            let b = base(tag)
            if !b.isEmpty && supported(b) { return b }
        }
        return "en"
    }

    /// Что записать в настройки при запуске: nil — уже настроено. Прежние пользователи (есть следы использования) остаются на «ru».
    static func initialLanguage(existing: String?, hadPriorUse: Bool, preferred: [String], supported: (String) -> Bool) -> String? {
        if existing != nil { return nil }
        if hadPriorUse { return "ru" }
        return defaultDictationCode(preferred: preferred, supported: supported)
    }

    static var current: UILang = resolve(pref: Settings.uiLanguage, preferred: Locale.preferredLanguages)
    static func reload() { current = resolve(pref: Settings.uiLanguage, preferred: Locale.preferredLanguages) }
    static func pick(ru: String, en: String) -> String { current == .ru ? ru : en }
}

/// Бренд it&. — адрес и цвет знака (амперсанд всегда #547AFF). Адрес бренда — в одном месте.
enum Brand {
    static let url = "https://itndot.ru"
    static let blue = "#547AFF"
}

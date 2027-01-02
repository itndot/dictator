import Foundation

enum Settings {
    static let d = UserDefaults.standard
    static var language: String { get { d.string(forKey: "language") ?? "ru" } set { d.set(newValue, forKey: "language") } }
    static var trailingSpace: Bool { get { d.object(forKey: "trailingSpace") as? Bool ?? true } set { d.set(newValue, forKey: "trailingSpace") } }
    /// Язык интерфейса: "auto" | "ru" | "en".
    static var uiLanguage: String { get { d.string(forKey: "uiLanguage") ?? "auto" } set { d.set(newValue, forKey: "uiLanguage") } }
    /// Набор звуков: "default" | "walkie" | "click" | "glass" | "off". Старый флаг sounds=false → "off".
    static var soundSet: String {
        get { d.string(forKey: "soundSet") ?? ((d.object(forKey: "sounds") as? Bool ?? true) ? "default" : "off") }
        set { d.set(newValue, forKey: "soundSet") }
    }
    static var sounds: Bool { soundSet != "off" }
    /// Знаки препинания: маска PunctBit (63 — как распознано; у существующих пользователей поведение не меняется).
    static var punctBits: Int { get { (d.object(forKey: "punctBits") as? Int ?? punctAll) & punctAll } set { d.set(newValue & punctAll, forKey: "punctBits") } }
    /// Расшифровка файла: последний выбранный формат (TranscriptFormat.rawValue) и «с таймкодами» для markdown.
    static var fileFormat: Int { get { d.object(forKey: "fileFormat") as? Int ?? 0 } set { d.set(newValue, forKey: "fileFormat") } }
    static var fileTimestamps: Bool { get { d.object(forKey: "fileTimestamps") as? Bool ?? false } set { d.set(newValue, forKey: "fileTimestamps") } }
    static var hasPriorUse: Bool { ["hotkeyCode", "hotkeyMods", "auxKeyCode", "sounds", "trailingSpace", "loginConfigured"].contains { d.object(forKey: $0) != nil } }
    /// Основная клавиша: обычный keycode (97 = F6) + модификаторы (маска ⌃⌥⇧⌘), либо aux-код системной клавиши (NX_SYSDEFINED).
    static var hotkeyCode: Int { get { d.object(forKey: "hotkeyCode") as? Int ?? 97 } set { d.set(newValue, forKey: "hotkeyCode") } }
    static var hotkeyMods: Int { get { d.object(forKey: "hotkeyMods") as? Int ?? 0 } set { d.set(newValue, forKey: "hotkeyMods") } }
    static var auxKeyCode: Int { get { d.object(forKey: "auxKeyCode") as? Int ?? -1 } set { d.set(newValue, forKey: "auxKeyCode") } }
    static var modelsDir: URL {
        if let o = ProcessInfo.processInfo.environment["DICTATOR_MODELS_DIR"] { return URL(fileURLWithPath: o) }   // только для тестов
        return FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/Dictator/models")
    }
}

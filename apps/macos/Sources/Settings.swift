import Foundation

enum Settings {
    static let d = UserDefaults.standard
    static var language: String { get { d.string(forKey: "language") ?? "ru" } set { d.set(newValue, forKey: "language") } }
    static var trailingSpace: Bool { get { d.object(forKey: "trailingSpace") as? Bool ?? true } set { d.set(newValue, forKey: "trailingSpace") } }
    static var sounds: Bool { get { d.object(forKey: "sounds") as? Bool ?? true } set { d.set(newValue, forKey: "sounds") } }
    /// Основная клавиша: обычный keycode (97 = F6) + модификаторы (маска ⌃⌥⇧⌘), либо aux-код системной клавиши (NX_SYSDEFINED).
    static var hotkeyCode: Int { get { d.object(forKey: "hotkeyCode") as? Int ?? 97 } set { d.set(newValue, forKey: "hotkeyCode") } }
    static var hotkeyMods: Int { get { d.object(forKey: "hotkeyMods") as? Int ?? 0 } set { d.set(newValue, forKey: "hotkeyMods") } }
    static var auxKeyCode: Int { get { d.object(forKey: "auxKeyCode") as? Int ?? -1 } set { d.set(newValue, forKey: "auxKeyCode") } }
    static var modelsDir: URL {
        if let o = ProcessInfo.processInfo.environment["DICTATOR_MODELS_DIR"] { return URL(fileURLWithPath: o) }   // только для тестов
        return FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/Dictator/models")
    }
}

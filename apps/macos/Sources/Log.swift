import Foundation

/// Единый лог приложения: ~/Library/Logs/Dictator/dictator.log (+ dictator.log.1). Ротация по размеру, итого ≤ 2×limit (1 МБ при 512 КБ).
/// Запись только по событию (никаких таймеров), последовательная очередь. Никогда не пишем: распознанный текст, буфер обмена, коды буквенных/цифровых клавиш, имена окон.
final class AppLog: @unchecked Sendable {
    static let limitBytes = 512 * 1024
    static let shared = AppLog(dir: FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Logs/Dictator"), limit: limitBytes)

    let dir: URL, limit: Int
    var url: URL { dir.appendingPathComponent("dictator.log") }
    var oldURL: URL { dir.appendingPathComponent("dictator.log.1") }
    private let q = DispatchQueue(label: "dictator.log", qos: .utility)
    private var handle: FileHandle?
    private var size = 0
    private var _lastError: String?
    private let fmt: DateFormatter = { let f = DateFormatter(); f.locale = Locale(identifier: "en_US_POSIX"); f.dateFormat = "yyyy-MM-dd HH:mm:ss.SSS"; return f }()

    init(dir: URL, limit: Int) { self.dir = dir; self.limit = limit }

    static func i(_ m: String) { shared.write("I", m) }
    static func w(_ m: String) { shared.write("W", m) }
    static func e(_ m: String) { shared.write("E", m) }

    func write(_ level: String, _ msg: String) {
        let now = Date()
        q.async { [self] in
            let line = "\(fmt.string(from: now)) \(level) \(msg.replacingOccurrences(of: "\n", with: " "))\n"
            if level == "E" { _lastError = String(line.dropLast()) }
            guard let data = line.data(using: .utf8) else { return }
            if handle == nil { open() }
            if size + data.count > limit { rotate() }
            handle?.write(data); size += data.count
        }
    }

    /// Дождаться записи (для отчёта и тестов).
    func flush() { q.sync {} }
    var lastError: String? { q.sync { _lastError } }

    private func open() {
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        if !FileManager.default.fileExists(atPath: url.path) { FileManager.default.createFile(atPath: url.path, contents: nil) }
        handle = try? FileHandle(forWritingTo: url)
        size = Int((try? handle?.seekToEnd()) ?? 0)
    }
    private func rotate() {
        try? handle?.close(); handle = nil
        try? FileManager.default.removeItem(at: oldURL)
        try? FileManager.default.moveItem(at: url, to: oldURL)
        open()
    }
}

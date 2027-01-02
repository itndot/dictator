import Foundation

/// «Собрать отчёт»: zip на Рабочем столе (разовое создание по явной команде пользователя) с логами и summary.txt. Сеть не используется.
enum Report {
    static func hwModel() -> String {
        var size = 0; sysctlbyname("hw.model", nil, &size, nil, 0)
        var b = [CChar](repeating: 0, count: max(size, 1)); sysctlbyname("hw.model", &b, &size, nil, 0)
        return String(cString: b)
    }

    static func summary(permissions p: (ax: Bool, mic: Bool, listen: Bool, tap: Bool), secure: String?, loginStatus: String) -> String {
        let i = Bundle.main.infoDictionary ?? [:]
        let models = ((try? FileManager.default.contentsOfDirectory(atPath: Settings.modelsDir.path)) ?? []).filter { $0.hasSuffix(".tzf") }.sorted()
        let bundled = Bundle.main.resourceURL.flatMap { try? FileManager.default.contentsOfDirectory(atPath: $0.appendingPathComponent("models").path) }?.filter { $0.hasSuffix(".tzf") }.sorted() ?? []
        return """
        Dictator — report
        Date: \(Date())
        Version: \(i["CFBundleShortVersionString"] ?? "?") (build \(i["CFBundleVersion"] ?? "?")), \(Bundle.main.bundleIdentifier ?? "?")
        macOS: \(ProcessInfo.processInfo.operatingSystemVersionString)
        Mac: \(hwModel())
        System language: \(Locale.preferredLanguages.prefix(3).joined(separator: ", "))
        Permissions: Accessibility=\(p.ax), Microphone=\(p.mic), Input Monitoring=\(p.listen), event tap running=\(p.tap)
        Secure input: \(secure ?? "off")
        Hotkey: keycode=\(Settings.hotkeyCode), mods=0x\(String(Settings.hotkeyMods, radix: 16)), aux=\(Settings.auxKeyCode) (\(KeyNames.describeCurrent()))
        Dictation language: \(Settings.language)
        Login item: \(loginStatus)
        Models in Application Support: \(models.isEmpty ? "none" : models.joined(separator: ", "))
        Models in the bundle: \(bundled.isEmpty ? "none" : bundled.joined(separator: ", "))
        Last error: \(AppLog.shared.lastError ?? "none")

        This report contains no dictated text and no clipboard contents.
        """
    }

    static func build(permissions: (ax: Bool, mic: Bool, listen: Bool, tap: Bool), secure: String?, loginStatus: String) -> URL? {
        let fm = FileManager.default
        AppLog.shared.flush()
        let outDir: URL
        if let o = ProcessInfo.processInfo.environment["DICTATOR_REPORT_DIR"] { outDir = URL(fileURLWithPath: o) }
        else if let d = fm.urls(for: .desktopDirectory, in: .userDomainMask).first { outDir = d } else { return nil }
        let stage = fm.temporaryDirectory.appendingPathComponent("dictator-report-\(UUID().uuidString)")
        defer { try? fm.removeItem(at: stage) }
        do {
            try fm.createDirectory(at: stage, withIntermediateDirectories: true)
            try summary(permissions: permissions, secure: secure, loginStatus: loginStatus).write(to: stage.appendingPathComponent("summary.txt"), atomically: true, encoding: .utf8)
            for (src, name) in [(AppLog.shared.url, "dictator.log"), (AppLog.shared.oldURL, "dictator.log.1")] where fm.fileExists(atPath: src.path) {
                try fm.copyItem(at: src, to: stage.appendingPathComponent(name))
            }
        } catch { AppLog.e("report: preparation failed: \(error.localizedDescription)"); return nil }
        let df = DateFormatter(); df.dateFormat = "yyyy-MM-dd"
        var zip = outDir.appendingPathComponent("Dictator-report-\(df.string(from: Date())).zip")
        if fm.fileExists(atPath: zip.path) { df.dateFormat = "yyyy-MM-dd-HHmmss"; zip = outDir.appendingPathComponent("Dictator-report-\(df.string(from: Date())).zip") }
        let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/zip")
        p.arguments = ["-q", "-j", zip.path] + ((try? fm.contentsOfDirectory(atPath: stage.path)) ?? []).map { stage.appendingPathComponent($0).path }
        do { try p.run(); p.waitUntilExit() } catch { AppLog.e("report: zip failed to start: \(error.localizedDescription)"); return nil }
        guard p.terminationStatus == 0 else { AppLog.e("report: zip exited with code \(p.terminationStatus)"); return nil }
        return zip
    }
}

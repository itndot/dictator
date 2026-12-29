import Foundation
import CryptoKit

/// Докачка моделей по требованию (без фоновых проверок): URLSession живёт только на время загрузки.
/// Источник — тот же репозиторий tinyasr, что в fetch-models.sh, закреплённый на коммите; проверка размера и git-blob sha1; атомарный rename.
final class ModelDownloader: NSObject, URLSessionDownloadDelegate {
    struct Entry: Decodable { let size: Int64; let sha: String }
    struct Manifest: Decodable { let base: String; let files: [String: Entry] }
    struct DLError: Error { let msg: String }

    private var session: URLSession?
    private var onProgress: ((Double) -> Void)?
    private var completion: ((Result<Void, DLError>) -> Void)?
    private var file = ""
    private var entry: Entry?
    private var destination: URL!

    static var manifest: Manifest? {
        guard let u = Bundle.main.url(forResource: "models-manifest", withExtension: "json"), let d = try? Data(contentsOf: u) else { return nil }
        return try? JSONDecoder().decode(Manifest.self, from: d)
    }

    /// Скачанная ранее модель не совпадает с манифестом этой версии приложения (проверка — только при выборе языка).
    static func isStale(file: String) -> Bool {
        guard let e = manifest?.files[file + ".gz"] else { return false }
        let meta = try? String(contentsOf: Settings.modelsDir.appendingPathComponent(file + ".meta"), encoding: .utf8)
        return modelIsStale(meta: meta, expectedSize: e.size, expectedSha: e.sha)
    }

    /// file — имя .tzf (например "de.tzf"); результат кладётся в Settings.modelsDir.
    func download(file: String, progress: @escaping (Double) -> Void, completion: @escaping (Result<Void, DLError>) -> Void) {
        guard let m = Self.manifest, let e = m.files[file + ".gz"], let url = URL(string: m.base + file + ".gz") else {
            completion(.failure(DLError(msg: "нет в манифесте"))); return
        }
        self.file = file; entry = e; onProgress = progress; self.completion = completion
        destination = Settings.modelsDir.appendingPathComponent(file)
        try? FileManager.default.createDirectory(at: Settings.modelsDir, withIntermediateDirectories: true)
        let cfg = URLSessionConfiguration.ephemeral
        cfg.timeoutIntervalForRequest = 30; cfg.waitsForConnectivity = false
        session = URLSession(configuration: cfg, delegate: self, delegateQueue: .main)
        session?.downloadTask(with: url).resume()
    }

    func urlSession(_ s: URLSession, downloadTask: URLSessionDownloadTask, didWriteData b: Int64, totalBytesWritten w: Int64, totalBytesExpectedToWrite t: Int64) {
        let total = t > 0 ? t : (entry?.size ?? 0)
        if total > 0 { onProgress?(min(1, Double(w) / Double(total))) }
    }

    func urlSession(_ s: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo tmp: URL) {
        // tmp удалится после возврата — переносим сразу
        let keep = FileManager.default.temporaryDirectory.appendingPathComponent("dictator-\(UUID().uuidString).gz")
        do { try FileManager.default.moveItem(at: tmp, to: keep) } catch { finish(.failure(DLError(msg: "диск: \(error.localizedDescription)"))); return }
        guard let e = entry else { return }
        if let code = (downloadTask.response as? HTTPURLResponse)?.statusCode, code != 200 { try? FileManager.default.removeItem(at: keep); finish(.failure(DLError(msg: "HTTP \(code)"))); return }
        let dest = destination!
        DispatchQueue.global(qos: .utility).async {
            let r = Self.verifyAndInstall(gz: keep, expected: e, dest: dest)
            try? FileManager.default.removeItem(at: keep)
            DispatchQueue.main.async { self.finish(r) }
        }
    }

    func urlSession(_ s: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        if let error { finish(.failure(DLError(msg: error.localizedDescription))) }
    }

    private func finish(_ r: Result<Void, DLError>) {
        guard let c = completion else { return }
        completion = nil; onProgress = nil
        session?.finishTasksAndInvalidate(); session = nil
        c(r)
    }

    /// Проверка размера и git-blob sha1 (sha1("blob <size>\0" + содержимое)), распаковка во временный файл, атомарный rename.
    static func verifyAndInstall(gz: URL, expected e: Entry, dest: URL) -> Result<Void, DLError> {
        let size = ((try? FileManager.default.attributesOfItem(atPath: gz.path)[.size]) as? NSNumber)?.int64Value ?? -1
        guard size == e.size else { return .failure(DLError(msg: "размер \(size) ≠ \(e.size)")) }
        guard let h = try? FileHandle(forReadingFrom: gz) else { return .failure(DLError(msg: "чтение")) }
        var sha = Insecure.SHA1(); sha.update(data: Data("blob \(size)\0".utf8))
        while let chunk = try? h.read(upToCount: 1 << 20), !chunk.isEmpty { sha.update(data: chunk) }
        try? h.close()
        let hex = sha.finalize().map { String(format: "%02x", $0) }.joined()
        guard hex == e.sha else { return .failure(DLError(msg: "хеш не совпал")) }
        let tmp = dest.appendingPathExtension("part")
        try? FileManager.default.removeItem(at: tmp)
        FileManager.default.createFile(atPath: tmp.path, contents: nil)
        let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/gunzip"); p.arguments = ["-c", gz.path]
        guard let out = try? FileHandle(forWritingTo: tmp) else { return .failure(DLError(msg: "запись")) }
        p.standardOutput = out
        do { try p.run(); p.waitUntilExit() } catch { return .failure(DLError(msg: "gunzip")) }
        try? out.close()
        let outSize = ((try? FileManager.default.attributesOfItem(atPath: tmp.path)[.size]) as? NSNumber)?.int64Value ?? 0
        guard p.terminationStatus == 0, outSize > 10_000_000 else { try? FileManager.default.removeItem(at: tmp); return .failure(DLError(msg: "распаковка")) }
        do {
            if FileManager.default.fileExists(atPath: dest.path) { try FileManager.default.removeItem(at: dest) }
            try FileManager.default.moveItem(at: tmp, to: dest)   // атомарный rename в пределах одного тома
        } catch { return .failure(DLError(msg: "rename")) }
        try? "\(e.size) \(e.sha)".write(to: dest.appendingPathExtension("meta"), atomically: true, encoding: .utf8)
        return .success(())
    }
}

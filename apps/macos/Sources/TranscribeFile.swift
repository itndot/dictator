import CDictatorCore
import AppKit
import Synchronization
import UniformTypeIdentifiers

/// Расшифровка файла: фоновое задание (декодирование AVFoundation → ядро) и окно результата.
/// Логика нарезки, распознавания и форматов — в ядре (core/src/longform.rs, transcript.rs); здесь только файл, очередь и окно.

enum FileJobStage { case reading, loadingModel, recognizing }
enum FileJobResult { case done(CoreTranscript), cancelled, failed(String) }

final class FileJob: @unchecked Sendable {
    let url: URL
    let language: String
    private let cancelFlag = Atomic<Bool>(false)
    // все колбэки вызываются на главном потоке
    var onStage: ((FileJobStage) -> Void)?
    var onDuration: ((Double) -> Void)?
    var onProgress: ((Double) -> Void)?
    var onFinish: ((FileJobResult) -> Void)?
    init(url: URL, language: String) { self.url = url; self.language = language }
    func cancel() { cancelFlag.store(true, ordering: .relaxed) }
    var isCancelled: Bool { cancelFlag.load(ordering: .relaxed) }
}

/// Сообщение для пользователя по ошибке чтения файла.
func fileErrorMessage(_ e: Error) -> String {
    if let f = e as? FileAudioError, f == .noAudio { return T.Strings.tfErrNoAudio }
    return T.Strings.tfErrUnreadable
}

extension Controller {
    var isTranscribing: Bool { fileJob != nil }

    /// Запускает задание на очереди ASR (та же очередь, что у диктовки: модель одна; пока идёт файл, диктовка вежливо отказывает).
    func startFileJob(_ job: FileJob) {
        fileJob = job
        onStateChange?()
        let lang = job.language
        AppLog.i("file transcription: start, language \(lang)")
        asrQueue.async { [self] in
            let t0 = DispatchTime.now()
            let main = { (f: @escaping () -> Void) in DispatchQueue.main.async(execute: f) }
            var result: FileJobResult
            var audioSeconds = 0.0
            do {
                let reader = try FileAudioReader(url: job.url)
                audioSeconds = reader.duration
                main { job.onDuration?(reader.duration) }
                if job.isCancelled { result = .cancelled }
                else if !engine.hasModel(lang) { result = .failed(T.Strings.tfErrNoModel) }
                else {
                    main { job.onStage?(.loadingModel) }
                    let (lt, lerr) = engine.load(lang)
                    if lt == nil { AppLog.e("file transcription: model failed to load: \(lerr)"); result = .failed(T.Strings.tfErrFailed) }
                    else {
                        main { job.onStage?(.recognizing) }
                        var lastSent: UInt64 = 0
                        let ctx = StreamContext(
                            read: { buf, cap in try reader.read(into: buf, cap: cap) },
                            progress: { pos in
                                let now = DispatchTime.now().uptimeNanoseconds
                                if now - lastSent > 100_000_000 { lastSent = now; main { job.onProgress?(pos) } }
                                return !job.isCancelled
                            })
                        switch engine.transcribeStream(lang: lang, ctx) {
                        case .done(let tr): tr.setPunct(bits: Settings.punctBits, lang: lang); result = .done(tr)
                        case .cancelled: result = .cancelled
                        case .failed(let m):
                            AppLog.e("file transcription failed: \(m)")
                            result = .failed(ctx.readError.map(fileErrorMessage) ?? T.Strings.tfErrFailed)
                        }
                    }
                }
            } catch {
                AppLog.e("file transcription: cannot read the file: \(error)")
                result = .failed(fileErrorMessage(error))
            }
            let wall = Double(DispatchTime.now().uptimeNanoseconds - t0.uptimeNanoseconds) / 1e9
            var tag = "failed"
            switch result { case .done(let t): tag = "done, \(t.count) segments"; case .cancelled: tag = "cancelled"; default: break }
            AppLog.i("file transcription: \(tag), \(String(format: "%.1f", audioSeconds)) s of audio in \(String(format: "%.1f", wall)) s")
            main {
                self.fileJob = nil
                self.onStateChange?()
                job.onFinish?(result)
            }
        }
    }
}

// MARK: самопроверка без окна (только переменные окружения; в обычном запуске не действует)

enum TranscribeSelfTest {
    /// DICTATOR_TEST_TRANSCRIBE_WINDOW=<файл> DICTATOR_TEST_SNAPSHOT_DIR=<каталог>: настоящее окно расшифровки (на экран не выводится),
    /// PNG-снимки: пусто, середина работы и результат в разных форматах, светлая и тёмная тема; потом выход.
    static func snapshots(path: String, dir: String, ctl: Controller, keep: @escaping (TranscribeWindow) -> Void) {
        try? FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        let w = TranscribeWindow(ctl: ctl); keep(w)
        for dark in [false, true] { w.setDark(dark); w.showEmpty(); w.snapshot(to: dir + "/empty-\(dark ? "dark" : "light").png") }
        w.setDark(false)
        var shot = false
        w.begin(url: URL(fileURLWithPath: path), visible: false)
        let watch = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { t in
            if w.mode == .working, !shot, ctl.fileJob != nil, w.progressFraction > 0.35 {
                shot = true
                for dark in [false, true] { w.setDark(dark); w.snapshot(to: dir + "/progress-\(dark ? "dark" : "light").png") }
                w.setDark(false)
            }
            if w.mode == .result {
                t.invalidate()
                for dark in [false, true] {
                    w.setDark(dark)
                    for (f, ts, name) in [(TranscriptFormat.txt, false, "txt"), (.markdown, true, "markdown"), (.srt, false, "srt")] {
                        w.selectFormat(f, timestamps: ts); w.snapshot(to: dir + "/result-\(name)-\(dark ? "dark" : "light").png")
                    }
                }
                print("snapshots in \(dir)"); fflush(stdout); NSApp.terminate(nil)
            } else if w.mode == .failed { t.invalidate(); print("FAILED"); NSApp.terminate(nil) }
        }
        _ = watch
    }

    /// DICTATOR_TEST_TRANSCRIBE=<файл> [DICTATOR_TEST_TRANSCRIBE_OUT=<каталог>] [DICTATOR_TEST_TRANSCRIBE_CANCEL_AT=<сек>]:
    /// расшифровывает файл тем же путём, что и окно, пишет все форматы в каталог, печатает время и память и выходит.
    static func run(path: String, outDir: String?, cancelAt: Double?, ctl: Controller) {
        let job = FileJob(url: URL(fileURLWithPath: path), language: Settings.language)
        let t0 = Date()
        var dur = 0.0
        job.onDuration = { dur = $0; print("duration \(String(format: "%.1f", $0)) s"); fflush(stdout) }
        job.onProgress = { p in if let c = cancelAt, p >= c { job.cancel() } }
        job.onFinish = { r in
            let wall = Date().timeIntervalSince(t0)
            switch r {
            case .cancelled: print("CANCELLED after \(String(format: "%.1f", wall)) s wall")
            case .failed(let m): print("FAILED: \(m)")
            case .done(let tr):
                print("audio \(String(format: "%.1f", dur)) s, processed in \(String(format: "%.1f", wall)) s (\(String(format: "%.1f", dur / max(wall, 0.001)))x realtime), peak rss \(peakRSSMB()) MB, \(tr.count) segments, language \(tr.language)")
                var prev = 0.0, mono = true
                for i in 0..<tr.count { if let s = tr.segment(i) { if s.start < prev - 1e-6 || s.end < s.start || s.end > dur + 0.05 { mono = false }; prev = s.end } }
                print("timestamps monotonic and within duration: \(mono)")
                if let out = outDir {
                    try? FileManager.default.createDirectory(atPath: out, withIntermediateDirectories: true)
                    let base = (path as NSString).lastPathComponent
                    for f in TranscriptFormat.allCases {
                        let text = tr.format(f, file: base, date: "2027-01-01", timestamps: true, ru: Loc.current == .ru)
                        try? text.write(toFile: out + "/result." + f.fileExtension, atomically: true, encoding: .utf8)
                    }
                    print("written to \(out)")
                }
            }
            fflush(stdout); NSApp.terminate(nil)
        }
        ctl.startFileJob(job)
        if ProcessInfo.processInfo.environment["DICTATOR_TEST_HOTKEY_DURING"] != nil {   // клавиша диктовки во время расшифровки должна отказать
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { ctl.send(DC_EV_HOTKEY); print("hotkey during job: machine idle = \(ctl.state == DC_STATE_IDLE)"); fflush(stdout) }
        }
    }
    static func peakRSSMB() -> Int {
        var u = rusage(); getrusage(RUSAGE_SELF, &u)
        return Int(u.ru_maxrss) / 1_048_576   // macOS: байты
    }
}

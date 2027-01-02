import CDictatorCore
import AppKit
import Synchronization
import UniformTypeIdentifiers

/// Расшифровка файла: фоновое задание (декодирование AVFoundation → ядро) и окно результата.
/// Логика нарезки, распознавания и форматов — в ядре (core/src/longform.rs, transcript.rs); здесь только файл, очередь и окно.

enum FileJobStage { case reading, detecting, loadingModel, recognizing }
/// Откуда взят язык расшифровки: выбран вручную, определён по звуку или взят язык диктовки, потому что определить не вышло.
enum FileLangSource { case chosen, detected, fallback }
enum FileJobResult { case done(CoreTranscript), cancelled, failed(String) }

final class FileJob: @unchecked Sendable {
    let url: URL
    /// Язык, выбранный в окне; nil — «Авто» (определить по файлу среди скачанных моделей).
    let language: String?
    /// Язык диктовки: запасной, когда автоопределение не уверено.
    let fallbackLanguage: String
    private let cancelFlag = Atomic<Bool>(false)
    /// Пауза на время диктовки. Хозяин один — Controller (`setDictating`); рабочий поток встаёт на ней сам.
    let gate = PauseGate()
    /// Идёт диктовка, расшифровка на паузе (только главный поток).
    private(set) var dictating = false
    /// Последняя известная позиция (секунды звука) и длина: для меню.
    private(set) var progressSeconds = 0.0
    fileprivate(set) var durationSeconds = 0.0
    // все колбэки вызываются на главном потоке
    var onStage: ((FileJobStage) -> Void)?
    var onDuration: ((Double) -> Void)?
    var onProgress: ((Double) -> Void)?
    var onLanguage: ((String, FileLangSource) -> Void)?
    var onFinish: ((FileJobResult) -> Void)?
    /// Диктовка началась (true) или полностью закончилась (false). Главный поток.
    var onPause: ((Bool) -> Void)?
    init(url: URL, language: String?, fallbackLanguage: String = Settings.language) { self.url = url; self.language = language; self.fallbackLanguage = fallbackLanguage }
    func cancel() { cancelFlag.store(true, ordering: .relaxed); gate.cancel() }   // будит и поток, спящий на паузе
    func setDictating(_ on: Bool) {
        guard on != dictating else { return }
        dictating = on; gate.set(on); onPause?(on)
    }
    fileprivate func noteProgress(_ pos: Double) { progressSeconds = pos }
    var isCancelled: Bool { cancelFlag.load(ordering: .relaxed) }
}

/// Сообщение для пользователя по ошибке чтения файла.
func fileErrorMessage(_ e: Error) -> String {
    if let f = e as? FileAudioError, f == .noAudio { return T.Strings.tfErrNoAudio }
    return T.Strings.tfErrUnreadable
}

extension Controller {
    var isTranscribing: Bool { fileJob != nil }

    /// Автоопределение языка файла: короткие куски из разных мест файла → ядро (tinylid) → язык среди скачанных моделей.
    /// Нет уверенного ответа (мало речи, одна модель, низкая вероятность) — язык диктовки. Только на очереди файла.
    func detectFileLanguage(engine: CoreEngine, url: URL, duration: Double, fallback: String) -> (String, FileLangSource) {
        var pieces: [[Float]] = []
        for r in CoreEngine.sampleRanges(duration: duration) {
            guard let rd = try? FileAudioReader(url: url, range: r.length > 0 && duration > 50 ? r : nil) else { continue }
            var all: [Float] = []
            var buf = [Float](repeating: 0, count: 16000)
            while all.count < Int(r.length * 16000) + 16000, let n = try? rd.read(into: &buf, cap: buf.count), n > 0 { all.append(contentsOf: buf[..<n]) }
            if !all.isEmpty { pieces.append(all) }
        }
        guard let d = engine.detectLanguage(pieces: pieces), d.confident, engine.hasModel(d.code) else { return (fallback, .fallback) }
        return (d.code, .detected)
    }

    /// Запускает задание на своей очереди со СВОИМ движком (вторая копия модели, десятки МБ): диктовка работает на `engine`/`asrQueue`
    /// и не ждёт файла. Пока идёт диктовка (`send` → `syncFilePause`), задание стоит на паузе между шагами ядра и потом идёт дальше.
    func startFileJob(_ job: FileJob) {
        fileJob = job
        syncFilePause()
        onStateChange?()
        AppLog.i("file transcription: start, language \(job.language ?? "auto")")
        fileQueue.async { [self] in
            let t0 = DispatchTime.now()
            let main = { (f: @escaping () -> Void) in DispatchQueue.main.async(execute: f) }
            let fileEngine = Controller.makeEngine()
            var result: FileJobResult
            var audioSeconds = 0.0
            // Безопасная точка: пока идёт диктовка — спим; false — задание отменено.
            let go = { job.gate.checkpoint() && !job.isCancelled }
            do {
                let reader = try FileAudioReader(url: job.url)
                audioSeconds = reader.duration
                main { job.durationSeconds = reader.duration; job.onDuration?(reader.duration) }
                var lang = job.language ?? job.fallbackLanguage
                if go(), job.language == nil {
                    main { job.onStage?(.detecting) }
                    let t1 = DispatchTime.now()
                    let (code, source) = detectFileLanguage(engine: fileEngine, url: job.url, duration: reader.duration, fallback: job.fallbackLanguage)
                    lang = code
                    let took = Double(DispatchTime.now().uptimeNanoseconds - t1.uptimeNanoseconds) / 1e9
                    AppLog.i("file transcription: language \(code) (\(source)), detection took \(String(format: "%.2f", took)) s")
                    main { job.onLanguage?(code, source) }
                }
                if !go() { result = .cancelled }
                else if !fileEngine.hasModel(lang) { result = .failed(T.Strings.tfErrNoModel) }
                else {
                    main { job.onStage?(.loadingModel) }
                    let (lt, lerr) = fileEngine.load(lang)
                    if lt == nil { AppLog.e("file transcription: model failed to load: \(lerr)"); result = .failed(T.Strings.tfErrFailed) }
                    else if !go() { result = .cancelled }
                    else {
                        if job.language != nil { main { job.onLanguage?(lang, .chosen) } }
                        main { job.onStage?(.recognizing) }
                        var lastSent: UInt64 = 0
                        let ctx = StreamContext(
                            read: { buf, cap in try reader.read(into: buf, cap: cap) },
                            progress: { pos in
                                let now = DispatchTime.now().uptimeNanoseconds
                                if now - lastSent > 100_000_000 { lastSent = now; main { job.noteProgress(pos); job.onProgress?(pos) } }
                                return !job.isCancelled
                            })
                        switch fileEngine.transcribeStream(lang: lang, ctx, gate: job.gate) {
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
            job.gate.finish()   // любой путь выхода: тот, кто ждёт паузы, просыпается
            let wall = Double(DispatchTime.now().uptimeNanoseconds - t0.uptimeNanoseconds) / 1e9
            var tag = "failed"
            switch result { case .done(let t): tag = "done, \(t.count) segments"; case .cancelled: tag = "cancelled"; default: break }
            AppLog.i("file transcription: \(tag), \(String(format: "%.1f", audioSeconds)) s of audio in \(String(format: "%.1f", wall)) s, paused \(job.gate.parkCount) time(s)")
            main {
                self.fileJob = nil
                self.onStateChange?()
                job.onFinish?(result)
            }
        }
    }

    /// ЕДИНСТВЕННОЕ место, где решается, стоит ли файл на паузе: диктовка идёт, пока машина не в покое (запись, разбор, вставка).
    /// Вызывается из `send` после каждого события ядра и при старте задания, поэтому любой путь выхода из диктовки
    /// (успех, ошибка микрофона, лимит, отмена, смена устройства, смена фокуса) возвращает файл к работе.
    func syncFilePause() {
        guard let job = fileJob else { return }
        let dictating = machine.state != DC_STATE_IDLE
        if dictating != job.dictating { AppLog.i(dictating ? "file transcription: pause requested (dictation)" : "file transcription: resumed") }
        job.setDictating(dictating)
    }

    /// Текст строки в меню: состояние расшифровки файла (nil — файла нет).
    var fileStatusLine: String? {
        guard let j = fileJob else { return nil }
        if j.dictating { return T.Strings.tfMenuPaused }
        if j.durationSeconds > 0, j.progressSeconds > 0 { return "\(T.Strings.tfMenuWorking): \(Int(min(1, j.progressSeconds / j.durationSeconds) * 100))%" }
        return T.Strings.tfMenuWorking + "…"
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
                ctl.fileJob?.setDictating(true)   // тот же путь, что у настоящей диктовки: окно показывает паузу
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                    for dark in [false, true] { w.setDark(dark); w.snapshot(to: dir + "/paused-\(dark ? "dark" : "light").png") }
                    w.setDark(false); ctl.fileJob?.setDictating(false)
                }
            }
            if w.mode == .result {
                t.invalidate()
                print("language list: \(w.languageTitles.joined(separator: ", "))")
                for dark in [false, true] {
                    w.setDark(dark)
                    w.selectFormat(.txt, timestamps: false)
                    w.snapshot(to: dir + "/result-auto-\(dark ? "dark" : "light").png")
                    let was = w.selectedLanguageIndex
                    w.selectLanguage(at: w.languageTitles.count > 2 ? 2 : 0); w.snapshot(to: dir + "/result-other-language-\(dark ? "dark" : "light").png")
                    w.selectLanguage(at: was)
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
        let envLang = ProcessInfo.processInfo.environment["DICTATOR_TEST_TRANSCRIBE_LANG"]   // код языка или «auto»; без переменной — язык диктовки
        let job = FileJob(url: URL(fileURLWithPath: path), language: envLang == nil ? Settings.language : (envLang == "auto" ? nil : envLang))
        job.onLanguage = { l, src in print("language \(l) (\(src))"); fflush(stdout) }
        let t0 = Date()
        var dur = 0.0
        let env = ProcessInfo.processInfo.environment
        // Симуляция диктовки во время расшифровки: DICTATOR_TEST_DICTATE_PCM=<звуковой файл с репликой> DICTATOR_TEST_DICTATE_AT=<сек,сек,…>
        // (позиция в файле, отрицательное — за столько секунд до конца; одинаковые числа — диктовки подряд без зазора).
        let sim = DictationSim(ctl: ctl, env: env)
        job.onDuration = { dur = $0; sim?.setDuration($0); print("duration \(String(format: "%.1f", $0)) s"); fflush(stdout) }
        job.onProgress = { p in sim?.position = p; if let c = cancelAt, p >= c { job.cancel() } }
        if env["DICTATOR_TEST_DICTATE_CANCEL_FILE"] != nil { sim?.whileRecording = { print("cancelling the file while it is paused"); job.cancel() } }
        job.onPause = { on in print("file job \(on ? "paused" : "resumed") at \(String(format: "%.1f", job.progressSeconds)) s of the file"); fflush(stdout) }
        job.onFinish = { r in
            if let sim { sim.afterQuiet { finishRun(r) } } else { finishRun(r) }
        }
        func finishRun(_ r: FileJobResult) {
            sim?.report(); print("file job paused \(job.gate.parkCount) time(s)")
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
    }

    /// DICTATOR_TEST_DICTATE_PCM=<файл> DICTATOR_TEST_DICTATE_ONLY=<n>: n диктовок подряд без расшифровки файла — для сравнения задержек.
    static func dictateOnly(env: [String: String], ctl: Controller) {
        guard let sim = DictationSim(ctl: ctl, env: env), let n = env["DICTATOR_TEST_DICTATE_ONLY"].flatMap(Int.init) else { print("no dictation clip"); NSApp.terminate(nil); return }
        sim.standalone = true; sim.setDuration(0); sim.triggers = Array(repeating: 0, count: n)
        sim.afterQuiet { sim.report(); fflush(stdout); NSApp.terminate(nil) }
    }
    static func peakRSSMB() -> Int {
        var u = rusage(); getrusage(RUSAGE_SELF, &u)
        return Int(u.ru_maxrss) / 1_048_576   // macOS: байты
    }
}

/// Тестовая «диктовка» (без микрофона и вставки): по позиции в файле нажимает клавишу, «говорит» заготовленную реплику, нажимает ещё раз
/// и меряет: через сколько началась запись и через сколько после остановки готов текст. Работает на главном потоке по таймеру.
final class DictationSim {
    let ctl: Controller
    let hold: Double
    private let spec: [Double]
    var triggers: [Double] = []
    var position = 0.0
    var standalone = false   // без файла: ждать все диктовки
    private var next = 0
    private var phase = 0            // 0 — ждёт, 1 — «говорит», 2 — ждёт текст
    private var tKey = Date(), tStop = Date(), tRec = 0.0, tText = -1.0
    private var texts: [String] = []
    private var timer: Timer?
    private var quiet: [() -> Void] = []
    private var failed = 0
    /// Один раз за прогон, на первой диктовке в середине «записи» (файл в этот момент на паузе): например, отмена файла.
    var whileRecording: (() -> Void)?

    init?(ctl: Controller, env: [String: String]) {
        guard let clip = env["DICTATOR_TEST_DICTATE_PCM"], let rd = try? FileAudioReader(url: URL(fileURLWithPath: clip)) else { return nil }
        var all: [Float] = [], buf = [Float](repeating: 0, count: 16000)
        while let n = try? rd.read(into: &buf, cap: buf.count), n > 0 { all.append(contentsOf: buf[..<n]) }
        guard !all.isEmpty else { return nil }
        self.ctl = ctl
        if let l = env["DICTATOR_TEST_DICTATE_LANG"] { Settings.language = l }   // язык диктовки (другая модель, чем у файла)
        hold = env["DICTATOR_TEST_DICTATE_HOLD"].flatMap(Double.init) ?? 1.0
        spec = (env["DICTATOR_TEST_DICTATE_AT"] ?? "").split(separator: ",").compactMap { Double($0) }
        ctl.testDictation = TestDictation(pcm: all) { [weak self] text in
            guard let self else { return }
            self.tText = Date().timeIntervalSince(self.tStop); self.texts.append(text)
        }
        timer = Timer.scheduledTimer(withTimeInterval: 0.02, repeats: true) { [weak self] _ in self?.tick() }
    }
    func setDuration(_ d: Double) { triggers = spec.map { $0 < 0 ? max(0, d + $0) : $0 }.sorted() }

    /// Когда всё, что запланировано и началось, закончилось (или файл кончился раньше): можно выходить.
    func afterQuiet(_ f: @escaping () -> Void) { quiet.append(f) }

    private func tick() {
        switch phase {
        case 0:
            if next < triggers.count, position >= triggers[next], ctl.state == DC_STATE_IDLE {
                tKey = Date(); tText = -1; ctl.send(DC_EV_HOTKEY)
                if ctl.state == DC_STATE_RECORDING { tRec = Date().timeIntervalSince(tKey); phase = 1; tKey = Date() }
            }
        case 1:
            if let f = whileRecording, Date().timeIntervalSince(tKey) >= hold / 2 { whileRecording = nil; f() }
            if Date().timeIntervalSince(tKey) >= hold { tStop = Date(); ctl.send(DC_EV_HOTKEY); phase = 2 }
        default:
            if ctl.state == DC_STATE_IDLE {   // диктовка полностью закончена (вставка или ошибка)
                if tText < 0 { failed += 1 }
                print(String(format: "dictation #%d at file %.1f s: recording started %.1f ms after the key, text ready %.0f ms after the stop key, %d chars",
                             next + 1, position, tRec * 1000, tText * 1000, texts.last?.count ?? 0))
                fflush(stdout)
                next += 1; phase = 0
            }
        }
        if phase == 0, !quiet.isEmpty, next >= triggers.count || (ctl.fileJob == nil && !standalone) {
            timer?.invalidate(); timer = nil
            let q = quiet; quiet = []; q.forEach { $0() }
        }
    }

    func report() {
        print("dictations: fired \(next) of \(triggers.count), with text \(texts.count), failed \(failed), all texts identical: \(Set(texts).count <= 1)")
        if let t = texts.first { print("dictation text: \(t)") }
    }
}

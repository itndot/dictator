import AppKit
import AVFoundation
import CDictatorCore

/// Исполняет команды ядра (dictator-core). Логики состояний здесь нет.
final class Controller {
    let machine = CoreMachine()
    let audio = AudioCapture()
    let overlay = OverlayPanel()
    let engine = Controller.makeEngine()   // движок диктовки; у расшифровки файла свой (`startFileJob`)
    let asrQueue = DispatchQueue(label: "asr", qos: .userInitiated)
    /// Очередь расшифровки файла: отдельная от `asrQueue`, чтобы диктовка не стояла за файлом.
    let fileQueue = DispatchQueue(label: "file-asr", qos: .userInitiated)
    /// Тестовая «диктовка» без микрофона и вставки (только переменные окружения, см. TranscribeSelfTest).
    var testDictation: TestDictation?
    var target: InsertTarget?
    /// Идущая расшифровка файла (одна за раз). На время диктовки она встаёт на паузу (`syncFilePause`), потом идёт дальше сама.
    var fileJob: FileJob?
    var onStateChange: (() -> Void)?
    var onNeedPermissions: (() -> Void)?
    private var unloadTimer: DispatchSourceTimer?
    private var coldLoadSeconds: Double = 0
    private(set) var loadingText: String? { didSet { onStateChange?() } }
    private var sounds: [String: NSSound] = [:]
    private var recStart: Date?

    init() {
        overlay.levelProvider = { [weak self] in self?.audio.level ?? 0 }
        audio.onLimit = { [weak self] in self?.send(DC_EV_LIMIT_REACHED) }
        audio.onConfigChange = { [weak self] in
            if self?.machine.state == DC_STATE_RECORDING { self?.send(DC_EV_DEVICE_CHANGED) }
        }
    }

    var state: Int32 { machine.state }

    /// Новый движок: основной каталог моделей, модели из бандла (ru/en/uk) — запасной.
    static func makeEngine() -> CoreEngine {
        let e = CoreEngine(modelsDir: Settings.modelsDir.path)
        if let b = Bundle.main.resourceURL?.appendingPathComponent("models").path { e.addDir(b) }
        return e
    }

    // MARK: модель
    func preloadModel() {
        let lang = Settings.language
        machine.modelLoading = true; loadingText = T.Strings.menuLoading
        asrQueue.async { [self] in
            let (t, err) = engine.load(lang)
            DispatchQueue.main.async {
                if let t, t > 0 { self.coldLoadSeconds = t; AppLog.i("model loaded: \(lang), \(String(format: "%.2f", t)) s") }
                self.machine.modelLoading = false; self.loadingText = nil
                if t == nil { AppLog.e("model failed to load: \(lang): \(err)") }
            }
        }
    }
    private var downloader: ModelDownloader?

    /// Выбор языка: если модели нет ни в Application Support, ни в бандле — докачка с плашкой; язык меняется только после успеха.
    func selectLanguage(_ code: String) {
        guard downloader == nil else { return }
        let info = CoreRegistry.info(code)
        if engine.hasModel(code), !(info.map { ModelDownloader.isStale(file: $0.file) } ?? false) { Settings.language = code; preloadModel(); return }
        guard let info else { return }
        let d = ModelDownloader(); downloader = d
        let mb = (ModelDownloader.manifest?.files[info.file + ".gz"]?.size).map { String($0 / 1_000_000) + " MB" } ?? "?"
        AppLog.i("model download: \(code) (\(info.file), ~\(mb)) started")
        machine.modelLoading = true; loadingText = T.Strings.downloading
        overlay.show(.loading(T.Strings.downloading))
        var last = -1
        d.download(file: info.file, progress: { [weak self] p in
            let pct = Int(p * 100); if pct == last { return }; last = pct
            self?.overlay.show(.loading("\(T.Strings.downloading) \(pct)%"))
        }, completion: { [weak self] r in
            guard let self else { return }
            self.downloader = nil; self.machine.modelLoading = false; self.loadingText = nil
            switch r {
            case .success:
                AppLog.i("model download: \(code) finished"); self.overlay.hide(); Settings.language = code; self.preloadModel()
            case .failure(let e):
                AppLog.e("model download: \(code) failed: \(e.msg)")
                self.overlay.show(.status(icon: "exclamationmark.triangle.fill", color: T.Accent.error, text: T.Strings.downloadFailed))
                self.overlay.hide(after: T.Hold.errorMs / 1000)
            }
        })
    }
    func languageChanged() { preloadModel() }

    private func scheduleUnload() {
        unloadTimer?.cancel(); unloadTimer = nil
        guard coldLoadSeconds > 0, coldLoadSeconds <= T.Limits.unloadMaxColdLoadSeconds else { return }
        let t = DispatchSource.makeTimerSource(queue: .main)
        t.schedule(deadline: .now() + T.Limits.unloadAfterIdleSeconds, leeway: .seconds(120))   // одноразовый
        t.setEventHandler { [weak self] in
            guard let self, self.machine.state == DC_STATE_IDLE else { return }
            self.asrQueue.async { self.engine.unload() }
            AppLog.i("model unloaded (idle)")
            self.unloadTimer = nil
        }
        t.resume(); unloadTimer = t
    }

    // MARK: события → команды
    func send(_ ev: Int32, arg: Int32 = 0, text: String? = nil) {
        let cmds = machine.handle(ev, arg: arg, text: text)
        syncFilePause()   // до команд: файл встаёт на паузу раньше, чем начнётся запись
        for c in cmds { exec(c) }
        onStateChange?()
    }
    private func later(_ ev: Int32, arg: Int32 = 0, text: String? = nil) { DispatchQueue.main.async { self.send(ev, arg: arg, text: text) } }

    private func exec(_ c: DcCommand) {
        switch c.kind {
        case DC_CMD_START_AUDIO:
            let delay = Settings.sounds && testDictation == nil ? T.Limits.startSoundDelayMs / 1000 : 0   // звук старта не должен попасть в запись
            if delay > 0 { DispatchQueue.main.asyncAfter(deadline: .now() + delay) { self.beginRecording() } } else { beginRecording() }
        case DC_CMD_STOP_AUDIO: finishRecording()
        case DC_CMD_SHOW_OVERLAY: showOverlay(kind: c.arg, err: c.arg2)
        case DC_CMD_HIDE_OVERLAY: overlay.hide(); scheduleUnload()
        case DC_CMD_INSERT_TEXT: insert(machine.text)
        case DC_CMD_COPY_TEXT: Inserter.copyOnly(machine.text)
        case DC_CMD_PLAY_SOUND: play(c.arg)
        default: break
        }
    }

    private func showOverlay(kind: Int32, err: Int32) {
        if testDictation != nil { return }
        switch kind {
        case DC_OV_RECORDING: overlay.show(.recording)
        case DC_OV_PROCESSING: overlay.show(.processing)
        case DC_OV_SUCCESS:
            overlay.show(.status(icon: "checkmark", color: T.Accent.success, text: T.Strings.success)); overlay.hide(after: T.Hold.successMs / 1000); scheduleUnload()
        case DC_OV_FOCUS_CHANGED:
            overlay.show(.status(icon: "doc.on.clipboard", color: T.Accent.warning, text: T.Strings.focusChanged)); overlay.hide(after: T.Hold.focusMs / 1000); scheduleUnload()
        case DC_OV_SECURE_FIELD:
            overlay.show(.status(icon: "lock.fill", color: T.Accent.warning, text: T.Strings.secureField)); overlay.hide(after: T.Hold.focusMs / 1000); scheduleUnload()
        case DC_OV_LOADING:
            overlay.show(.loading(T.Strings.loading)); overlay.hide(after: T.Hold.loadingMs / 1000)
        case DC_OV_CANCELLED:
            overlay.show(.status(icon: "xmark", color: T.Accent.muted, text: T.Strings.cancelled)); overlay.hide(after: T.Hold.cancelMs / 1000)
        default: // ошибка
            let text: String
            switch err {
            case DC_ERR_MIC_DENIED: text = T.Strings.errMic; onNeedPermissions?()
            case DC_ERR_ACCESS_DENIED: text = T.Strings.errAccess; onNeedPermissions?()
            case DC_ERR_NO_SPEECH: text = T.Strings.errNoSpeech
            default: text = T.Strings.errGeneric
            }
            AppLog.w("error shown to the user: \(text)")
            overlay.show(.status(icon: "exclamationmark.triangle.fill", color: T.Accent.error, text: text))
            overlay.hide(after: T.Hold.errorMs / 1000); scheduleUnload()
        }
    }

    // MARK: звуки
    private func play(_ s: Int32) {
        guard Settings.sounds, testDictation == nil else { return }
        playSound(["start", "stop", "error"][Int(max(0, min(2, s)))], set: Settings.soundSet)
    }
    private func playSound(_ name: String, set: String) {
        let key = set + "/" + name
        if sounds[key] == nil, let u = Bundle.main.url(forResource: name, withExtension: "wav", subdirectory: "sounds/" + set) { sounds[key] = NSSound(contentsOf: u, byReference: true) }
        sounds[key]?.stop(); sounds[key]?.play()
    }
    /// Выбор набора в меню: проигрывает пару «старт — стоп».
    func previewSounds(_ set: String) {
        guard set != "off" else { return }
        playSound("start", set: set)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) { [weak self] in self?.playSound("stop", set: set) }
    }

    // MARK: запись
    private func beginRecording() {
        if testDictation != nil { startEngine(); return }   // тест: ни прав, ни микрофона
        guard AXIsProcessTrusted() else { send(DC_EV_AUDIO_FAILED, arg: DC_ERR_ACCESS_DENIED); return }
        switch AVCaptureDevice.authorizationStatus(for: .audio) {
        case .authorized: startEngine()
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .audio) { ok in
                DispatchQueue.main.async { ok ? self.startEngine() : self.send(DC_EV_AUDIO_FAILED, arg: DC_ERR_MIC_DENIED) }
            }
        default: send(DC_EV_AUDIO_FAILED, arg: DC_ERR_MIC_DENIED)
        }
    }

    private func startEngine() {
        unloadTimer?.cancel(); unloadTimer = nil
        if testDictation == nil { target = Inserter.captureTarget() }
        do { if testDictation == nil { try audio.start(maxSeconds: Int(T.Limits.maxRecordingSeconds)) } }
        catch {
            AppLog.e("recording: failed to start: \(error.localizedDescription)")
            send(DC_EV_AUDIO_FAILED, arg: DC_ERR_GENERIC); return
        }
        // Если модель выгружена по таймауту — грузим параллельно записи.
        let lang = Settings.language
        asrQueue.async { [self] in _ = engine.load(lang) }
        recStart = Date(); AppLog.i("recording: start, language \(lang)")
        send(DC_EV_AUDIO_STARTED)
    }

    private func finishRecording() {
        let pcm = testDictation?.pcm ?? audio.stop()
        AppLog.i("recording: stop, \(String(format: "%.1f", Double(pcm.count) / 16000)) s of audio (wall clock \(String(format: "%.1f", -(recStart?.timeIntervalSinceNow ?? 0))) s)"); recStart = nil
        if testDictation == nil { target = Inserter.captureTarget() ?? target }
        let lang = Settings.language
        let gate = fileJob?.gate   // главный поток: файл, который надо дождаться
        if Double(pcm.count) < T.Limits.minRecordingMs * 16 { AppLog.i("recording too short, skipped"); later(DC_EV_RECOGNIZED, text: ""); return }
        asrQueue.async { [self] in
            let (_, lerr) = engine.load(lang)
            // Запись уже идёт/закончилась без ожидания; теперь, перед самым распознаванием, ждём, пока файл реально встал (обычно он уже стоит).
            if let gate {
                let w0 = DispatchTime.now()
                let parked = gate.waitParked(seconds: T.Limits.pauseWaitSeconds)
                AppLog.i("recognition: file transcription \(parked ? "is paused" : "did not pause in time, recognizing anyway") (waited \(String(format: "%.2f", Double(DispatchTime.now().uptimeNanoseconds - w0.uptimeNanoseconds) / 1e9)) s)")
            }
            let t0 = DispatchTime.now()
            let (text, err) = engine.transcribe(pcm, lang: lang)
            if let text {
                AppLog.i("recognition: \(String(format: "%.2f", Double(DispatchTime.now().uptimeNanoseconds - t0.uptimeNanoseconds) / 1e9)) s, \(text.count) chars")
                let bits = Settings.punctBits
                let shown = bits == punctAll ? text : (dc_punct_apply(text, UInt32(bits), lang).map { String(cString: $0) } ?? text)
                DispatchQueue.main.async { self.send(DC_EV_RECOGNIZED, text: shown) }
            } else {
                AppLog.e("recognition failed: \(err) \(lerr)")
                DispatchQueue.main.async { self.send(DC_EV_FAILED, arg: DC_ERR_GENERIC) }
            }
        }
    }

    private func insert(_ text: String) {
        if let t = testDictation { t.onText(text); DispatchQueue.main.async { self.send(DC_EV_INSERTED) }; return }   // тест: ничего не вставляем и буфер не трогаем
        let out = Settings.trailingSpace ? text + " " : text
        Inserter.insert(out, target: target) { [self] r in
            DispatchQueue.main.async {
                AppLog.i("insert: " + (r == .pasted ? "pasted" : r == .copiedFocusChanged ? "copied (focus changed)" : "copied (password field)"))
                switch r { case .pasted: self.send(DC_EV_INSERTED); case .copiedFocusChanged: self.send(DC_EV_FOCUS_CHANGED); case .copiedSecure: self.send(DC_EV_SECURE_FIELD) }
            }
        }
    }
}

/// Тест без микрофона: «записью» служит готовый звук, «вставкой» — колбэк. Создаётся только хуками окружения (TranscribeSelfTest).
final class TestDictation {
    let pcm: [Float]
    let onText: (String) -> Void
    init(pcm: [Float], onText: @escaping (String) -> Void) { self.pcm = pcm; self.onText = onText }
}

import AppKit
import AVFoundation
import ServiceManagement
import CDictatorCore

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    let ctl = Controller()
    let hotkey = HotkeyMonitor()
    var statusItem: NSStatusItem!
    var onboarding = OnboardingWindow()
    var lastPerm: (ax: Bool, mic: Bool)?
    var learnPromptWork: DispatchWorkItem?
    var copiedIndex: Int?
    let updater = Updater()
    var secure: SecureInputDisplay?
    var lastWasIdle = true

    /// Событийная перепроверка защищённого ввода (без таймеров). Источники: запуск, пробуждение, смена активной программы, открытие меню, конец диктовки.
    func refreshSecure(_ why: String) {
        let n = SecureInput.current()
        if n != secure { AppLog.i("secure input (\(why)): " + (n.map { "on — " + $0.title } ?? "off")); secure = n; updateIcon() }
    }

    func applicationDidFinishLaunching(_ n: Notification) {
        let migrated = migrateOldDefaults()
        // Первый запуск: язык диктовки по системному. Прежним пользователям язык не меняется.
        var pendingDictationLang: String?
        if let c = Loc.initialLanguage(existing: UserDefaults.standard.string(forKey: "language"), hadPriorUse: Settings.hasPriorUse, preferred: Locale.preferredLanguages, supported: CoreRegistry.has) {
            if ctl.engine.hasModel(c) { Settings.language = c } else { Settings.language = "en"; pendingDictationLang = c }
            AppLog.i("first launch: dictation language \(c)")
        }
        logStartup(migrated: migrated)
        let hk = HotkeyShared.shared
        hk.keyCode.store(Settings.hotkeyCode, ordering: .relaxed)
        hk.keyMods.store(Settings.hotkeyMods, ordering: .relaxed)
        hk.auxCode.store(Settings.auxKeyCode, ordering: .relaxed)
        hk.onLearn = { [weak self] r in DispatchQueue.main.async { self?.finishLearning(r) } }
        onboarding.onAssign = { [weak self] in self?.startLearning() }
        if migrated.registerLogin && ProcessInfo.processInfo.environment["DICTATOR_NO_HOTKEY"] == nil { do { try SMAppService.mainApp.register(); AppLog.i("login item: registered after settings migration") } catch { AppLog.e("login item: registration after migration failed: \(error.localizedDescription)") } }
        hk.onToggle = { [ctl] in DispatchQueue.main.async { ctl.send(DC_EV_HOTKEY) } }

        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        let menu = NSMenu(); menu.delegate = self; menu.autoenablesItems = false
        statusItem.menu = menu
        ctl.onStateChange = { [weak self] in
            guard let self else { return }
            self.updateIcon()
            let idle = self.ctl.state == DC_STATE_IDLE
            if idle && !self.lastWasIdle { self.refreshSecure("after dictation") }
            self.lastWasIdle = idle
        }
        let wsnc = NSWorkspace.shared.notificationCenter
        wsnc.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main) { [weak self] _ in self?.refreshSecure("app switch") }
        wsnc.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in self?.refreshSecure("wake") }
        refreshSecure("launch")
        ctl.onNeedPermissions = { [weak self] in self?.onboarding.show() }
        updateIcon()

        // Права подхватываются событийно (без поллинга в простое).
        DistributedNotificationCenter.default().addObserver(forName: NSNotification.Name("com.apple.accessibility.api"), object: nil, queue: .main) { [weak self] _ in
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { self?.logPermissions("permission change"); self?.ensureTap() }
        }
        onboarding.onFinished = { [weak self] in self?.ensureTap() }
        onboarding.onPermChange = { [weak self] in self?.logPermissions("permissions window") }
        logPermissions("launch")
        // Тестовые хуки (только через переменные окружения; в обычном запуске не действуют): проверка цикла обновления без перехвата клавиш у рабочей копии.
        let env = ProcessInfo.processInfo.environment
        if env["DICTATOR_NO_HOTKEY"] == nil { ensureTap() }
        if env["DICTATOR_TEST_UPDATE"] != nil {
            DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in self?.updater.checkInBackground() }
            if let q = env["DICTATOR_TEST_QUIT_AFTER"], let sec = Double(q) { DispatchQueue.main.asyncAfter(deadline: .now() + sec) { NSApp.terminate(nil) } }
        }
        if let d = env["DICTATOR_TEST_REPORT"] { setenv("DICTATOR_REPORT_DIR", d, 1); if let z = buildReport() { print("report: \(z.path)") } else { print("report FAIL") }; fflush(stdout); NSApp.terminate(nil); return }
        if env["DICTATOR_TEST_UNREGISTER_LOGIN"] != nil { try? SMAppService.mainApp.unregister(); print("login: \(SMAppService.mainApp.status)"); fflush(stdout); NSApp.terminate(nil); return }
        if env["DICTATOR_TEST_LEARN"] != nil { DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in self?.startLearning() } }
        if env["DICTATOR_TEST_RELAUNCH"] != nil { DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in self?.relaunch() } }
        if let f = env["DICTATOR_TEST_DOWNLOAD"] {   // тест докачки модели: Dictator скачивает файл в DICTATOR_MODELS_DIR и выходит
            let d = ModelDownloader(); var last = -10
            d.download(file: f, progress: { p in let pct = Int(p * 100); if pct >= last + 10 { last = pct; print("progress \(pct)%"); fflush(stdout) } }, completion: { r in
                switch r { case .success: print("download OK"); case .failure(let e): print("download FAIL: \(e.msg)") }
                fflush(stdout); NSApp.terminate(nil) })
            return
        }
        if env["DICTATOR_TEST_MENU"] != nil {   // дерево меню значка: то, что откроется по клику, без показа на экране
            menuNeedsUpdate(statusItem.menu!)
            func dump(_ m: NSMenu, _ d: Int) { for i in m.items { print(String(repeating: "  ", count: d) + (i.isSeparatorItem ? "---" : i.title + (i.isEnabled ? "" : " [off]") + (i.hasSubmenu ? " >" : ""))); if let s = i.submenu { dump(s, d + 1) } } }
            print("button: \(statusItem.button != nil), subviews: \(statusItem.button?.subviews.count ?? -1), menu items: \(statusItem.menu?.items.count ?? -1)")
            dump(statusItem.menu!, 0); fflush(stdout); NSApp.terminate(nil); return
        }
        if env["DICTATOR_TEST_DICTATE_ONLY"] != nil, env["DICTATOR_TEST_TRANSCRIBE"] == nil {   // только диктовки без файла: база для сравнения задержек
            TranscribeSelfTest.dictateOnly(env: env, ctl: ctl); return
        }
        if let f = env["DICTATOR_TEST_TRANSCRIBE"] {   // расшифровка файла без окна: результаты, время и память в stdout
            TranscribeSelfTest.run(path: f, outDir: env["DICTATOR_TEST_TRANSCRIBE_OUT"], cancelAt: env["DICTATOR_TEST_TRANSCRIBE_CANCEL_AT"].flatMap(Double.init), ctl: ctl)
            return
        }
        if let f = env["DICTATOR_TEST_TRANSCRIBE_WINDOW"], let d = env["DICTATOR_TEST_SNAPSHOT_DIR"] {   // окно расшифровки без показа на экране: PNG-снимки
            installEditMenuIfNeeded()
            TranscribeSelfTest.snapshots(path: f, dir: d, ctl: ctl) { _ in }
            return
        }
        if env["DICTATOR_NO_HOTKEY"] != nil { return }
        if !onboarding.axOK || !onboarding.micOK { onboarding.show() }
        if let c = pendingDictationLang { ctl.preloadModel(); ctl.selectLanguage(c) } else { ctl.preloadModel() }
        // Автозапуск включён по умолчанию (один раз; дальше управляется из меню).
        if !UserDefaults.standard.bool(forKey: "loginConfigured") {
            UserDefaults.standard.set(true, forKey: "loginConfigured")
            if SMAppService.mainApp.status != .enabled { try? SMAppService.mainApp.register() }
        }
        if CommandLine.arguments.contains("--demo-overlay") { demoOverlay() }
    }

    /// Отладочный показ плашки (без прав и микрофона): Dictator --demo-overlay
    func demoOverlay() {
        let o = ctl.overlay
        var t = 0.0
        o.levelProvider = { Float(0.02 + 0.08 * abs(sin(t))) }
        Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { _ in t += 0.18 }
        let steps: [(Double, () -> Void)] = [
            (0.5, { o.show(.recording) }), (4, { o.show(.processing) }), (6, { o.show(.status(icon: "checkmark", color: T.Accent.success, text: T.Strings.success)) }), (7.5, { print(o.debugFrame); fflush(stdout) }),
            (8, { o.show(.status(icon: "doc.on.clipboard", color: T.Accent.warning, text: T.Strings.focusChanged)) }),
            (10, { o.show(.status(icon: "exclamationmark.triangle.fill", color: T.Accent.error, text: T.Strings.errNoSpeech)) }),
            (12, { o.show(.loading(T.Strings.loading)) }), (14, { o.hide() }),
        ]
        for (d, f) in steps { DispatchQueue.main.asyncAfter(deadline: .now() + d, execute: f) }
    }

    func ensureTap() {
        if onboarding.axOK && !hotkey.isActive {
            if !hotkey.start() { onboarding.needInputMonitoring = true; onboarding.show() }
        }
    }

    // MARK: расшифровка файла
    lazy var transcribeWindow: TranscribeWindow = {
        let w = TranscribeWindow(ctl: ctl)
        w.onChooseFile = { [weak self] in self?.chooseFileToTranscribe(sheetOn: true) }
        w.onDropFile = { [weak self] u in self?.transcribeFile(u) }
        return w
    }()

    /// Пункт меню: показывает окно (пустое, с зоной перетаскивания) и сразу предлагает выбрать файл.
    @objc func openTranscribeWindow() {
        installEditMenuIfNeeded()
        let w = transcribeWindow
        if w.mode == .empty || w.mode == .failed { w.showEmpty() }
        w.show()
        if w.mode == .empty { chooseFileToTranscribe(sheetOn: true) }
    }

    func chooseFileToTranscribe(sheetOn: Bool = false) {
        NSApp.activate(ignoringOtherApps: true)
        let p = NSOpenPanel()
        p.message = T.Strings.tfPanelMessage
        p.allowsMultipleSelection = false; p.canChooseDirectories = false; p.canChooseFiles = true
        p.allowedContentTypes = [.audio, .movie, .audiovisualContent]
        let done: (NSApplication.ModalResponse) -> Void = { [weak self] r in if r == .OK, let u = p.url { self?.transcribeFile(u) } }
        if sheetOn, transcribeWindow.window.isVisible { p.beginSheetModal(for: transcribeWindow.window, completionHandler: done) } else { p.begin(completionHandler: done) }
    }

    /// Единая точка входа: меню, перетаскивание в окно, открытие файла приложением (Finder, «Открыть в программе»).
    func transcribeFile(_ url: URL) {
        let w = transcribeWindow
        if ctl.isTranscribing {
            w.show()
            ctl.overlay.show(.status(icon: "doc.text", color: T.Accent.warning, text: T.Strings.tfBusyAlready)); ctl.overlay.hide(after: T.Hold.errorMs / 1000)
            return
        }
        if ctl.machine.state != DC_STATE_IDLE {   // идёт диктовка: очередь распознавания нужна ей
            ctl.overlay.show(.status(icon: "doc.text", color: T.Accent.warning, text: T.Strings.tfBusyRecording)); ctl.overlay.hide(after: T.Hold.errorMs / 1000)
            return
        }
        installEditMenuIfNeeded()
        guard w.confirmReplace() else { return }
        w.begin(url: url)
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        guard let u = urls.first(where: { $0.isFileURL }) else { return }
        if urls.count > 1 { AppLog.i("open: \(urls.count) files given, transcribing the first one only") }
        transcribeFile(u)
    }

    /// У приложения без Dock-значка нет строки меню, но сочетания ⌘C / ⌘A в окне результата работают только через главное меню.
    private func installEditMenuIfNeeded() {
        guard NSApp.mainMenu == nil else { return }
        let main = NSMenu(), appItem = NSMenuItem(), editItem = NSMenuItem(title: "Edit", action: nil, keyEquivalent: "")
        main.addItem(appItem); main.addItem(editItem)
        let edit = NSMenu(title: "Edit")
        edit.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        editItem.submenu = edit
        let app = NSMenu(); app.addItem(withTitle: "Close", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w"); appItem.submenu = app
        NSApp.mainMenu = main
    }

    // MARK: иконка: покой — template (фуражка-«диктатор»); запись — она же + красная точка; обработка — «…»
    lazy var trayImage: NSImage? = {
        guard let u1 = Bundle.main.url(forResource: "TrayIdle", withExtension: "png"), let u2 = Bundle.main.url(forResource: "TrayIdle@2x", withExtension: "png"),
              let r1 = NSImageRep.imageReps(withContentsOf: u1)?.first, let r2 = NSImageRep.imageReps(withContentsOf: u2)?.first else { return nil }
        let im = NSImage(size: NSSize(width: 18, height: 18)); im.addRepresentation(r1); im.addRepresentation(r2); return im
    }()

    func updateIcon() {
        let st = ctl.state
        let busy = st == DC_STATE_FINALIZING || st == DC_STATE_INSERTING
        let recording = st == DC_STATE_RECORDING
        let fallback = NSImage(systemSymbolName: busy ? "ellipsis" : "waveform", accessibilityDescription: "Dictator")?.withSymbolConfiguration(.init(pointSize: 14, weight: .medium))
        let base = busy ? fallback : (trayImage ?? fallback)
        if !recording {
            if secure?.dimIcon == true, let b = base {   // приглушённая иконка: альфа 0.4, template — сама подстраивается под тему
                let d = NSImage(size: b.size, flipped: false) { r in b.draw(in: r, from: .zero, operation: .sourceOver, fraction: 0.4); return true }
                d.isTemplate = true; statusItem.button?.image = d
                statusItem.button?.toolTip = secure?.title
                return
            }
            statusItem.button?.toolTip = nil
            base?.isTemplate = true
            statusItem.button?.image = base
            return
        }
        statusItem.button?.toolTip = nil
        let img = NSImage(size: NSSize(width: 18, height: 18), flipped: false) { rect in
            if let b = base {
                let tinted = NSImage(size: b.size); tinted.lockFocus()
                b.draw(in: NSRect(origin: .zero, size: b.size)); NSColor.labelColor.set(); NSRect(origin: .zero, size: b.size).fill(using: .sourceAtop); tinted.unlockFocus()
                tinted.draw(in: rect)
            }
            // вырез вокруг точки и красная точка записи
            NSGraphicsContext.current?.saveGraphicsState()
            NSGraphicsContext.current?.compositingOperation = .clear
            NSBezierPath(ovalIn: NSRect(x: rect.width - 8.2, y: 0.2, width: 8, height: 8)).fill()
            NSGraphicsContext.current?.restoreGraphicsState()
            NSColor(hex: T.Accent.record).setFill(); NSBezierPath(ovalIn: NSRect(x: rect.width - 6.6, y: 1.8, width: 4.8, height: 4.8)).fill()
            return true
        }
        img.isTemplate = false
        statusItem.button?.image = img
    }

    // MARK: меню — строится только при открытии
    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        refreshSecure("menu")
        if let sd = secure {
            let t = NSMenuItem(title: sd.title, action: nil, keyEquivalent: ""); t.isEnabled = false; menu.addItem(t)
            let h = NSMenuItem(title: "", action: nil, keyEquivalent: ""); h.isEnabled = false
            h.attributedTitle = NSAttributedString(string: sd.hint, attributes: [.font: NSFont.menuFont(ofSize: 11), .foregroundColor: NSColor.secondaryLabelColor])
            menu.addItem(h); menu.addItem(.separator())
        }
        let st = ctl.state
        let first: NSMenuItem
        if let l = ctl.loadingText { first = NSMenuItem(title: l, action: nil, keyEquivalent: ""); first.isEnabled = false }
        else if st == DC_STATE_FINALIZING || st == DC_STATE_INSERTING { first = NSMenuItem(title: T.Strings.menuBusy, action: nil, keyEquivalent: ""); first.isEnabled = false }
        else {
            first = NSMenuItem(title: st == DC_STATE_RECORDING ? T.Strings.menuStop : T.Strings.menuStart, action: #selector(toggleFromMenu), keyEquivalent: Settings.hotkeyCode == 97 && Settings.hotkeyMods == 0 && Settings.auxKeyCode < 0 ? String(UnicodeScalar(NSF6FunctionKey)!) : "")
            first.keyEquivalentModifierMask = []; first.target = self
        }
        menu.addItem(first)
        if let line = ctl.fileStatusLine {   // расшифровка файла: идёт или стоит на паузе, пока диктуешь
            let t = NSMenuItem(title: line, action: nil, keyEquivalent: ""); t.isEnabled = false
            t.image = NSImage(systemSymbolName: ctl.fileJob?.dictating == true ? "pause.circle" : "doc.text", accessibilityDescription: nil)
            menu.addItem(t)
        }
        let tf = menu.addItem(withTitle: T.Strings.menuTranscribe, action: #selector(openTranscribeWindow), keyEquivalent: ""); tf.target = self
        menu.addItem(.separator())
        menu.addItem(recentsMenu())
        menu.addItem(settingsMenu())
        menu.addItem(.separator())
        for (t, s) in [(T.Strings.menuUpdates, #selector(checkUpdates)), (T.Strings.menuAbout, #selector(about))] {
            let i = menu.addItem(withTitle: t, action: s, keyEquivalent: ""); i.target = self
        }
        menu.addItem(.separator())
        let q = menu.addItem(withTitle: T.Strings.menuQuit, action: #selector(quit), keyEquivalent: "q"); q.target = self
    }

    /// Всё настраиваемое — в одном подменю, чтобы верхний уровень оставался коротким. Ключи defaults прежние.
    func settingsMenu() -> NSMenuItem {
        let item = NSMenuItem(title: T.Strings.menuSettings, action: nil, keyEquivalent: "")
        let m = NSMenu(); m.autoenablesItems = false
        m.addItem(languageMenu())
        m.addItem(punctMenu())
        m.addItem(soundMenu())
        m.addItem(uiLanguageMenu())
        m.addItem(.separator())
        m.addItem(check(T.Strings.menuSpace, Settings.trailingSpace, #selector(toggleSpace)))
        m.addItem(check(T.Strings.menuLogin, SMAppService.mainApp.status == .enabled, #selector(toggleLogin)))
        let au = check(T.Strings.menuAutoUpdate, updater.automatic, #selector(toggleAutoUpdate)); au.isEnabled = updater.configured; m.addItem(au)
        m.addItem(.separator())
        for (t, s) in [(T.Strings.menuAssignKey, #selector(assignKey)), (T.Strings.menuPermissions, #selector(showPerms)), (T.Strings.menuReport, #selector(makeReport)), (T.Strings.menuShowLog, #selector(showLog))] {
            let i = m.addItem(withTitle: t, action: s, keyEquivalent: ""); i.target = self
        }
        item.submenu = m
        return item
    }

    func check(_ title: String, _ on: Bool, _ sel: Selector) -> NSMenuItem {
        let i = NSMenuItem(title: title, action: sel, keyEquivalent: ""); i.target = self; i.state = on ? .on : .off; return i
    }

    func languageMenu() -> NSMenuItem {
        let cur = Settings.language
        let item = NSMenuItem(title: T.Strings.menuLanguage, action: nil, keyEquivalent: "")
        let m = NSMenu(); m.autoenablesItems = false
        func add(_ l: LangInfo, to menu: NSMenu) {
            let it = NSMenuItem(title: Loc.current == .ru ? l.nameRu : l.nameEn, action: #selector(pickLanguage(_:)), keyEquivalent: "")
            it.target = self; it.representedObject = l.code
            it.state = l.code.caseInsensitiveCompare(cur) == .orderedSame ? .on : .off
            menu.addItem(it)
        }
        let top = Loc.current == .ru ? ["ru", "en", "uk"] : ["en", "ru", "uk"]
        for c in top { if let l = CoreRegistry.info(c) { add(l, to: m) } }
        let others = NSMenuItem(title: T.Strings.menuOtherLanguages, action: nil, keyEquivalent: "")
        let sub = NSMenu(); sub.autoenablesItems = false
        let regionNames = [T.Strings.regionEurope, T.Strings.regionAsia, T.Strings.regionMEA, T.Strings.regionAmericas]
        for r in 0..<4 {
            let list = CoreRegistry.all.filter { $0.region == r && !top.contains($0.code) }.sorted { (Loc.current == .ru ? $0.nameRu : $0.nameEn).localizedCompare(Loc.current == .ru ? $1.nameRu : $1.nameEn) == .orderedAscending }
            if list.isEmpty { continue }
            let ri = NSMenuItem(title: regionNames[r], action: nil, keyEquivalent: ""); let rm = NSMenu(); rm.autoenablesItems = false
            for l in list { add(l, to: rm) }
            ri.submenu = rm; sub.addItem(ri)
        }
        others.submenu = sub; m.addItem(others)
        item.submenu = m
        return item
    }

    func recentsMenu() -> NSMenuItem {
        let item = NSMenuItem(title: T.Strings.menuRecents, action: nil, keyEquivalent: "")
        let sub = NSMenu(); sub.autoenablesItems = false
        let r = ctl.machine.recents
        if r.isEmpty { let e = sub.addItem(withTitle: T.Strings.menuEmpty, action: nil, keyEquivalent: ""); e.isEnabled = false }
        for (i, t) in r.enumerated() {
            let one = t.replacingOccurrences(of: "\n", with: " ")
            let shown = one.count > 56 ? String(one.prefix(56)) + "…" : one
            let it = NSMenuItem(title: copiedIndex == i ? T.Strings.menuCopied : "«\(shown)»", action: #selector(copyRecent(_:)), keyEquivalent: "")
            it.target = self; it.tag = i; it.toolTip = t; sub.addItem(it)
        }
        if !r.isEmpty {
            sub.addItem(.separator())
            let c = sub.addItem(withTitle: T.Strings.menuClear, action: #selector(clearRecents), keyEquivalent: ""); c.target = self
        }
        item.submenu = sub
        return item
    }

    @objc func pickLanguage(_ s: NSMenuItem) { if let c = s.representedObject as? String { ctl.selectLanguage(c) } }
    @objc func toggleFromMenu() { ctl.send(DC_EV_HOTKEY) }
    @objc func copyRecent(_ s: NSMenuItem) {
        let r = ctl.machine.recents
        if r.indices.contains(s.tag) { Inserter.copyOnly(r[s.tag]); copiedIndex = s.tag
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.copiedIndex = nil } }
    }
    @objc func clearRecents() { ctl.machine.clearRecents() }
    @objc func toggleSpace() { Settings.trailingSpace.toggle() }
    func punctMenu() -> NSMenuItem {
        let item = NSMenuItem(title: T.Strings.menuPunct, action: nil, keyEquivalent: ""); let m = NSMenu(); m.autoenablesItems = false
        let bits = Settings.punctBits, mode = punctMode(bits: bits)
        for (md, title) in [(PunctMode.asRecognized, T.Strings.punctAsIs), (.noFinalPeriod, T.Strings.punctNoFinal), (.none, T.Strings.punctNone)] {
            let it = NSMenuItem(title: title, action: #selector(pickPunctMode(_:)), keyEquivalent: ""); it.target = self
            it.tag = punctBits(for: md, current: bits); it.state = mode == md ? .on : .off; m.addItem(it)
        }
        if mode == .custom { let c = NSMenuItem(title: T.Strings.punctCustom, action: nil, keyEquivalent: ""); c.state = .on; c.isEnabled = false; m.addItem(c) }
        m.addItem(.separator())
        let boxes: [(PunctBit, String)] = [(.final, T.Strings.punctFinal), (.inner, T.Strings.punctInner), (.commas, T.Strings.punctCommas), (.questionExclaim, T.Strings.punctQE), (.dashColon, T.Strings.punctDash), (.capital, T.Strings.punctCapital)]
        for (bit, title) in boxes {
            let it = NSMenuItem(title: title, action: #selector(togglePunct(_:)), keyEquivalent: ""); it.target = self
            it.tag = bit.rawValue; it.state = bits & bit.rawValue != 0 ? .on : .off; m.addItem(it)
        }
        item.submenu = m; return item
    }
    @objc func pickPunctMode(_ s: NSMenuItem) { Settings.punctBits = s.tag; AppLog.i("punctuation: mode \(punctMode(bits: s.tag)) bits=\(s.tag)") }
    @objc func togglePunct(_ s: NSMenuItem) {
        guard let bit = PunctBit(rawValue: s.tag) else { return }
        Settings.punctBits = punctToggled(Settings.punctBits, bit); AppLog.i("punctuation: bits=\(Settings.punctBits)")
    }
    func soundMenu() -> NSMenuItem {
        let item = NSMenuItem(title: T.Strings.menuSound, action: nil, keyEquivalent: ""); let m = NSMenu(); m.autoenablesItems = false
        let sets: [(String, String)] = [("default", T.Strings.soundDefault), ("walkie", T.Strings.soundWalkie), ("click", T.Strings.soundClick), ("glass", T.Strings.soundGlass), ("off", T.Strings.soundOff)]
        for (id, title) in sets {
            if id == "off" { m.addItem(.separator()) }
            let it = NSMenuItem(title: title, action: #selector(pickSoundSet(_:)), keyEquivalent: ""); it.target = self; it.representedObject = id
            it.state = Settings.soundSet == id ? .on : .off; m.addItem(it)
        }
        item.submenu = m; return item
    }
    @objc func pickSoundSet(_ s: NSMenuItem) {
        guard let id = s.representedObject as? String else { return }
        Settings.soundSet = id; ctl.previewSounds(id)
    }
    func uiLanguageMenu() -> NSMenuItem {
        let item = NSMenuItem(title: T.Strings.menuUILanguage, action: nil, keyEquivalent: ""); let m = NSMenu(); m.autoenablesItems = false
        for (id, title) in [("auto", T.Strings.uiAuto), ("ru", T.Strings.uiRu), ("en", T.Strings.uiEn)] {
            let it = NSMenuItem(title: title, action: #selector(pickUILanguage(_:)), keyEquivalent: ""); it.target = self; it.representedObject = id
            it.state = Settings.uiLanguage == id ? .on : .off; m.addItem(it)
        }
        item.submenu = m; return item
    }
    @objc func pickUILanguage(_ s: NSMenuItem) {
        guard let id = s.representedObject as? String else { return }
        Settings.uiLanguage = id; Loc.reload(); onboarding.resetForLanguage()
        AppLog.i("interface language: \(id) → \(Loc.current.rawValue)")
    }
    @objc func toggleLogin() {
        do { if SMAppService.mainApp.status == .enabled { try SMAppService.mainApp.unregister() } else { try SMAppService.mainApp.register() } }
        catch { AppLog.e("login item: \(error.localizedDescription)") }
        AppLog.i("login item: \(String(describing: SMAppService.mainApp.status))")
    }
    @objc func checkUpdates() { updater.checkForUpdates() }
    @objc func toggleAutoUpdate() { updater.automatic.toggle() }
    @objc func showPerms() { onboarding.show() }
    /// Текст «О программе» со ссылкой на репозиторий.
    func aboutCredits(string: String) -> NSAttributedString {
        let a = NSMutableAttributedString(string: string, attributes: [.font: NSFont.systemFont(ofSize: 11), .foregroundColor: NSColor.labelColor])
        let url = "https://github.com/itndot/dictator"
        let r = (string as NSString).range(of: url)
        if r.location != NSNotFound { a.addAttribute(.link, value: URL(string: url)!, range: r) }
        let site = (string as NSString).range(of: Brand.url)
        if site.location != NSNotFound { a.addAttribute(.link, value: URL(string: Brand.url)!, range: site) }
        // Фирменный знак «it&.»: амперсанд всегда синий, знак ведёт на сайт команды.
        let brand = (string as NSString).range(of: "it&.")
        if brand.location != NSNotFound {
            a.addAttribute(.foregroundColor, value: NSColor(hex: Brand.blue), range: NSRange(location: brand.location + 2, length: 1))
        }
        return a
    }
    @objc func about() {
        NSApp.activate(ignoringOtherApps: true)
        NSApp.orderFrontStandardAboutPanel(options: [.applicationName: "Dictator", .applicationVersion: (Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String) ?? "", .credits: aboutCredits(string: T.Strings.aboutBrand + "\n" + T.Strings.aboutBody)])
    }
    // MARK: обучение клавише
    var learnTimer: DispatchWorkItem?

    @objc func assignKey() { startLearning() }

    func startLearning() {
        let hk = HotkeyShared.shared
        var pre = learnPrecondition(axTrusted: AXIsProcessTrusted(), tapActive: hotkey.isActive, listenOK: CGPreflightListenEventAccess())
        if pre != .ok && pre != .needAccessibility { hotkey.start(); pre = learnPrecondition(axTrusted: AXIsProcessTrusted(), tapActive: hotkey.isActive, listenOK: CGPreflightListenEventAccess()) }
        AppLog.i("key learning: started (\(pre))")
        guard pre == .ok else { showLearnPrecondition(pre); return }
        hk.learnSaw.store(false, ordering: .relaxed)
        hk.learn.store(true, ordering: .relaxed)
        learnDeadline = Date().addingTimeInterval(T.Limits.learnTimeoutSeconds)
        showLearnPrompt()
        learnTick?.invalidate()
        learnTick = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            guard let self, HotkeyShared.shared.learn.load(ordering: .relaxed), self.learnPromptWork == nil else { return }
            self.showLearnPrompt()
        }
        learnTimer?.cancel()
        let w = DispatchWorkItem { [weak self] in
            guard let self else { return }
            if learnTimeoutKind(sawAnyEvent: hk.learnSaw.load(ordering: .relaxed)) == .noEvents { AppLog.w("key learning: in \(Int(T.Limits.learnTimeoutSeconds)) s no events arrived — the system kept the key or permissions are missing"); self.stopLearning(); self.learnFailed() }
            else {   // события доходят, но подходящей клавиши не было — ждём ещё, но не бесконечно
                let w2 = DispatchWorkItem { [weak self] in AppLog.i("key learning: timed out"); self?.stopLearning(); self?.ctl.overlay.hide() }
                self.learnTimer = w2; DispatchQueue.main.asyncAfter(deadline: .now() + 50, execute: w2)
            }
        }
        learnTimer = w
        DispatchQueue.main.asyncAfter(deadline: .now() + T.Limits.learnTimeoutSeconds, execute: w)
    }

    private var learnDeadline = Date()
    private var learnTick: Timer?
    /// Подсказка с обратным отсчётом: пока ждём нажатия, видно сколько секунд осталось. Таймер живёт только во время обучения.
    private func showLearnPrompt() {
        let left = max(0, Int(ceil(learnDeadline.timeIntervalSinceNow)))
        let hk = HotkeyShared.shared
        let sawAny = hk.learnSaw.load(ordering: .relaxed)
        let text = learnPromptText(secondsLeft: sawAny ? nil : left, prompt: T.Strings.learnPrompt)
        ctl.overlay.show(.status(icon: "keyboard", color: T.Accent.info, text: text))
    }

    func stopLearning() {
        HotkeyShared.shared.learn.store(false, ordering: .relaxed)
        learnTimer?.cancel(); learnTimer = nil
        learnTick?.invalidate(); learnTick = nil
        learnPromptWork?.cancel(); learnPromptWork = nil
    }

    func applyHotkey(code: Int, mods: Int) {
        let hk = HotkeyShared.shared
        Settings.hotkeyCode = code; Settings.hotkeyMods = mods; Settings.auxKeyCode = -1
        hk.keyCode.store(code, ordering: .relaxed); hk.keyMods.store(mods, ordering: .relaxed); hk.auxCode.store(-1, ordering: .relaxed)
    }

    func finishLearning(_ r: LearnResult) {
        guard HotkeyShared.shared.learn.load(ordering: .relaxed) else { return }
        let hk = HotkeyShared.shared
        switch r {
        case .cancelled: AppLog.i("key learning: cancelled (Esc)"); stopLearning(); ctl.overlay.hide(); return
        case .rejected:
            AppLog.i("key learning: plain key rejected (types text)")
            ctl.overlay.show(.status(icon: "exclamationmark.triangle.fill", color: T.Accent.warning, text: T.Strings.learnRejectText))
            learnPromptWork?.cancel()
            let w = DispatchWorkItem { [weak self] in self?.learnPromptWork = nil; if HotkeyShared.shared.learn.load(ordering: .relaxed) { self?.showLearnPrompt() } }
            learnPromptWork = w; DispatchQueue.main.asyncAfter(deadline: .now() + 3, execute: w)
            return
        case .rare(let code):
            stopLearning(); ctl.overlay.hide()
            AppLog.i("key learning: rare key — confirmation requested")
            NSApp.activate(ignoringOtherApps: true)
            let a = NSAlert(); a.messageText = T.Strings.learnRareTitle; a.informativeText = T.Strings.learnRareText
            a.addButton(withTitle: T.Strings.learnRareOK); a.addButton(withTitle: T.Strings.learnCancel)
            if a.runModal() == .alertFirstButtonReturn { applyHotkey(code: code, mods: 0); AppLog.i("key learning: accepted — \(KeyNames.describeCurrent()) (keycode=\(code))"); learnDoneHUD() }
            else { AppLog.i("key learning: confirmation declined") }
            return
        case .key(let code, let mods):
            stopLearning()
            applyHotkey(code: code, mods: mods)
            AppLog.i("key learning: accepted — \(KeyNames.describeCurrent()) (keycode=\(code), mods=0x\(String(mods, radix: 16)))")
        case .aux(let code):
            stopLearning()
            Settings.auxKeyCode = code; Settings.hotkeyCode = -1; Settings.hotkeyMods = 0
            hk.auxCode.store(code, ordering: .relaxed); hk.keyCode.store(-1, ordering: .relaxed); hk.keyMods.store(0, ordering: .relaxed)
            AppLog.i("key learning: accepted — system key #\(code)")
        }
        learnDoneHUD()
    }

    private func learnDoneHUD() {
        ctl.overlay.show(.status(icon: "checkmark", color: T.Accent.success, text: "\(T.Strings.learnDone): \(KeyNames.describeCurrent())"))
        ctl.overlay.hide(after: T.Hold.focusMs / 1000)
        onboarding.refreshKey()
    }

    func learnFailed() {
        ctl.overlay.hide()
        NSApp.activate(ignoringOtherApps: true)
        let a = NSAlert(); a.messageText = T.Strings.learnFailTitle; a.informativeText = T.Strings.learnFailText.replacingOccurrences(of: "{key}", with: KeyNames.describeCurrent())
        a.addButton(withTitle: "OK"); a.addButton(withTitle: T.Strings.learnOpenSettings)
        if a.runModal() == .alertSecondButtonReturn {
            NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.Keyboard-Settings.extension")!)
        }
    }

    /// Нет прав / тап не поднялся: сразу объясняем, а не ждём 10 с.
    func showLearnPrecondition(_ p: LearnPrecondition) {
        NSApp.activate(ignoringOtherApps: true)
        let a = NSAlert()
        switch p {
        case .needAccessibility:
            a.messageText = T.Strings.learnNeedAxTitle; a.informativeText = T.Strings.learnNeedAxText
            a.addButton(withTitle: T.Strings.openAccessSettings); a.addButton(withTitle: T.Strings.learnCancel)
            if a.runModal() == .alertFirstButtonReturn { onboarding.show(); NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!) }
        case .needInputMonitoring:
            a.messageText = T.Strings.learnNeedInputTitle; a.informativeText = T.Strings.learnNeedInputText
            a.addButton(withTitle: T.Strings.openInputSettings); a.addButton(withTitle: T.Strings.restartApp); a.addButton(withTitle: T.Strings.learnCancel)
            switch a.runModal() {
            case .alertFirstButtonReturn: NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")!)
            case .alertSecondButtonReturn: relaunch()
            default: break
            }
        case .needRestart:
            a.messageText = T.Strings.learnNeedRestartTitle; a.informativeText = T.Strings.learnNeedRestartText
            a.addButton(withTitle: T.Strings.restartApp); a.addButton(withTitle: T.Strings.learnCancel)
            if a.runModal() == .alertFirstButtonReturn { relaunch() }
        case .ok: break
        }
    }

    /// Перезапуск: дочерний sh переживает выход, ждёт секунду и открывает новую копию приложения.
    func relaunch() {
        AppLog.i("app relaunch requested by the user")
        AppLog.shared.flush()
        let p = Process(); p.executableURL = URL(fileURLWithPath: "/bin/sh")
        let envFlag = ProcessInfo.processInfo.environment["DICTATOR_NO_HOTKEY"] != nil ? "--env DICTATOR_NO_HOTKEY=1" : ""
        p.arguments = ["-c", "unset DICTATOR_TEST_RELAUNCH DICTATOR_TEST_LEARN DICTATOR_TEST_UPDATE; sleep 1; /usr/bin/open -n \(envFlag) \"$0\"", Bundle.main.bundlePath]
        try? p.run()
        NSApp.terminate(nil)
    }

    // MARK: лог и отчёт
    func logStartup(migrated: MigrationResult) {
        let i = Bundle.main.infoDictionary ?? [:]
        var u = utsname(); uname(&u)
        let arch = withUnsafePointer(to: &u.machine) { $0.withMemoryRebound(to: CChar.self, capacity: 256) { String(cString: $0) } }
        try? FileManager.default.removeItem(at: AppLog.shared.dir.appendingPathComponent("keys.log"))   // старый диагностический лог
        AppLog.i("launch: Dictator \(i["CFBundleShortVersionString"] ?? "?") (build \(i["CFBundleVersion"] ?? "?")), \(Bundle.main.bundleIdentifier ?? "?"), macOS \(ProcessInfo.processInfo.operatingSystemVersionString), \(Report.hwModel()), \(arch), system language \(Locale.preferredLanguages.first ?? "?")")
        AppLog.i("settings: dictation language \(Settings.language), \(KeyNames.describeCurrent()) (keycode=\(Settings.hotkeyCode), mods=0x\(String(Settings.hotkeyMods, radix: 16)), aux=\(Settings.auxKeyCode)), login item \(String(describing: SMAppService.mainApp.status))" + (migrated.copied > 0 ? ", settings migrated from the old id: \(migrated.copied)" : ""))
    }

    func logPermissions(_ why: String) {
        let ax = AXIsProcessTrusted(), mic = AVCaptureDevice.authorizationStatus(for: .audio)
        let cur = (ax: ax, mic: mic == .authorized)
        if let l = lastPerm, l == cur, why != "launch" { return }
        lastPerm = cur
        AppLog.i("permissions (\(why)): Accessibility=\(ax ? "yes" : "no"), Microphone=\(["unknown", "restricted", "denied", "yes"][Int(mic.rawValue) % 4]), Input Monitoring=\(CGPreflightListenEventAccess() ? "yes" : "no"), event tap=\(hotkey.isActive ? "running" : "no")")
    }

    @objc func showLog() {
        AppLog.shared.flush()
        if FileManager.default.fileExists(atPath: AppLog.shared.url.path) { NSWorkspace.shared.activateFileViewerSelecting([AppLog.shared.url]) }
        else { NSWorkspace.shared.open(AppLog.shared.dir) }
    }

    @objc func makeReport() {
        NSApp.activate(ignoringOtherApps: true)
        let a = NSAlert()
        if let z = buildReport() {
            AppLog.i("report collected: \(z.lastPathComponent)")
            a.messageText = T.Strings.reportDoneTitle; a.informativeText = T.Strings.reportDoneText; a.runModal()
            NSWorkspace.shared.activateFileViewerSelecting([z])
        } else {
            a.messageText = T.Strings.reportFailed; a.runModal()
        }
    }

    func buildReport() -> URL? {
        Report.build(permissions: (ax: AXIsProcessTrusted(), mic: AVCaptureDevice.authorizationStatus(for: .audio) == .authorized, listen: CGPreflightListenEventAccess(), tap: hotkey.isActive),
                     secure: secure?.title, loginStatus: String(describing: SMAppService.mainApp.status))
    }

    @objc func quit() { NSApp.terminate(nil) }
}

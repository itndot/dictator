import AppKit
import UniformTypeIdentifiers

/// Можно ли расшифровывать этот файл (аудио, видео).
func isMediaFile(_ u: URL) -> Bool {
    guard let t = try? u.resourceValues(forKeys: [.contentTypeKey]).contentType else { return false }
    return t.conforms(to: .audio) || t.conforms(to: .movie) || t.conforms(to: .audiovisualContent)
}

private let brandBlue = NSColor(hex: Brand.blue)

/// Тонкий прогресс-бар: фирменный голубой, дорожка — системный цвет (работает в светлой и тёмной теме).
final class SlimProgressView: NSView {
    var value: Double = 0 { didSet { needsDisplay = true } }
    var indeterminate = false { didSet { needsDisplay = true } }
    override var intrinsicContentSize: NSSize { NSSize(width: NSView.noIntrinsicMetric, height: 8) }
    override func draw(_ dirtyRect: NSRect) {
        let r = bounds.insetBy(dx: 0, dy: 0)
        NSColor.quaternaryLabelColor.setFill(); NSBezierPath(roundedRect: r, xRadius: 4, yRadius: 4).fill()
        let w = indeterminate ? r.width * 0.3 : max(r.height, r.width * CGFloat(min(max(value, 0), 1)))
        let x = indeterminate ? (r.width - w) * CGFloat(0.5 + 0.5 * sin(Date.timeIntervalSinceReferenceDate * 3)) : 0
        brandBlue.setFill(); NSBezierPath(roundedRect: NSRect(x: x, y: 0, width: w, height: r.height), xRadius: 4, yRadius: 4).fill()
    }
}

/// Зона перетаскивания: пунктирная рамка, иконка, подпись и кнопка выбора файла.
final class DropZoneView: NSView {
    var onDrop: ((URL) -> Void)?
    var onChoose: (() -> Void)?
    private var hot = false { didSet { needsDisplay = true; title.stringValue = hot ? T.Strings.tfDropHere : T.Strings.tfDropTitle } }
    private let title = NSTextField(labelWithString: T.Strings.tfDropTitle)

    init() {
        super.init(frame: .zero)
        registerForDraggedTypes([.fileURL])
        let icon = NSImageView(image: NSImage(systemSymbolName: "waveform.badge.plus", accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: 46, weight: .light)) ?? NSImage())
        icon.contentTintColor = brandBlue
        title.font = .systemFont(ofSize: 17, weight: .semibold)
        let hint = NSTextField(wrappingLabelWithString: T.Strings.tfDropHint)
        hint.font = .systemFont(ofSize: 12); hint.textColor = .secondaryLabelColor; hint.alignment = .center
        let b = NSButton(title: T.Strings.tfChoose, target: self, action: #selector(choose)); b.bezelStyle = .rounded; b.controlSize = .large
        b.keyEquivalent = "\r"
        let st = NSStackView(views: [icon, title, hint, b]); st.orientation = .vertical; st.alignment = .centerX; st.spacing = 10
        st.setCustomSpacing(18, after: hint)
        st.translatesAutoresizingMaskIntoConstraints = false; addSubview(st)
        NSLayoutConstraint.activate([st.centerXAnchor.constraint(equalTo: centerXAnchor), st.centerYAnchor.constraint(equalTo: centerYAnchor), st.widthAnchor.constraint(lessThanOrEqualTo: widthAnchor, constant: -60)])
    }
    required init?(coder: NSCoder) { nil }
    @objc private func choose() { onChoose?() }

    override func draw(_ dirtyRect: NSRect) {
        let r = bounds.insetBy(dx: 1, dy: 1)
        let path = NSBezierPath(roundedRect: r, xRadius: 14, yRadius: 14)
        (hot ? brandBlue.withAlphaComponent(0.10) : NSColor.labelColor.withAlphaComponent(0.035)).setFill(); path.fill()
        (hot ? brandBlue : NSColor.tertiaryLabelColor).setStroke()
        path.lineWidth = hot ? 2 : 1.5; path.setLineDash([7, 5], count: 2, phase: 0); path.stroke()
    }
    private func media(_ i: NSDraggingInfo) -> URL? {
        (i.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL])?.first(where: isMediaFile)
    }
    override func draggingEntered(_ s: NSDraggingInfo) -> NSDragOperation { if media(s) != nil { hot = true; return .copy }; return [] }
    override func draggingExited(_ s: NSDraggingInfo?) { hot = false }
    override func draggingEnded(_ s: NSDraggingInfo) { hot = false }
    override func performDragOperation(_ s: NSDraggingInfo) -> Bool { hot = false; guard let u = media(s) else { return false }; onDrop?(u); return true }
}

/// Корневой вид окна: принимает файл, брошенный в любое состояние (пусто, прогресс, результат).
final class DropRootView: NSView {
    var onDrop: ((URL) -> Void)?
    override init(frame: NSRect) { super.init(frame: frame); registerForDraggedTypes([.fileURL]) }
    required init?(coder: NSCoder) { nil }
    private func media(_ i: NSDraggingInfo) -> URL? {
        (i.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL])?.first(where: isMediaFile)
    }
    override func draggingEntered(_ s: NSDraggingInfo) -> NSDragOperation { media(s) == nil ? [] : .copy }
    override func performDragOperation(_ s: NSDraggingInfo) -> Bool { guard let u = media(s) else { return false }; onDrop?(u); return true }
}

/// Окно расшифровки файла: пусто → прогресс → результат (или ошибка). Одно окно на приложение.
final class TranscribeWindow: NSObject, NSWindowDelegate {
    enum Mode { case empty, working, result, failed }
    let window: NSWindow
    private let ctl: Controller
    private(set) var mode: Mode = .empty
    private var job: FileJob?
    private var url: URL?
    private var transcript: CoreTranscript?
    private var saved = false
    private var duration = 0.0
    private var startedAt = Date()
    private var paused = false
    private var pausedSince: Date?
    private var pausedTotal: TimeInterval = 0
    private var statusBeforePause = ""
    /// Статус работы; пока идёт пауза, он запоминается и вернётся после неё.
    private func setStatus(_ s: String) { if paused { statusBeforePause = s } else { statusLabel.stringValue = s } }

    private let root = DropRootView()
    private let drop = DropZoneView()
    private let fileIcon = NSImageView()
    private let nameLabel = NSTextField(labelWithString: "")
    private let infoLabel = NSTextField(labelWithString: "")
    private let statusLabel = NSTextField(wrappingLabelWithString: "")
    private let bar = SlimProgressView()
    private let percentLabel = NSTextField(labelWithString: "")
    private let etaLabel = NSTextField(labelWithString: "")
    private let cancelButton = NSButton()
    private let work = NSStackView()
    private let scroll = NSTextView.scrollableTextView()
    private let seg = NSSegmentedControl()
    private let stampBox = NSButton(checkboxWithTitle: T.Strings.tfTimestamps, target: nil, action: nil)
    private let copyButton = NSButton()
    private let saveButton = NSButton()
    private let newButton = NSButton()
    private let resultBox = NSStackView()
    // выбор языка файла (не трогает язык диктовки)
    private let langLabel = NSTextField(labelWithString: T.Strings.tfLangLabel)
    private let langPopup = NSPopUpButton(frame: .zero, pullsDown: false)
    private let redoButton = NSButton()
    private let langHint = NSTextField(labelWithString: T.Strings.tfLangAutoTip)
    private let langBar = NSStackView()
    private var usedLang: String?
    private var usedSource: FileLangSource = .chosen
    private var madeWith: String?     // выбор в списке, с которым запущена последняя расшифровка (nil — «Авто»)
    private var textView: NSTextView { scroll.documentView as! NSTextView }
    var onChooseFile: (() -> Void)?
    var onDropFile: ((URL) -> Void)?

    init(ctl: Controller) {
        self.ctl = ctl
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 700, height: 560), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        super.init()
        window.title = T.Strings.tfTitle
        window.isReleasedWhenClosed = false
        window.minSize = NSSize(width: 560, height: 420)
        window.delegate = self
        build()
        window.center()
        setMode(.empty)
    }

    private func label(_ l: NSTextField, _ size: CGFloat, _ weight: NSFont.Weight = .regular, _ color: NSColor = .labelColor) {
        l.font = .systemFont(ofSize: size, weight: weight); l.textColor = color
    }

    private func build() {
        // пусто
        drop.onDrop = { [weak self] u in self?.onDropFile?(u) }
        drop.onChoose = { [weak self] in self?.onChooseFile?() }
        root.onDrop = { [weak self] u in self?.onDropFile?(u) }

        // шапка (имя файла, сведения) — общая для прогресса и результата
        fileIcon.imageScaling = .scaleProportionallyUpOrDown
        fileIcon.widthAnchor.constraint(equalToConstant: 40).isActive = true; fileIcon.heightAnchor.constraint(equalToConstant: 40).isActive = true
        label(nameLabel, 15, .semibold); nameLabel.lineBreakMode = .byTruncatingMiddle
        label(infoLabel, 12, .regular, .secondaryLabelColor)
        let titles = NSStackView(views: [nameLabel, infoLabel]); titles.orientation = .vertical; titles.alignment = .leading; titles.spacing = 2
        let header = NSStackView(views: [fileIcon, titles]); header.orientation = .horizontal; header.spacing = 12; header.alignment = .centerY

        // прогресс
        label(statusLabel, 12, .regular, .secondaryLabelColor)
        percentLabel.font = .monospacedDigitSystemFont(ofSize: 28, weight: .semibold)
        label(etaLabel, 12, .regular, .secondaryLabelColor); etaLabel.alignment = .right
        cancelButton.title = T.Strings.tfCancel; cancelButton.bezelStyle = .rounded; cancelButton.target = self; cancelButton.action = #selector(cancelPressed)
        cancelButton.keyEquivalent = "\u{1b}"
        let pctRow = NSStackView(views: [percentLabel, NSView(), etaLabel]); pctRow.orientation = .horizontal; pctRow.alignment = .lastBaseline
        work.orientation = .vertical; work.alignment = .leading; work.spacing = 10
        for v in [pctRow, bar, statusLabel] as [NSView] { work.addArrangedSubview(v); v.widthAnchor.constraint(equalTo: work.widthAnchor).isActive = true }
        work.addArrangedSubview(cancelButton); work.setCustomSpacing(18, after: statusLabel)

        // результат
        seg.segmentCount = 5; seg.segmentStyle = .rounded; seg.trackingMode = .selectOne
        for (i, t) in [T.Strings.tfSegTxt, T.Strings.tfSegMd, T.Strings.tfSegSrt, T.Strings.tfSegVtt, T.Strings.tfSegJson].enumerated() { seg.setLabel(t, forSegment: i) }
        seg.selectedSegment = min(max(Settings.fileFormat, 0), 4); seg.target = self; seg.action = #selector(formatChanged)
        stampBox.state = Settings.fileTimestamps ? .on : .off; stampBox.target = self; stampBox.action = #selector(formatChanged)
        let fmtRow = NSStackView(views: [seg, stampBox]); fmtRow.orientation = .horizontal; fmtRow.spacing = 14
        let tv = textView
        tv.isEditable = false; tv.isSelectable = true; tv.isRichText = false; tv.drawsBackground = false
        tv.textContainerInset = NSSize(width: 14, height: 12); tv.font = .systemFont(ofSize: 14)
        scroll.hasVerticalScroller = true; scroll.drawsBackground = false; scroll.borderType = .noBorder
        scroll.wantsLayer = true; scroll.layer?.cornerRadius = 10; scroll.layer?.borderWidth = 1
        scroll.heightAnchor.constraint(greaterThanOrEqualToConstant: 180).isActive = true
        newButton.title = T.Strings.tfChoose; newButton.bezelStyle = .rounded; newButton.target = self; newButton.action = #selector(newPressed)
        copyButton.title = T.Strings.tfCopy; copyButton.bezelStyle = .rounded; copyButton.target = self; copyButton.action = #selector(copyPressed)
        saveButton.title = T.Strings.tfSave; saveButton.bezelStyle = .rounded; saveButton.target = self; saveButton.action = #selector(savePressed)
        saveButton.keyEquivalent = "\r"
        let btns = NSStackView(views: [newButton, NSView(), copyButton, saveButton]); btns.orientation = .horizontal; btns.spacing = 8
        resultBox.orientation = .vertical; resultBox.alignment = .leading; resultBox.spacing = 12
        for v in [fmtRow, scroll, btns] as [NSView] { resultBox.addArrangedSubview(v) }
        scroll.widthAnchor.constraint(equalTo: resultBox.widthAnchor).isActive = true; btns.widthAnchor.constraint(equalTo: resultBox.widthAnchor).isActive = true

        let col = NSStackView(views: [header, work, resultBox]); col.orientation = .vertical; col.alignment = .leading; col.spacing = 18
        col.translatesAutoresizingMaskIntoConstraints = false
        for v in [drop, col] as [NSView] { root.addSubview(v) }
        drop.translatesAutoresizingMaskIntoConstraints = false
        let pad: CGFloat = 24
        NSLayoutConstraint.activate([
            drop.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: pad), drop.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -pad),
            drop.topAnchor.constraint(equalTo: root.topAnchor, constant: pad),
            col.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: pad), col.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -pad),
            col.topAnchor.constraint(equalTo: root.topAnchor, constant: pad),
            header.widthAnchor.constraint(equalTo: col.widthAnchor), work.widthAnchor.constraint(equalTo: col.widthAnchor), resultBox.widthAnchor.constraint(equalTo: col.widthAnchor),
        ])
        // строка выбора языка файла: видна, пока не идёт расшифровка
        langPopup.target = self; langPopup.action = #selector(langChanged); langPopup.controlSize = .regular
        langPopup.toolTip = T.Strings.tfLangAutoTip
        redoButton.title = T.Strings.tfRedo; redoButton.bezelStyle = .rounded; redoButton.target = self; redoButton.action = #selector(redoPressed)
        label(langLabel, 13, .regular, .secondaryLabelColor); label(langHint, 12, .regular, .secondaryLabelColor)
        let langRow = NSStackView(views: [langLabel, langPopup, redoButton]); langRow.orientation = .horizontal; langRow.spacing = 8; langRow.alignment = .centerY
        langBar.orientation = .vertical; langBar.alignment = .leading; langBar.spacing = 4
        langBar.addArrangedSubview(langRow); langBar.addArrangedSubview(langHint)
        langBar.translatesAutoresizingMaskIntoConstraints = false; root.addSubview(langBar)
        NSLayoutConstraint.activate([
            langBar.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: pad), langBar.trailingAnchor.constraint(lessThanOrEqualTo: root.trailingAnchor, constant: -pad),
            langBar.bottomAnchor.constraint(equalTo: root.bottomAnchor, constant: -16),
            drop.bottomAnchor.constraint(equalTo: langBar.topAnchor, constant: -14),
            col.bottomAnchor.constraint(equalTo: langBar.topAnchor, constant: -14),
        ])
        window.contentView = root
        col.setContentHuggingPriority(.defaultLow, for: .vertical)
        updateBorder()
    }

    private func updateBorder() { scroll.layer?.borderColor = NSColor.separatorColor.cgColor }

    private func setMode(_ m: Mode) {
        mode = m
        drop.isHidden = m != .empty
        let showHeader = m != .empty
        for v in root.subviews where v is NSStackView && v !== langBar { v.isHidden = !showHeader }
        langBar.isHidden = m == .working
        reloadLanguages(); updateRedo()
        work.isHidden = !(m == .working || m == .failed)
        resultBox.isHidden = m != .result
        cancelButton.isHidden = m != .working
        bar.isHidden = m != .working; percentLabel.isHidden = m != .working; etaLabel.isHidden = m != .working
        updateBorder()
    }

    func show() { NSApp.activate(ignoringOtherApps: true); window.makeKeyAndOrderFront(nil) }

    /// Есть результат, который не сохраняли и не копировали.
    var hasUnsavedResult: Bool { mode == .result && !saved }
    var isWorking: Bool { mode == .working }
    var progressFraction: Double { bar.value }

    func showEmpty() { setMode(.empty) }

    /// Начинает расшифровку файла (проверки — у вызывающего).
    func begin(url: URL, visible: Bool = true) {
        self.url = url; transcript = nil; saved = false; duration = 0; startedAt = Date()
        usedLang = nil; usedSource = .chosen; madeWith = selectedLanguage
        let job = FileJob(url: url, language: selectedLanguage); self.job = job
        nameLabel.stringValue = url.lastPathComponent
        fileIcon.image = NSWorkspace.shared.icon(forFile: url.path)
        statusLabel.stringValue = T.Strings.tfReading; statusLabel.textColor = .secondaryLabelColor
        bar.indeterminate = true; bar.value = 0; percentLabel.stringValue = ""; etaLabel.stringValue = ""
        cancelButton.isEnabled = true
        updateInfo()
        setMode(.working)
        animateIndeterminate()
        job.onDuration = { [weak self] d in self?.duration = d; self?.updateInfo() }
        paused = false; pausedTotal = 0; pausedSince = nil
        job.onPause = { [weak self] on in self?.setPaused(on) }
        job.onLanguage = { [weak self] code, src in self?.usedLang = code; self?.usedSource = src; self?.updateInfo() }
        job.onStage = { [weak self] s in
            guard let self else { return }
            switch s {
            case .reading: self.setStatus(T.Strings.tfReading)
            case .detecting: self.setStatus(T.Strings.tfDetecting)
            case .loadingModel: self.setStatus(T.Strings.tfLoadingModel)
            case .recognizing:
                self.setStatus(T.Strings.tfProgress)
                self.startedAt = Date(); self.pausedTotal = 0; self.pausedSince = self.paused ? Date() : nil   // время на паузе в оценку не входит
                if self.duration > 0 { self.bar.indeterminate = false; self.percentLabel.stringValue = "0%" }
            }
        }
        job.onProgress = { [weak self] pos in
            guard let self, self.duration > 0, !self.bar.indeterminate else { return }
            let f = min(max(pos / self.duration, 0), 1)
            self.bar.value = f; self.percentLabel.stringValue = "\(Int(f * 100))%"
            self.setStatus("\(T.Strings.tfProgress) \(clock(pos)) / \(clock(self.duration))")   // запоздавший отчёт не затирает статус паузы
            if self.paused { return }
            let el = Date().timeIntervalSince(self.startedAt) - self.pausedTotal
            if f > 0.02 && el > 2 { self.etaLabel.stringValue = "\(T.Strings.tfRemaining) \(clock(el * (1 - f) / f))" }
        }
        job.onFinish = { [weak self, weak job] r in if let self, self.job === job { self.finish(r) } }
        if visible { show() }
        ctl.startFileJob(job)
    }

    /// Диктовка идёт — расшифровка на паузе: показываем это, полоса и позиция остаются на месте, оценка не считает паузу.
    private func setPaused(_ on: Bool) {
        guard on != paused, mode == .working else { return }
        paused = on
        if on {
            pausedSince = Date()
            statusBeforePause = statusLabel.stringValue
            statusLabel.stringValue = T.Strings.tfPaused
            etaLabel.stringValue = ""
        } else {
            if let t = pausedSince { pausedTotal += Date().timeIntervalSince(t) }
            pausedSince = nil
            statusLabel.stringValue = statusBeforePause
        }
    }

    private func animateIndeterminate() {
        guard bar.indeterminate, mode == .working else { return }
        bar.needsDisplay = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.0 / 30) { [weak self] in self?.animateIndeterminate() }
    }

    private func langName(_ code: String) -> String {
        CoreRegistry.info(code).map { Loc.current == .ru ? $0.nameRu : $0.nameEn } ?? code
    }
    private func updateInfo() {
        var parts: [String] = []
        if duration > 0 { parts.append(clock(duration)) }
        if let l = usedLang {
            switch usedSource {
            case .chosen: parts.append(langName(l))
            case .detected: parts.append("\(langName(l)) — \(T.Strings.tfLangDetected)")
            case .fallback: parts.append("\(langName(l)) — \(T.Strings.tfLangFallback)")
            }
        }
        infoLabel.stringValue = parts.joined(separator: " · ")
    }

    // MARK: язык файла
    /// nil — «Авто».
    private var selectedLanguage: String? { langPopup.selectedItem?.representedObject as? String }
    /// Языки со скачанной моделью; «Авто» — если их хотя бы два (иначе выбирать не из чего).
    private func reloadLanguages() {
        let keep = langPopup.numberOfItems > 0 ? selectedLanguage : nil
        var langs = ctl.engine.downloadedLanguages()
        let dict = Settings.language
        if !langs.contains(where: { $0.code.caseInsensitiveCompare(dict) == .orderedSame }), ctl.engine.hasModel(dict), let i = CoreRegistry.info(dict) { langs.append(i) }
        langs.sort { langName($0.code).localizedCaseInsensitiveCompare(langName($1.code)) == .orderedAscending }
        langPopup.removeAllItems()
        let auto = langs.count >= 2
        if auto { langPopup.addItem(withTitle: T.Strings.tfLangAuto); langPopup.lastItem?.representedObject = nil }
        for l in langs { langPopup.addItem(withTitle: langName(l.code)); langPopup.lastItem?.representedObject = l.code }
        if let k = keep, let i = langPopup.itemArray.firstIndex(where: { ($0.representedObject as? String) == k }) { langPopup.selectItem(at: i) }
        else if auto { langPopup.selectItem(at: 0) }
        else if let i = langPopup.itemArray.firstIndex(where: { ($0.representedObject as? String)?.caseInsensitiveCompare(dict) == .orderedSame }) { langPopup.selectItem(at: i) }
        updateRedo()
    }
    /// Подсказка про «Авто» и кнопка «Расшифровать заново» (когда выбран не тот язык, которым сделан показанный результат).
    private func updateRedo() {
        langHint.isHidden = !(selectedLanguage == nil && langPopup.itemArray.first?.representedObject == nil && langPopup.numberOfItems > 1)
        redoButton.isHidden = !(url != nil && (mode == .result || mode == .failed) && selectedLanguage != madeWith)
    }
    @objc private func langChanged() { updateRedo() }
    @objc private func redoPressed() { if let u = url { onDropFile?(u) } }

    private func finish(_ r: FileJobResult) {
        defer { updateRedo() }
        switch r {
        case .failed(let m):
            setMode(.failed); statusLabel.stringValue = m; statusLabel.textColor = NSColor(hex: T.Accent.error)
            newButtonToWork()
        case .cancelled:
            setMode(.failed); statusLabel.stringValue = T.Strings.tfCancelled; statusLabel.textColor = .secondaryLabelColor
            newButtonToWork()
        case .done(let tr):
            transcript = tr; updateInfo()
            if tr.count == 0 { setMode(.failed); statusLabel.stringValue = T.Strings.tfEmpty; statusLabel.textColor = .secondaryLabelColor; newButtonToWork(); return }
            setMode(.result); render()
        }
    }
    /// После ошибки/отмены нужен путь дальше: кнопка «Выбрать файл…» на месте «Отмены».
    private func newButtonToWork() {
        cancelButton.isHidden = false; cancelButton.isEnabled = true
        cancelButton.title = T.Strings.tfChoose; cancelButton.action = #selector(newPressed); cancelButton.keyEquivalent = "\r"
    }

    private var currentFormat: TranscriptFormat { TranscriptFormat(rawValue: max(seg.selectedSegment, 0)) ?? .txt }
    private func currentText() -> String {
        guard let tr = transcript else { return "" }
        let date = DateFormatter(); date.locale = Locale(identifier: "en_US_POSIX"); date.dateFormat = "yyyy-MM-dd"
        return tr.format(currentFormat, file: url?.lastPathComponent ?? "", date: date.string(from: Date()), timestamps: stampBox.state == .on, ru: Loc.current == .ru)
    }
    private func render() {
        stampBox.isHidden = currentFormat != .markdown
        let f = currentFormat
        textView.font = (f == .srt || f == .vtt || f == .json) ? .monospacedSystemFont(ofSize: 12, weight: .regular) : .systemFont(ofSize: 14)
        let para = NSMutableParagraphStyle(); para.lineSpacing = (f == .txt || f == .markdown) ? 4 : 1; para.paragraphSpacing = 0
        textView.textStorage?.setAttributedString(NSAttributedString(string: currentText(), attributes: [.font: textView.font!, .foregroundColor: NSColor.labelColor, .paragraphStyle: para]))
        textView.scrollToBeginningOfDocument(nil)
    }

    @objc private func formatChanged() {
        Settings.fileFormat = max(seg.selectedSegment, 0); Settings.fileTimestamps = stampBox.state == .on
        render()
    }
    @objc private func cancelPressed() {
        if mode == .working { job?.cancel(); cancelButton.isEnabled = false } else { onChooseFile?() }
    }
    @objc private func newPressed() { onChooseFile?() }
    @objc private func copyPressed() {
        Inserter.copyOnly(currentText()); saved = true
        copyButton.title = T.Strings.tfCopied
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { [weak self] in self?.copyButton.title = T.Strings.tfCopy }
    }
    @objc private func savePressed() {
        let f = currentFormat
        let panel = NSSavePanel()
        panel.nameFieldStringValue = (url?.deletingPathExtension().lastPathComponent ?? "transcript") + "." + f.fileExtension
        if let d = url?.deletingLastPathComponent() { panel.directoryURL = d }
        panel.canCreateDirectories = true
        if let ut = UTType(filenameExtension: f.fileExtension) { panel.allowedContentTypes = [ut] }
        let text = currentText()
        panel.beginSheetModal(for: window) { [weak self] r in
            guard r == .OK, let u = panel.url else { return }
            do { try text.write(to: u, atomically: true, encoding: .utf8); self?.saved = true }
            catch {
                AppLog.e("file transcription: save failed: \(error.localizedDescription)")
                let a = NSAlert(); a.messageText = T.Strings.tfErrSave; a.informativeText = error.localizedDescription; a.alertStyle = .warning
                if let w = self?.window { a.beginSheetModal(for: w) } else { a.runModal() }
            }
        }
    }

    /// Подтверждение перед заменой несохранённого результата; true — можно продолжать.
    func confirmReplace() -> Bool {
        guard hasUnsavedResult else { return true }
        show()
        let a = NSAlert(); a.messageText = T.Strings.tfNewTitle; a.informativeText = T.Strings.tfNewBody; a.alertStyle = .informational
        a.addButton(withTitle: T.Strings.tfNewGo); a.addButton(withTitle: T.Strings.tfCancel)
        return a.runModal() == .alertFirstButtonReturn
    }

    func windowWillClose(_ notification: Notification) {
        if mode == .working { job?.cancel() }
        job = nil; transcript = nil; langPopup.removeAllItems()   // язык файла каждый раз заново: «Авто»
        if mode != .empty { setMode(.empty) }
    }

    // MARK: для самопроверки
    func snapshot(to path: String) {
        guard let frame = window.contentView?.superview else { return }
        window.layoutIfNeeded(); frame.layoutSubtreeIfNeeded()
        guard let rep = frame.bitmapImageRepForCachingDisplay(in: frame.bounds) else { return }
        frame.cacheDisplay(in: frame.bounds, to: rep)
        try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
    }
    func selectFormat(_ f: TranscriptFormat, timestamps: Bool) { seg.selectedSegment = f.rawValue; stampBox.state = timestamps ? .on : .off; formatChanged() }
    /// Названия в списке языков файла (для проверки).
    var languageTitles: [String] { langPopup.itemTitles }
    /// Выбрать в списке язык по номеру — как это сделал бы пользователь (показывает «Расшифровать заново»).
    func selectLanguage(at i: Int) { langPopup.selectItem(at: i); langChanged() }
    var selectedLanguageIndex: Int { langPopup.indexOfSelectedItem }
    func setDark(_ dark: Bool) { window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua); updateBorder() }
}

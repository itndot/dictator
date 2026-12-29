import AppKit
import AVFoundation
import ServiceManagement

/// Окно первого запуска / прав (DESIGN.md §4). Опрос прав каждые 500 мс — ТОЛЬКО пока окно открыто.
final class OnboardingWindow: NSObject, NSWindowDelegate {
    private var window: NSWindow?
    private var poll: Timer?
    private var micRow: Row!, axRow: Row!
    private let readyBox = NSView()
    private let cardsBox = NSView()
    private var loginCheck: NSButton!
    var onFinished: (() -> Void)?
    var onAssign: (() -> Void)?
    var onPermChange: (() -> Void)?
    private var lastPerm: [Bool] = []
    private let keyLabel = NSTextField(labelWithString: "")
    var needInputMonitoring = false

    final class Row { let button = NSButton(); let done = NSStackView(); let title = NSTextField(labelWithString: ""); let sub = NSTextField(labelWithString: "") ; var card = NSView() }

    /// Язык интерфейса сменился: закрыть окно, при следующем показе оно соберётся заново.
    func resetForLanguage() { window?.orderOut(nil); window = nil }
    func show() {
        if window == nil { build() }
        refresh()
        NSApp.activate(ignoringOtherApps: true)
        window?.makeKeyAndOrderFront(nil)
        startPolling()
    }
    func close() { stopPolling(); window?.orderOut(nil) }
    func windowWillClose(_ n: Notification) { stopPolling() }

    private func startPolling() {
        guard poll == nil else { return }
        let t = Timer(timeInterval: T.Onboarding.pollMs / 1000, repeats: true) { [weak self] _ in self?.refresh() }
        t.tolerance = 0.1; RunLoop.main.add(t, forMode: .common); poll = t
    }
    private func stopPolling() { poll?.invalidate(); poll = nil }

    var micOK: Bool { AVCaptureDevice.authorizationStatus(for: .audio) == .authorized }
    var axOK: Bool { AXIsProcessTrusted() }

    private func build() {
        let W = cg(T.Onboarding.width), H = cg(T.Onboarding.height), m = cg(T.Onboarding.margin)
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: W, height: H), styleMask: [.titled, .closable, .fullSizeContentView], backing: .buffered, defer: false)
        w.titlebarAppearsTransparent = true; w.titleVisibility = .hidden; w.isReleasedWhenClosed = false; w.delegate = self
        w.standardWindowButton(.miniaturizeButton)?.isHidden = true; w.standardWindowButton(.zoomButton)?.isHidden = true
        w.isMovableByWindowBackground = true; w.center()
        let v = w.contentView!
        let iconView = NSImageView(frame: NSRect(x: m, y: H - m - 56 - 12, width: 56, height: 56))
        iconView.image = NSApp.applicationIconImage; v.addSubview(iconView)
        let title = NSTextField(wrappingLabelWithString: T.Strings.onbTitle)
        title.font = .systemFont(ofSize: 24, weight: .semibold); title.frame = NSRect(x: m, y: H - m - 56 - 12 - 38, width: W - 2 * m, height: 32); v.addSubview(title)
        let sub = NSTextField(wrappingLabelWithString: T.Strings.onbSubtitle)
        sub.font = .systemFont(ofSize: 14); sub.textColor = .secondaryLabelColor; sub.frame = NSRect(x: m, y: H - m - 56 - 12 - 38 - 44, width: W - 2 * m, height: 40); v.addSubview(sub)

        cardsBox.frame = NSRect(x: 0, y: 0, width: W, height: H - 200); v.addSubview(cardsBox)
        micRow = card(y: 96, symbol: "mic.fill", title: T.Strings.onbMicTitle, text: T.Strings.onbMicText, action: #selector(askMic), in: cardsBox, x: m)
        axRow = card(y: 0, symbol: "keyboard", title: T.Strings.onbAxTitle, text: T.Strings.onbAxText, action: #selector(askAX), in: cardsBox, x: m)

        readyBox.frame = NSRect(x: 0, y: 0, width: W, height: H - 200); readyBox.isHidden = true; v.addSubview(readyBox)
        keyLabel.alignment = .center; keyLabel.font = .monospacedSystemFont(ofSize: 24, weight: .semibold)
        keyLabel.wantsLayer = true; keyLabel.layer?.cornerRadius = 10; keyLabel.layer?.borderWidth = 1.5; keyLabel.layer?.borderColor = NSColor.separatorColor.cgColor
        keyLabel.stringValue = KeyNames.describeCurrent()
        keyLabel.frame = NSRect(x: (W - 220) / 2, y: 170, width: 220, height: 54); readyBox.addSubview(keyLabel)
        let rt = NSTextField(labelWithString: T.Strings.onbReadyTitle); rt.font = .systemFont(ofSize: 18, weight: .semibold); rt.alignment = .center
        rt.frame = NSRect(x: m, y: 142, width: W - 2 * m, height: 24); readyBox.addSubview(rt)
        let rx = NSTextField(wrappingLabelWithString: T.Strings.onbReadyText); rx.alignment = .center; rx.textColor = .secondaryLabelColor
        rx.frame = NSRect(x: m, y: 102, width: W - 2 * m, height: 36); readyBox.addSubview(rx)
        let assign = NSButton(title: T.Strings.onbKeyAssign, target: self, action: #selector(assignTapped)); assign.bezelStyle = .rounded
        assign.frame = NSRect(x: (W - 200) / 2, y: 72, width: 200, height: 28); readyBox.addSubview(assign)
        let start = NSButton(title: T.Strings.onbStart, target: self, action: #selector(finish)); start.bezelStyle = .rounded; start.keyEquivalent = "\r"
        start.frame = NSRect(x: (W - 120) / 2, y: 30, width: 120, height: 36); readyBox.addSubview(start)
        loginCheck = NSButton(checkboxWithTitle: T.Strings.onbLogin, target: nil, action: nil); loginCheck.state = .on
        loginCheck.frame = NSRect(x: (W - 230) / 2, y: 4, width: 230, height: 20); readyBox.addSubview(loginCheck)
        window = w
    }

    private func card(y: CGFloat, symbol: String, title: String, text: String, action: Selector, in box: NSView, x: CGFloat) -> Row {
        let r = Row()
        let c = NSView(frame: NSRect(x: x, y: y, width: cg(T.Onboarding.cardWidth), height: cg(T.Onboarding.cardHeight)))
        c.wantsLayer = true; c.layer?.cornerRadius = cg(T.Onboarding.cardRadius); c.layer?.backgroundColor = NSColor.quaternaryLabelColor.cgColor
        let im = NSImageView(frame: NSRect(x: 18, y: 32, width: 28, height: 28))
        im.image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: 22, weight: .regular)); im.contentTintColor = .labelColor
        c.addSubview(im)
        let t = NSTextField(labelWithString: title); t.font = .systemFont(ofSize: 14, weight: .semibold); t.frame = NSRect(x: 60, y: 46, width: 300, height: 20); c.addSubview(t)
        let s = NSTextField(wrappingLabelWithString: text); s.font = .systemFont(ofSize: 12); s.textColor = .secondaryLabelColor; s.frame = NSRect(x: 60, y: 16, width: 290, height: 30); c.addSubview(s)
        r.button.title = T.Strings.onbAllow; r.button.bezelStyle = .rounded; r.button.target = self; r.button.action = action
        r.button.frame = NSRect(x: c.frame.width - 104 - 16, y: 28, width: 104, height: 32); c.addSubview(r.button)
        r.title.stringValue = "✓ " + T.Strings.onbDone; r.title.textColor = NSColor(hex: T.Accent.success); r.title.font = .systemFont(ofSize: 13, weight: .medium)
        r.title.frame = NSRect(x: c.frame.width - 104 - 16, y: 34, width: 104, height: 20); r.title.alignment = .right; c.addSubview(r.title)
        box.addSubview(c); r.card = c
        return r
    }

    func refresh() {
        let mic = micOK, ax = axOK
        if lastPerm != [mic, ax] { if !lastPerm.isEmpty { onPermChange?() }; lastPerm = [mic, ax] }
        micRow.button.isHidden = mic; micRow.title.isHidden = !mic
        axRow.button.isHidden = ax; axRow.title.isHidden = !ax
        cardsBox.isHidden = mic && ax; readyBox.isHidden = !(mic && ax)
        if mic && ax { stopPolling() }
    }

    @objc private func askMic() {
        if AVCaptureDevice.authorizationStatus(for: .audio) == .notDetermined { AVCaptureDevice.requestAccess(for: .audio) { _ in } }
        else { open("Privacy_Microphone") }
        startPolling()
    }
    @objc private func askAX() {
        _ = AXIsProcessTrustedWithOptions([kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary)
        open("Privacy_Accessibility"); startPolling()
    }
    @objc private func assignTapped() { onAssign?() }
    func refreshKey() { keyLabel.stringValue = KeyNames.describeCurrent() }
    @objc private func finish() {
        if loginCheck.state == .on { try? SMAppService.mainApp.register() }
        close(); onFinished?()
    }
    private func open(_ p: String) { NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?\(p)")!) }
}

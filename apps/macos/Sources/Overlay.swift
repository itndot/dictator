import AppKit
import QuartzCore

/// Состояния плашки (DESIGN.md §1). Размеры/цвета/тайминги — только из T (tokens.json).
enum OverlayState: Equatable {
    case recording, processing
    case status(icon: String, color: String, text: String)
    case loading(String)
}

final class OverlayWindow: NSPanel {
    override func animationResizeTime(_ newFrame: NSRect) -> TimeInterval { T.Motion.resizeMs / 1000 }
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

/// Плашка внизу экрана. Не берёт фокус, клики проходят насквозь.
/// Таймер 60 fps существует ТОЛЬКО в состоянии .recording и пока плашка видна; остальные анимации — Core Animation.
final class OverlayPanel {
    private let panel: OverlayWindow
    private let vfx = NSVisualEffectView()
    private let tint = NSView()
    private let content = NSView()
    private let dot = CALayer()
    private let waveHost = NSView()
    private var bars: [CAGradientLayer] = []
    private let icon = NSImageView()
    private let label = NSTextField(labelWithString: "")
    private var timer: Timer?
    private var state: OverlayState = .recording
    private var generation = 0
    var levelProvider: (() -> Float)?
    var debugFrame: String { "panel \(panel.frame) vfx \(vfx.frame) label \(label.frame) scale \(panel.backingScaleFactor)" }

    // огибающая и состояние волн
    private var env: Float = 0
    private var envHistory: [Float] = Array(repeating: 0, count: 16)
    private var lastTick: CFTimeInterval = 0
    private var t0: CFTimeInterval = 0
    private let seeds: [Double] = (0..<Int(T.Wave.bars)).map { i in (sin(Double(i) * 12.9898) * 43758.5453).truncatingRemainder(dividingBy: 1).magnitude }
    private let omegas: [Double] = (0..<Int(T.Wave.bars)).map { i in 3.2 + 2.8 * ((sin(Double(i) * 78.233) * 12345.678).truncatingRemainder(dividingBy: 1).magnitude) }
    private let phases: [Double] = (0..<Int(T.Wave.bars)).map { i in 6.28 * ((sin(Double(i) * 39.346) * 9876.54).truncatingRemainder(dividingBy: 1).magnitude) }

    init() {
        let h = cg(T.Overlay.height)
        panel = OverlayWindow(contentRect: NSRect(x: 0, y: 0, width: cg(T.Overlay.widthListening), height: h),
                        styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        panel.isFloatingPanel = true
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        panel.isOpaque = false; panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.ignoresMouseEvents = true; panel.hidesOnDeactivate = false; panel.isReleasedWhenClosed = false

        let root = NSView(); root.wantsLayer = true
        root.layer?.shadowColor = NSColor(hex: T.Overlay.shadow).withAlphaComponent(1).cgColor
        root.layer?.shadowOpacity = Float(NSColor(hex: T.Overlay.shadow).alphaComponent)
        root.layer?.shadowRadius = cg(T.Overlay.shadowBlur) / 2
        root.layer?.shadowOffset = CGSize(width: 0, height: cg(T.Overlay.shadowY))
        panel.contentView = root

        vfx.material = .hudWindow; vfx.blendingMode = .behindWindow; vfx.state = .active
        vfx.appearance = NSAppearance(named: .darkAqua)
        vfx.wantsLayer = true; vfx.layer?.cornerRadius = cg(T.Overlay.radius); vfx.layer?.masksToBounds = true
        vfx.autoresizingMask = [.width, .height]
        root.addSubview(vfx)
        tint.wantsLayer = true; tint.layer?.backgroundColor = NSColor(hex: T.Overlay.fill).cgColor
        tint.layer?.cornerRadius = cg(T.Overlay.radius)
        tint.layer?.borderWidth = 1; tint.layer?.borderColor = NSColor(hex: T.Overlay.border).cgColor
        tint.autoresizingMask = [.width, .height]
        vfx.addSubview(tint)
        content.wantsLayer = true
        vfx.addSubview(content)

        dot.backgroundColor = NSColor(hex: T.Accent.record).cgColor
        dot.cornerRadius = cg(T.Overlay.recordDot) / 2
        content.layer?.addSublayer(dot)

        waveHost.wantsLayer = true
        content.addSubview(waveHost)
        for _ in 0..<Int(T.Wave.bars) {
            let g = CAGradientLayer()
            g.colors = [NSColor(hex: T.Wave.gradientTop).cgColor, NSColor(hex: T.Wave.gradientBottom).cgColor] // верх → низ (layer не flipped: y=1 сверху)
            g.startPoint = CGPoint(x: 0.5, y: 1); g.endPoint = CGPoint(x: 0.5, y: 0)
            g.cornerRadius = cg(T.Wave.radius)
            waveHost.layer?.addSublayer(g); bars.append(g)
        }
        icon.imageScaling = .scaleProportionallyDown
        content.addSubview(icon)
        label.textColor = NSColor(hex: T.Overlay.text)
        label.font = .systemFont(ofSize: cg(T.Overlay.fontSize), weight: .medium)
        label.lineBreakMode = .byTruncatingTail
        content.addSubview(label)
    }

    // MARK: показ
    func show(_ s: OverlayState) {
        generation += 1
        let wasVisible = panel.isVisible && panel.alphaValue > 0.01
        state = s
        let (w, _) = apply(s)
        let target = frame(width: w)
        if !wasVisible {
            var start = target; start.origin.y -= cg(T.Motion.enterRise)
            panel.setFrame(start, display: false)
            panel.alphaValue = 0
            panel.orderFrontRegardless()
            NSAnimationContext.runAnimationGroup { c in
                c.duration = T.Motion.enterMs / 1000; c.timingFunction = curve(T.Motion.enterCurve)
                panel.animator().alphaValue = 1
            }
            panel.setFrame(target, display: true, animate: true)
            scaleIn()
        } else {
            NSAnimationContext.runAnimationGroup { c in
                c.duration = T.Motion.resizeMs / 1000; c.timingFunction = curve(T.Motion.resizeCurve)
                panel.animator().alphaValue = 1
            }
            panel.setFrame(target, display: true, animate: true)
        }
        layoutContent(width: w)
        if case .recording = s { startTimer() } else { stopTimer() }
    }

    func hide(after delay: TimeInterval = 0) {
        let g = generation
        let work = { [weak self] in
            guard let self, self.generation == g, self.panel.isVisible else { return }
            self.stopTimer()
            var f = self.panel.frame; f.origin.y -= cg(T.Motion.exitDrop)
            NSAnimationContext.runAnimationGroup({ c in
                c.duration = T.Motion.exitMs / 1000; c.timingFunction = curve(T.Motion.exitCurve)
                self.panel.animator().alphaValue = 0
            }) { if self.generation == g { self.panel.orderOut(nil); self.removeAnimations() } }
        }
        if delay > 0 { DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work) } else { work() }
    }

    /// scale 0.92 → 1 вокруг центра плашки (Core Animation, без таймера).
    private func scaleIn() {
        guard let layer = panel.contentView?.layer else { return }
        let b = layer.bounds, a = CGPoint(x: layer.anchorPoint.x * b.width, y: layer.anchorPoint.y * b.height)
        let c = CGPoint(x: b.midX, y: b.midY)
        func tf(_ s: CGFloat) -> CATransform3D {
            var t = CATransform3DMakeTranslation(c.x - a.x, c.y - a.y, 0)
            t = CATransform3DScale(t, s, s, 1)
            return CATransform3DTranslate(t, a.x - c.x, a.y - c.y, 0)
        }
        let an = CABasicAnimation(keyPath: "transform")
        an.fromValue = NSValue(caTransform3D: tf(0.92)); an.toValue = NSValue(caTransform3D: CATransform3DIdentity)
        an.duration = T.Motion.enterMs / 1000; an.timingFunction = curve(T.Motion.enterCurve)
        layer.add(an, forKey: "scaleIn")
    }

    private func frame(width: CGFloat) -> NSRect {
        let mouse = NSEvent.mouseLocation
        let screen = NSScreen.screens.first { NSMouseInRect(mouse, $0.frame, false) } ?? NSScreen.main ?? NSScreen.screens[0]
        let minY = max(screen.visibleFrame.minY + cg(T.Overlay.bottomInset), screen.frame.minY + 20)
        return NSRect(x: (screen.frame.midX - width / 2).rounded(), y: minY.rounded(), width: width, height: cg(T.Overlay.height))
    }

    // MARK: содержимое
    private var showsWave = false, showsDot = false
    private func apply(_ s: OverlayState) -> (CGFloat, Bool) {
        var text = "", symbol: String?, color = T.Accent.info
        showsWave = false; showsDot = false
        removeAnimations()
        switch s {
        case .recording: showsWave = true; showsDot = true
        case .processing: text = T.Strings.processing; showsWave = false
        case .status(let i, let c, let t): symbol = i; color = c; text = t
        case .loading(let t): symbol = "arrow.down.circle"; color = T.Accent.info; text = t
        }
        label.stringValue = text; label.sizeToFit()
        waveHost.isHidden = !(showsWave || { if case .processing = s { return true }; return false }())
        dot.isHidden = !showsDot
        if let symbol {
            let cfg = NSImage.SymbolConfiguration(pointSize: cg(T.Overlay.iconSize), weight: .medium)
            icon.image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?.withSymbolConfiguration(cfg)
            icon.contentTintColor = NSColor(hex: color); icon.isHidden = false
        } else { icon.isHidden = true }
        var w: CGFloat
        switch s {
        case .recording: w = cg(T.Overlay.widthListening)
        case .processing: w = 156
        default:
            let iconW = symbol == nil ? 0 : cg(T.Overlay.iconSize) + cg(T.Overlay.iconGap)
            w = min(max(2 * cg(T.Overlay.padding) + iconW + label.frame.width, cg(T.Overlay.widthMin)), cg(T.Overlay.widthMax))
        }
        return (w, true)
    }

    private func layoutContent(width w: CGFloat) {
        let h = cg(T.Overlay.height), pad = cg(T.Overlay.padding)
        vfx.frame = NSRect(x: 0, y: 0, width: w, height: h)
        content.frame = NSRect(x: 0, y: 0, width: w, height: h)
        let barW = cg(T.Wave.barWidth), gap = cg(T.Wave.gap), n = CGFloat(bars.count)
        let waveW = n * barW + (n - 1) * gap
        CATransaction.begin(); CATransaction.setDisableActions(true)
        switch state {
        case .recording:
            dot.frame = CGRect(x: pad, y: (h - cg(T.Overlay.recordDot)) / 2, width: cg(T.Overlay.recordDot), height: cg(T.Overlay.recordDot))
            let pulse = CABasicAnimation(keyPath: "opacity")
            pulse.fromValue = 1; pulse.toValue = 0.45; pulse.duration = T.Overlay.recordDotPulseMs / 2000
            pulse.autoreverses = true; pulse.repeatCount = .infinity
            dot.add(pulse, forKey: "pulse")
            waveHost.frame = NSRect(x: pad + cg(T.Overlay.recordDot) + 12, y: 0, width: waveW, height: h)
            layoutBars(heights: Array(repeating: cg(T.Wave.minHeight), count: bars.count), opacity: 1)
        case .processing:
            // три пульсирующих столбика 3×12 pt + текст
            waveHost.frame = NSRect(x: pad, y: 0, width: 3 * barW + 2 * gap, height: h)
            for (i, b) in bars.enumerated() {
                b.isHidden = i >= 3
                b.frame = CGRect(x: CGFloat(i) * (barW + gap), y: (h - 12) / 2, width: barW, height: 12)
                let a = CABasicAnimation(keyPath: "transform.scale.y")
                a.fromValue = 0.45; a.toValue = 1; a.duration = 0.45; a.autoreverses = true; a.repeatCount = .infinity
                a.beginTime = CACurrentMediaTime() + Double(i) * 0.15
                a.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
                b.add(a, forKey: "pulse")
            }
            label.frame = NSRect(x: pad + 3 * barW + 2 * gap + cg(T.Overlay.iconGap) + 4, y: (h - label.frame.height) / 2, width: label.frame.width, height: label.frame.height)
        default:
            var x = pad
            if !icon.isHidden { icon.frame = NSRect(x: x, y: (h - cg(T.Overlay.iconSize)) / 2 - 1, width: cg(T.Overlay.iconSize), height: cg(T.Overlay.iconSize) + 2); x += cg(T.Overlay.iconSize) + cg(T.Overlay.iconGap) }
            label.frame = NSRect(x: x, y: (h - label.frame.height) / 2, width: min(label.frame.width, w - x - pad), height: label.frame.height)
        }
        if case .recording = state { label.frame = .zero }
        CATransaction.commit()
        if case .recording = state { for b in bars { b.isHidden = false } }
    }

    private func removeAnimations() { dot.removeAllAnimations(); bars.forEach { $0.removeAllAnimations() } }

    // MARK: волны (только пока записывается)
    private func startTimer() {
        guard timer == nil else { return }
        env = 0; envHistory = Array(repeating: 0, count: envHistory.count)
        lastTick = CACurrentMediaTime(); t0 = lastTick
        let t = Timer(timeInterval: 1 / T.Wave.fps, repeats: true) { [weak self] _ in self?.tick() }
        t.tolerance = 0.004
        RunLoop.main.add(t, forMode: .common)
        timer = t
    }
    private func stopTimer() { timer?.invalidate(); timer = nil }

    private func tick() {
        let now = CACurrentMediaTime(), dt = Float(now - lastTick); lastTick = now
        let rms = max(levelProvider?() ?? 0, 1e-6)
        let db = 20 * log10f(rms)
        let x = min(max((db + Float(T.Wave.dbFloor)) / Float(T.Wave.dbRange), 0), 1)
        let target = powf(x, Float(T.Wave.gamma))
        let tau = (target > env ? T.Wave.attackMs : T.Wave.releaseMs) / 1000
        env += (target - env) * (1 - expf(-dt / Float(tau)))
        envHistory.removeFirst(); envHistory.append(env)
        let t = now - t0
        let n = bars.count, mid = n / 2
        var raw = [Double](repeating: 0, count: n)
        let fpsMs = 1000 / T.Wave.fps
        for i in 0..<n {
            let delayFrames = Int((Double(abs(i - mid)) * T.Wave.delayPerBarMs / fpsMs).rounded())
            let lvl = Double(envHistory[max(0, envHistory.count - 1 - delayFrames)])
            let v = min(max(lvl * (0.68 + 0.22 * seeds[i] + 0.10 * sin(t * omegas[i] + phases[i])), 0), 1)
            raw[i] = v
        }
        var heights = [CGFloat](repeating: 0, count: n)
        let silent = env < 0.03
        let breath = 0.5 + 0.5 * sin(2 * .pi * t / (T.Wave.idleBreathMs / 1000))
        for i in 0..<n {
            let l = raw[max(0, i - 1)], r = raw[min(n - 1, i + 1)]
            let sm = 0.2 * l + 0.6 * raw[i] + 0.2 * r
            var h = T.Wave.minHeight + (T.Wave.maxHeight - T.Wave.minHeight) * sm
            if silent { h = T.Wave.idleMinHeight + (T.Wave.idleMaxHeight - T.Wave.idleMinHeight) * breath * (0.6 + 0.4 * seeds[i]) }
            heights[i] = cg(h)
        }
        let op = silent ? T.Wave.idleOpacityMin + (T.Wave.idleOpacityMax - T.Wave.idleOpacityMin) * breath : 1
        CATransaction.begin(); CATransaction.setDisableActions(true)
        layoutBars(heights: heights, opacity: op)
        CATransaction.commit()
    }

    private func layoutBars(heights: [CGFloat], opacity: Double) {
        let h = cg(T.Overlay.height), barW = cg(T.Wave.barWidth), gap = cg(T.Wave.gap)
        for (i, b) in bars.enumerated() {
            b.frame = CGRect(x: CGFloat(i) * (barW + gap), y: (h - heights[i]) / 2, width: barW, height: heights[i])
            b.opacity = Float(opacity)
        }
    }
}

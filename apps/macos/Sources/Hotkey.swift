import AppKit
import CoreGraphics
import Synchronization

/// Маска учитываемых модификаторов (CGEventFlags): ⌃ ⌥ ⇧ ⌘.
let kModMask: UInt64 = CGEventFlags.maskControl.rawValue | CGEventFlags.maskAlternate.rawValue | CGEventFlags.maskShift.rawValue | CGEventFlags.maskCommand.rawValue

enum LearnResult { case key(code: Int, mods: Int), aux(code: Int), rare(code: Int), rejected, cancelled }

/// Разделяемое состояние для tap-колбэка: только атомики, никаких UserDefaults/аллокаций.
final class HotkeyShared: @unchecked Sendable {
    static let shared = HotkeyShared()
    let keyCode = Atomic<Int>(97)      // основная клавиша (-1 — нет)
    let keyMods = Atomic<Int>(0)
    let auxCode = Atomic<Int>(-1)      // aux-код системной клавиши (NX_SYSDEFINED), -1 = нет
    let learn = Atomic<Bool>(false)
    let learnSaw = Atomic<Bool>(false) // в режиме обучения до tap дошло хоть одно событие
    var onToggle: (@Sendable () -> Void)?
    var onLearn: (@Sendable (LearnResult) -> Void)?
    let modPending = Atomic<Int>(-1)   // ожидание «нажал-отпустил» правого ⌥/⌘
    let modPendingTime = Atomic<UInt64>(0)
    let tapDisabledCount = Atomic<Int>(0)
    var tap: CFMachPort?
}

/// Колбэк вызывается на КАЖДОЕ нажатие в системе: для нецелевых клавиш — сравнение keycode и сразу выход.
private let tapCallback: CGEventTapCallBack = { _, type, event, _ in
    let hk = HotkeyShared.shared
    switch type {
    case .keyDown, .keyUp:
        hk.modPending.store(-1, ordering: .relaxed)   // любая клавиша отменяет «одиночный модификатор»
        let kc = Int(event.getIntegerValueField(.keyboardEventKeycode))
        let fl = event.flags.rawValue & kModMask
        if hk.learn.load(ordering: .relaxed) {
            hk.learnSaw.store(true, ordering: .relaxed)
            let fresh = type == .keyDown && event.getIntegerValueField(.keyboardEventAutorepeat) == 0
            switch learnDecision(keyCode: kc, mods: fl) {
            case .cancel: if type == .keyDown { hk.onLearn?(.cancelled) }; return nil
            case .accept(let c, let m): if fresh { hk.onLearn?(.key(code: c, mods: m)) }; return nil
            case .confirmRare(let c): if fresh { hk.onLearn?(.rare(code: c)) }; return nil
            case .rejectTypesText: if fresh { hk.onLearn?(.rejected) }; return nil   // глотаем, чтобы символ не печатался в чужое поле
            case .ignore: return Unmanaged.passUnretained(event)
            }
        }
        let main = hk.keyCode.load(ordering: .relaxed)
        if kc == main && Int(fl) == hk.keyMods.load(ordering: .relaxed) {
            if type == .keyDown, event.getIntegerValueField(.keyboardEventAutorepeat) == 0 { hk.onToggle?() }
            return nil
        }
        if kc == 49 {   // ⌃⌥Space — запасная комбинация, работает всегда
            if fl == (CGEventFlags.maskControl.rawValue | CGEventFlags.maskAlternate.rawValue) {
                if type == .keyDown, event.getIntegerValueField(.keyboardEventAutorepeat) == 0 { hk.onToggle?() }
                return nil
            }
        }
        return Unmanaged.passUnretained(event)
    case .tapDisabledByTimeout, .tapDisabledByUserInput:
        if let t = hk.tap { CGEvent.tapEnable(tap: t, enable: true) }
        let n = hk.tapDisabledCount.add(1, ordering: .relaxed).newValue
        DispatchQueue.main.async { AppLog.w("event tap was disabled by the system (\(type == .tapDisabledByTimeout ? "timeout" : "user input")), re-enabled, times: \(n)") }
        return Unmanaged.passUnretained(event)
    case .flagsChanged:
        // правый ⌥/⌘ как одиночная клавиша: «нажал и отпустил, ничего больше». События не глотаем.
        let kc = Int(event.getIntegerValueField(.keyboardEventKeycode))
        let age = event.timestamp &- hk.modPendingTime.load(ordering: .relaxed)
        switch sideModifierEvent(code: kc, raw: event.flags.rawValue, pendingCode: hk.modPending.load(ordering: .relaxed), pendingAgeNs: age) {
        case .startPending: hk.modPending.store(kc, ordering: .relaxed); hk.modPendingTime.store(event.timestamp, ordering: .relaxed)
        case .reset: hk.modPending.store(-1, ordering: .relaxed)
        case .fire:
            hk.modPending.store(-1, ordering: .relaxed)
            if hk.learn.load(ordering: .relaxed) { hk.learnSaw.store(true, ordering: .relaxed); hk.onLearn?(.key(code: kc, mods: 0)) }
            else if kc == hk.keyCode.load(ordering: .relaxed) && hk.keyMods.load(ordering: .relaxed) == 0 { hk.onToggle?() }
        }
        return Unmanaged.passUnretained(event)
    case .leftMouseDown, .rightMouseDown, .otherMouseDown:
        hk.modPending.store(-1, ordering: .relaxed)   // ⌥+клик — не хоткей
        return Unmanaged.passUnretained(event)
    default:
        // NX_SYSDEFINED = 14 (редкие события: медиа-клавиши, яркость, громкость, системная клавиша на F6)
        if type.rawValue == 14, let ns = NSEvent(cgEvent: event), ns.subtype.rawValue == 8 {
            let d1 = ns.data1
            let code = (d1 & 0xFFFF0000) >> 16
            let down = ((d1 & 0xFF00) >> 8) == 0xA
            if hk.learn.load(ordering: .relaxed) {
                hk.learnSaw.store(true, ordering: .relaxed)
                if down, (d1 & 0x1) == 0 { hk.onLearn?(.aux(code: code)) }
                return nil
            }
            if code == hk.auxCode.load(ordering: .relaxed) {
                if down, (d1 & 0x1) == 0 { hk.onToggle?() }   // bit0 = repeat
                return nil
            }
        }
        return Unmanaged.passUnretained(event)
    }
}

final class HotkeyMonitor {
    private var source: CFRunLoopSource?
    var isActive: Bool { HotkeyShared.shared.tap != nil }

    /// false — tap не создался (нет прав).
    @discardableResult
    func start() -> Bool {
        if isActive { return true }
        let mask: CGEventMask = (1 << CGEventType.keyDown.rawValue) | (1 << CGEventType.keyUp.rawValue) | (1 << 14) | (1 << CGEventType.flagsChanged.rawValue)
            | (1 << CGEventType.leftMouseDown.rawValue) | (1 << CGEventType.rightMouseDown.rawValue) | (1 << CGEventType.otherMouseDown.rawValue)
        guard let tap = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap, options: .defaultTap,
                                          eventsOfInterest: mask, callback: tapCallback, userInfo: nil) else {
            AppLog.e("event tap: could not create (AXIsProcessTrusted=\(AXIsProcessTrusted()), ListenEvent=\(CGPreflightListenEventAccess()))")
            return false
        }
        HotkeyShared.shared.tap = tap
        source = CFMachPortCreateRunLoopSource(nil, tap, 0)
        CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
        CGEvent.tapEnable(tap: tap, enable: true)
        AppLog.i("event tap: created and enabled")
        return true
    }
}

/// Названия клавиш для интерфейса.
enum KeyNames {
    static var names: [Int: String] { base.merging([61: T.Strings.keyRightOpt, 54: T.Strings.keyRightCmd]) { $1 } }
    private static let base: [Int: String] = [50: "`", 10: "§", 122: "F1", 120: "F2", 99: "F3", 118: "F4", 96: "F5", 97: "F6", 98: "F7", 100: "F8", 101: "F9", 109: "F10", 103: "F11", 111: "F12",
        105: "F13", 107: "F14", 113: "F15", 106: "F16", 64: "F17", 79: "F18", 80: "F19", 90: "F20", 49: "Space", 36: "Return", 48: "Tab", 51: "Delete",
        123: "←", 124: "→", 125: "↓", 126: "↑", 114: "Help", 115: "Home", 116: "Page Up", 117: "⌦", 119: "End", 121: "Page Down", 53: "Esc"]
    static func mods(_ m: Int) -> String {
        let f = UInt64(m)
        return (f & CGEventFlags.maskControl.rawValue != 0 ? "⌃" : "") + (f & CGEventFlags.maskAlternate.rawValue != 0 ? "⌥" : "")
            + (f & CGEventFlags.maskShift.rawValue != 0 ? "⇧" : "") + (f & CGEventFlags.maskCommand.rawValue != 0 ? "⌘" : "")
    }
    static func describe(code: Int, mods m: Int) -> String { mods(m) + (names[code] ?? T.Strings.keyFmt.replacingOccurrences(of: "{n}", with: "\(code)")) }
    static func describeCurrent() -> String {
        if Settings.auxKeyCode >= 0 { return T.Strings.keySystemFmt.replacingOccurrences(of: "{n}", with: "\(Settings.auxKeyCode)") }
        return describe(code: Settings.hotkeyCode, mods: Settings.hotkeyMods)
    }
}

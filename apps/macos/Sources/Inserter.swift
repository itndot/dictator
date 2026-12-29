import AppKit
import ApplicationServices

struct InsertTarget {
    let pid: pid_t
    let element: AXUIElement?
}

enum InsertResult { case pasted, copiedFocusChanged, copiedSecure }

enum Inserter {
    static func captureTarget() -> InsertTarget? {
        guard let app = NSWorkspace.shared.frontmostApplication else { return nil }
        var el: AXUIElement?
        if AXIsProcessTrusted() {
            var ref: CFTypeRef?
            let sys = AXUIElementCreateSystemWide()
            if AXUIElementCopyAttributeValue(sys, kAXFocusedUIElementAttribute as CFString, &ref) == .success, let r = ref {
                el = (r as! AXUIElement)
            }
        }
        return InsertTarget(pid: app.processIdentifier, element: el)
    }

    static func isSecure(_ el: AXUIElement?) -> Bool {
        guard let el else { return false }
        var ref: CFTypeRef?
        if AXUIElementCopyAttributeValue(el, kAXSubroleAttribute as CFString, &ref) == .success, let s = ref as? String {
            return s == "AXSecureTextField"
        }
        return false
    }

    /// Физически зажатые Control/Option/Shift/Command (после ⌃⌥Space пользователь может ещё держать их).
    private static func modifiersHeld() -> Bool {
        let f = CGEventSource.flagsState(.hidSystemState)
        return f.contains(.maskControl) || f.contains(.maskAlternate) || f.contains(.maskShift) || f.contains(.maskCommand)
    }

    /// Вставка через Cmd+V с полным сохранением/восстановлением pasteboard.
    static func insert(_ text: String, target: InsertTarget?, completion: @escaping (InsertResult) -> Void) {
        let pb = NSPasteboard.general
        let front = NSWorkspace.shared.frontmostApplication?.processIdentifier
        if let t = target, t.pid != front { copyOnly(text, pb); completion(.copiedFocusChanged); return }
        if isSecure(target?.element) { copyOnly(text, pb); completion(.copiedSecure); return }
        // Ждём отпускания модификаторов до modifierWaitMs (поллинг только на время вставки).
        let deadline = Date().addingTimeInterval(T.Limits.modifierWaitMs / 1000)
        func attempt() {
            if modifiersHeld() && Date() < deadline { DispatchQueue.main.asyncAfter(deadline: .now() + 0.02, execute: attempt); return }
            let snap = PasteboardSnapshot(pb)
            pb.clearContents()
            let item = NSPasteboardItem()
            item.setString(text, forType: .string)
            item.setData(Data(), forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
            pb.writeObjects([item])
            let ours = pb.changeCount
            postCmdV()
            DispatchQueue.main.asyncAfter(deadline: .now() + T.Limits.restoreMs / 1000) {
                if pb.changeCount == ours { snap.restore(to: pb) }
            }
            completion(.pasted)
        }
        attempt()
    }

    static func copyOnly(_ text: String, _ pb: NSPasteboard = .general) {
        pb.clearContents(); pb.setString(text, forType: .string)
    }

    static func postCmdV() {
        let src = CGEventSource(stateID: .privateState)   // не подмешивает физически зажатые модификаторы
        let down = CGEvent(keyboardEventSource: src, virtualKey: 9, keyDown: true)
        let up = CGEvent(keyboardEventSource: src, virtualKey: 9, keyDown: false)
        down?.flags = .maskCommand; up?.flags = .maskCommand
        down?.post(tap: .cghidEventTap); up?.post(tap: .cghidEventTap)
    }
}

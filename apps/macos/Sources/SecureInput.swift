import AppKit
import Carbon.HIToolbox
import IOKit

/// Что показать пользователю при защищённом вводе. Чистая функция: тесты в Tests/main.swift.
struct SecureInputDisplay: Equatable { let title: String; let hint: String; let dimIcon: Bool }

func secureInputDisplay(enabled: Bool, holderName: String?) -> SecureInputDisplay? {
    guard enabled else { return nil }
    let n = holderName?.trimmingCharacters(in: .whitespaces) ?? ""
    let title = n.isEmpty ? T.Strings.secureBlockedOther : T.Strings.secureBlockedApp.replacingOccurrences(of: "{app}", with: n)
    return SecureInputDisplay(title: title, hint: T.Strings.secureBlockedHint, dimIcon: true)
}

/// Защищённый ввод (Secure Event Input). Никаких таймеров: состояние читается только по событиям (см. AppDelegate).
enum SecureInput {
    static var enabled: Bool { IsSecureEventInputEnabled() }

    /// PID держателя из IORegistry (IOConsoleUsers → kCGSSessionSecureInputPID). Вызывать только когда enabled == true.
    static func holderPID() -> pid_t? {
        let root = IORegistryGetRootEntry(kIOMainPortDefault); defer { IOObjectRelease(root) }
        guard let users = IORegistryEntryCreateCFProperty(root, "IOConsoleUsers" as CFString, kCFAllocatorDefault, 0)?.takeRetainedValue() as? [[String: Any]] else { return nil }
        for u in users { if let p = u["kCGSSessionSecureInputPID"] as? Int, p > 0 { return pid_t(p) } }
        return nil
    }

    static func holderName() -> String? {
        guard let pid = holderPID() else { return nil }
        if let a = NSRunningApplication(processIdentifier: pid), let n = a.localizedName { return n }
        // не GUI-программа (например, консольный процесс): имя из ps-таблицы не берём, показываем «другой программе»
        return nil
    }

    static func current() -> SecureInputDisplay? {
        let on = enabled
        return secureInputDisplay(enabled: on, holderName: on ? holderName() : nil)
    }
}

import Foundation

/// Логика «Назначить клавишу…» — чистые функции (тесты в Tests/main.swift).

let kCtrl: UInt64 = 0x40000, kOpt: UInt64 = 0x80000, kShift: UInt64 = 0x20000, kCmd: UInt64 = 0x100000   // CGEventFlags

/// Функциональные/специальные клавиши, допустимые без модификаторов (буквы, цифры, пробел, Enter, Tab, Backspace — нет).
let specialKeyCodes: Set<Int> = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90, 114, 115, 116, 117, 119, 121, 123, 124, 125, 126]
/// «Редкие» одиночные клавиши, которые можно отдать под диктовку после подтверждения: ` (ё) и § .
let rareKeyCodes: Set<Int> = [50, 10]

enum LearnAction: Equatable {
    case cancel                 // Esc
    case accept(code: Int, mods: Int)
    case confirmRare(code: Int) // ` / § без модификаторов — нужно подтверждение
    case rejectTypesText        // обычная клавиша без ⌃⌥⌘: плашка объясняет, обучение продолжается
    case ignore                 // сами модификаторы
}

func learnDecision(keyCode kc: Int, mods: UInt64) -> LearnAction {
    if kc == 53 { return .cancel }
    if (54...63).contains(kc) { return .ignore }
    if specialKeyCodes.contains(kc) { return .accept(code: kc, mods: Int(mods)) }
    if mods & (kCtrl | kOpt | kCmd) != 0 { return .accept(code: kc, mods: Int(mods)) }
    if mods == 0 && rareKeyCodes.contains(kc) { return .confirmRare(code: kc) }
    return .rejectTypesText
}

/// Одиночные правый ⌥ (61) и правый ⌘ (54) как хоткей: срабатывают на «нажал и отпустил без других клавиш».
func isSideModifierHotkey(_ code: Int) -> Bool { code == 61 || code == 54 }
let sideModifierMaxHoldNs: UInt64 = 500_000_000

enum LearnPrecondition: Equatable { case ok, needAccessibility, needInputMonitoring, needRestart }

func learnPrecondition(axTrusted: Bool, tapActive: Bool, listenOK: Bool) -> LearnPrecondition {
    if !axTrusted { return .needAccessibility }
    if tapActive { return .ok }
    return listenOK ? .needRestart : .needInputMonitoring
}

/// Решение для «правого модификатора»: нажатие (press=true) / отпускание. raw — CGEventFlags.rawValue события flagsChanged.
/// Возвращает: начать ожидание (pending), сработать, либо сбросить.
enum SideModEvent: Equatable { case startPending, fire, reset }
func sideModifierEvent(code kc: Int, raw: UInt64, pendingCode: Int, pendingAgeNs: UInt64) -> SideModEvent {
    guard isSideModifierHotkey(kc) else { return .reset }
    let right: UInt64 = kc == 61 ? 0x40 : 0x10, left: UInt64 = kc == 61 ? 0x20 : 0x08
    let want: UInt64 = kc == 61 ? kOpt : kCmd
    let all: UInt64 = kCtrl | kOpt | kShift | kCmd
    if raw & right != 0 {
        return (raw & left == 0 && raw & all == want) ? .startPending : .reset
    }
    if pendingCode == kc && pendingAgeNs <= sideModifierMaxHoldNs && raw & all == 0 { return .fire }
    return .reset
}

/// Что случилось к концу ожидания: до event tap не дошло ни одного события («ничего не нажал или система забрала клавишу»)
/// либо события были, но подходящей клавиши не нашлось.
enum LearnTimeout: Equatable { case noEvents, noSuitableKey }
func learnTimeoutKind(sawAnyEvent: Bool) -> LearnTimeout { sawAnyEvent ? .noSuitableKey : .noEvents }

/// Текст подсказки в плашке: «Нажми клавишу… · Esc — отмена · 7». secondsLeft == nil — события уже идут, отсчёт не показываем.
func learnPromptText(secondsLeft: Int?, prompt: String) -> String {
    guard let s = secondsLeft, s > 0 else { return prompt }
    return "\(prompt) · \(s)"
}

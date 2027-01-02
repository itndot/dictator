import AppKit

// Проверки платформенной части (всё остальное — cargo test в core/). Запуск: apps/macos/run-tests.sh
var failures = 0
func check(_ c: Bool, _ m: String) { if c { print("PASS \(m)") } else { print("FAIL \(m)"); failures += 1 } }

Loc.current = .ru
check(secureInputDisplay(enabled: false, holderName: "Terminal") == nil, "secure: выключен → нет индикатора")
let sa = secureInputDisplay(enabled: true, holderName: "Терминал")
check(sa?.title == "Клавиши заблокированы: защищённый ввод в программе «Терминал»" && sa?.dimIcon == true && sa?.hint.contains("вернутся сами") == true, "secure: с именем")
check(secureInputDisplay(enabled: true, holderName: nil)?.title == "Клавиши заблокированы: защищённый ввод в другой программе", "secure: без имени")
check(secureInputDisplay(enabled: true, holderName: "  ")?.title.hasSuffix("в другой программе") == true, "secure: пустое имя")

let mo: [String: Any] = ["hotkeyCode": 50, "hotkeyMods": 0, "language": "ru", "SULastCheckTime": "x", "loginConfigured": true]
let mm = defaultsToMigrate(old: mo, new: nil)
check(mm["hotkeyCode"] as? Int == 50 && mm["language"] as? String == "ru" && mm["SULastCheckTime"] == nil && mm["loginConfigured"] == nil, "migrate: переносит пользовательские ключи, без Sparkle")
check(defaultsToMigrate(old: mo, new: ["hotkeyCode": 97]).isEmpty, "migrate: новый домен не пуст → ничего")
check(defaultsToMigrate(old: nil, new: nil).isEmpty, "migrate: старого нет")
check(defaultsToMigrate(old: mo, new: ["SUHasLaunchedBefore": true]).count == 3, "migrate: в новом только Sparkle-ключи → переносим")
check(modelIsStale(meta: "100 abc", expectedSize: 100, expectedSha: "abc") == false, "stale: совпадает")
check(modelIsStale(meta: "100 abc", expectedSize: 101, expectedSha: "abc"), "stale: размер")
check(modelIsStale(meta: "100 abc", expectedSize: 100, expectedSha: "abd"), "stale: sha")
check(modelIsStale(meta: nil, expectedSize: 100, expectedSha: "abc") == false, "stale: нет метки — не трогаем")
check(modelIsStale(meta: "1 a", expectedSize: nil, expectedSha: nil) == false, "stale: нет в манифесте")

// ---- Назначение клавиши ----
func la(_ kc: Int, _ m: UInt64 = 0) -> LearnAction { learnDecision(keyCode: kc, mods: m) }
check(la(53) == .cancel && la(53, kCmd) == .cancel, "learn: Esc → отмена")
check(la(97) == .accept(code: 97, mods: 0), "learn: F6 принимается")
check(la(122, kShift) == .accept(code: 122, mods: Int(kShift)), "learn: F1+⇧ принимается")
check(la(0, kCmd) == .accept(code: 0, mods: Int(kCmd)) && la(12, kCtrl | kOpt) == .accept(code: 12, mods: Int(kCtrl | kOpt)), "learn: сочетания с ⌃⌥⌘")
check(la(50, kOpt) == .accept(code: 50, mods: Int(kOpt)), "learn: ⌥+` принимается")
check(la(50) == .confirmRare(code: 50) && la(10) == .confirmRare(code: 10), "learn: ` и § — с подтверждением")
check(la(50, kShift) == .rejectTypesText, "learn: ⇧+` — печатает текст")
for (n, kc) in [("буква", 0), ("цифра", 18), ("пробел", 49), ("Enter", 36), ("Tab", 48), ("Backspace", 51)] { check(la(kc) == .rejectTypesText, "learn: \(n) без модификаторов отклонена") }
check(la(0, kShift) == .rejectTypesText, "learn: ⇧+буква отклонена")
check(la(123) == .accept(code: 123, mods: 0) && la(126) == .accept(code: 126, mods: 0), "learn: стрелки как «специальные» принимаются")
check(la(55) == .ignore && la(61) == .ignore, "learn: модификаторы игнорируются в keyDown")
check(learnPrecondition(axTrusted: false, tapActive: false, listenOK: false) == .needAccessibility, "pre: нет Универсального доступа")
check(learnPrecondition(axTrusted: false, tapActive: true, listenOK: true) == .needAccessibility, "pre: нет AX, тап есть")
check(learnPrecondition(axTrusted: true, tapActive: true, listenOK: false) == .ok, "pre: тап работает — ок")
check(learnPrecondition(axTrusted: true, tapActive: false, listenOK: true) == .needRestart, "pre: доступ есть, тапа нет → перезапуск")
check(learnPrecondition(axTrusted: true, tapActive: false, listenOK: false) == .needInputMonitoring, "pre: нужен Мониторинг ввода")
let ropt: UInt64 = kOpt | 0x40, rcmd: UInt64 = kCmd | 0x10
check(sideModifierEvent(code: 61, raw: ropt, pendingCode: -1, pendingAgeNs: 0) == .startPending, "side: правый ⌥ нажат")
check(sideModifierEvent(code: 61, raw: 0, pendingCode: 61, pendingAgeNs: 100_000_000) == .fire, "side: правый ⌥ отпущен быстро → срабатывает")
check(sideModifierEvent(code: 61, raw: 0, pendingCode: 61, pendingAgeNs: 900_000_000) == .reset, "side: удержан дольше 0.5 с → нет")
check(sideModifierEvent(code: 61, raw: 0, pendingCode: -1, pendingAgeNs: 0) == .reset, "side: отпускание без ожидания → нет (была другая клавиша)")
check(sideModifierEvent(code: 61, raw: ropt | 0x20, pendingCode: -1, pendingAgeNs: 0) == .reset, "side: левый+правый ⌥ → нет")
check(sideModifierEvent(code: 61, raw: ropt | kCmd, pendingCode: -1, pendingAgeNs: 0) == .reset, "side: ⌥ с ⌘ → нет")
check(sideModifierEvent(code: 61, raw: kCmd, pendingCode: 61, pendingAgeNs: 1) == .reset, "side: при отпускании держится другой модификатор → нет")
check(sideModifierEvent(code: 54, raw: rcmd, pendingCode: -1, pendingAgeNs: 0) == .startPending && sideModifierEvent(code: 54, raw: 0, pendingCode: 54, pendingAgeNs: 5) == .fire, "side: правый ⌘")
check(sideModifierEvent(code: 58, raw: kOpt | 0x20, pendingCode: -1, pendingAgeNs: 0) == .reset && sideModifierEvent(code: 60, raw: kShift, pendingCode: -1, pendingAgeNs: 0) == .reset, "side: левый ⌥ / правый ⇧ не хоткеи")
check(shouldRegisterLoginAfterMigration(old: ["loginConfigured": true], moved: ["hotkeyCode": 50]) && !shouldRegisterLoginAfterMigration(old: ["loginConfigured": true], moved: [:]) && !shouldRegisterLoginAfterMigration(old: ["hotkeyCode": 1], moved: ["hotkeyCode": 1]), "migrate: автозапуск только если был")

// ---- Лог: ротация ----
do {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("dictator-logtest-\(UUID().uuidString)")
    let lg = AppLog(dir: dir, limit: 4096)
    for i in 0..<400 { lg.write(i % 50 == 0 ? "E" : "I", "строка номер \(i) abcdefghijklmnopqrstuvwxyz") }
    lg.flush()
    let sz = { (u: URL) in ((try? FileManager.default.attributesOfItem(atPath: u.path)[.size]) as? Int) ?? -1 }
    check(sz(lg.url) > 0 && sz(lg.url) <= 4096 && sz(lg.oldURL) > 0 && sz(lg.oldURL) <= 4096, "log: два файла, каждый ≤ лимита")
    check((try? FileManager.default.contentsOfDirectory(atPath: dir.path))?.count == 2, "log: ровно dictator.log и dictator.log.1")
    check(lg.lastError?.contains("строка номер 350") == true, "log: lastError")
    let txt = (try? String(contentsOf: lg.url, encoding: .utf8)) ?? ""
    check(txt.hasSuffix("abcdefghijklmnopqrstuvwxyz\n") && txt.contains(" I строка номер 399 "), "log: формат строки и порядок")
    try? FileManager.default.removeItem(at: dir)
}

let pb = NSPasteboard(name: NSPasteboard.Name("dictator.test.\(UUID().uuidString)"))
pb.clearContents()
let i1 = NSPasteboardItem(); i1.setString("hello", forType: .string)
i1.setData(Data([1, 2, 3]), forType: NSPasteboard.PasteboardType("com.test.custom")); i1.setData(Data("<b>x</b>".utf8), forType: .html)
let i2 = NSPasteboardItem(); i2.setString("second", forType: .string)
pb.writeObjects([i1, i2])
let snap = PasteboardSnapshot(pb)
pb.clearContents(); pb.setString("DICTATED", forType: .string)
snap.restore(to: pb)
let items = pb.pasteboardItems ?? []
check(items.count == 2, "pasteboard: 2 items restored")
check(items.first?.string(forType: .string) == "hello" && items.first?.data(forType: NSPasteboard.PasteboardType("com.test.custom")) == Data([1, 2, 3]) && items.first?.string(forType: .html) == "<b>x</b>", "pasteboard: all types of item 1")
check(items.last?.string(forType: .string) == "second", "pasteboard: item 2")
// пустой буфер восстанавливается пустым
pb.clearContents(); let empty = PasteboardSnapshot(pb); pb.setString("x", forType: .string); empty.restore(to: pb)
check((pb.pasteboardItems ?? []).isEmpty, "pasteboard: empty snapshot restores empty")
// hex-цвета токенов
let c = NSColor(hex: "#FF5A47").usingColorSpace(.sRGB)!
check(abs(c.redComponent - 1) < 0.01 && abs(c.greenComponent - 0x5A / 255.0) < 0.01, "tokens: hex color parse")
check(T.Wave.bars == 17 && T.Overlay.height == 48, "tokens: generated constants")
check(KeyNames.describe(code: 97, mods: 0) == "F6", "keynames: F6")
check(KeyNames.describe(code: 49, mods: Int(CGEventFlags.maskControl.rawValue | CGEventFlags.maskAlternate.rawValue)) == "⌃⌥Space", "keynames: ⌃⌥Space")
pb.releaseGlobally()

// ---- Ожидание клавиши: таймаут и подсказка ----
check(learnTimeoutKind(sawAnyEvent: false) == .noEvents && learnTimeoutKind(sawAnyEvent: true) == .noSuitableKey, "learn: таймаут — нет событий / нет подходящей клавиши")
check(learnPromptText(secondsLeft: 7, prompt: "Нажми") == "Нажми · 7" && learnPromptText(secondsLeft: nil, prompt: "Нажми") == "Нажми" && learnPromptText(secondsLeft: 0, prompt: "Нажми") == "Нажми", "learn: подсказка с отсчётом")
Loc.current = .ru
check(T.Strings.learnFailText.contains("{key}") && T.Strings.learnFailText.contains("осталась прежней"), "learn: текст ошибки называет текущую клавишу")
Loc.current = .en
check(T.Strings.learnFailText.contains("{key}") && T.Strings.learnFailText.contains("unchanged"), "learn: текст ошибки (en)")
Loc.current = .ru

// ---- Знаки препинания: режимы и галочки ----
check(punctMode(bits: 63) == .asRecognized && punctMode(bits: 62) == .noFinalPeriod && punctMode(bits: 0) == .none && punctMode(bits: 61) == .custom, "punct: режим по маске")
check(punctBits(for: .noFinalPeriod, current: 5) == 62 && punctBits(for: .custom, current: 5) == 5 && punctBits(for: .asRecognized, current: 0) == 63, "punct: режим выставляет галочки")
check(punctToggled(63, .final) == 62 && punctMode(bits: punctToggled(62, .commas)) == .custom && punctToggled(0, .capital) == 32 && punctToggled(punctToggled(63, .inner), .inner) == 63, "punct: ручная галочка → «свой набор»")
check(PunctBit.allCases.map { $0.rawValue }.reduce(0, |) == 63, "punct: шесть битов покрывают маску")
check(UserDefaults.standard.object(forKey: "punctBits") != nil || Settings.punctBits == 63, "punct: по умолчанию «как распознано»")
Loc.current = .ru
check(T.Strings.punctNoFinal == "Без точки в конце" && T.Strings.menuPunct == "Знаки препинания", "punct: русские строки")
Loc.current = .en
check(T.Strings.punctNoFinal == "No period at the end" && T.Strings.punctQE == "Question and exclamation marks", "punct: английские строки")
Loc.current = .ru

// ---- Локализация ----
check(Loc.systemUILang(preferred: ["ru-RU", "en-US"]) == .ru, "loc: ru → русский")
for l in ["uk-UA", "be-BY", "kk-KZ", "uk"] { check(Loc.systemUILang(preferred: [l]) == .ru, "loc: \(l) → русский") }
for l in ["en-US", "de-DE", "ja-JP", "zh-Hans-CN", "fr"] { check(Loc.systemUILang(preferred: [l]) == .en, "loc: \(l) → English") }
check(Loc.systemUILang(preferred: []) == .en, "loc: пусто → English")
check(Loc.systemUILang(preferred: ["en-US", "ru-RU"]) == .en, "loc: решает первый язык")
check(Loc.resolve(pref: "ru", preferred: ["en-US"]) == .ru && Loc.resolve(pref: "en", preferred: ["ru-RU"]) == .en, "loc: явный выбор сильнее системного")
check(Loc.resolve(pref: "auto", preferred: ["ru-RU"]) == .ru && Loc.resolve(pref: "мусор", preferred: ["de"]) == .en, "loc: auto и мусор → по системе")
check(Loc.base("pt_BR") == "pt" && Loc.base("zh-Hans-CN") == "zh" && Loc.base("RU") == "ru", "loc: base()")
let sup: (String) -> Bool = { ["en", "ru", "de", "ja", "uk"].contains($0) }
check(Loc.defaultDictationCode(preferred: ["de-DE", "en-US"], supported: sup) == "de", "dict: de → de")
check(Loc.defaultDictationCode(preferred: ["xx-XX", "ja-JP"], supported: sup) == "ja", "dict: неизвестный пропускается, берётся следующий")
check(Loc.defaultDictationCode(preferred: ["xx"], supported: sup) == "en" && Loc.defaultDictationCode(preferred: [], supported: sup) == "en", "dict: нет модели → English")
check(Loc.initialLanguage(existing: "ja", hadPriorUse: true, preferred: ["de"], supported: sup) == nil, "initial: выбранный язык не трогаем")
check(Loc.initialLanguage(existing: nil, hadPriorUse: true, preferred: ["de"], supported: sup) == "ru", "initial: прежний пользователь без ключа остаётся на ru")
check(Loc.initialLanguage(existing: nil, hadPriorUse: false, preferred: ["de-AT"], supported: sup) == "de", "initial: новый пользователь → системный")
Loc.current = .en
check(T.Strings.menuQuit == "Quit Dictator" && secureInputDisplay(enabled: true, holderName: "Terminal")?.title == "Keys are blocked: secure input in “Terminal”", "loc: английские строки")
Loc.current = .ru
check(T.Strings.menuQuit == "Выйти из Dictator", "loc: русские строки")
check(Settings.soundSet == "default" || Settings.soundSet == "off" || ["walkie", "click", "glass"].contains(Settings.soundSet), "sounds: набор определён")

// ---- Расшифровка файла ----
check(clock(0) == "0:00" && clock(59.4) == "0:59" && clock(187) == "3:07" && clock(3599.6) == "1:00:00" && clock(3723) == "1:02:03" && clock(-5) == "0:00", "clock: m:ss и h:mm:ss")
Loc.current = .ru
check(T.Strings.menuTranscribe == "Расшифровать файл…" && T.Strings.tfErrNoAudio.contains("звуковой дорожки"), "loc: расшифровка, русский")
Loc.current = .en
check(T.Strings.menuTranscribe == "Transcribe file…" && T.Strings.tfFmtSrt.contains("SRT") && T.Strings.tfFmtJson == "JSON (.json)", "loc: расшифровка, английский")
Loc.current = .ru

print(failures == 0 ? "ALL TESTS PASSED" : "\(failures) FAILED")
exit(failures == 0 ? 0 : 1)

#!/usr/bin/env swift
// Генерирует core/src/registry.rs из langs.json (его делает `f6asr dump-langs`: коды берутся из самих моделей, tinyasr_lang).
// Использование: swift scripts/gen-registry.swift <langs.json> <out registry.rs>
import Foundation
struct E: Codable { let code: String; let file: String }
let a = CommandLine.arguments
let entries = try JSONDecoder().decode([E].self, from: Data(contentsOf: URL(fileURLWithPath: a[1])))
func rank(_ e: E) -> (Int, String) { (e.file.hasPrefix("en-ru-uk") ? 0 : 1, e.file) }
var seen = Set<String>(); var uniq: [E] = []
for e in entries.sorted(by: { rank($0) < rank($1) }) where seen.insert(e.code.lowercased()).inserted { uniq.append(e) }
// регионы: 0 Европа, 1 Азия, 2 Ближний Восток и Африка, 3 Америка и Океания
let asia: Set<String> = ["az","hy","ka","kk","ky","tg","tk","uz","mn","ja","ko","zh","yue","vi","th","lo","km","my","id","ms","hi","mr","ur","bn","gu","pa","si","or","as","ta","te","kn","ml","ne","fil"]
let me: Set<String> = ["ar","fa","he","ku","am","af","tr","sw","ps"]
func region(_ code: String) -> Int {
    let b = code.split(separator: "-").first.map(String.init)?.lowercased() ?? code
    if asia.contains(b) { return 1 }; if me.contains(b) { return 2 }; return 0
}
func name(_ code: String, _ loc: String) -> String {
    let id = code.replacingOccurrences(of: "_", with: "-")
    var n = Locale(identifier: loc).localizedString(forIdentifier: id) ?? code
    if n.hasPrefix(code) || n == code || !id.contains("-") == false && Locale(identifier: loc).localizedString(forIdentifier: id) == nil {
        let parts = id.split(separator: "-", maxSplits: 1).map(String.init)
        n = Locale(identifier: loc).localizedString(forLanguageCode: parts[0]) ?? code
        if parts.count > 1 { n += " (" + parts[1] + ")" }
    }
    return loc == "ru" ? n.prefix(1).uppercased() + n.dropFirst() : n
}
func q(_ s: String) -> String { "\"" + s.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\"") + "\"" }
var s = "// СГЕНЕРИРОВАНО scripts/gen-registry.swift из моделей tinyasr — не править руками.\n"
s += "pub struct Lang { pub code: &'static str, pub file: &'static str, pub name_ru: &'static str, pub name_en: &'static str, pub region: u8 }\n"
s += "/// Языки tinyasr: код (как в tinyasr_lang), файл модели, русское/английское название, регион (0 Европа, 1 Азия, 2 Ближний Восток и Африка, 3 Америка и Океания).\n"
s += "pub static LANGS: &[Lang] = &[\n"
for e in uniq {
    s += "    Lang { code: \(q(e.code)), file: \(q(e.file)), name_ru: \(q(name(e.code, "ru"))), name_en: \(q(name(e.code, "en"))), region: \(region(e.code)) },\n"
}
s += "];\n"
s += """

/// Поиск без учёта регистра: точный код, иначе первый вариант с тем же базовым языком («uz» → «uz-Cyrl»).
pub fn find(code: &str) -> Option<&'static Lang> {
    let c = code.replace('_', "-").to_lowercase();
    let norm = |l: &Lang| l.code.replace('_', "-").to_lowercase();
    LANGS.iter().find(|l| norm(l) == c)
        .or_else(|| LANGS.iter().find(|l| norm(l).split('-').next() == Some(c.as_str())))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn top_languages_use_en_ru_uk() {
        for c in ["ru", "en", "uk"] { assert_eq!(find(c).unwrap().file, "en-ru-uk.tzf", "{c}"); }
        assert_eq!(find("RU").unwrap().code, "ru");
    }
    #[test]
    fn codes_unique_and_named() {
        let mut seen = std::collections::HashSet::new();
        for l in LANGS { assert!(seen.insert(l.code.to_lowercase()), "дубль {}", l.code); assert!(!l.name_ru.is_empty() && !l.name_en.is_empty()); assert!(l.file.ends_with(".tzf")); assert!(l.region < 4); }
        assert!(LANGS.len() >= 60, "языков: {}", LANGS.len());
    }
    #[test]
    fn base_code_resolves_variant() {
        if let Some(l) = find("uz") { assert!(l.code.starts_with("uz")); }
        assert!(find("xx-nope").is_none());
    }
    #[test]
    fn variants_have_distinct_files_or_codes() {
        let de = find("de").unwrap(); assert_eq!(de.file, "fr-de.tzf");
        let es = find("es").unwrap(); assert_eq!(es.file, "en-es-it-pt.tzf");
    }
}

"""
try s.write(toFile: a[2], atomically: true, encoding: .utf8)
print("registry: \(uniq.count) языков")

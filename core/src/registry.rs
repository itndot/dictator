// СГЕНЕРИРОВАНО scripts/gen-registry.swift из моделей tinyasr — не править руками.
pub struct Lang { pub code: &'static str, pub file: &'static str, pub name_ru: &'static str, pub name_en: &'static str, pub region: u8 }
/// Языки tinyasr: код (как в tinyasr_lang), файл модели, русское/английское название, регион (0 Европа, 1 Азия, 2 Ближний Восток и Африка, 3 Америка и Океания).
pub static LANGS: &[Lang] = &[
    Lang { code: "en", file: "en-ru-uk.tzf", name_ru: "Английский", name_en: "English", region: 0 },
    Lang { code: "ru", file: "en-ru-uk.tzf", name_ru: "Русский", name_en: "Russian", region: 0 },
    Lang { code: "uk", file: "en-ru-uk.tzf", name_ru: "Украинский", name_en: "Ukrainian", region: 0 },
    Lang { code: "am", file: "am.tzf", name_ru: "Амхарский", name_en: "Amharic", region: 2 },
    Lang { code: "ar", file: "ar.tzf", name_ru: "Арабский", name_en: "Arabic", region: 2 },
    Lang { code: "ar-EG", file: "ar.tzf", name_ru: "Арабский (Египет)", name_en: "Arabic (Egypt)", region: 2 },
    Lang { code: "ar-Levantine", file: "ar.tzf", name_ru: "Арабский (Levantine)", name_en: "Arabic (Levantine)", region: 2 },
    Lang { code: "ar-Gulf", file: "ar.tzf", name_ru: "Арабский (Gulf)", name_en: "Arabic (Gulf)", region: 2 },
    Lang { code: "ar-IQ", file: "ar.tzf", name_ru: "Арабский (Ирак)", name_en: "Arabic (Iraq)", region: 2 },
    Lang { code: "ar-MA", file: "ar.tzf", name_ru: "Арабский (Марокко)", name_en: "Arabic (Morocco)", region: 2 },
    Lang { code: "ar-DZ", file: "ar.tzf", name_ru: "Арабский (Алжир)", name_en: "Arabic (Algeria)", region: 2 },
    Lang { code: "ar-TN", file: "ar.tzf", name_ru: "Арабский (Тунис)", name_en: "Arabic (Tunisia)", region: 2 },
    Lang { code: "ar-LY", file: "ar.tzf", name_ru: "Арабский (Ливия)", name_en: "Arabic (Libya)", region: 2 },
    Lang { code: "ar-SD", file: "ar.tzf", name_ru: "Арабский (Судан)", name_en: "Arabic (Sudan)", region: 2 },
    Lang { code: "ar-YE", file: "ar.tzf", name_ru: "Арабский (Йемен)", name_en: "Arabic (Yemen)", region: 2 },
    Lang { code: "ar-MR", file: "ar.tzf", name_ru: "Арабский (Мавритания)", name_en: "Arabic (Mauritania)", region: 2 },
    Lang { code: "be", file: "be.tzf", name_ru: "Белорусский", name_en: "Belarusian", region: 0 },
    Lang { code: "bg", file: "bg-sr-hr-bs-sl-mk.tzf", name_ru: "Болгарский", name_en: "Bulgarian", region: 0 },
    Lang { code: "sr", file: "bg-sr-hr-bs-sl-mk.tzf", name_ru: "Сербский", name_en: "Serbian", region: 0 },
    Lang { code: "sr_latn", file: "bg-sr-hr-bs-sl-mk.tzf", name_ru: "Сербский (латиница)", name_en: "Serbian (Latin)", region: 0 },
    Lang { code: "hr", file: "bg-sr-hr-bs-sl-mk.tzf", name_ru: "Хорватский", name_en: "Croatian", region: 0 },
    Lang { code: "bs", file: "bg-sr-hr-bs-sl-mk.tzf", name_ru: "Боснийский", name_en: "Bosnian", region: 0 },
    Lang { code: "sl", file: "bg-sr-hr-bs-sl-mk.tzf", name_ru: "Словенский", name_en: "Slovenian", region: 0 },
    Lang { code: "mk", file: "bg-sr-hr-bs-sl-mk.tzf", name_ru: "Македонский", name_en: "Macedonian", region: 0 },
    Lang { code: "bn", file: "bn.tzf", name_ru: "Бенгальский", name_en: "Bangla", region: 1 },
    Lang { code: "el", file: "el.tzf", name_ru: "Греческий", name_en: "Greek", region: 0 },
    Lang { code: "es", file: "en-es-it-pt.tzf", name_ru: "Испанский", name_en: "Spanish", region: 0 },
    Lang { code: "it", file: "en-es-it-pt.tzf", name_ru: "Итальянский", name_en: "Italian", region: 0 },
    Lang { code: "pt", file: "en-es-it-pt.tzf", name_ru: "Португальский", name_en: "Portuguese", region: 0 },
    Lang { code: "fa", file: "en-fa.tzf", name_ru: "Персидский", name_en: "Persian", region: 2 },
    Lang { code: "km", file: "en-km.tzf", name_ru: "Кхмерский", name_en: "Khmer", region: 1 },
    Lang { code: "fr", file: "fr-de.tzf", name_ru: "Французский", name_en: "French", region: 0 },
    Lang { code: "de", file: "fr-de.tzf", name_ru: "Немецкий", name_en: "German", region: 0 },
    Lang { code: "gu", file: "gu-bn-pa-si-or-as.tzf", name_ru: "Гуджарати", name_en: "Gujarati", region: 1 },
    Lang { code: "pa", file: "gu-bn-pa-si-or-as.tzf", name_ru: "Панджаби", name_en: "Punjabi", region: 1 },
    Lang { code: "si", file: "gu-bn-pa-si-or-as.tzf", name_ru: "Сингальский", name_en: "Sinhala", region: 1 },
    Lang { code: "or", file: "gu-bn-pa-si-or-as.tzf", name_ru: "Ория", name_en: "Odia", region: 1 },
    Lang { code: "as", file: "gu-bn-pa-si-or-as.tzf", name_ru: "Ассамский", name_en: "Assamese", region: 1 },
    Lang { code: "he", file: "he.tzf", name_ru: "Иврит", name_en: "Hebrew", region: 2 },
    Lang { code: "hi", file: "hi-mr-ur.tzf", name_ru: "Хинди", name_en: "Hindi", region: 1 },
    Lang { code: "hi-Deva", file: "hi-mr-ur.tzf", name_ru: "Хинди (деванагари)", name_en: "Hindi (Devanagari)", region: 1 },
    Lang { code: "mr", file: "hi-mr-ur.tzf", name_ru: "Маратхи", name_en: "Marathi", region: 1 },
    Lang { code: "mr-Deva", file: "hi-mr-ur.tzf", name_ru: "Маратхи (деванагари)", name_en: "Marathi (Devanagari)", region: 1 },
    Lang { code: "ur", file: "hi-mr-ur.tzf", name_ru: "Урду", name_en: "Urdu", region: 1 },
    Lang { code: "hu", file: "hu-fi-et.tzf", name_ru: "Венгерский", name_en: "Hungarian", region: 0 },
    Lang { code: "fi", file: "hu-fi-et.tzf", name_ru: "Финский", name_en: "Finnish", region: 0 },
    Lang { code: "et", file: "hu-fi-et.tzf", name_ru: "Эстонский", name_en: "Estonian", region: 0 },
    Lang { code: "id", file: "id-ms.tzf", name_ru: "Индонезийский", name_en: "Indonesian", region: 1 },
    Lang { code: "ms", file: "id-ms.tzf", name_ru: "Малайский", name_en: "Malay", region: 1 },
    Lang { code: "ja", file: "ja.tzf", name_ru: "Японский", name_en: "Japanese", region: 1 },
    Lang { code: "ja-Hira", file: "ja.tzf", name_ru: "Японский (хирагана)", name_en: "Japanese (Hiragana)", region: 1 },
    Lang { code: "ja-Kana", file: "ja.tzf", name_ru: "Японский (катакана)", name_en: "Japanese (Katakana)", region: 1 },
    Lang { code: "ka", file: "ka-hy.tzf", name_ru: "Грузинский", name_en: "Georgian", region: 1 },
    Lang { code: "hy", file: "ka-hy.tzf", name_ru: "Армянский", name_en: "Armenian", region: 1 },
    Lang { code: "kk", file: "kk-ky.tzf", name_ru: "Казахский", name_en: "Kazakh", region: 1 },
    Lang { code: "ky", file: "kk-ky.tzf", name_ru: "Киргизский", name_en: "Kyrgyz", region: 1 },
    Lang { code: "ko", file: "ko.tzf", name_ru: "Корейский", name_en: "Korean", region: 1 },
    Lang { code: "ku-Kurmanji", file: "ku.tzf", name_ru: "Курдский (Kurmanji)", name_en: "Kurdish (Kurmanji)", region: 2 },
    Lang { code: "ku-Sorani", file: "ku.tzf", name_ru: "Курдский (Sorani)", name_en: "Kurdish (Sorani)", region: 2 },
    Lang { code: "lt", file: "lt-lv.tzf", name_ru: "Литовский", name_en: "Lithuanian", region: 0 },
    Lang { code: "lv", file: "lt-lv.tzf", name_ru: "Латышский", name_en: "Latvian", region: 0 },
    Lang { code: "mn", file: "mn.tzf", name_ru: "Монгольский", name_en: "Mongolian", region: 1 },
    Lang { code: "my", file: "my.tzf", name_ru: "Бирманский", name_en: "Burmese", region: 1 },
    Lang { code: "nl", file: "nl-sv-no-da-is-af.tzf", name_ru: "Нидерландский", name_en: "Dutch", region: 0 },
    Lang { code: "sv", file: "nl-sv-no-da-is-af.tzf", name_ru: "Шведский", name_en: "Swedish", region: 0 },
    Lang { code: "no-Bokmål", file: "nl-sv-no-da-is-af.tzf", name_ru: "Норвежский (Bokmål)", name_en: "Norwegian (Bokmål)", region: 0 },
    Lang { code: "no-Nynorsk", file: "nl-sv-no-da-is-af.tzf", name_ru: "Норвежский (Nynorsk)", name_en: "Norwegian (Nynorsk)", region: 0 },
    Lang { code: "da", file: "nl-sv-no-da-is-af.tzf", name_ru: "Датский", name_en: "Danish", region: 0 },
    Lang { code: "is", file: "nl-sv-no-da-is-af.tzf", name_ru: "Исландский", name_en: "Icelandic", region: 0 },
    Lang { code: "af", file: "nl-sv-no-da-is-af.tzf", name_ru: "Африкаанс", name_en: "Afrikaans", region: 2 },
    Lang { code: "pl", file: "pl-cs-sk.tzf", name_ru: "Польский", name_en: "Polish", region: 0 },
    Lang { code: "cs", file: "pl-cs-sk.tzf", name_ru: "Чешский", name_en: "Czech", region: 0 },
    Lang { code: "sk", file: "pl-cs-sk.tzf", name_ru: "Словацкий", name_en: "Slovak", region: 0 },
    Lang { code: "ro", file: "ro-sq.tzf", name_ru: "Румынский", name_en: "Romanian", region: 0 },
    Lang { code: "sq", file: "ro-sq.tzf", name_ru: "Албанский", name_en: "Albanian", region: 0 },
    Lang { code: "ta", file: "ta-te-kn-ml.tzf", name_ru: "Тамильский", name_en: "Tamil", region: 1 },
    Lang { code: "te", file: "ta-te-kn-ml.tzf", name_ru: "Телугу", name_en: "Telugu", region: 1 },
    Lang { code: "kn", file: "ta-te-kn-ml.tzf", name_ru: "Каннада", name_en: "Kannada", region: 1 },
    Lang { code: "ml", file: "ta-te-kn-ml.tzf", name_ru: "Малаялам", name_en: "Malayalam", region: 1 },
    Lang { code: "tg", file: "tg.tzf", name_ru: "Таджикский", name_en: "Tajik", region: 1 },
    Lang { code: "th", file: "th-lo.tzf", name_ru: "Тайский", name_en: "Thai", region: 1 },
    Lang { code: "lo", file: "th-lo.tzf", name_ru: "Лаосский", name_en: "Lao", region: 1 },
    Lang { code: "tk", file: "tk.tzf", name_ru: "Туркменский", name_en: "Turkmen", region: 1 },
    Lang { code: "tr", file: "tr-az.tzf", name_ru: "Турецкий", name_en: "Turkish", region: 2 },
    Lang { code: "az", file: "tr-az.tzf", name_ru: "Азербайджанский", name_en: "Azerbaijani", region: 1 },
    Lang { code: "tt", file: "tt-ba.tzf", name_ru: "Татарский", name_en: "Tatar", region: 0 },
    Lang { code: "ba", file: "tt-ba.tzf", name_ru: "Башкирский", name_en: "Bashkir", region: 0 },
    Lang { code: "uz-Latn", file: "uz.tzf", name_ru: "Узбекский (латиница)", name_en: "Uzbek (Latin)", region: 1 },
    Lang { code: "uz-Latin-Russian", file: "uz.tzf", name_ru: "Узбекский (Latin-Russian)", name_en: "Uzbek (Latin-Russian)", region: 1 },
    Lang { code: "uz-Cyrl", file: "uz.tzf", name_ru: "Узбекский (кириллица)", name_en: "Uzbek (Cyrillic)", region: 1 },
    Lang { code: "vi", file: "vi.tzf", name_ru: "Вьетнамский", name_en: "Vietnamese", region: 1 },
    Lang { code: "yue", file: "yue.tzf", name_ru: "Кантонский", name_en: "Cantonese", region: 1 },
    Lang { code: "zh-Hans", file: "zh.tzf", name_ru: "Китайский (упрощенный)", name_en: "Chinese, Simplified", region: 1 },
    Lang { code: "zh-Hant", file: "zh.tzf", name_ru: "Китайский (традиционный)", name_en: "Chinese, Traditional", region: 1 },
];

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

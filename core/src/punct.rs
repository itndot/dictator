//! Пост-обработка знаков препинания итогового текста (без платформенного кода; модель не трогаем).
//! Режимы и галочки оболочки сводятся к `PunctOptions`; `apply` — чистая функция над строкой.

/// Что оставлять в тексте. `true` — оставить как распознано.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PunctOptions {
    /// Точка в конце всего сообщения.
    pub final_period: bool,
    /// Точки между предложениями.
    pub inner_periods: bool,
    pub commas: bool,
    /// Вопросительный и восклицательный знаки.
    pub question_exclaim: bool,
    /// Тире и двоеточия (а также точка с запятой).
    pub dash_colon: bool,
    /// Заглавная буква в начале текста.
    pub capital_start: bool,
}

impl PunctOptions {
    pub const ALL: Self = Self { final_period: true, inner_periods: true, commas: true, question_exclaim: true, dash_colon: true, capital_start: true };
    pub const NO_FINAL_PERIOD: Self = Self { final_period: false, ..Self::ALL };
    pub const NONE: Self = Self { final_period: false, inner_periods: false, commas: false, question_exclaim: false, dash_colon: false, capital_start: false };

    pub const BIT_FINAL: u32 = 1;
    pub const BIT_INNER: u32 = 2;
    pub const BIT_COMMAS: u32 = 4;
    pub const BIT_QE: u32 = 8;
    pub const BIT_DASH: u32 = 16;
    pub const BIT_CAPITAL: u32 = 32;

    pub fn from_bits(b: u32) -> Self {
        Self { final_period: b & Self::BIT_FINAL != 0, inner_periods: b & Self::BIT_INNER != 0, commas: b & Self::BIT_COMMAS != 0,
               question_exclaim: b & Self::BIT_QE != 0, dash_colon: b & Self::BIT_DASH != 0, capital_start: b & Self::BIT_CAPITAL != 0 }
    }
    pub fn to_bits(self) -> u32 {
        (self.final_period as u32) * Self::BIT_FINAL | (self.inner_periods as u32) * Self::BIT_INNER | (self.commas as u32) * Self::BIT_COMMAS
            | (self.question_exclaim as u32) * Self::BIT_QE | (self.dash_colon as u32) * Self::BIT_DASH | (self.capital_start as u32) * Self::BIT_CAPITAL
    }
}

const ABBREV: &[&str] = &[
    // ru
    "т", "д", "п", "г", "в", "ч", "мин", "сек", "нед", "гг", "вв", "др", "пр", "см", "руб", "коп", "тыс", "млн", "млрд", "ул", "им", "напр", "проф", "стр", "рис", "табл", "ср", "тел", "обл",
    // en
    "etc", "vs", "mr", "mrs", "ms", "dr", "st", "no", "approx", "inc", "ltd", "jr", "sr", "prof", "fig", "cf", "al", "min", "max",
    // de / fr / es
    "bzw", "usw", "ca", "nr", "vgl", "evtl", "ggf", "inkl", "bspw", "sog", "ggü", "mme", "mlle", "av", "sra", "sr", "dra", "pág", "ud", "uds",
];

fn is_space(c: char) -> bool { c == ' ' || c == '\t' || c == '\u{a0}' || c == '\u{3000}' }
fn is_ws(c: char) -> bool { c.is_whitespace() }
fn is_digit(c: Option<char>) -> bool { c.map_or(false, |c| c.is_numeric()) }
const TRAIL: &[char] = &['.', ',', ';', ':', '!', '?', ')', '»', '”', '"', '\'', '。', '！', '？'];
const LEAD: &[char] = &['(', '«', '“', '"', '\'', '¿', '¡'];
const CLOSERS: &[char] = &[',', '.', ';', ':', '!', '?', ')', '»', '”', '…', '。', '、', '？', '！', '%'];

/// Помечает символы, которые нельзя менять: адреса (URL, www.), почта. Хвостовые знаки предложения к адресу не относятся.
fn protected(chars: &[char]) -> Vec<bool> {
    let mut p = vec![false; chars.len()];
    let mut i = 0;
    while i < chars.len() {
        if is_ws(chars[i]) { i += 1; continue; }
        let s = i;
        while i < chars.len() && !is_ws(chars[i]) { i += 1; }
        let e = i;
        let (mut a, mut b) = (s, e);
        while b > a && TRAIL.contains(&chars[b - 1]) { b -= 1; }
        while a < b && LEAD.contains(&chars[a]) { a += 1; }
        let tok: String = chars[a..b].iter().collect();
        let lower = tok.to_lowercase();
        let email = tok.find('@').map_or(false, |at| at > 0 && tok[at + 1..].contains('.') && !tok[at + 1..].starts_with('.') && !tok.ends_with('.'));
        if lower.contains("://") || lower.starts_with("www.") || email { for k in a..b { p[k] = true; } }
    }
    p
}

fn is_abbrev(word: &[char]) -> bool {
    let w: String = word.iter().collect();
    let w = w.trim_start_matches(|c: char| LEAD.contains(&c));
    if w.is_empty() { return false; }
    if w.chars().last().map_or(false, |c| c.is_numeric()) { return true; }            // число: «в 2024.», «версия 3.»
    if w.contains('.') { return true; }                                               // т.е. / e.g. / z.B.
    let l = w.to_lowercase();
    if ABBREV.contains(&l.as_str()) { return true; }
    // инициалы: «В.» перед фамилией — одна заглавная буква
    let mut it = w.chars();
    if let (Some(c), None) = (it.next(), it.next()) { return c.is_uppercase(); }
    false
}

/// Применяет `o` к тексту. Язык (`lang`, код модели) нужен только для заглавной буквы: в немецком существительные с заглавной.
pub fn apply(text: &str, o: &PunctOptions, lang: &str) -> String {
    if *o == PunctOptions::ALL { return text.to_string(); }
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let prot = protected(&chars);
    let mut del = vec![false; n];
    let mut repl: Vec<Option<char>> = vec![None; n];

    for i in 0..n {
        if prot[i] { continue; }
        let c = chars[i];
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let next = chars.get(i + 1).copied();
        match c {
            '.' | '。' => {
                // многоточие и точки внутри слов/чисел/сокращений не трогаем
                if prev == Some('.') || next == Some('.') { continue; }
                let rest_ws = chars[i + 1..].iter().all(|x| is_ws(*x));
                let is_final = rest_ws;
                let cjk = c == '。';
                let inner = !is_final && if cjk { true } else { next.map_or(false, is_ws) };
                if !is_final && !inner { continue; }
                if !cjk {
                    // слово перед точкой
                    let mut s = i; while s > 0 && !is_ws(chars[s - 1]) { s -= 1; }
                    if !prot[s..i].iter().any(|p| *p) && is_abbrev(&chars[s..i]) { continue; }   // после адреса точка — обычная точка предложения
                }
                if is_final && !o.final_period { del[i] = true; }
                else if inner && !o.inner_periods { if cjk && next.map_or(false, |x| !is_ws(x)) { repl[i] = Some(' '); } else { del[i] = true; } }
            }
            ',' | '，' | '、' | '،' => {
                if !o.commas && !(c == ',' && is_digit(prev) && is_digit(next)) { del[i] = true; }
            }
            '?' | '!' | '？' | '！' | '¿' | '¡' => { if !o.question_exclaim { del[i] = true; } }
            ':' | '：' | ';' | '；' => {
                if !o.dash_colon && !(is_digit(prev) && is_digit(next)) { del[i] = true; }
            }
            '—' | '–' | '―' => {
                if !o.dash_colon && !(is_digit(prev) && is_digit(next)) { del[i] = true; }
            }
            '-' => {
                // дефис внутри слов («кто-то») не трогаем — только отдельно стоящее тире
                let spaced = prev.map_or(true, is_ws) && next.map_or(true, is_ws);
                if !o.dash_colon && spaced { del[i] = true; }
            }
            _ => {}
        }
    }

    let mut out = String::with_capacity(text.len());
    let mut skipped = false;
    for i in 0..n {
        if del[i] { skipped = true; continue; }
        let c = repl[i].unwrap_or(chars[i]);
        if is_space(c) {
            if out.ends_with(|x: char| is_space(x)) { continue; }   // не оставляем двойных пробелов
        } else if skipped && CLOSERS.contains(&c) && out.ends_with(' ') {
            out.pop();                                              // пробел перед знаком после удаления
        }
        out.push(c);
        skipped = false;
    }
    let mut out = out.trim_matches(|c: char| is_space(c)).to_string();
    if !o.capital_start { out = lower_first(&out, lang); }
    if out.is_empty() { return text.to_string(); }
    out
}

/// Понижает только первую букву текста — если слово не выглядит именем/аббревиатурой (вторая буква тоже заглавная), язык не немецкий
/// и это не английское «I» / «I'm». Имя собственное в начале фразы тоже будет понижено — признаков проще нет.
fn lower_first(s: &str, lang: &str) -> String {
    let base = lang.split(|c| c == '-' || c == '_').next().unwrap_or("").to_lowercase();
    if base == "de" { return s.to_string(); }
    let chars: Vec<char> = s.chars().collect();
    let Some(pos) = chars.iter().position(|c| c.is_alphanumeric()) else { return s.to_string() };
    if !chars[pos].is_alphabetic() || !chars[pos].is_uppercase() { return s.to_string(); }
    let word: Vec<char> = chars[pos..].iter().take_while(|c| c.is_alphanumeric() || **c == '\'' || **c == '’').copied().collect();
    if word.len() >= 2 && word[1].is_alphabetic() && word[1].is_uppercase() { return s.to_string(); }   // ИИ, NASA
    if base == "en" && (word == ['I'] || (word.len() > 1 && word[0] == 'I' && (word[1] == '\'' || word[1] == '’'))) { return s.to_string(); }
    let mut v = chars; let lowered: String = v[pos].to_lowercase().collect();
    let mut res: String = v.drain(..pos).collect(); res.push_str(&lowered); res.extend(v[1..].iter()); res
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOFINAL: PunctOptions = PunctOptions::NO_FINAL_PERIOD;
    fn only(f: impl Fn(&mut PunctOptions)) -> PunctOptions { let mut o = PunctOptions::ALL; f(&mut o); o }

    #[test]
    fn all_is_identity() {
        for t in ["Привет, мир. Как дела?", "", "  x  ", "Hello... world!"] { assert_eq!(apply(t, &PunctOptions::ALL, "ru"), t); }
    }

    #[test]
    fn bits_roundtrip() {
        for b in 0..64 { assert_eq!(PunctOptions::from_bits(b).to_bits(), b); }
        assert_eq!(PunctOptions::from_bits(63), PunctOptions::ALL);
        assert_eq!(PunctOptions::from_bits(0), PunctOptions::NONE);
        assert_eq!(PunctOptions::from_bits(62), PunctOptions::NO_FINAL_PERIOD);
    }

    /// (вход, ожидание, язык) для «Без точки в конце»
    #[test]
    fn no_final_period_table() {
        let cases = [
            ("Давай созвонимся после обеда.", "Давай созвонимся после обеда", "ru"),
            ("Привет. Как дела.", "Привет. Как дела", "ru"),
            ("Ты придёшь?", "Ты придёшь?", "ru"),
            ("Отлично!", "Отлично!", "ru"),
            ("Подожди...", "Подожди...", "ru"),
            ("Подожди…", "Подожди…", "ru"),
            ("Купи хлеб, молоко и т.д.", "Купи хлеб, молоко и т.д.", "ru"),
            ("Это было в 2024.", "Это было в 2024.", "ru"),
            ("Работает с 9 до 18 ч.", "Работает с 9 до 18 ч.", "ru"),
            ("Это сделал я.", "Это сделал я", "ru"),
            ("  Привет.  ", "Привет", "ru"),
            ("Let's catch up after lunch.", "Let's catch up after lunch", "en"),
            ("Send it to Dr. Smith.", "Send it to Dr. Smith", "en"),
            ("We need milk, eggs, etc.", "We need milk, eggs, etc.", "en"),
            ("It costs 3.5.", "It costs 3.5.", "en"),
            ("Version 2.", "Version 2.", "en"),
            ("Die Präsentation ist fertig.", "Die Präsentation ist fertig", "de"),
            ("Wir treffen uns am 5.", "Wir treffen uns am 5.", "de"),
            ("明日の会議は午後三時に始まります。", "明日の会議は午後三時に始まります", "ja"),
            ("本当ですか？", "本当ですか？", "ja"),
            ("See https://example.com/a.b.", "See https://example.com/a.b", "en"),
            (".", ".", "en"),
        ];
        for (i, e, l) in cases { assert_eq!(apply(i, &NOFINAL, l), e, "{i:?}"); }
    }

    #[test]
    fn inner_periods() {
        let o = only(|o| o.inner_periods = false);
        let cases = [
            ("Привет. Как дела. Всё хорошо.", "Привет Как дела Всё хорошо.", "ru"),
            ("Цена 3.5 рубля. Берём.", "Цена 3.5 рубля Берём.", "ru"),
            ("Это т.е. вот так. Да.", "Это т.е. вот так Да.", "ru"),
            ("Купи хлеб и т. д. Потом домой.", "Купи хлеб и т. д. Потом домой.", "ru"),
            ("Встреча в 10:30. Не опаздывай.", "Встреча в 10:30. Не опаздывай.", "ru"),
            ("Встреча в обед. Не опаздывай.", "Встреча в обед Не опаздывай.", "ru"),
            ("Кто-то пришёл. Это он.", "Кто-то пришёл Это он.", "ru"),
            ("Hello. How are you? Fine.", "Hello How are you? Fine.", "en"),
            ("Use e.g. this one. Or that.", "Use e.g. this one Or that.", "en"),
            ("Write to me@example.com. Thanks.", "Write to me@example.com Thanks.", "en"),
            ("Open www.example.com. Then go.", "Open www.example.com Then go.", "en"),
            ("Wait... what. Really.", "Wait... what Really.", "en"),
            ("Am 5. Mai ist es so. Ja.", "Am 5. Mai ist es so Ja.", "de"),
            ("今日は晴れです。明日は雨です。", "今日は晴れです 明日は雨です。", "ja"),
        ];
        for (i, e, l) in cases { assert_eq!(apply(i, &o, l), e, "{i:?}"); }
    }

    #[test]
    fn commas() {
        let o = only(|o| o.commas = false);
        let cases = [
            ("Привет, мир, как дела?", "Привет мир как дела?", "ru"),
            ("Цена 3,5 рубля, ну и 1,000.", "Цена 3,5 рубля ну и 1,000.", "ru"),
            ("Well, I think, yes.", "Well I think yes.", "en"),
            ("In 1,000 cases, maybe.", "In 1,000 cases maybe.", "en"),
            ("Hallo, wie geht's?", "Hallo wie geht's?", "de"),
            ("今日は、晴れです、たぶん。", "今日は晴れですたぶん。", "ja"),
            ("Write to a,b@example.com, please", "Write to a,b@example.com please", "en"),
        ];
        for (i, e, l) in cases { assert_eq!(apply(i, &o, l), e, "{i:?}"); }
    }

    #[test]
    fn question_exclaim() {
        let o = only(|o| o.question_exclaim = false);
        let cases = [
            ("Ты придёшь? Отлично!", "Ты придёшь Отлично", "ru"),
            ("Really?! Yes!", "Really Yes", "en"),
            ("Open https://example.com/?a=1 now!", "Open https://example.com/?a=1 now", "en"),
            ("¿Cómo estás? ¡Bien!", "Cómo estás Bien", "es"),
            ("本当ですか？はい！", "本当ですかはい", "ja"),
        ];
        for (i, e, l) in cases { assert_eq!(apply(i, &o, l), e, "{i:?}"); }
    }

    #[test]
    fn dashes_and_colons() {
        let o = only(|o| o.dash_colon = false);
        let cases = [
            ("Москва — столица: большая; красивая.", "Москва столица большая красивая.", "ru"),
            ("Кто-то пришёл в 10:30 - рано.", "Кто-то пришёл в 10:30 рано.", "ru"),
            ("Счёт 3:1, страницы 10–20.", "Счёт 3:1, страницы 10–20.", "ru"),
            ("Note: it works - mostly.", "Note it works mostly.", "en"),
            ("See https://example.com: now", "See https://example.com now", "en"),
            ("Well-known fact", "Well-known fact", "en"),
        ];
        for (i, e, l) in cases { assert_eq!(apply(i, &o, l), e, "{i:?}"); }
    }

    #[test]
    fn capital_start() {
        let o = only(|o| o.capital_start = false);
        let cases = [
            ("Привет, мир", "привет, мир", "ru"),
            ("ИИ работает", "ИИ работает", "ru"),
            ("«Привет» сказал он", "«привет» сказал он", "ru"),
            ("Hello world", "hello world", "en"),
            ("I think so", "I think so", "en"),
            ("I'm here", "I'm here", "en"),
            ("It works", "it works", "en"),
            ("NASA launched", "NASA launched", "en"),
            ("Die Präsentation", "Die Präsentation", "de"),
            ("Ärger gibt es", "Ärger gibt es", "de-AT"),
            ("明日の会議", "明日の会議", "ja"),
            ("3 яблока", "3 яблока", "ru"),
            ("Привет. Как дела", "привет. Как дела", "ru"),
        ];
        for (i, e, l) in cases { assert_eq!(apply(i, &o, l), e, "{i:?}"); }
    }

    #[test]
    fn no_punctuation_mode() {
        let cases = [
            ("Привет, мир! Как дела? Всё хорошо — спасибо.", "привет мир Как дела Всё хорошо спасибо", "ru"),
            ("Hello, world. See https://example.com/x.y, ok?", "hello world See https://example.com/x.y ok", "en"),
            ("Hallo, Welt. Wie geht's?", "Hallo Welt Wie geht's", "de"),
            ("こんにちは、世界。元気ですか？", "こんにちは世界 元気ですか", "ja"),
            ("Цена 3,5 рубля. Время 10:30.", "цена 3,5 рубля Время 10:30.", "ru"),
        ];
        for (i, e, l) in cases { assert_eq!(apply(i, &PunctOptions::NONE, l), e, "{i:?}"); }
    }

    #[test]
    fn no_double_spaces_and_no_space_before_marks() {
        let o = PunctOptions::NONE;
        let r = apply("Слово , другое — ещё . Конец", &o, "ru");
        assert!(!r.contains("  "), "{r:?}");
        assert!(!r.contains(" ,") && !r.contains(" ."), "{r:?}");
        let r = apply("a - b, c", &only(|o| { o.commas = false; o.dash_colon = false }), "en");
        assert_eq!(r, "a b c");
    }

    #[test]
    fn never_empties_the_text() {
        assert_eq!(apply("...", &PunctOptions::NONE, "en"), "...");
        assert_eq!(apply("?", &PunctOptions::NONE, "en"), "?");
        assert_eq!(apply("", &PunctOptions::NONE, "en"), "");
    }
}

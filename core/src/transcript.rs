//! Результат расшифровки файла: сегменты со временем и чистые форматтеры (txt, markdown, SRT, WebVTT, JSON).
//! Платформенного кода нет, модели не нужны: всё проверяется юнит-тестами и переиспользуется в портах.
use crate::punct::{self, PunctOptions};

/// Кусок речи: начало и конец в секундах от начала файла. `para` — модель абзацев (tinypar) начинает здесь новый абзац.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub para: bool,
}

/// Пауза между сегментами, с которой начинается новый абзац (txt/markdown).
pub const PARA_GAP_SEC: f64 = 1.5;
/// Абзац длиннее этого (в символах) закрывается на ближайшем конце предложения, даже без паузы.
pub const PARA_MAX_CHARS: usize = 700;
/// Ширина строки субтитров (CJK-символ считается за два).
pub const CUE_LINE_WIDTH: usize = 42;
pub const CUE_MAX_LINES: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Txt,
    Markdown,
    Srt,
    Vtt,
    Json,
}

impl Format {
    /// 0 txt, 1 markdown, 2 srt, 3 vtt, 4 json — номера зафиксированы в C API.
    pub fn from_index(i: i32) -> Option<Format> {
        Some(match i {
            0 => Format::Txt,
            1 => Format::Markdown,
            2 => Format::Srt,
            3 => Format::Vtt,
            4 => Format::Json,
            _ => return None,
        })
    }
    pub fn extension(self) -> &'static str {
        match self {
            Format::Txt => "txt",
            Format::Markdown => "md",
            Format::Srt => "srt",
            Format::Vtt => "vtt",
            Format::Json => "json",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FormatOptions<'a> {
    pub file_name: &'a str,
    pub duration_sec: f64,
    /// Код языка распознавания (для JSON).
    pub language: &'a str,
    /// Дата для заголовка markdown, уже готовой строкой (например 2027-01-01): часов и календаря в ядре нет.
    pub date: &'a str,
    /// markdown: `[mm:ss]` в начале абзаца.
    pub timestamps: bool,
    /// Подписи заголовка markdown по-русски (иначе по-английски).
    pub ui_ru: bool,
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFF60 | 0x20000..=0x2FFFF)
}
fn width(c: char) -> usize {
    if is_cjk(c) {
        2
    } else {
        1
    }
}

/// Склеивает два куска текста: пробел между ними, кроме стыка CJK-символов.
fn join_into(out: &mut String, next: &str) {
    let next = next.trim();
    if next.is_empty() {
        return;
    }
    if !out.is_empty() {
        let (a, b) = (
            out.chars().next_back().unwrap(),
            next.chars().next().unwrap(),
        );
        if !(is_cjk(a) || is_cjk(b)) {
            out.push(' ');
        }
    }
    out.push_str(next);
}

fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------- знаки препинания ----------

/// Применяет настройки знаков препинания к сегментам. Точка в конце сегмента — это «между предложениями»,
/// кроме самого последнего; заглавная в начале — только у первого. Сегменты, ставшие пустыми, выбрасываются.
pub fn apply_punct(raw: &[Segment], o: &PunctOptions, lang: &str) -> Vec<Segment> {
    if *o == PunctOptions::ALL {
        return raw.to_vec();
    }
    let last = raw.len().saturating_sub(1);
    let mut out = Vec::with_capacity(raw.len());
    for (i, s) in raw.iter().enumerate() {
        let mut so = *o;
        if i != last {
            so.final_period = o.inner_periods;
        }
        if i != 0 {
            so.capital_start = true;
        }
        let text = punct::apply(&s.text, &so, lang);
        if text.trim().is_empty() {
            continue;
        }
        out.push(Segment { text, ..s.clone() });
    }
    out
}

// ---------- время ----------

fn split_ms(secs: f64) -> (u64, u64, u64, u64) {
    let ms = if secs.is_finite() && secs > 0.0 {
        (secs * 1000.0).round() as u64
    } else {
        0
    };
    (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}
/// `HH:MM:SS,mmm` (SRT) или `HH:MM:SS.mmm` (WebVTT); часы не ограничены двумя знаками.
pub fn format_clock(secs: f64, ms_sep: char) -> String {
    let (h, m, s, ms) = split_ms(secs);
    format!("{h:02}:{m:02}:{s:02}{ms_sep}{ms:03}")
}
/// `m:ss` или `h:mm:ss` — длительность для заголовка.
pub fn format_duration(secs: f64) -> String {
    let (h, m, s, ms) = split_ms(secs);
    let s = s + (ms >= 500) as u64; // округление до секунды; 59.6 → 1:00
    let (h, m, s) = if s == 60 {
        if m == 59 {
            (h + 1, 0, 0)
        } else {
            (h, m + 1, 0)
        }
    } else {
        (h, m, s)
    };
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}
/// `[mm:ss]`, а с часа и дальше `[h:mm:ss]` (время отбрасывается вниз до секунды).
pub fn format_stamp(secs: f64) -> String {
    let (h, m, s, _) = split_ms(secs);
    if h > 0 {
        format!("[{h}:{m:02}:{s:02}]")
    } else {
        format!("[{m:02}:{s:02}]")
    }
}

// ---------- абзацы ----------

#[derive(Clone, Debug, PartialEq)]
pub struct Paragraph {
    pub start: f64,
    pub text: String,
}

fn ends_sentence(s: &str) -> bool {
    s.trim_end()
        .ends_with(['.', '!', '?', '…', '。', '！', '？'])
}

pub fn paragraphs(segs: &[Segment]) -> Vec<Paragraph> {
    let mut out: Vec<Paragraph> = Vec::new();
    let mut cur = String::new();
    let mut cur_start = 0.0;
    let mut prev_end = 0.0;
    for s in segs {
        let t = normalize(&s.text);
        if t.is_empty() {
            continue;
        }
        let brk = !cur.is_empty()
            && (s.para
                || s.start - prev_end >= PARA_GAP_SEC
                || (cur.chars().count() >= PARA_MAX_CHARS && ends_sentence(&cur)));
        if brk {
            out.push(Paragraph {
                start: cur_start,
                text: std::mem::take(&mut cur),
            });
        }
        if cur.is_empty() {
            cur_start = s.start;
        }
        join_into(&mut cur, &t);
        prev_end = s.end;
    }
    if !cur.is_empty() {
        out.push(Paragraph {
            start: cur_start,
            text: cur,
        });
    }
    out
}

// ---------- субтитры ----------

#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub lines: Vec<String>,
}

/// Переносит текст по строкам не шире `max` (слова не рвутся, кроме слов длиннее строки и текста без пробелов — CJK).
pub fn wrap_lines(text: &str, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let (mut cur, mut cur_w) = (String::new(), 0usize);
    let flush = |lines: &mut Vec<String>, cur: &mut String, w: &mut usize| {
        if !cur.is_empty() {
            lines.push(std::mem::take(cur));
            *w = 0;
        }
    };
    for word in text.split_whitespace() {
        let ww: usize = word.chars().map(width).sum();
        if ww > max {
            // слово длиннее строки: режем по символам
            flush(&mut lines, &mut cur, &mut cur_w);
            for c in word.chars() {
                if cur_w + width(c) > max {
                    flush(&mut lines, &mut cur, &mut cur_w);
                }
                cur.push(c);
                cur_w += width(c);
            }
            continue;
        }
        let sep = if cur.is_empty() { 0 } else { 1 };
        if cur_w + sep + ww > max {
            flush(&mut lines, &mut cur, &mut cur_w);
        }
        if !cur.is_empty() {
            cur.push(' ');
            cur_w += 1;
        }
        cur.push_str(word);
        cur_w += ww;
    }
    flush(&mut lines, &mut cur, &mut cur_w);
    lines
}

/// Сегменты → реплики: строки ≤ 42, не более двух в реплике; длинный сегмент делится на несколько реплик,
/// время между ними — пропорционально длине текста. Реплики идут по возрастанию и не выходят за границы сегмента.
pub fn cues(segs: &[Segment]) -> Vec<Cue> {
    let mut out = Vec::new();
    for s in segs {
        let lines = wrap_lines(&s.text, CUE_LINE_WIDTH);
        if lines.is_empty() {
            continue;
        }
        let (start, end) = (s.start, s.end.max(s.start));
        let groups: Vec<&[String]> = lines.chunks(CUE_MAX_LINES).collect();
        let weight = |g: &[String]| {
            g.iter()
                .map(|l| l.chars().map(width).sum::<usize>())
                .sum::<usize>()
                .max(1) as f64
        };
        let total: f64 = groups.iter().map(|g| weight(g)).sum();
        let mut acc = 0.0;
        for g in groups {
            let a = start + (end - start) * acc / total;
            acc += weight(g);
            let b = if (acc - total).abs() < 1e-9 {
                end
            } else {
                start + (end - start) * acc / total
            };
            out.push(Cue {
                start: a,
                end: b,
                lines: g.to_vec(),
            });
        }
    }
    out
}

fn escape_vtt(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn to_srt(segs: &[Segment]) -> String {
    let mut o = String::new();
    for (i, c) in cues(segs).iter().enumerate() {
        o.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            format_clock(c.start, ','),
            format_clock(c.end, ','),
            c.lines.join("\n")
        ));
    }
    o
}

pub fn to_vtt(segs: &[Segment]) -> String {
    let mut o = String::from("WEBVTT\n\n");
    for c in cues(segs) {
        let text: Vec<String> = c.lines.iter().map(|l| escape_vtt(l)).collect();
        o.push_str(&format!(
            "{} --> {}\n{}\n\n",
            format_clock(c.start, '.'),
            format_clock(c.end, '.'),
            text.join("\n")
        ));
    }
    o
}

// ---------- текст и markdown ----------

pub fn to_txt(segs: &[Segment]) -> String {
    let p: Vec<String> = paragraphs(segs).into_iter().map(|p| p.text).collect();
    let mut s = p.join("\n\n");
    if !s.is_empty() {
        s.push('\n');
    }
    s
}

/// Экранирует знаки разметки в одной строке (имя файла в заголовке).
pub fn escape_md_inline(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(
            c,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '~' | '&'
        ) {
            o.push('\\');
        }
        if c == '\n' || c == '\r' {
            o.push(' ');
        } else {
            o.push(c);
        }
    }
    o
}
/// Экранирует начало абзаца, которое markdown принял бы за заголовок, список, цитату или нумерацию.
pub fn escape_md_line_start(s: &str) -> String {
    let t = s.trim_start();
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    let numbered = digits > 0 && t[digits..].starts_with(['.', ')']);
    if t.starts_with(['#', '>', '-', '+', '*', '=', '`', '~', '|', '[']) || numbered {
        let mut o = String::with_capacity(s.len() + 1);
        if numbered {
            o.push_str(&t[..digits]);
            o.push('\\');
            o.push_str(&t[digits..]);
        } else {
            o.push('\\');
            o.push_str(t);
        }
        return o;
    }
    s.to_string()
}

pub fn to_markdown(segs: &[Segment], o: &FormatOptions) -> String {
    let (dl, datel) = if o.ui_ru {
        ("Длительность", "Дата")
    } else {
        ("Duration", "Date")
    };
    let name = escape_md_inline(if o.file_name.trim().is_empty() {
        "Transcript"
    } else {
        o.file_name.trim()
    });
    let mut s = format!("# {name}\n\n*{dl}: {}", format_duration(o.duration_sec));
    if !o.date.trim().is_empty() {
        s.push_str(&format!(" · {datel}: {}", escape_md_inline(o.date.trim())));
    }
    s.push_str("*\n");
    for p in paragraphs(segs) {
        s.push('\n');
        if o.timestamps {
            s.push_str(&format!("{} {}\n", format_stamp(p.start), p.text));
        } else {
            s.push_str(&escape_md_line_start(&p.text));
            s.push('\n');
        }
    }
    s
}

// ---------- JSON ----------

pub fn escape_json(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '\u{8}' => o.push_str("\\b"),
            '\u{c}' => o.push_str("\\f"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                o.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => o.push(c),
        }
    }
    o
}
fn num(x: f64) -> String {
    if x.is_finite() {
        format!("{:.3}", x.max(0.0))
    } else {
        "0.000".into()
    }
}

pub fn to_json(segs: &[Segment], o: &FormatOptions) -> String {
    let mut s = format!("{{\n  \"file\": \"{}\",\n  \"duration_sec\": {},\n  \"language\": \"{}\",\n  \"segments\": [", escape_json(o.file_name), num(o.duration_sec), escape_json(o.language));
    let items: Vec<String> = segs
        .iter()
        .map(|g| {
            format!(
                "\n    {{\"start\": {}, \"end\": {}, \"text\": \"{}\"}}",
                num(g.start),
                num(g.end),
                escape_json(&normalize(&g.text))
            )
        })
        .collect();
    s.push_str(&items.join(","));
    s.push_str(if items.is_empty() {
        "]\n}\n"
    } else {
        "\n  ]\n}\n"
    });
    s
}

pub fn format(segs: &[Segment], f: Format, o: &FormatOptions) -> String {
    match f {
        Format::Txt => to_txt(segs),
        Format::Markdown => to_markdown(segs, o),
        Format::Srt => to_srt(segs),
        Format::Vtt => to_vtt(segs),
        Format::Json => to_json(segs, o),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start: f64, end: f64, text: &str) -> Segment {
        Segment {
            start,
            end,
            text: text.into(),
            para: false,
        }
    }
    fn opts<'a>() -> FormatOptions<'a> {
        FormatOptions {
            file_name: "talk.mp4",
            duration_sec: 3725.5,
            language: "en",
            date: "2027-01-01",
            timestamps: false,
            ui_ru: false,
        }
    }

    #[test]
    fn clocks() {
        assert_eq!(format_clock(0.0, ','), "00:00:00,000");
        assert_eq!(format_clock(1.5, '.'), "00:00:01.500");
        assert_eq!(format_clock(3661.042, ','), "01:01:01,042");
        assert_eq!(format_clock(3600.0 * 12.0 + 59.9996, ','), "12:01:00,000"); // округление переносится
        assert_eq!(format_clock(100.0 * 3600.0, '.'), "100:00:00.000"); // больше 99 часов
        assert_eq!(format_clock(-5.0, ','), "00:00:00,000");
        assert_eq!(format_clock(f64::NAN, ','), "00:00:00,000");
    }
    #[test]
    fn durations_and_stamps() {
        assert_eq!(format_duration(0.0), "0:00");
        assert_eq!(format_duration(59.6), "1:00");
        assert_eq!(format_duration(3599.6), "1:00:00");
        assert_eq!(format_duration(3725.5), "1:02:06");
        assert_eq!(format_duration(7.0 * 3600.0 + 5.0), "7:00:05");
        assert_eq!(format_stamp(5.9), "[00:05]");
        assert_eq!(format_stamp(754.0), "[12:34]");
        assert_eq!(format_stamp(3600.0), "[1:00:00]");
        assert_eq!(format_stamp(3725.0), "[1:02:05]");
    }

    #[test]
    fn wraps_and_splits() {
        let l = wrap_lines(
            "one two three four five six seven eight nine ten eleven twelve",
            20,
        );
        assert!(l.iter().all(|x| x.chars().count() <= 20), "{l:?}");
        assert_eq!(
            l.join(" "),
            "one two three four five six seven eight nine ten eleven twelve"
        );
        let long = wrap_lines(&"x".repeat(100), 42);
        assert_eq!(
            long.iter().map(|x| x.len()).collect::<Vec<_>>(),
            vec![42, 42, 16]
        );
        let cjk = wrap_lines(&"你".repeat(50), 42);
        assert!(
            cjk.iter().all(|x| x.chars().count() <= 21) && cjk.len() == 3,
            "{cjk:?}"
        );
        assert!(wrap_lines("   ", 42).is_empty());
    }

    #[test]
    fn cues_are_ordered_and_bounded() {
        let text = "This is a fairly long sentence that certainly cannot fit into two subtitle lines of forty two characters each, so it must be split in several cues.";
        let segs = vec![seg(10.0, 22.0, text), seg(23.0, 24.0, "Short.")];
        let c = cues(&segs);
        assert!(c.len() >= 3);
        for x in &c {
            assert!(
                x.lines.len() <= 2 && x.lines.iter().all(|l| l.chars().count() <= 42),
                "{x:?}"
            );
            assert!(x.start <= x.end);
        }
        for w in c.windows(2) {
            assert!(w[0].end <= w[1].start + 1e-9, "{w:?}");
        }
        assert_eq!(c[0].start, 10.0);
        assert!((c[c.len() - 2].end - 22.0).abs() < 1e-9 && c.last().unwrap().start == 23.0);
    }

    #[test]
    fn srt_over_an_hour() {
        let s = to_srt(&[
            seg(3599.9, 3601.25, "Hello there."),
            seg(7322.0, 7323.5, "Second one."),
        ]);
        assert_eq!(s, "1\n00:59:59,900 --> 01:00:01,250\nHello there.\n\n2\n02:02:02,000 --> 02:02:03,500\nSecond one.\n\n");
    }

    #[test]
    fn vtt_header_and_escaping() {
        let v = to_vtt(&[seg(0.0, 2.0, "a < b & c --> d")]);
        assert!(v.starts_with("WEBVTT\n\n00:00:00.000 --> 00:00:02.000\n"));
        assert!(v.contains("a &lt; b &amp; c --&gt; d"));
        assert!(!v.lines().skip(3).any(|l| l.contains("-->")), "{v}");
        assert_eq!(to_vtt(&[]), "WEBVTT\n\n");
    }

    #[test]
    fn paragraphs_by_pauses() {
        let segs = vec![
            seg(0.0, 2.0, "One."),
            seg(2.2, 4.0, "Two."),
            seg(6.0, 7.0, "Three."),
            Segment {
                para: true,
                ..seg(7.1, 8.0, "Four.")
            },
        ];
        let p = paragraphs(&segs);
        assert_eq!(
            p.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(),
            vec!["One. Two.", "Three.", "Four."]
        );
        assert_eq!(p[1].start, 6.0);
        assert_eq!(to_txt(&segs), "One. Two.\n\nThree.\n\nFour.\n");
        assert_eq!(to_txt(&[]), "");
    }
    #[test]
    fn long_paragraph_is_cut_at_sentence_end() {
        let sentence = "Это довольно длинное предложение для проверки ограничения длины абзаца. ";
        let segs: Vec<Segment> = (0..20)
            .map(|i| seg(i as f64 * 4.0, i as f64 * 4.0 + 3.9, sentence.trim()))
            .collect();
        let p = paragraphs(&segs);
        assert!(
            p.len() >= 2
                && p.iter()
                    .all(|x| x.text.chars().count() < PARA_MAX_CHARS + 100),
            "{}",
            p.len()
        );
    }
    #[test]
    fn cjk_joins_without_space() {
        assert_eq!(
            to_txt(&[seg(0.0, 1.0, "你好。"), seg(1.0, 2.0, "世界。")]),
            "你好。世界。\n"
        );
    }

    #[test]
    fn markdown_header_timestamps_and_escaping() {
        let segs = vec![
            seg(0.0, 2.0, "# not a heading"),
            seg(4000.0, 4002.0, "1. not a list"),
        ];
        let mut o = opts();
        o.file_name = "my_talk [v2] *final*.mp4";
        let m = to_markdown(&segs, &o);
        assert!(
            m.starts_with(
                "# my\\_talk \\[v2\\] \\*final\\*.mp4\n\n*Duration: 1:02:06 · Date: 2027-01-01*\n"
            ),
            "{m}"
        );
        assert!(
            m.contains("\n\\# not a heading\n") && m.contains("\n\n1\\. not a list\n")
                || m.contains("\n\n1\\. not a list"),
            "{m}"
        );
        o.timestamps = true;
        o.ui_ru = true;
        let m = to_markdown(&segs, &o);
        assert!(m.contains("Длительность: 1:02:06 · Дата: 2027-01-01"));
        assert!(
            m.contains("\n[00:00] # not a heading\n") && m.contains("\n[1:06:40] 1. not a list\n"),
            "{m}"
        );
        assert!(to_markdown(&[], &opts()).ends_with("*\n"));
    }

    #[test]
    fn json_is_valid_and_escaped() {
        let mut o = opts();
        o.file_name = "a \"q\" \\ \u{1}\n.wav";
        let j = to_json(&[seg(1.0, 2.25, "say \"hi\"\tnow\u{2028}")], &o);
        assert!(
            j.contains("\"file\": \"a \\\"q\\\" \\\\ \\u0001\\n.wav\""),
            "{j}"
        );
        assert!(j.contains("\"duration_sec\": 3725.500") && j.contains("\"language\": \"en\""));
        assert!(
            j.contains("{\"start\": 1.000, \"end\": 2.250, \"text\": \"say \\\"hi\\\" now\"}"),
            "{j}"
        );
        assert_eq!(to_json(&[], &o).matches("\"segments\": []").count(), 1);
        assert_eq!(escape_json("\u{7f}é\u{2029}"), "\u{7f}é\\u2029");
    }

    #[test]
    fn punct_applies_per_segment() {
        let segs = vec![
            seg(0.0, 1.0, "Привет, мир."),
            seg(1.0, 2.0, "Как дела?"),
            seg(2.0, 3.0, "Хорошо."),
        ];
        let none = apply_punct(&segs, &PunctOptions::NO_FINAL_PERIOD, "ru");
        assert_eq!(
            none.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(),
            vec!["Привет, мир.", "Как дела?", "Хорошо"]
        );
        let bare = apply_punct(&segs, &PunctOptions::NONE, "ru");
        assert_eq!(
            bare.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(),
            vec!["привет мир", "Как дела", "Хорошо"]
        );
        assert_eq!(apply_punct(&segs, &PunctOptions::ALL, "ru"), segs);
    }
}

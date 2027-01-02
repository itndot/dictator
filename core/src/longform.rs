//! Расшифровка длинного файла: звук подаётся потоком, ядро режет его по паузам (VAD и голова конца реплики tinyasr),
//! распознаёт кусок за куском и отдаёт сегменты со временем. Оперативная память не зависит от длины файла:
//! tinyasr держит только скользящее окно за текущим куском.
use crate::engine::{join, Engine, PAD_HEAD, PAD_TAIL};
use crate::pause::PauseGate;
use crate::registry;
use crate::transcript::Segment;
use tinyasr::{Transcription, Word};

/// Предложение закрывает сегмент, если длится не меньше стольких секунд или символов (короткие склеиваются).
const SENTENCE_SPLIT_SEC: f64 = 3.0;
const SENTENCE_SPLIT_CHARS: usize = 70;

/// Сколько звука берём за одно чтение (секунды при 16 кГц).
pub const READ_SECONDS: usize = 2;

#[derive(Debug, PartialEq)]
pub struct Transcribed {
    pub segments: Vec<Segment>,
    /// Код языка, на котором шло распознавание.
    pub language: String,
    /// Сколько звука прочитано (секунды).
    pub duration_sec: f64,
}

/// Слова одного куска → сегменты. Слова-разрывы (tinypar, начинаются с `\n`) начинают новый сегмент с `para = true`.
/// `offset` — сколько секунд тишины добавлено в начало; `limit` — длина звука (конец не выходит за неё);
/// `floor` — конец прошлого сегмента: время не идёт назад.
pub fn words_to_segments(words: &[Word], offset: f64, limit: f64, floor: &mut f64) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut cur: Vec<&Word> = Vec::new();
    let mut para = false;
    let flush = |cur: &mut Vec<&Word>, para: bool, out: &mut Vec<Segment>, floor: &mut f64| {
        if cur.is_empty() {
            return;
        }
        let text = join(cur.iter().map(|w| (w.text.as_str(), w.join)));
        if !text.is_empty() {
            let start = (cur[0].start as f64 - offset)
                .max(*floor)
                .min(limit)
                .max(0.0);
            let end = (cur[cur.len() - 1].end as f64 - offset)
                .min(limit)
                .max(start);
            out.push(Segment {
                start,
                end,
                text,
                para,
            });
            *floor = end;
        }
        cur.clear();
    };
    for w in words {
        if w.text.starts_with('\n') {
            flush(&mut cur, para, &mut out, floor);
            para = true;
            continue;
        }
        if w.text.trim().is_empty() {
            continue;
        }
        cur.push(w);
        // Конец предложения — хорошее место для границы сегмента (субтитры и JSON получаются мельче и точнее по времени),
        // но совсем короткие предложения склеиваем.
        let ends = w
            .text
            .trim_end()
            .ends_with(['.', '!', '?', '…', '。', '！', '？']);
        let dur = (w.end - cur[0].start) as f64;
        let chars: usize = cur.iter().map(|x| x.text.chars().count() + 1).sum();
        if ends && (dur >= SENTENCE_SPLIT_SEC || chars >= SENTENCE_SPLIT_CHARS) {
            flush(&mut cur, para, &mut out, floor);
            para = false;
        }
    }
    flush(&mut cur, para, &mut out, floor);
    out
}

/// Читает звук 16 кГц mono f32 через `read` (заполняет буфер, возвращает число сэмплов; 0 — конец) и распознаёт.
/// `progress(позиция_в_секундах)` вызывается регулярно; `false` — отмена (тогда `Ok(None)`).
/// Язык один (`lang` — код из реестра), модель при необходимости загружается.
pub fn transcribe_stream(
    e: &mut Engine,
    lang: &str,
    read: &mut dyn FnMut(&mut [f32]) -> Result<usize, String>,
    progress: &mut dyn FnMut(f64) -> bool,
) -> Result<Option<Transcribed>, String> {
    transcribe_stream_gated(e, lang, read, progress, None)
}

/// То же, но с паузой: между шагами (чтение порции звука, выдача очередного куска tinyasr) поток проходит `gate.checkpoint()`
/// и, пока хозяин просит паузу, спит. Начатый вызов tinyasr не прерывается и не отбрасывается — пауза наступает на его границе,
/// поэтому результат побайтно тот же, что без пауз. Отмена через `gate.cancel()` будит спящий поток и даёт `Ok(None)`.
pub fn transcribe_stream_gated(
    e: &mut Engine,
    lang: &str,
    read: &mut dyn FnMut(&mut [f32]) -> Result<usize, String>,
    progress: &mut dyn FnMut(f64) -> bool,
    gate: Option<&PauseGate>,
) -> Result<Option<Transcribed>, String> {
    let ok = || gate.is_none_or(|g| g.checkpoint());
    let entry = registry::find(lang).ok_or_else(|| format!("язык {lang} неизвестен"))?;
    if !ok() {
        return Ok(None);
    }
    e.load(lang)?;
    let m = e.models().ok_or("модель не загружена")?;
    let mut t = Transcription::new(m, entry.code, 4)?;
    let offset = PAD_HEAD as f64 / 16000.0;
    // Модель теряет первое слово, если речь с первого сэмпла: та же тишина в начале, что и у живой диктовки.
    t.push(&vec![0.0f32; PAD_HEAD]);
    let mut buf = vec![0.0f32; 16000 * READ_SECONDS];
    let mut segs: Vec<Segment> = Vec::new();
    let (mut total, mut floor) = (0usize, 0.0f64);
    if !progress(0.0) {
        return Ok(None);
    }
    loop {
        if !ok() {
            return Ok(None);
        }
        let n = read(&mut buf)?;
        if n == 0 {
            break;
        }
        let n = n.min(buf.len());
        total += n;
        t.push(&buf[..n]);
        let limit = total as f64 / 16000.0;
        loop {
            if !ok() {
                return Ok(None);
            }
            let Some(w) = t.next() else { break };
            segs.extend(words_to_segments(&w, offset, limit, &mut floor));
            if !progress((t.position() as f64 - offset).clamp(0.0, limit)) {
                return Ok(None);
            }
        }
        if !progress((t.position() as f64 - offset).clamp(0.0, limit)) {
            return Ok(None);
        }
    }
    t.push(&vec![0.0f32; PAD_TAIL]);
    t.finish();
    let limit = total as f64 / 16000.0;
    loop {
        if !ok() {
            return Ok(None);
        }
        let Some(w) = t.next() else { break };
        segs.extend(words_to_segments(&w, offset, limit, &mut floor));
        if !progress((t.position() as f64 - offset).clamp(0.0, limit)) {
            return Ok(None);
        }
    }
    progress(limit);
    Ok(Some(Transcribed {
        segments: segs,
        language: entry.code.to_string(),
        duration_sec: limit,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(text: &str, start: f32, end: f32, join: bool) -> Word {
        Word {
            text: text.into(),
            start,
            end,
            join,
        }
    }

    #[test]
    fn words_become_segments_with_shifted_monotonic_times() {
        let words = [
            w("Привет,", 0.4, 0.8, false),
            w("мир.", 0.9, 1.3, false),
            w("\n\n", 1.3, 1.3, true),
            w("Ок", 2.5, 2.9, false),
        ];
        let mut floor = 0.0;
        let s = words_to_segments(&words, 0.3, 100.0, &mut floor);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].text.as_str(), s[0].para), ("Привет, мир.", false));
        assert!((s[0].start - 0.1).abs() < 1e-6 && (s[0].end - 1.0).abs() < 1e-6);
        assert_eq!((s[1].text.as_str(), s[1].para), ("Ок", true));
        assert!(s[1].start >= s[0].end && floor == s[1].end);
    }
    #[test]
    fn long_pieces_split_at_sentence_ends_but_short_sentences_merge() {
        let words = [
            w("Hello.", 0.0, 0.5, false),
            w("Yes.", 0.6, 0.9, false),
            w("Now", 1.0, 1.3, false),
            w("a", 1.4, 1.5, false),
            w("longer", 1.6, 2.5, false),
            w("one.", 2.6, 3.4, false),
            w("Next", 3.5, 3.8, false),
            w("bit", 3.9, 4.2, false),
        ];
        let mut floor = 0.0;
        let s = words_to_segments(&words, 0.0, 100.0, &mut floor);
        assert_eq!(
            s.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(),
            vec!["Hello. Yes. Now a longer one.", "Next bit"]
        );
        assert!(s[0].end <= s[1].start);
    }
    #[test]
    fn times_are_clamped() {
        let mut floor = 5.0;
        let s = words_to_segments(
            &[w("a", 1.0, 2.0, false), w("b", 9.0, 12.0, false)],
            0.0,
            10.0,
            &mut floor,
        );
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].start, s[0].end), (5.0, 10.0));
        let mut f = 0.0;
        assert!(words_to_segments(&[], 0.3, 1.0, &mut f).is_empty());
        assert!(words_to_segments(&[w("\n", 0.0, 0.0, true)], 0.3, 1.0, &mut f).is_empty());
        // начало до смещения не уходит в минус
        assert_eq!(
            words_to_segments(&[w("x", 0.1, 0.2, false)], 0.3, 1.0, &mut f)[0].start,
            0.0
        );
    }
}

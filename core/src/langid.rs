//! Автоопределение языка файла. У движка отдельная модель на каждый язык и нет встроенного определителя,
//! поэтому язык выбирает tinylid (tinyasr::lid, 4 МБ, лежит в бандле): он слышит только речь (Silero VAD) и отвечает
//! вероятностью среди языков, модели которых скачаны. Уверенность низкая — ответа нет (оболочка берёт язык диктовки).
use crate::engine::Engine;
use crate::registry;
use tinyasr::lid::{Mode, Model};

/// Вероятность ниже — не гадаем (ядро отдаёт ответ вместе с вероятностью, порог решает `detect`).
pub const MIN_CONFIDENCE: f32 = 0.6;
/// Меньше речи в куске — кусок не учитывается.
const MIN_SPEECH_SEC: f32 = 1.5;
const RATE: f32 = 16000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Detection {
    /// Код языка из реестра (годится для `Engine::load`/`transcribe_stream`).
    pub lang: String,
    /// Вероятность среди скачанных языков (0..1).
    pub p: f32,
    /// Сколько секунд речи услышано в выборке.
    pub speech_sec: f32,
}

/// Где брать куски файла длительностью `duration` секунд: (начало, длина) в секундах. Короткий файл — целиком,
/// длинный — три куска по 15 с из разных мест (не с самого начала: там часто заставка или тишина).
pub fn sample_ranges(duration: f64) -> Vec<(f64, f64)> {
    const PIECE: f64 = 15.0;
    if duration <= 50.0 {
        return vec![(0.0, duration.max(0.0))];
    }
    [0.12, 0.45, 0.78]
        .iter()
        .map(|f| {
            let start = (duration * f).min(duration - PIECE).max(0.0);
            (start, PIECE)
        })
        .collect()
}

/// Языки, для которых на диске есть модель: по одному коду на язык (письменные варианты вроде `ar-EG`, `ja-Hira`
/// звучат одинаково, остаётся первый по реестру).
pub fn downloaded_languages(e: &Engine) -> Vec<&'static str> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for l in registry::LANGS {
        let b = base(l.code);
        if !e.has_model(l.code) || seen.contains(&b) {
            continue;
        }
        seen.push(b);
        out.push(l.code);
    }
    out
}

fn base(code: &str) -> String {
    code.split(['-', '_']).next().unwrap_or(code).to_lowercase()
}

/// Код из модели tinylid допустим для кандидата (как `allows` в tinylid: совпадение, общий базовый язык).
fn allows(cand: &str, lid_lang: &str) -> bool {
    let (bc, bl) = (base(cand), base(lid_lang));
    cand.eq_ignore_ascii_case(lid_lang) || bc == lid_lang.to_lowercase() || (bc.len() == cand.len() && cand.eq_ignore_ascii_case(&bl))
}

fn lid_model(e: &mut Engine) -> Result<&Model, String> {
    if e.lid.is_none() {
        let path = e.resolve("tinylid.bin").ok_or("нет tinylid.bin")?;
        let mut m = Model::from_file(path).map_err(|x| x.to_string())?;
        if let Some(v) = e.resolve("silero_vad.onnx") {
            let bytes = std::fs::read(v).map_err(|x| x.to_string())?;
            m.set_vad(&bytes).map_err(|x| x.to_string())?;
        }
        e.lid = Some(m);
    }
    Ok(e.lid.as_ref().unwrap())
}

/// Распознаёт язык по кускам звука (16 кГц mono). Вероятности кусков усредняются с весом по длине речи.
/// `None` — речи нет, кандидатов меньше двух, или определитель недоступен/не уверен (`p < MIN_CONFIDENCE`).
pub fn detect(e: &mut Engine, pieces: &[&[f32]], candidates: &[&str]) -> Result<Option<Detection>, String> {
    detect_raw(e, pieces, candidates).map(|d| d.filter(|d| d.p >= MIN_CONFIDENCE))
}

/// То же без порога уверенности (для измерений).
pub fn detect_raw(e: &mut Engine, pieces: &[&[f32]], candidates: &[&str]) -> Result<Option<Detection>, String> {
    if candidates.len() < 2 {
        return Ok(None);
    }
    let lid = lid_model(e)?;
    let langs = lid.languages();
    let mut acc = vec![0.0f32; langs.len()];
    let mut weight = 0.0f32;
    let mut speech_total = 0.0f32;
    for piece in pieces {
        let sp = lid.speech(piece);
        let x: &[f32] = sp.as_deref().unwrap_or(piece);
        let sec = x.len() as f32 / RATE;
        if sec < MIN_SPEECH_SEC {
            continue;
        }
        let probs = lid.restrict(&lid.predict(x, Mode::Fast), candidates);
        let w = sec.min(30.0);
        for (a, p) in acc.iter_mut().zip(&probs) {
            *a += p * w;
        }
        weight += w;
        speech_total += sec;
    }
    if weight == 0.0 {
        return Ok(None);
    }
    let best = (0..langs.len())
        .filter(|&i| candidates.iter().any(|c| allows(c, &langs[i])))
        .max_by(|&a, &b| acc[a].total_cmp(&acc[b]));
    let Some(best) = best else { return Ok(None) };
    let heard = langs[best].as_str();
    // точнее из двух кодов: «uz-Cyrl» в списке при «uz» от модели
    let code = candidates.iter().copied().find(|c| allows(c, heard)).unwrap_or(heard);
    Ok(Some(Detection { lang: code.to_string(), p: acc[best] / weight, speech_sec: speech_total }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranges_cover_short_and_long_files() {
        assert_eq!(sample_ranges(12.0), vec![(0.0, 12.0)]);
        let r = sample_ranges(3600.0);
        assert_eq!(r.len(), 3);
        assert!(r[0].0 > 100.0 && r[2].0 < 3600.0 - 15.0 && r.windows(2).all(|w| w[0].0 + w[0].1 < w[1].0));
        let r = sample_ranges(60.0);
        assert!(r.iter().all(|(s, l)| *s >= 0.0 && s + l <= 60.0 + 1e-9));
    }
    #[test]
    fn allows_follows_tinylid() {
        assert!(allows("uz-Cyrl", "uz") && allows("ku", "ku-Sorani") && allows("ru", "RU"));
        assert!(!allows("uz-Cyrl", "ru") && !allows("ku-Sorani", "ku-Kurmanji"));
    }
    #[test]
    fn variants_collapse_to_one_code() {
        let base_dir = std::env::temp_dir().join(format!("dictator-langid-{}", std::process::id()));
        std::fs::create_dir_all(&base_dir).unwrap();
        for f in ["ar.tzf", "ja.tzf", "silero_vad.onnx"] {
            std::fs::write(base_dir.join(f), b"x").unwrap();
        }
        let e = Engine::new(&base_dir);
        assert_eq!(downloaded_languages(&e), vec!["ar", "ja"]);
        let _ = std::fs::remove_dir_all(&base_dir);
    }
}

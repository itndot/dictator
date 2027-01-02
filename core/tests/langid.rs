//! Автоопределение языка на реальных моделях (пропускается, если моделей или тестовых данных нет).
use dictator_core::engine::Engine;
use dictator_core::langid::{detect, downloaded_languages};
use std::path::PathBuf;

fn models() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var("HOME").ok()?).join("Library/Application Support/Dictator/models");
    (p.join("en-ru-uk.tzf").exists() && p.join("tinylid.bin").exists()).then_some(p)
}
fn pcm(name: &str) -> Option<Vec<f32>> {
    let b = std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../testdata").join(name)).ok()?;
    Some(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

#[test]
fn picks_the_spoken_language_among_downloaded_models() {
    let (Some(m), Some(ru), Some(ja)) = (models(), pcm("ru1.f32"), pcm("ja1.f32")) else { return };
    let mut e = Engine::new(m);
    let cands = downloaded_languages(&e);
    assert!(cands.len() >= 2);
    let d = detect(&mut e, &[&ru], &cands).unwrap().expect("ru confident");
    assert_eq!(d.lang, "ru", "{d:?}");
    if cands.contains(&"ja") {
        assert_eq!(detect(&mut e, &[&ja], &cands).unwrap().expect("ja confident").lang, "ja");
    }
}

#[test]
fn silence_and_a_single_candidate_give_no_answer() {
    let Some(m) = models() else { return };
    let mut e = Engine::new(m);
    let silence = vec![0.0f32; 16000 * 10];
    assert_eq!(detect(&mut e, &[&silence], &["ru", "en"]).unwrap(), None);
    let Some(ru) = pcm("ru1.f32") else { return };
    assert_eq!(detect(&mut e, &[&ru], &["ru"]).unwrap(), None, "одна модель — выбирать не из чего");
}

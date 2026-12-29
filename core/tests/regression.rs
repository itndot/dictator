//! Регрессии на реальных моделях (пропускаются, если моделей или тестовых данных нет).
use dictator_core::engine::Engine;
use std::path::PathBuf;

fn models() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var("HOME").ok()?).join("Library/Application Support/Dictator/models");
    p.join("en-ru-uk.tzf").exists().then_some(p)
}
fn pcm(name: &str) -> Option<Vec<f32>> {
    let b = std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../testdata").join(name)).ok()?;
    Some(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

#[test]
fn first_word_not_lost_ru() {
    let (Some(m), Some(a)) = (models(), pcm("ru1.f32")) else { return };
    let mut e = Engine::new(m);
    let t = e.transcribe("ru", &a).unwrap();
    assert!(t.starts_with("Привет"), "потеряно первое слово: {t}");
}

#[test]
fn first_word_not_lost_ja() {
    let (Some(m), Some(a)) = (models(), pcm("ja1.f32")) else { return };
    let mut e = Engine::new(m);
    let t = e.transcribe("ja", &a).unwrap();
    assert!(t.contains("おはよう"), "потеряно приветствие: {t}");
}

#[test]
fn silence_and_noise_give_no_text() {
    let Some(m) = models() else { return };
    let mut e = Engine::new(m);
    let zeros = vec![0.0f32; 16000 * 3];
    assert_eq!(e.transcribe("ru", &zeros).unwrap(), "");
    // тихий шум комнаты ~ -60 dBFS
    let mut x: u32 = 12345;
    let noise: Vec<f32> = (0..16000 * 3).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); ((x >> 8) as f32 / 8388608.0 - 1.0) * 0.001 }).collect();
    assert_eq!(e.transcribe("ru", &noise).unwrap(), "");
    assert_eq!(e.transcribe("en", &[]).unwrap(), "");
    assert_eq!(e.transcribe("ru", &vec![0.0f32; 100]).unwrap(), "");
}

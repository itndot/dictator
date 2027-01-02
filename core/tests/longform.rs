//! Расшифровка длинного файла на реальных моделях (пропускается, если моделей или тестовых данных нет).
use dictator_core::engine::Engine;
use dictator_core::longform::transcribe_stream;
use std::path::PathBuf;

fn models() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var("HOME").ok()?)
        .join("Library/Application Support/Dictator/models");
    p.join("en-ru-uk.tzf").exists().then_some(p)
}
fn pcm(name: &str) -> Option<Vec<f32>> {
    let b = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../testdata")
            .join(name),
    )
    .ok()?;
    Some(
        b.chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect(),
    )
}
/// Три реплики через паузы по 4 секунды.
fn long_clip(a: &[f32]) -> Vec<f32> {
    let gap = vec![0.0f32; 16000 * 4];
    let mut v = Vec::new();
    for _ in 0..3 {
        v.extend_from_slice(a);
        v.extend_from_slice(&gap);
    }
    v
}
fn feed(pcm: &[f32]) -> impl FnMut(&mut [f32]) -> Result<usize, String> + '_ {
    let mut pos = 0;
    move |b: &mut [f32]| {
        let n = b.len().min(pcm.len() - pos).min(7777);
        b[..n].copy_from_slice(&pcm[pos..pos + n]);
        pos += n;
        Ok(n)
    }
}

#[test]
fn long_file_is_cut_into_ordered_segments() {
    let (Some(m), Some(a)) = (models(), pcm("ru1.f32")) else {
        return;
    };
    let v = long_clip(&a);
    let dur = v.len() as f64 / 16000.0;
    let mut e = Engine::new(m);
    let mut last = -1.0;
    let mut read = feed(&v);
    let t = transcribe_stream(&mut e, "ru", &mut read, &mut |p| {
        assert!(p >= last && p <= dur + 1e-6, "progress {p}");
        last = p;
        true
    })
    .unwrap()
    .unwrap();
    assert_eq!(t.language, "ru");
    assert!((t.duration_sec - dur).abs() < 1e-6);
    assert!(t.segments.len() >= 3, "{:?}", t.segments);
    assert!(
        t.segments[0].text.starts_with("Привет"),
        "{:?}",
        t.segments[0]
    );
    for w in t.segments.windows(2) {
        assert!(w[0].end <= w[1].start + 1e-9, "{w:?}");
    }
    assert!(t
        .segments
        .iter()
        .all(|s| s.start >= 0.0 && s.start <= s.end && s.end <= dur + 1e-6));
    assert!(last > dur - 1.0, "progress reached the end: {last}");
}

#[test]
fn silence_gives_no_segments_and_cancel_stops() {
    let (Some(m), Some(a)) = (models(), pcm("ru1.f32")) else {
        return;
    };
    let mut e = Engine::new(m);
    let zeros = vec![0.0f32; 16000 * 20];
    let t = transcribe_stream(&mut e, "ru", &mut feed(&zeros), &mut |_| true)
        .unwrap()
        .unwrap();
    assert!(t.segments.is_empty());
    let v = long_clip(&a);
    let mut calls = 0;
    let r = transcribe_stream(&mut e, "ru", &mut feed(&v), &mut |_| {
        calls += 1;
        calls < 3
    })
    .unwrap();
    assert!(r.is_none(), "cancel gives None");
    assert!(transcribe_stream(&mut e, "xx", &mut feed(&v), &mut |_| true).is_err());
    assert!(transcribe_stream(
        &mut e,
        "ru",
        &mut |_: &mut [f32]| Err("boom".to_string()),
        &mut |_| true
    )
    .is_err());
}

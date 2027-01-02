//! Пауза расшифровки файла на реальных моделях (пропускается, если моделей или тестовых данных нет):
//! результат с паузами в любых местах побайтно совпадает с результатом без пауз; отмена на паузе не виснет.
use dictator_core::engine::Engine;
use dictator_core::longform::{transcribe_stream_gated, Transcribed};
use dictator_core::pause::PauseGate;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

fn models() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var("HOME").ok()?).join("Library/Application Support/Dictator/models");
    p.join("en-ru-uk.tzf").exists().then_some(p)
}
fn pcm(name: &str) -> Option<Vec<f32>> {
    let b = std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../testdata").join(name)).ok()?;
    Some(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}
/// Реплики через паузы по 3 секунды: несколько кусков, чтобы паузы попадали в разные места.
fn clip(a: &[f32]) -> Vec<f32> {
    let gap = vec![0.0f32; 16000 * 3];
    let mut v = Vec::new();
    for _ in 0..5 {
        v.extend_from_slice(a);
        v.extend_from_slice(&gap);
    }
    v
}

/// Один прогон. `hook(номер_чтения)` вызывается перед каждым чтением порции звука (в рабочем потоке).
fn run(m: &PathBuf, v: &[f32], gate: &PauseGate, mut hook: impl FnMut(usize)) -> Result<Option<Transcribed>, String> {
    let mut e = Engine::new(m);
    let (mut pos, mut calls) = (0usize, 0usize);
    transcribe_stream_gated(
        &mut e,
        "ru",
        &mut |b: &mut [f32]| {
            hook(calls);
            calls += 1;
            let n = b.len().min(v.len() - pos).min(7777);
            b[..n].copy_from_slice(&v[pos..pos + n]);
            pos += n;
            Ok(n)
        },
        &mut |_| true,
        Some(gate),
    )
}

/// Рабочий поток с жёстким лимитом: зависание — это провал теста, а не вечный прогон.
fn within<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let h = thread::spawn(f);
    let end = Instant::now() + Duration::from_secs(secs);
    while !h.is_finished() {
        assert!(Instant::now() < end, "deadlock: job did not finish in {secs} s");
        thread::sleep(Duration::from_millis(5));
    }
    h.join().unwrap()
}

#[test]
fn result_with_pauses_equals_result_without() {
    let (Some(m), Some(a)) = (models(), pcm("ru1.f32")) else { return };
    let v = Arc::new(clip(&a));
    let base = {
        let (m, v) = (m.clone(), v.clone());
        within(300, move || run(&m, &v, &PauseGate::new(), |_| {}).unwrap().unwrap())
    };
    assert!(base.segments.len() >= 5, "baseline has several segments: {:?}", base.segments.len());

    // 1. Паузы в заранее выбранных местах: самое начало, первые секунды, середина, перед самым концом.
    let total_reads = (v.len() / 7777) + 1;
    let at = [0usize, 1, 2, total_reads / 5, total_reads / 2, total_reads / 2 + 1, total_reads - 3, total_reads - 1];
    let paused = {
        let (m, v) = (m.clone(), v.clone());
        within(300, move || {
            let g = Arc::new(PauseGate::new());
            let g2 = g.clone();
            let r = run(&m, &v, &g, move |i| {
                if at.contains(&i) {
                    g2.set_paused(true);
                    let g3 = g2.clone();
                    thread::spawn(move || {
                        assert!(g3.wait_parked(Duration::from_secs(10)), "worker reaches the pause");
                        thread::sleep(Duration::from_millis(20));
                        g3.set_paused(false);
                    });
                }
            })
            .unwrap()
            .unwrap();
            assert!(g.park_count() >= 1);
            r
        })
    };
    assert_eq!(paused, base, "pauses at chosen places change nothing");

    // 2. Хаотичные паузы из соседнего потока (как повторные диктовки), много раз.
    let chaotic = {
        let (m, v) = (m.clone(), v.clone());
        within(600, move || {
            let g = Arc::new(PauseGate::new());
            let stop = Arc::new(AtomicBool::new(false));
            let owner = {
                let (g, stop) = (g.clone(), stop.clone());
                thread::spawn(move || {
                    let mut x = 88172645463325252u64;
                    while !stop.load(Ordering::SeqCst) {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        thread::sleep(Duration::from_millis(x % 40));
                        g.set_paused(true);
                        let _ = g.wait_parked(Duration::from_secs(10));
                        thread::sleep(Duration::from_millis((x >> 8) % 60));
                        g.set_paused(false);
                    }
                })
            };
            let r = run(&m, &v, &g, |_| {}).unwrap().unwrap();
            stop.store(true, Ordering::SeqCst);
            owner.join().unwrap();
            (r, g.park_count())
        })
    };
    assert!(chaotic.1 >= 3, "pauses actually happened: {}", chaotic.1);
    assert_eq!(chaotic.0, base, "chaotic pauses change nothing");
}

#[test]
fn cancel_while_paused_returns_promptly() {
    let (Some(m), Some(a)) = (models(), pcm("ru1.f32")) else { return };
    let v = Arc::new(clip(&a));
    let t0 = Instant::now();
    let r = within(120, move || {
        let g = Arc::new(PauseGate::new());
        let g2 = g.clone();
        let r = run(&m, &v, &g, move |i| {
            if i == 4 {
                g2.set_paused(true);
                let g3 = g2.clone();
                thread::spawn(move || {
                    assert!(g3.wait_parked(Duration::from_secs(10)));
                    thread::sleep(Duration::from_millis(50));
                    g3.cancel();
                });
            }
        })
        .unwrap();
        assert!(g.is_cancelled());
        r
    });
    assert!(r.is_none(), "cancel gives None");
    assert!(t0.elapsed() < Duration::from_secs(60));
}

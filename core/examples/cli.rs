//! CLI-харнесс: то же ядро, что в приложении.
//!   cli transcribe <models-dir> <file.f32 (16k mono float)> <lang>
//!   cli dump-langs <models-dir> <out.json>   (коды языков берутся из самих моделей)
use dictator_core::engine::Engine;
use std::time::Instant;

fn cpu_secs() -> f64 {
    let mut ts = [0i64; 2];
    extern "C" { fn clock_gettime(id: i32, ts: *mut i64) -> i32; }
    #[cfg(target_os = "macos")] const ID: i32 = 12; // CLOCK_PROCESS_CPUTIME_ID
    #[cfg(not(target_os = "macos"))] const ID: i32 = 2;
    unsafe { clock_gettime(ID, ts.as_mut_ptr()); }
    ts[0] as f64 + ts[1] as f64 / 1e9
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("dump-langs") => {
            let mut out = vec![];
            let mut files: Vec<_> = std::fs::read_dir(&a[2]).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".tzf")).collect();
            files.sort();
            for f in files {
                let t = Instant::now();
                match tinyasr::Models::load_file(format!("{}/{}", a[2], f), format!("{}/silero_vad.onnx", a[2])) {
                    Ok(m) => {
                        let l = m.langs();
                        println!("{f}: load {:.3}s langs={}", t.elapsed().as_secs_f64(), l.join(","));
                        for c in l { out.push(format!("{{\"code\":\"{c}\",\"file\":\"{f}\"}}")); }
                    }
                    Err(e) => println!("{f}: {e}"),
                }
            }
            std::fs::write(&a[3], format!("[{}]", out.join(","))).unwrap();
        }
        Some("transcribe") => {
            let bytes = std::fs::read(&a[3]).unwrap();
            let pcm: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            let mut e = Engine::new(&a[2]);
            e.set_threads(std::env::var("THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(8));
            let lt = e.load(&a[4]).unwrap();
            println!("model {} loaded in {:.3}s", e.loaded_file(), lt);
            let (t0, c0) = (Instant::now(), cpu_secs());
            let text = e.transcribe(&a[4], &pcm).unwrap();
            let (el, cpu) = (t0.elapsed().as_secs_f64(), cpu_secs() - c0);
            let dur = pcm.len() as f64 / 16000.0;
            println!("audio {dur:.1}s, recognized in {el:.2}s ({:.0}x realtime), cpu {cpu:.2}s", dur / el);
            println!("TEXT: {text}");
            if let Some(n) = std::env::var("IDLE_AFTER").ok().and_then(|v| v.parse::<u64>().ok()) { println!("idle {n}s (pid {})", std::process::id()); std::thread::sleep(std::time::Duration::from_secs(n)); }
        }
        _ => eprintln!("usage: cli transcribe <dir> <f32> <lang> | dump-langs <dir> <out.json>"),
    }
}

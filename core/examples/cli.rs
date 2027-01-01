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

fn max_rss_mb() -> f64 {
    #[repr(C)] struct Ru { _t: [i64; 4], maxrss: i64, _r: [i64; 13] }
    extern "C" { fn getrusage(who: i32, ru: *mut Ru) -> i32; }
    let mut r = Ru { _t: [0; 4], maxrss: 0, _r: [0; 13] };
    unsafe { getrusage(0, &mut r); }
    #[cfg(target_os = "macos")] { r.maxrss as f64 / 1048576.0 }
    #[cfg(not(target_os = "macos"))] { r.maxrss as f64 / 1024.0 }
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
        Some("transcribe-file") => {
            // cli transcribe-file <dir> <file.f32> <lang> [txt|md|srt|vtt|json]; CANCEL_AT=<сек> — отмена на этой позиции
            use dictator_core::transcript::{format, Format, FormatOptions};
            use std::io::Read;
            let mut f = std::fs::File::open(&a[3]).unwrap();
            let total = f.metadata().unwrap().len() as f64 / 4.0 / 16000.0;
            let mut e = Engine::new(&a[2]);
            e.set_threads(std::env::var("THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(8));
            let cancel_at: Option<f64> = std::env::var("CANCEL_AT").ok().and_then(|v| v.parse().ok());
            let (t0, c0) = (Instant::now(), cpu_secs());
            let mut raw = vec![0u8; 16000 * 4];
            let mut last_pct = -1;
            let mut read = |b: &mut [f32]| -> Result<usize, String> {
                let n = f.read(&mut raw[..b.len().min(16000) * 4]).map_err(|e| e.to_string())? / 4;
                for (d, c) in b.iter_mut().zip(raw.chunks_exact(4)).take(n) { *d = f32::from_le_bytes([c[0], c[1], c[2], c[3]]); }
                Ok(n)
            };
            let mut progress = |p: f64| {
                let pct = (p / total * 100.0) as i32;
                if pct / 10 != last_pct / 10 { eprintln!("  {pct}% (rss {:.0} MB)", max_rss_mb()); last_pct = pct; }
                cancel_at.map_or(true, |c| p < c)
            };
            match dictator_core::longform::transcribe_stream(&mut e, &a[4], &mut read, &mut progress).unwrap() {
                None => println!("CANCELLED after {:.2}s wall", t0.elapsed().as_secs_f64()),
                Some(t) => {
                    let (el, cpu) = (t0.elapsed().as_secs_f64(), cpu_secs() - c0);
                    println!("audio {:.1}s ({:.1} min), processed in {el:.1}s ({:.1}x realtime), cpu {cpu:.1}s, peak rss {:.0} MB, {} segments",
                        t.duration_sec, t.duration_sec / 60.0, t.duration_sec / el, max_rss_mb(), t.segments.len());
                    let mono = t.segments.windows(2).all(|w| w[0].end <= w[1].start + 1e-9) && t.segments.iter().all(|s| s.start <= s.end && s.end <= t.duration_sec + 1e-6);
                    println!("timestamps monotonic and within duration: {mono}");
                    let fmt = match a.get(5).map(String::as_str) { Some("md") => Format::Markdown, Some("srt") => Format::Srt, Some("vtt") => Format::Vtt, Some("json") => Format::Json, _ => Format::Txt };
                    let o = FormatOptions { file_name: "test", duration_sec: t.duration_sec, language: &t.language, date: "2027-01-01", timestamps: true, ui_ru: false };
                    if let Ok(out) = std::env::var("OUT") { std::fs::write(out, format(&t.segments, fmt, &o)).unwrap(); } else { println!("{}", format(&t.segments, fmt, &o)); }
                }
            }
        }
        _ => eprintln!("usage: cli transcribe <dir> <f32> <lang> | transcribe-file <dir> <f32> <lang> [fmt] | dump-langs <dir> <out.json>"),
    }
}

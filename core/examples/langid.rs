//! Измерение автоопределения языка: langid <models-dir> <dir-with-code__name.f32> [min-p]
//! Имя файла: `<код языка>__что-угодно.f32` (16 кГц mono float32). Считает точность по языкам и время.
use dictator_core::engine::Engine;
use dictator_core::langid::{detect_raw, downloaded_languages, sample_ranges};
use std::collections::BTreeMap;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut e = Engine::new(&a[1]);
    e.set_threads(8);
    let minp: f32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(0.6);
    let cands = downloaded_languages(&e);
    println!("кандидатов: {} ({})", cands.len(), cands.join(","));
    let mut files: Vec<_> = std::fs::read_dir(&a[2]).unwrap().flatten().map(|d| d.path()).filter(|p| p.extension().is_some_and(|x| x == "f32")).collect();
    files.sort();
    let base = |c: &str| c.split(['-', '_']).next().unwrap().to_lowercase();
    // (файлов, угадано, без ответа при пороге)
    let mut stat: BTreeMap<String, (u32, u32, u32, Vec<String>)> = BTreeMap::new();
    let mut times = Vec::new();
    let mut first = true;
    for f in files {
        let name = f.file_stem().unwrap().to_string_lossy().to_string();
        let want = name.split("__").next().unwrap().to_string();
        let bytes = std::fs::read(&f).unwrap();
        let pcm: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let dur = pcm.len() as f64 / 16000.0;
        let pieces: Vec<&[f32]> = sample_ranges(dur).iter().map(|(s, l)| { let i = (*s * 16000.0) as usize; &pcm[i.min(pcm.len())..(((*s + *l) * 16000.0) as usize).min(pcm.len())] }).collect();
        if first { let _ = detect_raw(&mut e, &pieces, &cands); first = false; } // прогрев: загрузка модели не в замере
        let t = Instant::now();
        let r = detect_raw(&mut e, &pieces, &cands).unwrap();
        let el = t.elapsed().as_secs_f64();
        times.push(el);
        let s = stat.entry(want.clone()).or_default();
        s.0 += 1;
        match &r {
            Some(d) if d.p >= minp => { if base(&d.lang) == base(&want) || d.lang == want { s.1 += 1 } else { s.3.push(format!("{name}→{} {:.2}", d.lang, d.p)) } }
            Some(d) => { s.2 += 1; s.3.push(format!("{name}→(неуверенно {} {:.2})", d.lang, d.p)) }
            None => { s.2 += 1; s.3.push(format!("{name}→(нет речи)")) }
        }
        if std::env::var("V").is_ok() { println!("{name} {:.1}s → {:?} за {:.2}s", dur, r.map(|d| (d.lang, d.p)), el); }
    }
    let (mut n, mut ok, mut un) = (0, 0, 0);
    println!("{:<12}{:>6}{:>8}{:>9}  ошибки", "язык", "файлов", "верно", "неув.");
    for (k, (t, g, u, errs)) in &stat {
        println!("{k:<12}{t:>6}{g:>8}{u:>9}  {}", errs.join("; "));
        n += t; ok += g; un += u;
    }
    times.sort_by(|a, b| a.total_cmp(b));
    println!("ИТОГО {ok}/{n} верно ({:.1}%), неуверенных {un}; время определения: медиана {:.2}s, p90 {:.2}s, макс {:.2}s", 100.0 * ok as f64 / n as f64, times[times.len()/2], times[times.len()*9/10], times[times.len()-1]);
}

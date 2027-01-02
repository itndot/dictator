//! Transcribing a file: decode as a stream → (language detection) → dictator-core `longform` → punctuation → format → save.
//! No GUI here: the tray shell and the `--transcribe` command line mode both use it.
use crate::decode::{DecodeError, Source};
use dictator_core::engine::Engine;
use dictator_core::punct::PunctOptions;
use dictator_core::transcript::{self, Format, FormatOptions};
use dictator_core::{langid, longform, registry};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Debug)]
pub struct Spec {
    pub path: PathBuf,
    /// `None` — "Auto": detect among the downloaded languages.
    pub lang: Option<String>,
    /// Dictation language: used when detection is not sure.
    pub fallback_lang: String,
    pub punct_bits: u32,
    pub format: Format,
    pub timestamps: bool,
    pub ui_ru: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Reading,
    Detecting,
    LoadingModel,
    Recognizing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangSource {
    Chosen,
    Detected,
    /// Detection was not sure (or impossible): the dictation language is used.
    Fallback,
}

#[derive(Clone, Debug)]
pub enum Note {
    Duration(f64),
    Stage(Stage),
    Language(String, LangSource),
    /// Position in the file, seconds.
    Progress(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    NoAudio,
    Unreadable,
    NoModel,
    Failed(String),
}

impl Failure {
    /// Key of the UI string (design/tokens.json).
    pub fn key(&self) -> &'static str {
        match self {
            Failure::NoAudio => "tfErrNoAudio",
            Failure::Unreadable => "tfErrUnreadable",
            Failure::NoModel => "tfErrNoModel",
            Failure::Failed(_) => "tfErrFailed",
        }
    }
}

#[derive(Debug)]
pub struct Finished {
    pub language: String,
    pub source: LangSource,
    pub duration: f64,
    pub segments: usize,
    /// The formatted transcript; empty when no speech was found.
    pub text: String,
}

fn decode_failure(e: &DecodeError) -> Failure {
    match e {
        DecodeError::NoAudio => Failure::NoAudio,
        DecodeError::Unreadable(_) => Failure::Unreadable,
    }
}

const DETECT_UNKNOWN_SEC: f64 = 45.0;

fn sample_pieces(src: &mut Source, duration: Option<f64>, cancel: &AtomicBool) -> Vec<Vec<f32>> {
    let (ranges, seekable) = match duration {
        Some(d) => (langid::sample_ranges(d), d > 50.0),
        None => (vec![(0.0, DETECT_UNKNOWN_SEC)], false),
    };
    let mut pieces = vec![];
    let mut buf = vec![0f32; 16000];
    for (start, len) in ranges {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if seekable && src.seek(start).is_err() {
            // no seek: read and drop, but never past the first range (the sampling must stay cheap)
            if start > 0.0 {
                continue;
            }
        }
        let want = (len * 16000.0) as usize + 16000;
        let mut all: Vec<f32> = Vec::with_capacity(want.min(16000 * 40));
        while all.len() < want {
            match src.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => all.extend_from_slice(&buf[..n]),
            }
        }
        if !all.is_empty() {
            pieces.push(all);
        }
    }
    pieces
}

/// Picks the file language: the chosen one, or detection among the downloaded models, or the dictation language.
fn resolve_language(
    e: &mut Engine,
    spec: &Spec,
    path: &Path,
    duration: Option<f64>,
    cancel: &AtomicBool,
) -> (String, LangSource) {
    if let Some(l) = &spec.lang {
        return (l.clone(), LangSource::Chosen);
    }
    let cands = langid::downloaded_languages(e);
    let mut fallback = spec.fallback_lang.clone();
    if !e.has_model(&fallback) {
        if let Some(c) = cands.first() {
            fallback = c.to_string();
        }
    }
    if cands.len() < 2 {
        return (fallback, LangSource::Fallback);
    }
    let Ok(mut src) = Source::open(path) else {
        return (fallback, LangSource::Fallback);
    };
    let pieces = sample_pieces(&mut src, duration, cancel);
    let refs: Vec<&[f32]> = pieces.iter().map(|p| p.as_slice()).collect();
    match langid::detect(e, &refs, &cands) {
        Ok(Some(d)) if e.has_model(&d.lang) => {
            log::info!(
                "dictator: file language {} (p={:.2}, speech {:.1}s)",
                d.lang,
                d.p,
                d.speech_sec
            );
            (d.lang, LangSource::Detected)
        }
        Ok(_) => (fallback, LangSource::Fallback),
        Err(err) => {
            log::warn!("dictator: language detection failed: {err}");
            (fallback, LangSource::Fallback)
        }
    }
}

/// Runs the job. `Ok(None)` — cancelled. The engine stays locked for the whole job (dictation is refused meanwhile).
pub fn run(
    engine: &Mutex<Engine>,
    spec: &Spec,
    cancel: &AtomicBool,
    note: &mut dyn FnMut(Note),
) -> Result<Option<Finished>, Failure> {
    note(Note::Stage(Stage::Reading));
    let mut src = Source::open(&spec.path).map_err(|e| {
        log::warn!("dictator: cannot read the file: {e}");
        decode_failure(&e)
    })?;
    log::info!(
        "dictator: file transcription: {} decoder, duration {:?}",
        src.backend,
        src.duration
    );
    let duration = src.duration;
    if let Some(d) = duration {
        note(Note::Duration(d));
    }
    let mut e = engine.lock().map_err(|e| Failure::Failed(e.to_string()))?;
    let (lang, source) = {
        if spec.lang.is_none() {
            note(Note::Stage(Stage::Detecting));
        }
        resolve_language(&mut e, spec, &spec.path, duration, cancel)
    };
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if registry::find(&lang).is_none() || !e.has_model(&lang) {
        return Err(Failure::NoModel);
    }
    note(Note::Language(lang.clone(), source));
    note(Note::Stage(Stage::LoadingModel));
    e.load(&lang).map_err(|m| {
        log::warn!("dictator: model failed to load: {m}");
        Failure::Failed(m)
    })?;
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    note(Note::Stage(Stage::Recognizing));
    let read_err: std::cell::RefCell<Option<String>> = Default::default();
    let mut read = |b: &mut [f32]| -> Result<usize, String> {
        src.read(b).map_err(|m| {
            *read_err.borrow_mut() = Some(m.clone());
            m
        })
    };
    let mut progress = |p: f64| {
        note(Note::Progress(p));
        !cancel.load(Ordering::Relaxed)
    };
    let tr = match longform::transcribe_stream(&mut e, &lang, &mut read, &mut progress) {
        Ok(Some(t)) => t,
        Ok(None) => return Ok(None),
        Err(m) => {
            log::warn!("dictator: transcription failed: {m}");
            return Err(if read_err.borrow().is_some() {
                Failure::Unreadable
            } else {
                Failure::Failed(m)
            });
        }
    };
    drop(e);
    let segs = transcript::apply_punct(
        &tr.segments,
        &PunctOptions::from_bits(spec.punct_bits),
        &lang,
    );
    let name = spec
        .path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let text = if segs.is_empty() {
        String::new()
    } else {
        let o = FormatOptions {
            file_name: &name,
            duration_sec: tr.duration_sec,
            language: &tr.language,
            date: &today_utc(),
            timestamps: spec.timestamps,
            ui_ru: spec.ui_ru,
        };
        transcript::format(&segs, spec.format, &o)
    };
    Ok(Some(Finished {
        language: tr.language,
        source,
        duration: tr.duration_sec,
        segments: segs.len(),
        text,
    }))
}

// ───────────────────────── saving ─────────────────────────

/// `stem.ext`, then `stem (2).ext`, `stem (3).ext`… — never overwrites.
fn write_unique(dir: &Path, stem: &str, ext: &str, text: &str) -> std::io::Result<PathBuf> {
    use std::io::Write;
    for n in 1..10_000u32 {
        let name = if n == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({n}).{ext}")
        };
        let p = dir.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&p)
        {
            Ok(mut f) => {
                let r = f.write_all(text.as_bytes()).and_then(|_| f.flush());
                if let Err(e) = r {
                    drop(f);
                    let _ = std::fs::remove_file(&p);
                    return Err(e);
                }
                return Ok(p);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "too many files with this name",
    ))
}

/// Saves next to the source file (same name, new extension); if that folder is not writable, into Documents.
pub fn save_next_to(src: &Path, ext: &str, text: &str) -> std::io::Result<PathBuf> {
    save_with_fallback(src, ext, text, dirs::document_dir().or_else(dirs::home_dir))
}

fn save_with_fallback(
    src: &Path,
    ext: &str,
    text: &str,
    fallback: Option<PathBuf>,
) -> std::io::Result<PathBuf> {
    let abs = std::path::absolute(src).unwrap_or_else(|_| src.to_path_buf());
    let src = abs.as_path();
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "transcript".into());
    let dir = src
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    match write_unique(&dir, &stem, ext, text) {
        Ok(p) => Ok(p),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && !dir.exists() => Err(e),
        Err(first) => {
            let docs = fallback.ok_or(first)?;
            let _ = std::fs::create_dir_all(&docs);
            write_unique(&docs, &stem, ext, text)
        }
    }
}

// ───────────────────────── date ─────────────────────────

/// `YYYY-MM-DD` (UTC; the core has no clock and we avoid a date crate).
pub fn today_utc() -> String {
    let s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    civil(s / 86400)
}

fn civil(days: u64) -> String {
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn parse_format(s: &str) -> Option<Format> {
    Some(match s.to_lowercase().as_str() {
        "txt" | "text" => Format::Txt,
        "md" | "markdown" => Format::Markdown,
        "srt" => Format::Srt,
        "vtt" => Format::Vtt,
        "json" => Format::Json,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), "1970-01-01");
        assert_eq!(civil(20_819), "2027-01-01");
        assert_eq!(civil(19_782), "2024-02-29");
    }

    #[test]
    fn formats_parse() {
        assert_eq!(parse_format("MD"), Some(Format::Markdown));
        assert_eq!(parse_format("srt"), Some(Format::Srt));
        assert_eq!(parse_format("docx"), None);
        for f in ["txt", "md", "srt", "vtt", "json"] {
            assert_eq!(parse_format(f).unwrap().extension(), f);
        }
    }

    #[test]
    fn saves_next_to_source_without_overwriting() {
        let d = std::env::temp_dir().join(format!("dictator-save-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("talk.mp3");
        let a = save_next_to(&src, "txt", "one").unwrap();
        let b = save_next_to(&src, "txt", "two").unwrap();
        let c = save_next_to(&src, "srt", "three").unwrap();
        assert_eq!(a.file_name().unwrap(), "talk.txt");
        assert_eq!(b.file_name().unwrap(), "talk (2).txt");
        assert_eq!(c.file_name().unwrap(), "talk.srt");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "one");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "two");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unwritable_folder_falls_back_to_documents() {
        // a path below a regular file can never be created
        let d = std::env::temp_dir().join(format!("dictator-save2-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let blocker = d.join("file");
        std::fs::write(&blocker, b"x").unwrap();
        let src = blocker.join("sub").join("voice.wav");
        let docs = d.join("Documents");
        let p = save_with_fallback(&src, "txt", "hi", Some(docs.clone())).unwrap();
        assert_eq!(p, docs.join("voice.txt"));
        assert_eq!(std::fs::read_to_string(p).unwrap(), "hi");
        let _ = std::fs::remove_dir_all(&d);
    }
}

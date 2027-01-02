//! Обёртка над tinyasr: загрузка/выгрузка модели, финальный проход (full-context, beam=4).
use crate::registry;
use std::path::PathBuf;
use std::time::Instant;
use tinyasr::{Models, Transcription};

pub const PAD_HEAD: usize = 16000 * 3 / 10;
pub const PAD_TAIL: usize = 16000 * 2 / 10;

pub struct Engine {
    dirs: Vec<PathBuf>,
    models: Option<Models>,
    file: String,
    threads: usize,
    /// Определитель языка (tinylid) — грузится при первом определении.
    pub(crate) lid: Option<tinyasr::lid::Model>,
}

impl Engine {
    pub fn new(dir: impl Into<PathBuf>) -> Engine {
        Engine { dirs: vec![dir.into()], models: None, file: String::new(), threads: 0, lid: None }
    }
    /// Дополнительный каталог поиска моделей (после основного): например, модели внутри бандла приложения.
    pub fn add_dir(&mut self, dir: impl Into<PathBuf>) { self.dirs.push(dir.into()); }
    /// Первый каталог, где есть файл.
    pub fn resolve(&self, name: &str) -> Option<PathBuf> {
        self.dirs.iter().map(|d| d.join(name)).find(|p| p.exists())
    }
    /// Есть ли на диске модель для языка (без загрузки).
    pub fn has_model(&self, lang: &str) -> bool {
        registry::find(lang).map_or(false, |e| self.resolve(e.file).is_some() && self.resolve("silero_vad.onnx").is_some())
    }
    /// Число потоков пула tinyasr (0/1 — один). Для Apple — число performance-ядер; задаёт оболочка.
    pub fn set_threads(&mut self, n: usize) { self.threads = n; }
    pub fn is_loaded(&self) -> bool { self.models.is_some() }
    pub fn loaded_file(&self) -> &str { &self.file }
    /// Загруженные модели (для стриминговых сессий; не выгружать, пока сессия жива).
    pub fn models(&self) -> Option<&Models> { self.models.as_ref() }
    pub fn unload(&mut self) { self.models = None; self.file.clear(); }

    /// Загружает модель, содержащую язык. Возвращает секунды (0 — уже загружена).
    pub fn load(&mut self, lang: &str) -> Result<f64, String> {
        let entry = registry::find(lang).ok_or_else(|| format!("язык {lang} неизвестен"))?;
        if self.models.is_some() && self.file == entry.file { return Ok(0.0); }
        self.unload();
        let t0 = Instant::now();
        let asr = self.resolve(entry.file).ok_or_else(|| format!("нет файла модели {}", entry.file))?;
        let vad = self.resolve("silero_vad.onnx").ok_or("нет silero_vad.onnx")?;
        let mut m = Models::load_file(asr, vad).map_err(|e| e.to_string())?;
        if let Some(p) = self.resolve("tinypar.tpar") { let _ = m.set_para_file(Some(p.as_path())); } // абзацы необязательны
        m.set_threads(self.threads);
        self.models = Some(m);
        self.file = entry.file.to_string();
        Ok(t0.elapsed().as_secs_f64())
    }

    pub fn transcribe(&mut self, lang: &str, pcm: &[f32]) -> Result<String, String> {
        let entry = registry::find(lang).ok_or_else(|| format!("язык {lang} неизвестен"))?;
        if self.models.is_none() || self.file != entry.file { self.load(lang)?; }
        let m = self.models.as_ref().ok_or("модель не загружена")?;
        let mut t = Transcription::new(m, entry.code, 4)?;
        let mut words = Vec::new();
        // Модель теряет первое слово, если речь начинается с первого сэмпла: 300 мс тишины в начале, 200 мс в конце.
        let mut padded = Vec::with_capacity(pcm.len() + PAD_HEAD + PAD_TAIL);
        padded.resize(PAD_HEAD, 0.0);
        padded.extend_from_slice(pcm);
        padded.resize(padded.len() + PAD_TAIL, 0.0);
        for chunk in padded.chunks(16000 * 10) {
            t.push(chunk);
            while let Some(w) = t.next() { words.extend(w); }
        }
        t.finish();
        while let Some(w) = t.next() { words.extend(w); }
        Ok(join(words.iter().map(|w| (w.text.as_str(), w.join))))
    }
}

/// Слова через пробел; join — без пробела; слова-разрывы "\n" (tinypar) без пробелов вокруг.
pub fn join<'a>(words: impl Iterator<Item = (&'a str, bool)>) -> String {
    let mut s = String::new();
    for (t, j) in words {
        let brk = t.starts_with('\n');
        if !s.is_empty() && !j && !brk && !s.ends_with('\n') { s.push(' '); }
        s.push_str(t);
    }
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::{join, Engine};

    #[test]
    fn resolves_across_dirs() {
        let base = std::env::temp_dir().join(format!("dictator-core-test-{}", std::process::id()));
        let (a, b) = (base.join("a"), base.join("b"));
        std::fs::create_dir_all(&a).unwrap(); std::fs::create_dir_all(&b).unwrap();
        std::fs::write(b.join("en-ru-uk.tzf"), b"x").unwrap();
        std::fs::write(b.join("silero_vad.onnx"), b"x").unwrap();
        let mut e = Engine::new(&a);
        assert!(!e.has_model("ru"));
        e.add_dir(&b);
        assert!(e.has_model("ru") && !e.has_model("de"));
        assert_eq!(e.resolve("en-ru-uk.tzf").unwrap(), b.join("en-ru-uk.tzf"));
        std::fs::write(a.join("en-ru-uk.tzf"), b"y").unwrap();
        assert_eq!(e.resolve("en-ru-uk.tzf").unwrap(), a.join("en-ru-uk.tzf"), "основной каталог приоритетнее");
        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn joins_words() {
        let w = [("Привет,", false), ("мир.", false), ("\n\n", true), ("Ок", false)];
        assert_eq!(join(w.iter().copied()), "Привет, мир.\n\nОк");
        assert_eq!(join([("你", false), ("好", true)].iter().copied()), "你好");
    }
}

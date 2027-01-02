//! "Collect a report": a zip with the log and a technical summary. One file, made on demand, no network.
//! No dictated text, no clipboard contents.
use std::path::{Path, PathBuf};

pub fn summary(
    version: &str,
    session: &str,
    cfg: &crate::settings::Settings,
    models: &[String],
    update_kind: &str,
) -> String {
    format!(
        "Dictator — report\nDate: {}\nVersion: {version}\nOS: {} {}\nSession: {session}\nInstallation: {update_kind}\nSystem language: {}\nHotkey: {}\nDictation language: {}\nFile language: {}\nPunctuation mask: {}\nAuto update: {}\nModels: {}\n\nThis report contains no dictated text and no clipboard contents.\n",
        crate::filejob::today_utc(), std::env::consts::OS, std::env::consts::ARCH, sys_locale::get_locale().unwrap_or_default(),
        cfg.hotkey, cfg.lang, cfg.file_lang, cfg.punct_bits, cfg.auto_update,
        if models.is_empty() { "none".to_string() } else { models.join(", ") },
    )
}

/// Minimal zip writer ("stored" entries): enough for a few text files, no extra dependency.
pub fn zip_stored(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let (c, n) = (crc.sum(), name.as_bytes());
        let off = out.len() as u32;
        out.extend_from_slice(&[0x50, 0x4b, 3, 4, 20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0]); // UTF-8 names, stored, DOS date 1980-01-01
        out.extend_from_slice(&c.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(n.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(n);
        out.extend_from_slice(data);
        central.extend_from_slice(&[0x50, 0x4b, 1, 2, 20, 0, 20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0]);
        central.extend_from_slice(&c.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(n.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0u8; 12]);
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(n);
    }
    let cd_off = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&[0x50, 0x4b, 5, 6, 0, 0, 0, 0]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Writes `Dictator-report-<date>.zip` into `dir` (never overwrites).
pub fn build(dir: &Path, summary: String, log: &Path) -> std::io::Result<PathBuf> {
    let mut files: Vec<(&str, Vec<u8>)> = vec![("summary.txt", summary.into_bytes())];
    if let Ok(b) = std::fs::read(log) {
        files.push(("dictator.log", b));
    }
    if let Ok(b) = std::fs::read(log.with_extension("log.1")) {
        files.push(("dictator.log.1", b));
    }
    let data = zip_stored(&files);
    let date = crate::filejob::today_utc();
    for n in 1..1000 {
        let name = if n == 1 {
            format!("Dictator-report-{date}.zip")
        } else {
            format!("Dictator-report-{date}-{n}.zip")
        };
        let p = dir.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&p)
        {
            Ok(mut f) => {
                use std::io::Write;
                f.write_all(&data)?;
                return Ok(p);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "too many reports",
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn zip_structure_and_crc() {
        let z = super::zip_stored(&[("a.txt", b"hello".to_vec()), ("b.log", b"".to_vec())]);
        assert_eq!(&z[..4], b"PK\x03\x04");
        let eocd = z.len() - 22;
        assert_eq!(&z[eocd..eocd + 4], b"PK\x05\x06");
        assert_eq!(u16::from_le_bytes([z[eocd + 10], z[eocd + 11]]), 2);
        // CRC-32 of "hello" = 3610a686
        assert_eq!(&z[14..18], &0x3610a686u32.to_le_bytes());
    }
}

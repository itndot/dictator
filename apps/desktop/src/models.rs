//! On-demand model download. The manifest is the macOS one (pinned tinyasr commit, size and git-blob sha1 per file).
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::io::{Read, Write};
use std::path::Path;

static MANIFEST: &str = include_str!("../../macos/Resources/models-manifest.json");

fn manifest() -> Value { serde_json::from_str(MANIFEST).expect("models-manifest.json") }

/// Files needed to recognise `lang` (model + VAD), as names without `.gz`.
pub fn files_for(lang: &str) -> Vec<String> {
    let mut v = vec![];
    if let Some(e) = dictator_core::registry::find(lang) { v.push(e.file.to_string()); }
    v.push("silero_vad.onnx".into());
    v.push("tinypar.tpar".into());
    v
}

/// Downloads missing files into `dir`, reporting progress 0..=100 across all of them.
pub fn download(lang: &str, dir: &Path, mut progress: impl FnMut(u8)) -> Result<(), String> {
    let m = manifest();
    let base = m["base"].as_str().ok_or("manifest: base")?.to_string();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let todo: Vec<String> = files_for(lang).into_iter().filter(|f| !dir.join(f).exists()).collect();
    let total: u64 = todo.iter().map(|f| m["files"][format!("{f}.gz")]["size"].as_u64().unwrap_or(0)).sum();
    let mut done_before = 0u64;
    for f in &todo {
        let key = format!("{f}.gz");
        let e = &m["files"][&key];
        let size = e["size"].as_u64().ok_or_else(|| format!("manifest: no {key}"))?;
        let sha = e["sha"].as_str().unwrap_or_default().to_string();
        let resp = ureq::get(&format!("{base}{key}")).timeout(std::time::Duration::from_secs(120)).call().map_err(|e| e.to_string())?;
        let mut r = resp.into_reader();
        let mut data = Vec::with_capacity(size as usize);
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = r.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 { break; }
            data.extend_from_slice(&buf[..n]);
            if data.len() as u64 > size { return Err(format!("{key}: too large")); }
            progress(((done_before + data.len() as u64) * 100 / total.max(1)).min(100) as u8);
        }
        if data.len() as u64 != size { return Err(format!("{key}: size {} != {size}", data.len())); }
        let mut h = Sha1::new();
        h.update(format!("blob {}\0", data.len()).as_bytes());
        h.update(&data);
        let got: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if got != sha { return Err(format!("{key}: sha1 mismatch")); }
        let tmp = dir.join(format!("{f}.part"));
        let mut out = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut gz = flate2::read::GzDecoder::new(&data[..]);
        std::io::copy(&mut gz, &mut out).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, dir.join(f)).map_err(|e| e.to_string())?;
        done_before += size;
        log::info!("dictator: downloaded {f}");
    }
    progress(100);
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_has_bundle() {
        let m = super::manifest();
        for f in ["en-ru-uk.tzf.gz", "silero_vad.onnx.gz", "tinypar.tpar.gz"] { assert!(m["files"][f]["size"].as_u64().is_some(), "{f}"); }
        for l in dictator_core::registry::LANGS { assert!(m["files"][format!("{}.gz", l.file)]["size"].as_u64().is_some(), "{}", l.file); }
    }
}

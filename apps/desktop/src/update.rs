//! Update check and verified download. The manifest lives at a fixed https address; every file it lists is signed with the
//! same EdDSA key as the macOS (Sparkle) updates, and an update is used only when the size, the sha256 and the ed25519
//! signature all match. No identifiers, no telemetry: one GET for the manifest, and one for the file if the user agrees.
//!
//! Manifest (`https://dl.itndot.ru/dictator/desktop.json`), see docs/RELEASE.md:
//! `{"schema":1,"version":"0.5.1-beta.2","notes_url":"https://github.com/itndot/dictator/releases/tag/…","published":"2027-01-05T10:00:00Z",
//!   "assets":{"windows-x64-setup":{"url":"https://github.com/itndot/dictator/releases/download/<tag>/<file>","size":123,"sha256":"…","ed_signature":"<base64>"}, …}}`
use base64::Engine as _;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

/// Public half of the Sparkle EdDSA key (`SUPublicEDKey` of the macOS app). The private half lives only in the owner's keychain.
const PUBLIC_KEY_B64: &str = include_str!("../../macos/update-public-key.txt");
pub const MANIFEST_URL: &str = "https://dl.itndot.ru/dictator/desktop.json";
pub const RELEASES_PAGE: &str = "https://github.com/itndot/dictator/releases";
const DOWNLOAD_PREFIX: &str = "/itndot/dictator/releases/download/";
const MAX_MANIFEST: u64 = 256 * 1024;
/// Hard cap for one update file (the real ones are about 60–100 MB with the bundled models).
const MAX_FILE: u64 = 400 * 1024 * 1024;

// ───────────────────────── versions ─────────────────────────

/// Semantic version with pre-releases: `0.5.1-beta.1 < 0.5.1-beta.2 < 0.5.1`. Build metadata (`+…`) is ignored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    core: [u64; 3],
    pre: Vec<Ident>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Ident {
    Num(u64),
    Alpha(String),
}

impl Version {
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim().trim_start_matches('v');
        let s = s.split('+').next()?;
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (s, None),
        };
        let mut it = core.split('.');
        let mut c = [0u64; 3];
        for slot in c.iter_mut() {
            let p = it.next()?;
            if p.is_empty()
                || !p.bytes().all(|b| b.is_ascii_digit())
                || (p.len() > 1 && p.starts_with('0'))
            {
                return None;
            }
            *slot = p.parse().ok()?;
        }
        if it.next().is_some() {
            return None;
        }
        let mut pre_ids = vec![];
        if let Some(p) = pre {
            for id in p.split('.') {
                if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                    return None;
                }
                pre_ids.push(if id.bytes().all(|b| b.is_ascii_digit()) {
                    Ident::Num(id.parse().ok()?)
                } else {
                    Ident::Alpha(id.to_string())
                });
            }
        }
        Some(Version {
            core: c,
            pre: pre_ids,
        })
    }
}

impl Ord for Version {
    fn cmp(&self, o: &Self) -> Ordering {
        self.core
            .cmp(&o.core)
            .then_with(|| match (self.pre.is_empty(), o.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater, // a release is newer than its pre-releases
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (a, b) in self.pre.iter().zip(&o.pre) {
                        let c = match (a, b) {
                            (Ident::Num(x), Ident::Num(y)) => x.cmp(y),
                            (Ident::Num(_), Ident::Alpha(_)) => Ordering::Less,
                            (Ident::Alpha(_), Ident::Num(_)) => Ordering::Greater,
                            (Ident::Alpha(x), Ident::Alpha(y)) => x.cmp(y),
                        };
                        if c != Ordering::Equal {
                            return c;
                        }
                    }
                    self.pre.len().cmp(&o.pre.len())
                }
            })
    }
}
impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

// ───────────────────────── manifest ─────────────────────────

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Asset {
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub ed_signature: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    #[serde(default = "one")]
    pub schema: u32,
    pub version: String,
    #[serde(default)]
    pub notes_url: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub published: String,
    pub assets: HashMap<String, Asset>,
}
fn one() -> u32 {
    1
}

pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let m: Manifest = serde_json::from_str(text).map_err(|e| format!("manifest: {e}"))?;
    if m.schema != 1 {
        return Err(format!("manifest: unsupported schema {}", m.schema));
    }
    Version::parse(&m.version).ok_or_else(|| format!("manifest: bad version {:?}", m.version))?;
    Ok(m)
}

// ───────────────────────── policy (what is trusted) ─────────────────────────

pub struct Policy {
    pub manifest_url: String,
    pubkey: [u8; 32],
    /// Tests only: allow `http://127.0.0.1:<port>/…` for the manifest, files and redirects. The field does not exist in release builds.
    #[cfg(test)]
    loopback: bool,
}

impl Policy {
    pub fn production() -> Policy {
        let raw = base64::engine::general_purpose::STANDARD
            .decode(PUBLIC_KEY_B64.trim())
            .expect("update-public-key.txt is base64");
        let pubkey: [u8; 32] = raw
            .try_into()
            .expect("update-public-key.txt holds 32 bytes");
        Policy {
            manifest_url: MANIFEST_URL.into(),
            pubkey,
            #[cfg(test)]
            loopback: false,
        }
    }

    #[cfg(test)]
    fn for_test(port: u16, pubkey: [u8; 32]) -> Policy {
        Policy {
            manifest_url: format!("http://127.0.0.1:{port}/desktop.json"),
            pubkey,
            loopback: true,
        }
    }

    #[cfg(test)]
    fn is_loopback(&self, url: &str) -> bool {
        self.loopback
            && parse_url(url).map_or(false, |u| u.scheme == "http" && u.host == "127.0.0.1")
    }

    /// Where the file may come from: the project's GitHub releases over https.
    pub fn download_url_ok(&self, url: &str) -> bool {
        #[cfg(test)]
        if self.is_loopback(url) {
            return true;
        }
        match parse_url(url) {
            Some(u) => {
                u.scheme == "https"
                    && u.host == "github.com"
                    && u.port.is_none()
                    && u.path.starts_with(DOWNLOAD_PREFIX)
                    && u.path.len() > DOWNLOAD_PREFIX.len()
                    && !u.path.contains("..")
            }
            None => false,
        }
    }

    /// Redirect targets: GitHub itself or its CDN, https only.
    pub fn redirect_ok(&self, url: &str) -> bool {
        #[cfg(test)]
        if self.is_loopback(url) {
            return true;
        }
        match parse_url(url) {
            Some(u) => {
                u.scheme == "https"
                    && u.port.is_none()
                    && (u.host == "github.com" || u.host.ends_with(".githubusercontent.com"))
            }
            None => false,
        }
    }

    pub fn manifest_url_ok(&self) -> bool {
        #[cfg(test)]
        if self.is_loopback(&self.manifest_url) {
            return true;
        }
        matches!(parse_url(&self.manifest_url), Some(u) if u.scheme == "https" && u.host == "dl.itndot.ru" && u.port.is_none())
    }

    /// `notes_url` is opened in a browser: only our own GitHub pages.
    pub fn notes_url_or_default(&self, url: &str) -> String {
        match parse_url(url) {
            Some(u)
                if u.scheme == "https"
                    && u.host == "github.com"
                    && u.port.is_none()
                    && u.path.starts_with("/itndot/dictator/") =>
            {
                url.to_string()
            }
            _ => RELEASES_PAGE.to_string(),
        }
    }
}

#[derive(Debug, PartialEq)]
struct Url {
    scheme: String,
    host: String,
    port: Option<u16>,
    path: String,
}

fn parse_url(s: &str) -> Option<Url> {
    if s.bytes().any(|b| b <= 0x20 || b == 0x7f || b == b'\\') || !s.is_ascii() {
        return None;
    }
    let (scheme, rest) = s.split_once("://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (auth, tail) = rest.split_at(end);
    if auth.is_empty() || auth.contains('@') {
        return None; // user:pass@host is a classic disguise
    }
    let (host, port) = match auth.rsplit_once(':') {
        Some((h, p)) => {
            let port: u16 = p.parse().ok()?;
            (
                h,
                if (scheme == "https" && port == 443) || (scheme == "http" && port == 80) {
                    None
                } else {
                    Some(port)
                },
            )
        }
        None => (auth, None),
    };
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    let path = tail.split(['?', '#']).next().unwrap_or("").to_string();
    Some(Url {
        scheme: scheme.to_ascii_lowercase(),
        host: host.to_ascii_lowercase(),
        port,
        path,
    })
}

// ───────────────────────── verification ─────────────────────────

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Size, sha256 and ed25519 signature over the bytes of the file (what Sparkle's `sign_update` produces).
pub fn verify_bytes(pubkey: &[u8; 32], data: &[u8], a: &Asset) -> Result<(), String> {
    if data.len() as u64 != a.size {
        return Err(format!(
            "size {} does not match the manifest ({})",
            data.len(),
            a.size
        ));
    }
    let got = hex(&Sha256::digest(data));
    if !got.eq_ignore_ascii_case(a.sha256.trim()) {
        return Err("sha256 does not match the manifest".into());
    }
    let sig = base64::engine::general_purpose::STANDARD
        .decode(a.ed_signature.trim())
        .map_err(|_| "signature is not base64")?;
    let sig: [u8; 64] = sig.try_into().map_err(|_| "signature has a wrong length")?;
    let key = VerifyingKey::from_bytes(pubkey).map_err(|e| e.to_string())?;
    key.verify_strict(data, &Signature::from_bytes(&sig))
        .map_err(|_| "bad signature".to_string())
}

pub fn verify_file(policy: &Policy, path: &Path, a: &Asset) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() != a.size {
        return Err(format!(
            "size {} does not match the manifest ({})",
            meta.len(),
            a.size
        ));
    }
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    verify_bytes(&policy.pubkey, &data, a)
}

// ───────────────────────── network ─────────────────────────

pub fn user_agent() -> String {
    format!(
        "Dictator/{} ({}; {})",
        crate::VERSION,
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .user_agent(&user_agent())
        .build()
}

/// GET with manual redirects: every hop must pass `policy.redirect_ok`.
fn get(policy: &Policy, url: &str) -> Result<ureq::Response, String> {
    let ag = agent();
    let mut cur = url.to_string();
    for _ in 0..5 {
        let resp = match ag.get(&cur).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) if (301..=308).contains(&r.status()) => r,
            Err(ureq::Error::Status(c, _)) => return Err(format!("HTTP {c}")),
            Err(e) => return Err(e.to_string()),
        };
        if (301..=308).contains(&resp.status()) {
            let loc = resp
                .header("Location")
                .ok_or("redirect without Location")?
                .to_string();
            if !policy.redirect_ok(&loc) {
                return Err("redirect to a host that is not allowed".into());
            }
            cur = loc;
            continue;
        }
        return Ok(resp);
    }
    Err("too many redirects".into())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub version: String,
    pub notes_url: String,
    /// The file for this platform/installation kind (None: only "see the release page" is possible).
    pub asset: Option<Asset>,
}

#[derive(Debug, PartialEq)]
pub enum Checked {
    UpToDate,
    Available(Info),
}

/// One GET of the manifest. `asset_key`: which entry of `assets` fits this installation (None: none does).
pub fn check(policy: &Policy, current: &str, asset_key: Option<&str>) -> Result<Checked, String> {
    if !policy.manifest_url_ok() {
        return Err("manifest address is not allowed".into());
    }
    let cur = Version::parse(current)
        .ok_or_else(|| format!("own version {current:?} is not a semantic version"))?;
    let resp = get(policy, &policy.manifest_url)?;
    let mut body = String::new();
    resp.into_reader()
        .take(MAX_MANIFEST + 1)
        .read_to_string(&mut body)
        .map_err(|e| e.to_string())?;
    if body.len() as u64 > MAX_MANIFEST {
        return Err("manifest is too large".into());
    }
    decide(policy, &cur, &body, asset_key)
}

/// The decision part of `check` (no network): parse, compare, choose the asset, validate its address.
pub fn decide(
    policy: &Policy,
    cur: &Version,
    manifest: &str,
    asset_key: Option<&str>,
) -> Result<Checked, String> {
    let m = parse_manifest(manifest)?;
    let v = Version::parse(&m.version).unwrap();
    if v <= *cur {
        return Ok(Checked::UpToDate); // equal or older: never a downgrade
    }
    let asset = match asset_key.and_then(|k| m.assets.get(k)) {
        Some(a) => {
            if !policy.download_url_ok(&a.url) {
                return Err(format!("asset address is not allowed: {}", a.url));
            }
            // A signed file carries no version of its own, so the label in the manifest is tied to the file name:
            // an old signed installer cannot be passed off as a newer release.
            let name = a.url.rsplit('/').next().unwrap_or("");
            if !name.contains(&m.version) {
                return Err("asset file name does not carry the manifest version".into());
            }
            if !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'~' | b'+'))
            {
                return Err("asset file name has unexpected characters".into());
            }
            if a.size == 0 || a.size > MAX_FILE {
                return Err("asset size is not plausible".into());
            }
            Some(a.clone())
        }
        None => None,
    };
    Ok(Checked::Available(Info {
        version: m.version.clone(),
        notes_url: policy.notes_url_or_default(&m.notes_url),
        asset,
    }))
}

/// Release check (`dictator --verify-manifest desktop.json <dir>`): every asset of the manifest must exist in `dir` under the name
/// from its URL and pass the same checks as on a user's computer (address, name, size, sha256, signature with the built-in key).
pub fn verify_manifest_dir(
    policy: &Policy,
    manifest: &Path,
    dir: &Path,
) -> Result<Vec<String>, String> {
    let m = parse_manifest(&std::fs::read_to_string(manifest).map_err(|e| e.to_string())?)?;
    if m.assets.is_empty() {
        return Err("manifest has no assets".into());
    }
    let mut keys: Vec<&String> = m.assets.keys().collect();
    keys.sort();
    let mut report = vec![];
    for k in keys {
        let a = &m.assets[k];
        if !policy.download_url_ok(&a.url) {
            return Err(format!("{k}: address is not allowed: {}", a.url));
        }
        let name = a.url.rsplit('/').next().unwrap_or("");
        if !name.contains(&m.version) {
            return Err(format!(
                "{k}: file name {name} does not carry the version {}",
                m.version
            ));
        }
        verify_file(policy, &dir.join(name), a).map_err(|e| format!("{k} ({name}): {e}"))?;
        report.push(format!("{k}: {name} ok"));
    }
    Ok(report)
}

/// Downloads `a` into `dest` (through `dest.part`) and verifies it; on any mismatch nothing is left behind.
/// `progress` gets 0..=100.
pub fn download(
    policy: &Policy,
    a: &Asset,
    dest: &Path,
    progress: &mut dyn FnMut(u8),
) -> Result<(), String> {
    use std::io::Write;
    if !policy.download_url_ok(&a.url) {
        return Err("asset address is not allowed".into());
    }
    if a.size == 0 || a.size > MAX_FILE {
        return Err("asset size is not plausible".into());
    }
    let part = dest.with_file_name(format!(
        "{}.part",
        dest.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));
    if let Some(d) = part.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let mut run = || -> Result<(), String> {
        let resp = get(policy, &a.url)?;
        let mut r = resp.into_reader().take(a.size + 1);
        let mut f = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 64 * 1024];
        let (mut got, mut last) = (0u64, 255u8);
        loop {
            let n = r.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            got += n as u64;
            if got > a.size {
                return Err("the file is larger than the manifest says".into());
            }
            f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            let p = (got * 100 / a.size) as u8;
            if p != last {
                last = p;
                progress(p);
            }
        }
        f.flush().map_err(|e| e.to_string())?;
        drop(f);
        verify_file(policy, &part, a)?;
        std::fs::rename(&part, dest).map_err(|e| e.to_string())
    };
    let r = run();
    if r.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap_or_else(|| panic!("{s}"))
    }

    // A throw-away key pair for tests: the seed is public on purpose, it protects nothing.
    fn test_key() -> SigningKey {
        SigningKey::from_bytes(&[42u8; 32])
    }

    fn signed(data: &[u8], url: &str) -> Asset {
        let b64 = base64::engine::general_purpose::STANDARD;
        Asset {
            url: url.into(),
            size: data.len() as u64,
            sha256: hex(&Sha256::digest(data)),
            ed_signature: b64.encode(test_key().sign(data).to_bytes()),
        }
    }

    #[test]
    fn version_order() {
        let order = [
            "0.5.1-alpha",
            "0.5.1-beta.1",
            "0.5.1-beta.2",
            "0.5.1-beta.10",
            "0.5.1-rc.1",
            "0.5.1",
            "0.5.2-beta.1",
            "0.6.0",
            "1.0.0",
        ];
        for w in order.windows(2) {
            assert!(v(w[0]) < v(w[1]), "{} < {}", w[0], w[1]);
            assert!(v(w[1]) > v(w[0]));
        }
        assert_eq!(v("0.5.1"), v("v0.5.1+build7"));
        assert!(
            v("0.5.1-1") < v("0.5.1-beta"),
            "numeric identifiers are lower than alphanumeric"
        );
        assert!(
            v("0.5.1-beta") < v("0.5.1-beta.1"),
            "a shorter prefix is lower"
        );
        assert!(v("0.10.0") > v("0.9.9"));
    }

    #[test]
    fn version_rejects_garbage() {
        for s in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "a.b.c",
            "1.2.3-",
            "1.2.3-be ta",
            "01.2.3",
            "1.2.-3",
        ] {
            assert!(Version::parse(s).is_none(), "{s:?}");
        }
    }

    #[test]
    fn manifest_parses() {
        let m = parse_manifest(r#"{"version":"0.5.1-beta.2","assets":{"windows-x64-setup":{"url":"https://github.com/itndot/dictator/releases/download/t/f.exe","size":5,"sha256":"00","ed_signature":"AA=="}}}"#).unwrap();
        assert_eq!(m.version, "0.5.1-beta.2");
        assert_eq!(m.assets["windows-x64-setup"].size, 5);
        assert!(parse_manifest("{").is_err());
        assert!(parse_manifest(r#"{"version":"x","assets":{}}"#).is_err());
        assert!(parse_manifest(r#"{"schema":2,"version":"1.0.0","assets":{}}"#).is_err());
        assert!(parse_manifest(r#"{"version":"1.0.0"}"#).is_err());
    }

    #[test]
    fn production_policy_is_pinned() {
        let p = Policy::production();
        assert_eq!(p.manifest_url, "https://dl.itndot.ru/dictator/desktop.json");
        assert!(p.manifest_url_ok());
        assert!(p.download_url_ok(
            "https://github.com/itndot/dictator/releases/download/v1/Dictator-1-x.exe"
        ));
        // the hosts of other people, other schemes, disguises
        for bad in [
            "http://github.com/itndot/dictator/releases/download/v1/x.exe",
            "https://github.com.evil.example/itndot/dictator/releases/download/v1/x.exe",
            "https://evil.example/itndot/dictator/releases/download/v1/x.exe",
            "https://github.com@evil.example/itndot/dictator/releases/download/v1/x.exe",
            "https://github.com:8443/itndot/dictator/releases/download/v1/x.exe",
            "https://github.com/other/repo/releases/download/v1/x.exe",
            "https://github.com/itndot/dictator/releases/download/../../../x.exe",
            "https://github.com/itndot/dictator/releases/download/",
            "https://dl.itndot.ru/dictator/x.exe",
            "file:///etc/passwd",
            "https://github.com/itndot/dictator/releases/download/v1/a b.exe",
        ] {
            assert!(!p.download_url_ok(bad), "{bad}");
        }
        assert!(p.redirect_ok("https://release-assets.githubusercontent.com/x?y=1"));
        assert!(p.redirect_ok("https://objects.githubusercontent.com/x"));
        assert!(!p.redirect_ok("http://objects.githubusercontent.com/x"));
        assert!(!p.redirect_ok("https://githubusercontent.com.evil.example/x"));
        assert!(!p.redirect_ok("https://evil.example/x"));
        assert_eq!(
            p.notes_url_or_default("https://evil.example/x"),
            RELEASES_PAGE
        );
        assert_eq!(
            p.notes_url_or_default("https://github.com/itndot/dictator/releases/tag/v1"),
            "https://github.com/itndot/dictator/releases/tag/v1"
        );
    }

    #[test]
    fn signature_checks() {
        let key = test_key().verifying_key().to_bytes();
        let data = b"installer bytes".to_vec();
        let a = signed(&data, "u");
        assert!(verify_bytes(&key, &data, &a).is_ok());
        // flipped byte
        let mut bad = data.clone();
        bad[3] ^= 1;
        assert!(verify_bytes(&key, &bad, &a).is_err());
        // wrong size
        let mut a2 = a.clone();
        a2.size += 1;
        assert!(verify_bytes(&key, &data, &a2).unwrap_err().contains("size"));
        // wrong sha256 (signature still fine)
        let mut a3 = a.clone();
        a3.sha256 = "0".repeat(64);
        assert!(verify_bytes(&key, &data, &a3)
            .unwrap_err()
            .contains("sha256"));
        // broken signature
        let mut a4 = a.clone();
        let mut sig = base64::engine::general_purpose::STANDARD
            .decode(&a.ed_signature)
            .unwrap();
        sig[10] ^= 0x40;
        a4.ed_signature = base64::engine::general_purpose::STANDARD.encode(sig);
        assert_eq!(verify_bytes(&key, &data, &a4).unwrap_err(), "bad signature");
        a4.ed_signature = "not base64!".into();
        assert!(verify_bytes(&key, &data, &a4).is_err());
        a4.ed_signature = base64::engine::general_purpose::STANDARD.encode([1u8; 10]);
        assert!(verify_bytes(&key, &data, &a4)
            .unwrap_err()
            .contains("length"));
        // someone else's key
        let other = SigningKey::from_bytes(&[43u8; 32])
            .verifying_key()
            .to_bytes();
        assert_eq!(
            verify_bytes(&other, &data, &a).unwrap_err(),
            "bad signature"
        );
        // the real key does not accept a test signature
        let prod = Policy::production();
        assert!(verify_bytes(&prod.pubkey, &data, &a).is_err());
    }

    fn manifest_json(version: &str, a: &Asset) -> String {
        format!(
            r#"{{"schema":1,"version":"{version}","notes_url":"https://github.com/itndot/dictator/releases/tag/x","published":"2027-01-05T10:00:00Z","assets":{{"windows-x64-setup":{}}}}}"#,
            serde_json::to_string(&serde_json::json!({"url": a.url, "size": a.size, "sha256": a.sha256, "ed_signature": a.ed_signature})).unwrap()
        )
    }

    #[test]
    fn decide_rules() {
        let p = Policy::production();
        let data = b"x".repeat(100);
        let good_url = "https://github.com/itndot/dictator/releases/download/v0.5.1-beta.2/Dictator-0.5.1-beta.2-windows-x64-setup.exe";
        let a = signed(&data, good_url);
        let key = Some("windows-x64-setup");
        // newer: available
        match decide(
            &p,
            &v("0.5.1-beta.1"),
            &manifest_json("0.5.1-beta.2", &a),
            key,
        )
        .unwrap()
        {
            Checked::Available(i) => {
                assert_eq!(i.version, "0.5.1-beta.2");
                assert_eq!(i.asset.unwrap().size, 100);
            }
            other => panic!("{other:?}"),
        }
        // same and older versions are never offered
        assert_eq!(
            decide(
                &p,
                &v("0.5.1-beta.2"),
                &manifest_json("0.5.1-beta.2", &a),
                key
            )
            .unwrap(),
            Checked::UpToDate
        );
        assert_eq!(
            decide(&p, &v("0.5.1"), &manifest_json("0.5.1-beta.2", &a), key).unwrap(),
            Checked::UpToDate
        );
        assert_eq!(
            decide(&p, &v("0.6.0"), &manifest_json("0.5.1-beta.2", &a), key).unwrap(),
            Checked::UpToDate
        );
        // a release is an update for its own beta
        let rel = signed(&data, "https://github.com/itndot/dictator/releases/download/v0.5.1/Dictator-0.5.1-windows-x64-setup.exe");
        assert!(matches!(
            decide(&p, &v("0.5.1-beta.9"), &manifest_json("0.5.1", &rel), key).unwrap(),
            Checked::Available(_)
        ));
        // foreign host in the asset
        let mut evil = a.clone();
        evil.url = "https://evil.example/itndot/dictator/releases/download/v1/Dictator-0.5.1-beta.2-setup.exe".into();
        assert!(decide(
            &p,
            &v("0.5.1-beta.1"),
            &manifest_json("0.5.1-beta.2", &evil),
            key
        )
        .unwrap_err()
        .contains("not allowed"));
        // an old signed file under a new label
        let mut old = a.clone();
        old.url = "https://github.com/itndot/dictator/releases/download/v0.4.0/Dictator-0.4.0-windows-x64-setup.exe".into();
        assert!(decide(
            &p,
            &v("0.5.1-beta.1"),
            &manifest_json("0.5.1-beta.2", &old),
            key
        )
        .unwrap_err()
        .contains("version"));
        // no entry for this installation: still reported, without a file
        match decide(
            &p,
            &v("0.5.1-beta.1"),
            &manifest_json("0.5.1-beta.2", &a),
            Some("linux-x86_64-deb"),
        )
        .unwrap()
        {
            Checked::Available(i) => assert!(i.asset.is_none()),
            other => panic!("{other:?}"),
        }
        // absurd size
        let mut huge = a.clone();
        huge.size = 10 << 30;
        assert!(decide(
            &p,
            &v("0.5.1-beta.1"),
            &manifest_json("0.5.1-beta.2", &huge),
            key
        )
        .is_err());
    }

    // ── local HTTP server for the integration tests ──
    type Routes = Arc<Mutex<HashMap<String, (u16, Vec<(String, String)>, Vec<u8>)>>>;

    fn serve() -> (u16, Routes) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let routes: Routes = Arc::new(Mutex::new(HashMap::new()));
        let r2 = routes.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut s = s;
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                let hit = r2.lock().unwrap().get(&path).cloned();
                let (code, hdrs, body) = hit.unwrap_or((404, vec![], b"no".to_vec()));
                let mut head = format!(
                    "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                    body.len()
                );
                for (k, val) in hdrs {
                    head.push_str(&format!("{k}: {val}\r\n"));
                }
                head.push_str("\r\n");
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body);
            }
        });
        (port, routes)
    }

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dictator-upd-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn end_to_end_against_a_local_server() {
        let (port, routes) = serve();
        let p = Policy::for_test(port, test_key().verifying_key().to_bytes());
        let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let url =
            format!("http://127.0.0.1:{port}/file/Dictator-0.5.1-beta.2-windows-x64-setup.exe");
        let a = signed(&data, &url);
        routes.lock().unwrap().insert(
            "/desktop.json".into(),
            (200, vec![], manifest_json("0.5.1-beta.2", &a).into_bytes()),
        );
        routes.lock().unwrap().insert(
            "/file/Dictator-0.5.1-beta.2-windows-x64-setup.exe".into(),
            (200, vec![], data.clone()),
        );

        // check
        assert_eq!(
            check(&p, "0.5.1-beta.2", Some("windows-x64-setup")).unwrap(),
            Checked::UpToDate
        );
        let info = match check(&p, "0.5.1-beta.1", Some("windows-x64-setup")).unwrap() {
            Checked::Available(i) => i,
            o => panic!("{o:?}"),
        };
        let asset = info.asset.unwrap();

        // download + verify
        let dir = tmpdir("ok");
        let dest = dir.join("setup.exe");
        let mut seen = vec![];
        download(&p, &asset, &dest, &mut |pc| seen.push(pc)).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), data);
        assert_eq!(*seen.last().unwrap(), 100);
        assert!(!dir.join("setup.exe.part").exists());
        verify_file(&p, &dest, &asset).unwrap();

        // the server serves tampered bytes: refused, nothing left
        let mut bad = data.clone();
        bad[1000] ^= 0xff;
        routes.lock().unwrap().insert(
            "/file/Dictator-0.5.1-beta.2-windows-x64-setup.exe".into(),
            (200, vec![], bad),
        );
        let dest2 = dir.join("setup2.exe");
        assert!(download(&p, &asset, &dest2, &mut |_| {})
            .unwrap_err()
            .contains("sha256"));
        assert!(!dest2.exists() && !dir.join("setup2.exe.part").exists());

        // too long / too short
        let mut long = data.clone();
        long.extend_from_slice(b"extra");
        routes.lock().unwrap().insert(
            "/file/Dictator-0.5.1-beta.2-windows-x64-setup.exe".into(),
            (200, vec![], long),
        );
        assert!(download(&p, &asset, &dest2, &mut |_| {}).is_err());
        routes.lock().unwrap().insert(
            "/file/Dictator-0.5.1-beta.2-windows-x64-setup.exe".into(),
            (200, vec![], data[..1000].to_vec()),
        );
        assert!(download(&p, &asset, &dest2, &mut |_| {}).is_err());
        assert!(!dest2.exists() && !dir.join("setup2.exe.part").exists());

        // signed by somebody else
        let evil_key = SigningKey::from_bytes(&[9u8; 32]);
        let mut forged = asset.clone();
        forged.ed_signature =
            base64::engine::general_purpose::STANDARD.encode(evil_key.sign(&data).to_bytes());
        routes.lock().unwrap().insert(
            "/file/Dictator-0.5.1-beta.2-windows-x64-setup.exe".into(),
            (200, vec![], data.clone()),
        );
        assert_eq!(
            download(&p, &forged, &dest2, &mut |_| {}).unwrap_err(),
            "bad signature"
        );
        assert!(!dest2.exists());

        // HTTP errors
        assert!(download(
            &p,
            &Asset {
                url: format!("http://127.0.0.1:{port}/nope/x"),
                ..asset.clone()
            },
            &dest2,
            &mut |_| {}
        )
        .is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn redirects_are_followed_only_to_allowed_hosts() {
        let (port, routes) = serve();
        let p = Policy::for_test(port, test_key().verifying_key().to_bytes());
        let data = b"payload".repeat(500);
        let url = format!("http://127.0.0.1:{port}/r/Dictator-0.5.1-beta.2-x.AppImage");
        let a = signed(&data, &url);
        routes.lock().unwrap().insert(
            "/r/Dictator-0.5.1-beta.2-x.AppImage".into(),
            (
                302,
                vec![(
                    "Location".into(),
                    format!("http://127.0.0.1:{port}/cdn/blob"),
                )],
                vec![],
            ),
        );
        routes
            .lock()
            .unwrap()
            .insert("/cdn/blob".into(), (200, vec![], data.clone()));
        let dir = tmpdir("redir");
        let dest = dir.join("a.AppImage");
        download(&p, &a, &dest, &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), data);
        // redirect to another host: refused
        routes.lock().unwrap().insert(
            "/r/Dictator-0.5.1-beta.2-x.AppImage".into(),
            (
                302,
                vec![("Location".into(), "https://evil.example/blob".into())],
                vec![],
            ),
        );
        let dest2 = dir.join("b.AppImage");
        assert!(download(&p, &a, &dest2, &mut |_| {})
            .unwrap_err()
            .contains("not allowed"));
        // redirect loop
        routes.lock().unwrap().insert(
            "/r/Dictator-0.5.1-beta.2-x.AppImage".into(),
            (302, vec![("Location".into(), url.clone())], vec![]),
        );
        assert!(download(&p, &a, &dest2, &mut |_| {})
            .unwrap_err()
            .contains("redirects"));
        assert!(!dest2.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn release_check_of_a_manifest_directory() {
        let dir = tmpdir("relcheck");
        let data = b"a release file".to_vec();
        let name = "Dictator-0.5.1-beta.2-windows-x64-setup.exe";
        std::fs::write(dir.join(name), &data).unwrap();
        let a = signed(
            &data,
            &format!("https://github.com/itndot/dictator/releases/download/t/{name}"),
        );
        std::fs::write(dir.join("desktop.json"), manifest_json("0.5.1-beta.2", &a)).unwrap();
        // the production key does not know the test signature: refused
        let prod = Policy::production();
        assert!(verify_manifest_dir(&prod, &dir.join("desktop.json"), &dir)
            .unwrap_err()
            .contains("bad signature"));
        // with the test key it passes (the address check is the production one)
        let p = Policy {
            manifest_url: prod.manifest_url.clone(),
            pubkey: test_key().verifying_key().to_bytes(),
            loopback: false,
        };
        assert_eq!(
            verify_manifest_dir(&p, &dir.join("desktop.json"), &dir).unwrap(),
            vec![format!("windows-x64-setup: {name} ok")]
        );
        std::fs::write(dir.join(name), b"tampered").unwrap();
        assert!(verify_manifest_dir(&p, &dir.join("desktop.json"), &dir).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn oversized_manifest_and_bad_manifest_address() {
        let (port, routes) = serve();
        let p = Policy::for_test(port, [0u8; 32]);
        routes.lock().unwrap().insert(
            "/desktop.json".into(),
            (200, vec![], vec![b' '; 300 * 1024]),
        );
        assert!(check(&p, "0.5.1", None).unwrap_err().contains("large"));
        routes
            .lock()
            .unwrap()
            .insert("/desktop.json".into(), (500, vec![], b"x".to_vec()));
        assert!(check(&p, "0.5.1", None).is_err());
        // a manifest address outside dl.itndot.ru is not used (production policy, no request is made)
        let mut prod = Policy::production();
        prod.manifest_url = "https://evil.example/desktop.json".into();
        assert!(check(&prod, "0.5.1", None)
            .unwrap_err()
            .contains("not allowed"));
        prod.manifest_url = "http://dl.itndot.ru/dictator/desktop.json".into();
        assert!(check(&prod, "0.5.1", None).is_err());
    }
}

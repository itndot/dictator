//! Audio/video file → 16 kHz mono f32, as a stream (memory does not grow with the length of the file).
//! Decoder: symphonia (pure Rust: wav, mp3, flac, ogg/vorbis, aac, m4a/mp4, mkv/webm, aiff, caf). If symphonia cannot open the file
//! (unsupported container or codec, e.g. opus, ac3) and `ffmpeg` is in PATH, ffmpeg decodes it through a pipe. ffmpeg is never bundled.
use dictator_core::capture::Resampler;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[derive(Debug, Clone, PartialEq)]
pub enum DecodeError {
    /// The container has no audio track.
    NoAudio,
    /// Not a supported format / damaged file / no ffmpeg to help.
    Unreadable(String),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::NoAudio => write!(f, "no audio track"),
            DecodeError::Unreadable(s) => write!(f, "{s}"),
        }
    }
}

pub struct Source {
    inner: Inner,
    /// Length in seconds, if the container says (ffmpeg: parsed from its banner).
    pub duration: Option<f64>,
    /// "symphonia" or "ffmpeg" (for the log).
    pub backend: &'static str,
}

enum Inner {
    Sym(Box<Sym>),
    Ff(Box<Ff>),
}

impl Source {
    pub fn open(path: &Path) -> Result<Source, DecodeError> {
        match Sym::open(path) {
            Ok((s, duration)) => Ok(Source {
                inner: Inner::Sym(Box::new(s)),
                duration,
                backend: "symphonia",
            }),
            Err(e) => match find_tool("ffmpeg") {
                Some(ff) => {
                    log::info!("dictator: symphonia cannot open the file ({e}); trying ffmpeg");
                    match Ff::open(&ff, path, 0.0) {
                        Ok(f) => {
                            let duration = ff_duration(&ff, path);
                            Ok(Source {
                                inner: Inner::Ff(Box::new(f)),
                                duration,
                                backend: "ffmpeg",
                            })
                        }
                        Err(e2) => {
                            Err(if e2 == DecodeError::NoAudio || e == DecodeError::NoAudio {
                                DecodeError::NoAudio
                            } else {
                                e2
                            })
                        }
                    }
                }
                None => Err(e),
            },
        }
    }

    /// Fills `out` as far as possible. 0 — end of the stream.
    pub fn read(&mut self, out: &mut [f32]) -> Result<usize, String> {
        match &mut self.inner {
            Inner::Sym(s) => s.read(out),
            Inner::Ff(f) => f.read(out),
        }
    }

    /// Jumps to (about) `secs`; the position may land a little earlier (coarse seek).
    pub fn seek(&mut self, secs: f64) -> Result<(), String> {
        match &mut self.inner {
            Inner::Sym(s) => s.seek(secs),
            Inner::Ff(f) => f.seek(secs),
        }
    }
}

// ───────────────────────── symphonia ─────────────────────────
struct Sym {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    resampler: Option<(Resampler, u32)>,
    pending: Vec<f32>,
    pos: usize,
    eof: bool,
    sample_buf: Option<symphonia::core::audio::SampleBuffer<f32>>,
    mono: Vec<f32>,
    out16: Vec<f32>,
}

const MAX_CHUNK: usize = 8192;

impl Sym {
    fn open(path: &Path) -> Result<(Sym, Option<f64>), DecodeError> {
        use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
        use symphonia::core::formats::FormatOptions;
        use symphonia::core::io::MediaSourceStream;
        use symphonia::core::meta::MetadataOptions;
        use symphonia::core::probe::Hint;
        let file = File::open(path).map_err(|e| DecodeError::Unreadable(e.to_string()))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|e| DecodeError::Unreadable(e.to_string()))?;
        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or(DecodeError::NoAudio)?;
        let duration = match (track.codec_params.n_frames, track.codec_params.time_base) {
            (Some(n), Some(tb)) => {
                let t = tb.calc_time(n);
                Some(t.seconds as f64 + t.frac)
            }
            (Some(n), None) => track.codec_params.sample_rate.map(|r| n as f64 / r as f64),
            _ => None,
        };
        let track_id = track.id;
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| DecodeError::Unreadable(e.to_string()))?;
        Ok((
            Sym {
                format,
                decoder,
                track_id,
                resampler: None,
                pending: vec![],
                pos: 0,
                eof: false,
                sample_buf: None,
                mono: vec![],
                out16: vec![],
            },
            duration.filter(|d| d.is_finite() && *d > 0.0),
        ))
    }

    /// Decodes one packet into `pending`. Returns false at the end of the stream.
    fn step(&mut self) -> Result<bool, String> {
        use symphonia::core::errors::Error;
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(false)
                }
                Err(Error::ResetRequired) => return Ok(false),
                Err(e) => return Err(e.to_string()),
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(d) => d,
                Err(Error::DecodeError(_)) | Err(Error::IoError(_)) => continue, // a damaged packet: skip it
                Err(e) => return Err(e.to_string()),
            };
            let spec = *decoded.spec();
            let ch = spec.channels.count().max(1);
            let need = decoded.capacity() as u64;
            if self
                .sample_buf
                .as_ref()
                .map_or(true, |b| (b.capacity() as u64) < need * ch as u64)
            {
                self.sample_buf =
                    Some(symphonia::core::audio::SampleBuffer::<f32>::new(need, spec));
            }
            let sb = self.sample_buf.as_mut().unwrap();
            sb.copy_interleaved_ref(decoded);
            let data = sb.samples();
            self.mono.clear();
            for fr in data.chunks_exact(ch) {
                self.mono.push(fr.iter().sum::<f32>() / ch as f32);
            }
            if self
                .resampler
                .as_ref()
                .map_or(true, |(_, r)| *r != spec.rate)
            {
                self.resampler = Some((Resampler::new(spec.rate as f64, MAX_CHUNK), spec.rate));
            }
            let (rs, rate) = self.resampler.as_mut().unwrap();
            let cap = (MAX_CHUNK as f64 * 16000.0 / *rate as f64) as usize + 16;
            if self.out16.len() < cap {
                self.out16.resize(cap, 0.0);
            }
            if self.pos > 0 {
                self.pending.drain(..self.pos);
                self.pos = 0;
            }
            for c in self.mono.chunks(MAX_CHUNK) {
                let n = rs.process(c, &mut self.out16);
                self.pending.extend_from_slice(&self.out16[..n]);
            }
            if !self.pending.is_empty() {
                return Ok(true);
            }
        }
    }

    fn read(&mut self, out: &mut [f32]) -> Result<usize, String> {
        let mut n = 0;
        while n < out.len() {
            if self.pos >= self.pending.len() {
                if self.eof {
                    break;
                }
                self.pending.clear();
                self.pos = 0;
                if !self.step()? {
                    self.eof = true;
                    break;
                }
            }
            let k = (self.pending.len() - self.pos).min(out.len() - n);
            out[n..n + k].copy_from_slice(&self.pending[self.pos..self.pos + k]);
            self.pos += k;
            n += k;
        }
        Ok(n)
    }

    fn seek(&mut self, secs: f64) -> Result<(), String> {
        use symphonia::core::formats::{SeekMode, SeekTo};
        use symphonia::core::units::Time;
        let r = self.format.seek(
            SeekMode::Coarse,
            SeekTo::Time {
                time: Time::from(secs.max(0.0)),
                track_id: Some(self.track_id),
            },
        );
        match r {
            Ok(_) => {
                self.decoder.reset();
                self.pending.clear();
                self.pos = 0;
                self.eof = false;
                self.resampler = None;
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }
}

// ───────────────────────── ffmpeg ─────────────────────────
pub fn find_tool(name: &str) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        vec![format!("{name}.exe")]
    } else {
        vec![name.to_string()]
    };
    let p = std::env::var_os("PATH")?;
    std::env::split_paths(&p)
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .find(|f| f.is_file())
}

fn command(exe: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// `Duration: 01:02:03.45` from the banner printed by `ffmpeg -i`.
fn ff_duration(ff: &Path, path: &Path) -> Option<f64> {
    let out = command(ff)
        .args(["-hide_banner", "-nostdin", "-i"])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    parse_ff_duration(&String::from_utf8_lossy(&out.stderr))
}

pub fn parse_ff_duration(banner: &str) -> Option<f64> {
    let i = banner.find("Duration:")? + 9;
    let t = banner[i..].trim_start().split([',', ' ']).next()?;
    let mut it = t.split(':');
    let (h, m, s): (f64, f64, f64) = (
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    );
    let d = h * 3600.0 + m * 60.0 + s;
    (d > 0.0).then_some(d)
}

struct Ff {
    child: Child,
    out: std::process::ChildStdout,
    err: std::sync::Arc<std::sync::Mutex<String>>,
    got: u64,
    carry: Vec<u8>,
    exe: PathBuf,
    path: PathBuf,
}

impl Ff {
    fn open(exe: &Path, path: &Path, start: f64) -> Result<Ff, DecodeError> {
        let mut c = command(exe);
        c.args(["-v", "error", "-nostdin"]);
        if start > 0.0 {
            c.arg("-ss").arg(format!("{start:.3}"));
        }
        c.arg("-i").arg(path).args([
            "-vn", "-sn", "-dn", "-ac", "1", "-ar", "16000", "-f", "f32le", "-",
        ]);
        c.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = c
            .spawn()
            .map_err(|e| DecodeError::Unreadable(format!("ffmpeg: {e}")))?;
        let out = child.stdout.take().unwrap();
        let mut se = child.stderr.take().unwrap();
        let err = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let e2 = err.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 1024];
            while let Ok(n) = se.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let mut g = e2.lock().unwrap();
                if g.len() < 4096 {
                    g.push_str(&String::from_utf8_lossy(&buf[..n]));
                }
            }
        });
        let mut ff = Ff {
            child,
            out,
            err,
            got: 0,
            carry: vec![],
            exe: exe.to_path_buf(),
            path: path.to_path_buf(),
        };
        // Wait for the first bytes: a file ffmpeg cannot decode must fail here, not later in the middle of a job.
        let mut first = vec![0u8; 16 * 1024];
        let n = ff
            .out
            .read(&mut first)
            .map_err(|e| DecodeError::Unreadable(format!("ffmpeg: {e}")))?;
        if n == 0 {
            return Err(ff.fail());
        }
        first.truncate(n);
        ff.got = n as u64;
        ff.carry = first;
        Ok(ff)
    }

    fn fail(&mut self) -> DecodeError {
        let _ = self.child.wait();
        let msg = self.err.lock().map(|g| g.clone()).unwrap_or_default();
        if msg.contains("does not contain any stream")
            || msg.contains("Output file #0 does not contain")
            || msg.contains("matches no streams")
        {
            DecodeError::NoAudio
        } else {
            DecodeError::Unreadable(format!(
                "ffmpeg: {}",
                msg.lines().last().unwrap_or("failed")
            ))
        }
    }

    fn read(&mut self, out: &mut [f32]) -> Result<usize, String> {
        let want = out.len() * 4;
        let mut bytes = std::mem::take(&mut self.carry);
        let mut tmp = vec![0u8; want.saturating_sub(bytes.len()).max(4)];
        while bytes.len() < want {
            let lim = (want - bytes.len()).min(tmp.len());
            let n = self.out.read(&mut tmp[..lim]).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            self.got += n as u64;
            bytes.extend_from_slice(&tmp[..n]);
        }
        let whole = bytes.len() / 4 * 4;
        self.carry = bytes[whole..].to_vec();
        for (d, c) in out.iter_mut().zip(bytes[..whole].chunks_exact(4)) {
            *d = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        }
        if whole == 0 && self.got == 0 {
            return Err(self.fail().to_string());
        }
        Ok(whole / 4)
    }

    fn seek(&mut self, secs: f64) -> Result<(), String> {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let n = Ff::open(&self.exe.clone(), &self.path.clone(), secs).map_err(|e| e.to_string())?;
        *self = n;
        Ok(())
    }
}

impl Drop for Ff {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// 16-bit PCM WAV, interleaved.
    pub fn wav_bytes(rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let data_len = (samples.len() * 2) as u32;
        let mut v = Vec::new();
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&(36 + data_len).to_le_bytes());
        v.extend_from_slice(b"WAVEfmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&channels.to_le_bytes());
        v.extend_from_slice(&rate.to_le_bytes());
        v.extend_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
        v.extend_from_slice(&(channels * 2).to_le_bytes());
        v.extend_from_slice(&16u16.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            v.extend_from_slice(&s.to_le_bytes());
        }
        v
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dictator-decode-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    #[test]
    fn decodes_stereo_44k_wav_to_16k_mono() {
        let secs = 3.0f32;
        let n = (44100.0 * secs) as usize;
        let mut s = Vec::with_capacity(n * 2);
        for i in 0..n {
            let x = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 44100.0).sin();
            let v = (x * 12000.0) as i16;
            s.push(v);
            s.push(v);
        }
        let p = tmp("tone.wav");
        std::fs::write(&p, wav_bytes(44100, 2, &s)).unwrap();
        let mut src = Source::open(&p).expect("open");
        assert_eq!(src.backend, "symphonia");
        assert!((src.duration.unwrap() - 3.0).abs() < 0.01);
        let mut all = Vec::new();
        let mut buf = vec![0f32; 16000];
        loop {
            let k = src.read(&mut buf).unwrap();
            if k == 0 {
                break;
            }
            all.extend_from_slice(&buf[..k]);
        }
        assert!((all.len() as i64 - 48000).abs() < 200, "len {}", all.len());
        let rms = (all[2000..all.len() - 2000]
            .iter()
            .map(|x| x * x)
            .sum::<f32>()
            / (all.len() - 4000) as f32)
            .sqrt();
        assert!(
            (rms - 12000.0 / 32768.0 / 2f32.sqrt()).abs() < 0.03,
            "rms {rms}"
        );
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn seek_skips_forward() {
        let n = 16000 * 10;
        let s: Vec<i16> = (0..n)
            .map(|i| if i < 16000 * 5 { 0 } else { 16000 })
            .collect();
        let p = tmp("step.wav");
        std::fs::write(&p, wav_bytes(16000, 1, &s)).unwrap();
        let mut src = Source::open(&p).unwrap();
        src.seek(6.0).unwrap();
        let mut buf = vec![0f32; 1600];
        assert_eq!(src.read(&mut buf).unwrap(), 1600);
        assert!(buf.iter().all(|x| *x > 0.3));
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn garbage_is_unreadable() {
        let p = tmp("junk.bin");
        std::fs::write(&p, vec![7u8; 4096]).unwrap();
        match Source::open(&p) {
            Err(DecodeError::Unreadable(_)) | Err(DecodeError::NoAudio) => {}
            Ok(_) => panic!("junk decoded"),
        }
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn ffmpeg_banner_duration() {
        assert_eq!(
            parse_ff_duration("  Duration: 01:02:03.50, start: 0.000000, bitrate: 128 kb/s"),
            Some(3723.5)
        );
        assert_eq!(parse_ff_duration("nothing"), None);
    }
}

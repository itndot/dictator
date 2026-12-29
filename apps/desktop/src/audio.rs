//! Microphone capture (cpal), open only while dictating; or a 16 kHz mono f32 file for tests.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use dictator_core::capture::Capture;
use std::sync::{Arc, Mutex};

pub struct Recording {
    stream: Option<Stream>,
    cap: Arc<Mutex<Capture>>,
}

#[derive(Debug)]
pub enum StartError { NoDevice, Denied, Other(String) }

pub fn max_seconds() -> u32 { crate::tokens::f("limits.maxRecordingSeconds") as u32 }

pub fn read_f32_file(path: &std::path::Path) -> Result<Vec<f32>, String> {
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

impl Recording {
    /// Whole file is fed immediately (tests, `--input-file`).
    pub fn from_pcm(pcm: &[f32]) -> Recording {
        let mut cap = Capture::new(16000.0, 1, max_seconds());
        cap.push_interleaved(pcm, pcm.len());
        Recording { stream: None, cap: Arc::new(Mutex::new(cap)) }
    }

    pub fn start_mic(on_error: impl Fn() + Send + 'static) -> Result<Recording, StartError> {
        let host = cpal::default_host();
        let dev = host.default_input_device().ok_or(StartError::NoDevice)?;
        let cfg = dev.default_input_config().map_err(|e| classify(&e.to_string()))?;
        let rate = cfg.sample_rate().0 as f64;
        let ch = cfg.channels() as u32;
        let cap = Arc::new(Mutex::new(Capture::new(rate, ch, max_seconds())));
        let c = cap.clone();
        let err = move |e: cpal::StreamError| { log::warn!("dictator: input stream error: {e}"); on_error(); };
        let conf: cpal::StreamConfig = cfg.config();
        let stream = match cfg.sample_format() {
            SampleFormat::F32 => dev.build_input_stream(&conf, move |d: &[f32], _| {
                if let Ok(mut c) = c.lock() { let n = d.len() / ch as usize; c.push_interleaved(d, n); }
            }, err, None),
            SampleFormat::I16 => { let mut buf: Vec<f32> = vec![]; dev.build_input_stream(&conf, move |d: &[i16], _| {
                buf.clear(); buf.extend(d.iter().map(|x| *x as f32 / 32768.0));
                if let Ok(mut c) = c.lock() { let n = buf.len() / ch as usize; c.push_interleaved(&buf, n); }
            }, err, None) }
            SampleFormat::U16 => { let mut buf: Vec<f32> = vec![]; dev.build_input_stream(&conf, move |d: &[u16], _| {
                buf.clear(); buf.extend(d.iter().map(|x| (*x as f32 - 32768.0) / 32768.0));
                if let Ok(mut c) = c.lock() { let n = buf.len() / ch as usize; c.push_interleaved(&buf, n); }
            }, err, None) }
            f => return Err(StartError::Other(format!("unsupported sample format {f:?}"))),
        }.map_err(|e| classify(&e.to_string()))?;
        stream.play().map_err(|e| classify(&e.to_string()))?;
        log::info!("dictator: microphone opened: {rate} Hz, {ch} ch");
        Ok(Recording { stream: Some(stream), cap })
    }

    pub fn level(&self) -> f32 { self.cap.try_lock().map(|c| c.level()).unwrap_or(0.0) }
    pub fn limit_reached(&self) -> bool { self.cap.try_lock().map(|c| c.limit_reached()).unwrap_or(false) }

    /// Closes the device and returns 16 kHz mono PCM.
    pub fn finish(mut self) -> Vec<f32> {
        self.stream.take();
        let pcm = self.cap.lock().map(|c| c.take_all()).unwrap_or_default();
        pcm
    }
}

fn classify(m: &str) -> StartError {
    let l = m.to_lowercase();
    if l.contains("denied") || l.contains("permission") || l.contains("access") { StartError::Denied } else { StartError::Other(m.to_string()) }
}

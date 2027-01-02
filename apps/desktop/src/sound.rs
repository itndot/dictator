//! Start/stop/error cues synthesised from design tokens; the output device is opened only for the cue.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dictator_core::machine::Sound;
use crate::tokens as tk;

fn synth(s: Sound, rate: f32) -> Vec<f32> {
    let (name, ms) = match s { Sound::Start => ("sounds.start", tk::f("sounds.start.ms")), Sound::Stop => ("sounds.stop", tk::f("sounds.stop.ms")), Sound::Error => ("sounds.error", tk::f("sounds.error.ms")) };
    let n = (rate * ms / 1000.0) as usize;
    let amp = 10f32.powf(tk::f(&format!("{name}.db")) / 20.0);
    let fade = (rate * tk::f("sounds.fadeMs") / 1000.0).max(1.0);
    let mut ph = 0f32;
    (0..n).map(|i| {
        let x = i as f32 / n as f32;
        let (freq, gate) = match s {
            Sound::Error => {
                let pulses = tk::f("sounds.error.pulses");
                (tk::f("sounds.error.freq"), if (x * pulses * 2.0) as u32 % 2 == 0 { 1.0 } else { 0.0 })
            }
            _ => { let a = tk::f(&format!("{name}.from")); let b = tk::f(&format!("{name}.to")); (a + (b - a) * x, 1.0) }
        };
        ph += 2.0 * std::f32::consts::PI * freq / rate;
        let edge = (i as f32 / fade).min((n - i) as f32 / fade).min(1.0);
        ph.sin() * amp * edge * gate
    }).collect()
}

/// Plays in a short-lived thread; failures (no output device) are ignored.
pub fn play(s: Sound) {
    std::thread::spawn(move || {
        let host = cpal::default_host();
        let Some(dev) = host.default_output_device() else { return };
        let Ok(cfg) = dev.default_output_config() else { return };
        if cfg.sample_format() != cpal::SampleFormat::F32 { return; }
        let rate = cfg.sample_rate().0 as f32;
        let ch = cfg.channels() as usize;
        let data = synth(s, rate);
        let total = data.len();
        let mut pos = 0usize;
        let cfg: cpal::StreamConfig = cfg.config();
        let res = dev.build_output_stream(&cfg, move |out: &mut [f32], _| {
            for frame in out.chunks_mut(ch) {
                let v = data.get(pos).copied().unwrap_or(0.0);
                pos += 1;
                for o in frame { *o = v; }
            }
        }, |_| {}, None);
        if let Ok(stream) = res {
            if stream.play().is_ok() { std::thread::sleep(std::time::Duration::from_millis((total as f32 / rate * 1000.0) as u64 + 60)); }
        }
    });
}

//! Lock-free SPSC ring buffer, моно-микс, RMS и ресемплер в 16 кГц. push_* вызывается из аудио-колбэка:
//! никаких аллокаций, блокировок и системных вызовов.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

pub const OUT_RATE: f64 = 16000.0;

/// SPSC-кольцо f32. Один писатель, один читатель. При переполнении новые сэмплы отбрасываются (dropped).
pub struct Ring {
    buf: Vec<AtomicU32>,
    head: AtomicUsize,
    tail: AtomicUsize,
    dropped: AtomicUsize,
}

impl Ring {
    pub fn new(capacity: usize) -> Ring {
        let mut buf = Vec::with_capacity(capacity);
        buf.resize_with(capacity, || AtomicU32::new(0));
        Ring { buf, head: AtomicUsize::new(0), tail: AtomicUsize::new(0), dropped: AtomicUsize::new(0) }
    }
    pub fn capacity(&self) -> usize { self.buf.len() }
    pub fn dropped(&self) -> usize { self.dropped.load(Relaxed) }
    pub fn available(&self) -> usize { self.head.load(Acquire) - self.tail.load(Relaxed) }

    /// Писатель. Возвращает сколько записано.
    pub fn write(&self, src: &[f32]) -> usize {
        let h = self.head.load(Relaxed);
        let t = self.tail.load(Acquire);
        let n = src.len().min(self.buf.len() - (h - t));
        if n < src.len() { self.dropped.fetch_add(src.len() - n, Relaxed); }
        let cap = self.buf.len();
        for (i, s) in src[..n].iter().enumerate() { self.buf[(h + i) % cap].store(s.to_bits(), Relaxed); }
        self.head.store(h + n, Release);
        n
    }
    /// Читатель.
    pub fn read(&self, dst: &mut [f32]) -> usize {
        let t = self.tail.load(Relaxed);
        let h = self.head.load(Acquire);
        let n = dst.len().min(h - t);
        let cap = self.buf.len();
        for (i, d) in dst[..n].iter_mut().enumerate() { *d = f32::from_bits(self.buf[(t + i) % cap].load(Relaxed)); }
        self.tail.store(t + n, Release);
        n
    }
    pub fn drain(&self) -> Vec<f32> {
        let mut v = vec![0.0; self.available()];
        let n = self.read(&mut v);
        v.truncate(n);
        v
    }
}

/// Моно-ресемплер в 16 кГц (оконный sinc ФНЧ). Все буферы выделены в new().
pub struct Resampler {
    ratio: f64,
    half: usize,
    table: Vec<f32>,
    steps: usize,
    scratch: Vec<f32>,
    len: usize,
    base: i64,
    next_pos: f64,
    pass: bool,
    pub max_chunk: usize,
}

impl Resampler {
    pub fn new(input_rate: f64, max_chunk: usize) -> Resampler {
        let pass = (input_rate - OUT_RATE).abs() < 0.5;
        let ratio = input_rate / OUT_RATE;
        let half = (8.0 * ratio.max(1.0)).ceil() as usize;
        let steps = 512;
        let n = 2 * half * steps + 1;
        let fc = 0.45 / ratio.max(1.0);
        let mut table = Vec::with_capacity(n);
        for i in 0..n {
            let x = i as f64 / steps as f64 - half as f64;
            let sinc = if x.abs() < 1e-9 { 2.0 * fc } else { (2.0 * std::f64::consts::PI * fc * x).sin() / (std::f64::consts::PI * x) };
            let w = 0.5 + 0.5 * (std::f64::consts::PI * x / half as f64).cos();
            table.push((sinc * w) as f32);
        }
        Resampler { ratio, half, table, steps, scratch: vec![0.0; max_chunk + 2 * half + 8], len: 0, base: 0, next_pos: 0.0, pass, max_chunk }
    }

    /// mono.len() <= max_chunk; out должен вмещать mono.len()/ratio + 4. Возвращает число выходных сэмплов.
    pub fn process(&mut self, mono: &[f32], out: &mut [f32]) -> usize {
        if self.pass { out[..mono.len()].copy_from_slice(mono); return mono.len(); }
        let half = self.half as i64;
        self.scratch[self.len..self.len + mono.len()].copy_from_slice(mono);
        self.len += mono.len();
        let mut produced = 0;
        loop {
            let c = self.next_pos;
            let lo = c.floor() as i64 - half + 1;
            let hi = lo + 2 * half - 1;
            if hi >= self.base + self.len as i64 { break; }
            let (mut acc, mut wsum) = (0f32, 0f32);
            for k in lo..=hi {
                let ti = (((k as f64 - c) + half as f64) * self.steps as f64).round() as i64;
                let w = self.table[ti.clamp(0, (2 * self.half * self.steps) as i64) as usize];
                let si = k - self.base;
                if si >= 0 { acc += w * self.scratch[si as usize]; }
                wsum += w;
            }
            out[produced] = if wsum > 1e-6 { acc / wsum } else { acc };
            produced += 1;
            self.next_pos += self.ratio;
        }
        let keep_from = self.next_pos.floor() as i64 - half;
        let drop = (keep_from - self.base).clamp(0, self.len as i64) as usize;
        if drop > 0 {
            self.scratch.copy_within(drop..self.len, 0);
            self.len -= drop;
            self.base += drop as i64;
        }
        produced
    }
}

/// Захват: микс каналов → RMS → ресемплинг → ring. push_* — из аудио-потока; take/read — после остановки.
pub struct Capture {
    ring: Ring,
    res: Resampler,
    channels: usize,
    mono: Vec<f32>,
    out: Vec<f32>,
    level: AtomicU32,
    limit: usize,
    limit_hit: AtomicBool,
}

impl Capture {
    pub fn new(input_rate: f64, channels: u32, max_seconds: u32) -> Capture {
        let chunk = 4096;
        let limit = max_seconds as usize * OUT_RATE as usize;
        Capture {
            ring: Ring::new(limit + OUT_RATE as usize), res: Resampler::new(input_rate, chunk), channels: channels.max(1) as usize,
            mono: vec![0.0; chunk], out: vec![0.0; chunk + 16], level: AtomicU32::new(0), limit, limit_hit: AtomicBool::new(false),
        }
    }

    fn feed(&mut self, n: usize) {
        let e: f32 = self.mono[..n].iter().map(|x| x * x).sum();
        self.level.store((e / n.max(1) as f32).sqrt().to_bits(), Relaxed);
        let m = self.res.process(&self.mono[..n], &mut self.out);
        self.ring.write(&self.out[..m]);
        if self.ring.available() >= self.limit { self.limit_hit.store(true, Relaxed); }
    }

    /// planar: по одному срезу на канал.
    pub fn push_planar(&mut self, chans: &[&[f32]], frames: usize) {
        let inv = 1.0 / self.channels.min(chans.len()).max(1) as f32;
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(self.res.max_chunk);
            for i in 0..n {
                let mut s = 0.0;
                for c in chans.iter().take(self.channels) { s += c[done + i]; }
                self.mono[i] = s * inv;
            }
            self.feed(n);
            done += n;
        }
    }
    pub fn push_interleaved(&mut self, data: &[f32], frames: usize) {
        let ch = self.channels;
        let inv = 1.0 / ch as f32;
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(self.res.max_chunk);
            for i in 0..n {
                let mut s = 0.0;
                for c in 0..ch { s += data[(done + i) * ch + c]; }
                self.mono[i] = s * inv;
            }
            self.feed(n);
            done += n;
        }
    }
    pub fn level(&self) -> f32 { f32::from_bits(self.level.load(Relaxed)) }
    pub fn available(&self) -> usize { self.ring.available() }
    pub fn limit_reached(&self) -> bool { self.limit_hit.load(Relaxed) }
    pub fn take_all(&self) -> Vec<f32> { self.ring.drain() }
    pub fn read(&self, dst: &mut [f32]) -> usize { self.ring.read(dst) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_wrap_and_overflow() {
        let r = Ring::new(1000);
        let a: Vec<f32> = (0..700).map(|x| x as f32).collect();
        assert_eq!(r.write(&a), 700);
        let mut out = vec![0.0; 500];
        assert_eq!(r.read(&mut out), 500);
        assert_eq!(out[499], 499.0);
        let b: Vec<f32> = (700..1400).map(|x| x as f32).collect();
        assert_eq!(r.write(&b), 700);
        let all = r.drain();
        assert_eq!(all.len(), 900);
        assert!(all.windows(2).all(|w| w[1] == w[0] + 1.0));
        assert_eq!(all[0], 500.0);
        let c = vec![1.0; 1500];
        assert_eq!(r.write(&c), 1000);
        assert_eq!(r.dropped(), 500);
    }

    #[test]
    fn ring_spsc_threads() {
        use std::sync::Arc;
        let r = Arc::new(Ring::new(4096));
        let total = 1_000_000usize;
        let p = r.clone();
        let h = std::thread::spawn(move || {
            let mut i = 0;
            while i < total {
                let n = 256.min(total - i);
                let buf: Vec<f32> = (0..n).map(|k| (i + k) as f32).collect();
                let mut w = 0;
                while w < n { w += p.write(&buf[w..]); }
                i += n;
            }
        });
        let (mut next, mut bad) = (0usize, 0usize);
        let mut rb = vec![0.0; 1024];
        while next < total {
            let n = r.read(&mut rb);
            for k in 0..n { if rb[k] != (next + k) as f32 { bad += 1; } }
            next += n;
        }
        h.join().unwrap();
        assert_eq!(bad, 0);
    }

    fn run(rate: f64, freq: f64, secs: f64, chunk: usize) -> Vec<f32> {
        let mut rs = Resampler::new(rate, 4096);
        let n = (rate * secs) as usize;
        let inp: Vec<f32> = (0..n).map(|i| ((2.0 * std::f64::consts::PI * freq * i as f64 / rate).sin() * 0.5) as f32).collect();
        let (mut out_all, mut tmp, mut pos) = (vec![], vec![0.0; 4096], 0);
        while pos < n {
            let c = chunk.min(n - pos);
            let m = rs.process(&inp[pos..pos + c], &mut tmp);
            out_all.extend_from_slice(&tmp[..m]);
            pos += c;
        }
        out_all
    }

    #[test]
    fn resampler_keeps_tone() {
        for rate in [48000.0, 44100.0, 16000.0] {
            let o = run(rate, 1000.0, 2.0, 1500);
            assert!((o.len() as i64 - 32000).abs() < 40, "len {}", o.len());
            let mid = &o[4000..28000];
            let rms = (mid.iter().map(|x| x * x).sum::<f32>() / mid.len() as f32).sqrt();
            assert!((rms - 0.3536).abs() < 0.02, "rms {rms}");
        }
    }

    #[test]
    fn resampler_antialias() {
        let o = run(48000.0, 20000.0, 2.0, 2048);
        let mid = &o[4000..28000];
        let rms = (mid.iter().map(|x| x * x).sum::<f32>() / mid.len() as f32).sqrt();
        assert!(rms < 0.02, "rms {rms}");
    }

    #[test]
    fn capture_stereo_level_and_limit() {
        let mut c = Capture::new(48000.0, 2, 1);
        let l = vec![0.5f32; 48000 * 2];
        let r = vec![0.5f32; 48000 * 2];
        c.push_planar(&[&l, &r], 48000 * 2);
        assert!((c.level() - 0.5).abs() < 1e-3);
        assert!(c.limit_reached());
        assert!(c.take_all().len() >= 15000);
    }
}

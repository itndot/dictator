//! The pill at the bottom of the screen: borderless, always on top, never takes focus, click-through.
//! Sizes, colours, timings and wave maths come from design/tokens.json (see docs/DESIGN.md).
use crate::tokens as tk;
use ab_glyph::{Font, FontRef, ScaleFont};
use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tiny_skia::*;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowLevel};

static FONT_BYTES: &[u8] = include_bytes!("../assets/NotoSans-Regular.ttf");
fn font() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(FONT_BYTES).expect("font"))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glyph { Check, Clipboard, Warning, Download, Cross }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Visual { Recording, Processing, Status(Glyph, [u8; 4]) }

fn rgba(c: [u8; 4]) -> Color { Color::from_rgba8(c[0], c[1], c[2], c[3]) }

// ───────────────────────── text ─────────────────────────
pub fn text_width(s: &str, px: f32) -> f32 {
    let sf = font().as_scaled(ab_glyph::PxScale::from(px));
    s.chars().map(|c| sf.h_advance(sf.glyph_id(c))).sum()
}

pub fn fit_text(s: &str, px: f32, max: f32) -> String {
    if text_width(s, px) <= max { return s.to_string(); }
    let mut v: Vec<char> = s.chars().collect();
    while !v.is_empty() {
        v.pop();
        let t: String = v.iter().collect::<String>() + "…";
        if text_width(&t, px) <= max { return t; }
    }
    String::new()
}

pub fn draw_text(pm: &mut Pixmap, s: &str, x: f32, baseline: f32, px: f32, col: [u8; 4]) {
    let f = font();
    let sf = f.as_scaled(ab_glyph::PxScale::from(px));
    let mut cx = x;
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let data = pm.data_mut();
    for ch in s.chars() {
        let id = sf.glyph_id(ch);
        let g = id.with_scale_and_position(ab_glyph::PxScale::from(px), ab_glyph::point(cx, baseline));
        if let Some(o) = f.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|gx, gy, cov| {
                let (px_, py_) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if px_ < 0 || py_ < 0 || px_ >= w || py_ >= h { return; }
                let a = cov * col[3] as f32 / 255.0;
                let i = ((py_ * w + px_) * 4) as usize;
                // pixmap is premultiplied RGBA
                for (k, c) in col[..3].iter().enumerate() {
                    let src = *c as f32 * a;
                    data[i + k] = (src + data[i + k] as f32 * (1.0 - a)).min(255.0) as u8;
                }
                data[i + 3] = (a * 255.0 + data[i + 3] as f32 * (1.0 - a)).min(255.0) as u8;
            });
        }
        cx += sf.h_advance(id);
    }
}

// ───────────────────────── easing ─────────────────────────
pub fn bezier(c: [f32; 4], x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let at = |t: f32, a: f32, b: f32| 3.0 * (1.0 - t).powi(2) * t * a + 3.0 * (1.0 - t) * t * t * b + t.powi(3);
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 { let m = (lo + hi) / 2.0; if at(m, c[0], c[2]) < x { lo = m } else { hi = m } }
    at((lo + hi) / 2.0, c[1], c[3])
}

// ───────────────────────── waves ─────────────────────────
const BARS: usize = 17;

fn seed(i: usize) -> (f32, f32, f32) {
    let h = |k: u32| { let mut x = (i as u32 + 1).wrapping_mul(2654435761).wrapping_add(k.wrapping_mul(40503)); x ^= x >> 15; x = x.wrapping_mul(2246822519); x ^= x >> 13; (x % 1000) as f32 / 1000.0 };
    (h(1), 3.2 + 2.8 * h(2), h(3) * std::f32::consts::TAU)
}

/// RMS → 0..1 per the design formula.
pub fn level_from_rms(rms: f32) -> f32 {
    let db = 20.0 * rms.max(1e-6).log10();
    ((db + tk::f("wave.dbFloor")) / tk::f("wave.dbRange")).clamp(0.0, 1.0).powf(tk::f("wave.gamma"))
}

pub fn bar_heights(env_at: impl Fn(f32) -> f32, t: f32) -> ([f32; BARS], [f32; BARS]) {
    let (min_h, max_h) = (tk::f("wave.minHeight"), tk::f("wave.maxHeight"));
    let mut h = [0.0f32; BARS];
    let mut op = [1.0f32; BARS];
    let breath = 0.5 + 0.5 * (t * std::f32::consts::TAU / (tk::f("wave.idleBreathMs") / 1000.0)).sin();
    let (imin, imax) = (tk::f("wave.idleMinHeight"), tk::f("wave.idleMaxHeight"));
    let (omin, omax) = (tk::f("wave.idleOpacityMin"), tk::f("wave.idleOpacityMax"));
    for i in 0..BARS {
        let delay = (i as f32 - 8.0).abs() * tk::f("wave.delayPerBarMs") / 1000.0;
        let lvl = env_at(delay);
        let (sd, om, ph) = seed(i);
        let v = (lvl * (0.68 + 0.22 * sd + 0.10 * (t * om + ph).sin())).clamp(0.0, 1.0);
        let live = min_h + (max_h - min_h) * v;
        let idle = imin + (imax - imin) * (0.5 + 0.5 * (t * std::f32::consts::TAU / 1.8 + i as f32 * 0.35).sin() * breath);
        h[i] = live.max(idle);
        let silent = (1.0 - lvl * 4.0).clamp(0.0, 1.0);
        op[i] = 1.0 - silent * (1.0 - (omin + (omax - omin) * breath));
    }
    let mut o = h;
    for i in 0..BARS {
        let l = h[i.saturating_sub(1)];
        let r = h[(i + 1).min(BARS - 1)];
        o[i] = 0.2 * l + 0.6 * h[i] + 0.2 * r;
    }
    (o, op)
}

// ───────────────────────── painting ─────────────────────────
pub struct Frame<'a> {
    pub visual: Visual,
    pub text: &'a str,
    pub progress: Option<u8>,
    pub width: f32,
    pub opacity: f32,
    pub t: f32,
    pub bars: [f32; BARS],
    pub bar_op: [f32; BARS],
    pub scale: f32,
    pub opaque_bg: bool,
}

fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let mut pb = PathBuilder::new();
    let k = 0.5522847 * r;
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish().unwrap()
}

fn paint_color(c: [u8; 4], a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(c[0], c[1], c[2], (c[3] as f32 * a.clamp(0.0, 1.0)) as u8));
    p.anti_alias = true;
    p
}

fn draw_glyph(pm: &mut Pixmap, g: Glyph, x: f32, y: f32, s: f32, col: [u8; 4], op: f32) {
    // 14×14 design box scaled by s, top-left at (x, y)
    let p = paint_color(col, op);
    let stroke = Stroke { width: 1.7 * s, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    let pt = |a: f32, b: f32| (x + a * s, y + b * s);
    let mut pb = PathBuilder::new();
    match g {
        Glyph::Check => { let (a, b) = pt(2.0, 7.5); pb.move_to(a, b); let (a, b) = pt(5.5, 11.0); pb.line_to(a, b); let (a, b) = pt(12.0, 3.5); pb.line_to(a, b); }
        Glyph::Cross => { let (a, b) = pt(3.0, 3.0); pb.move_to(a, b); let (a, b) = pt(11.0, 11.0); pb.line_to(a, b); let (a, b) = pt(11.0, 3.0); pb.move_to(a, b); let (a, b) = pt(3.0, 11.0); pb.line_to(a, b); }
        Glyph::Warning => {
            let (a, b) = pt(7.0, 1.8); pb.move_to(a, b); let (a, b) = pt(13.0, 12.2); pb.line_to(a, b); let (a, b) = pt(1.0, 12.2); pb.line_to(a, b); pb.close();
            let (a, b) = pt(7.0, 5.6); pb.move_to(a, b); let (a, b) = pt(7.0, 8.4); pb.line_to(a, b);
            let (a, b) = pt(7.0, 10.3); pb.move_to(a, b); let (a, b) = pt(7.0, 10.4); pb.line_to(a, b);
        }
        Glyph::Clipboard => {
            if let Some(r) = Rect::from_xywh(x + 2.5 * s, y + 2.5 * s, 9.0 * s, 10.5 * s) { pb.push_rect(r); }
            let (a, b) = pt(5.3, 1.6); pb.move_to(a, b); let (a, b) = pt(8.7, 1.6); pb.line_to(a, b);
        }
        Glyph::Download => {
            pb.push_circle(x + 7.0 * s, y + 7.0 * s, 6.0 * s);
            let (a, b) = pt(7.0, 4.0); pb.move_to(a, b); let (a, b) = pt(7.0, 9.6); pb.line_to(a, b);
            let (a, b) = pt(4.8, 7.6); pb.move_to(a, b); let (a, b) = pt(7.0, 9.8); pb.line_to(a, b); let (a, b) = pt(9.2, 7.6); pb.line_to(a, b);
        }
    }
    if let Some(path) = pb.finish() { pm.stroke_path(&path, &p, &stroke, Transform::identity(), None); }
}

pub fn paint(f: &Frame, w_px: u32, h_px: u32) -> Pixmap {
    let mut pm = Pixmap::new(w_px.max(1), h_px.max(1)).unwrap();
    let s = f.scale;
    let (w, h) = (f.width * s, tk::f("overlay.height") * s);
    let radius = tk::f("overlay.radius") * s;
    let op = f.opacity;
    let body = rrect(0.0, 0.0, w, h, radius);
    if f.opaque_bg {
        pm.fill(Color::from_rgba8(0x12, 0x13, 0x18, 255));
    } else {
        pm.fill_path(&body, &paint_color(tk::color("overlay.fill"), op), FillRule::Winding, Transform::identity(), None);
    }
    let border = rrect(0.5 * s, 0.5 * s, w - s, h - s, radius - 0.5 * s);
    pm.stroke_path(&border, &paint_color(tk::color("overlay.border"), op), &Stroke { width: s, ..Default::default() }, Transform::identity(), None);

    let px = tk::f("overlay.fontSize") * s;
    let txt = tk::color("overlay.text");
    match f.visual {
        Visual::Recording => {
            let dot = tk::f("overlay.recordDot") * s;
            let pulse = 0.725 + 0.275 * (f.t * std::f32::consts::TAU / (tk::f("overlay.recordDotPulseMs") / 1000.0)).cos();
            let mut pb = PathBuilder::new();
            pb.push_circle(tk::f("overlay.padding") * s + dot / 2.0, h / 2.0, dot / 2.0);
            pm.fill_path(&pb.finish().unwrap(), &paint_color(tk::color("accent.record"), op * pulse), FillRule::Winding, Transform::identity(), None);
            let (bw, gap, max_h) = (tk::f("wave.barWidth") * s, tk::f("wave.gap") * s, tk::f("wave.maxHeight") * s);
            let total = BARS as f32 * bw + (BARS as f32 - 1.0) * gap;
            let x0 = (w - total) / 2.0;
            let (top, bot) = (tk::color("wave.gradientTop"), tk::color("wave.gradientBottom"));
            for i in 0..BARS {
                let bh = f.bars[i] * s;
                let x = x0 + i as f32 * (bw + gap);
                let y = (h - bh) / 2.0;
                let mut p = Paint::default();
                p.anti_alias = true;
                p.shader = LinearGradient::new(Point::from_xy(0.0, h / 2.0 + max_h / 2.0), Point::from_xy(0.0, h / 2.0 - max_h / 2.0),
                    vec![GradientStop::new(0.0, rgba([bot[0], bot[1], bot[2], (255.0 * op * f.bar_op[i]) as u8])), GradientStop::new(1.0, rgba([top[0], top[1], top[2], (255.0 * op * f.bar_op[i]) as u8]))],
                    SpreadMode::Pad, Transform::identity()).unwrap_or(Shader::SolidColor(rgba(bot)));
                pm.fill_path(&rrect(x, y, bw, bh, tk::f("wave.radius") * s), &p, FillRule::Winding, Transform::identity(), None);
            }
        }
        Visual::Processing | Visual::Status(..) => {
            let icon = tk::f("overlay.iconSize") * s;
            let gap = tk::f("overlay.iconGap") * s;
            let max_text = (f.width - 2.0 * tk::f("overlay.padding") - tk::f("overlay.iconSize") - tk::f("overlay.iconGap")) * s;
            let t = fit_text(f.text, px, max_text);
            let tw = text_width(&t, px);
            let content = icon + gap + tw;
            let x0 = (w - content) / 2.0;
            match f.visual {
                Visual::Processing => {
                    let (bw, bgap, bh) = (tk::f("wave.barWidth") * s, tk::f("wave.gap") * s * 0.5, 12.0 * s);
                    let phase = (f.t * 1000.0 / tk::f("motion.processingBarMs")) as usize % 3;
                    for i in 0..3 {
                        let a = if i == phase { 1.0 } else { 0.45 };
                        let x = x0 + i as f32 * (bw + bgap) * 1.0;
                        pm.fill_path(&rrect(x, (h - bh) / 2.0, bw, bh, 1.5 * s), &paint_color(tk::color("wave.gradientTop"), op * a), FillRule::Winding, Transform::identity(), None);
                    }
                }
                Visual::Status(g, c) => draw_glyph(&mut pm, g, x0, (h - icon) / 2.0, s, c, op),
                _ => {}
            }
            let base = h / 2.0 + px * 0.35 - if f.progress.is_some() { 3.0 * s } else { 0.0 };
            draw_text(&mut pm, &t, x0 + icon + gap, base, px, [txt[0], txt[1], txt[2], (txt[3] as f32 * op) as u8]);
            if let Some(pc) = f.progress {
                let lw = 120.0 * s;
                let (lx, ly) = ((w - lw) / 2.0, h - 9.0 * s);
                pm.fill_path(&rrect(lx, ly, lw, 2.0 * s, s), &paint_color([255, 255, 255, 40], op), FillRule::Winding, Transform::identity(), None);
                pm.fill_path(&rrect(lx, ly, (lw * pc as f32 / 100.0).max(2.0 * s), 2.0 * s, s), &paint_color(tk::color("accent.info"), op), FillRule::Winding, Transform::identity(), None);
            }
        }
    }
    pm
}

// ───────────────────────── window ─────────────────────────
pub struct Overlay {
    win: Arc<Window>,
    surf: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    visual: Visual,
    text: String,
    progress: Option<u8>,
    w_from: f32, w_to: f32, w_t0: Instant,
    opened: Instant,
    closing: Option<Instant>,
    hide_at: Option<Instant>,
    env: f32,
    hist: VecDeque<(Instant, f32)>,
    last: Instant,
    scale: f32,
    transparent: bool,
    anchor: (i32, i32, i32), // physical: centre x, bottom y (above which the pill sits), plus monitor scale ×100
}

pub struct Tick { pub alive: bool, pub next: Option<Instant> }

fn target_width(visual: Visual, text: &str) -> f32 {
    match visual {
        Visual::Recording => tk::f("overlay.widthListening"),
        Visual::Processing => 156.0,
        Visual::Status(..) => {
            let w = tk::f("overlay.iconSize") + tk::f("overlay.iconGap") + text_width(text, tk::f("overlay.fontSize")) + 2.0 * tk::f("overlay.padding");
            w.clamp(tk::f("overlay.widthMin"), tk::f("overlay.widthMax"))
        }
    }
}

impl Overlay {
    pub fn open(el: &ActiveEventLoop, visual: Visual, text: &str, progress: Option<u8>, hold: Option<Duration>) -> Option<Overlay> {
        let mon = el.primary_monitor().or_else(|| el.available_monitors().next());
        let (mpos, msize, scale) = match &mon {
            Some(m) => (m.position(), m.size(), m.scale_factor() as f32),
            None => (PhysicalPosition::new(0, 0), PhysicalSize::new(1280, 800), 1.0),
        };
        let (wx, wy, ww, wh) = crate::platform::work_area().unwrap_or((mpos.x, mpos.y, msize.width as i32, msize.height as i32));
        let cx = wx + ww / 2;
        let bottom = wy + wh - (tk::f("overlay.bottomInset") * scale) as i32;
        let compositor = crate::platform::has_compositor();
        let w0 = target_width(visual, text);
        let hgt = tk::f("overlay.height");
        let mut attrs = Window::default_attributes()
            .with_title("Dictator")
            .with_decorations(false)
            .with_resizable(false)
            .with_transparent(compositor)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_active(false)
            .with_inner_size(LogicalSize::new(w0 as f64, hgt as f64))
            .with_position(PhysicalPosition::new(cx - (w0 * scale / 2.0) as i32, bottom - (hgt * scale) as i32));
        #[cfg(target_os = "linux")]
        {
            use raw_window_handle::HasDisplayHandle;
            use winit::platform::x11::{WindowAttributesExtX11, WindowType};
            if el.owned_display_handle().display_handle().map(|h| matches!(h.as_raw(), raw_window_handle::RawDisplayHandle::Xlib(_) | raw_window_handle::RawDisplayHandle::Xcb(_))).unwrap_or(false) {
                attrs = attrs.with_override_redirect(true).with_x11_window_type(vec![WindowType::Notification]);
            }
        }
        #[cfg(windows)]
        { use winit::platform::windows::WindowAttributesExtWindows; attrs = attrs.with_skip_taskbar(true); }
        let win = Arc::new(el.create_window(attrs).map_err(|e| log::warn!("dictator: overlay window: {e}")).ok()?);
        let _ = win.set_cursor_hittest(false);
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = win.window_handle() { if let RawWindowHandle::Win32(w) = h.as_raw() { crate::platform::make_no_activate(w.hwnd.get()); } }
        }
        let ctx = softbuffer::Context::new(win.clone()).map_err(|e| log::warn!("dictator: overlay context: {e}")).ok()?;
        let surf = softbuffer::Surface::new(&ctx, win.clone()).map_err(|e| log::warn!("dictator: overlay surface: {e}")).ok()?;
        log::info!("dictator: overlay opened (compositor {compositor})");
        let now = Instant::now();
        let s = win.scale_factor() as f32;
        let mut o = Overlay {
            win, surf, visual, text: text.into(), progress, w_from: w0, w_to: w0, w_t0: now, opened: now, closing: None,
            hide_at: hold.map(|h| now + h), env: 0.0, hist: VecDeque::new(), last: now, scale: s, transparent: compositor, anchor: (cx, bottom, 0),
        };
        o.place(w0, 0.0);
        Some(o)
    }

    pub fn set(&mut self, visual: Visual, text: &str, progress: Option<u8>, hold: Option<Duration>) {
        let now = Instant::now();
        let cur = self.cur_width(now);
        self.w_from = cur;
        self.w_to = target_width(visual, text);
        self.w_t0 = now;
        self.visual = visual;
        self.text = text.into();
        self.progress = progress;
        self.hide_at = hold.map(|h| now + h);
        if self.closing.take().is_some() { self.opened = now; }
    }

    pub fn id(&self) -> winit::window::WindowId { self.win.id() }
    pub fn begin_close(&mut self) { if self.closing.is_none() { self.closing = Some(Instant::now()); } }

    fn cur_width(&self, now: Instant) -> f32 {
        let t = (now - self.w_t0).as_secs_f32() / tk::f("motion.resizeMs") * 1000.0;
        self.w_from + (self.w_to - self.w_from) * bezier(tk::curve("motion.resizeCurve"), t)
    }

    fn place(&mut self, width: f32, rise: f32) {
        let s = self.scale;
        let _ = self.win.request_inner_size(PhysicalSize::new((width * s).round() as u32, (tk::f("overlay.height") * s).round() as u32));
        let x = self.anchor.0 - (width * s / 2.0) as i32;
        let y = self.anchor.1 - (tk::f("overlay.height") * s) as i32 + (rise * s) as i32;
        self.win.set_outer_position(PhysicalPosition::new(x, y));
    }

    fn animating(&self, now: Instant) -> bool {
        self.closing.is_some()
            || matches!(self.visual, Visual::Recording | Visual::Processing)
            || (now - self.opened) < tk::ms("motion.enterMs")
            || (now - self.w_t0) < tk::ms("motion.resizeMs")
    }

    /// Advance animations, paint, and say when to wake next. `rms` is the latest mic level (linear).
    pub fn tick(&mut self, now: Instant, rms: f32) -> Tick {
        if self.closing.is_none() && self.hide_at.map_or(false, |h| now >= h) { self.closing = Some(now); }
        let mut opacity = 1.0f32;
        let mut rise = 0.0f32;
        let enter = (now - self.opened).as_secs_f32() * 1000.0 / tk::f("motion.enterMs");
        if enter < 1.0 { let e = bezier(tk::curve("motion.enterCurve"), enter); opacity = e; rise = tk::f("motion.enterRise") * (1.0 - e); }
        if let Some(c) = self.closing {
            let x = (now - c).as_secs_f32() * 1000.0 / tk::f("motion.exitMs");
            if x >= 1.0 { return Tick { alive: false, next: None }; }
            let e = bezier(tk::curve("motion.exitCurve"), x);
            opacity = opacity.min(1.0 - e);
            rise = tk::f("motion.exitDrop") * e;
        }
        // envelope with attack/release
        let dt = (now - self.last).as_secs_f32().max(0.0);
        self.last = now;
        let target = level_from_rms(rms);
        let tau = if target > self.env { tk::f("wave.attackMs") } else { tk::f("wave.releaseMs") } / 1000.0;
        self.env += (target - self.env) * (1.0 - (-dt / tau).exp());
        self.hist.push_back((now, self.env));
        while self.hist.front().map_or(false, |h| now - h.0 > Duration::from_millis(200)) { self.hist.pop_front(); }
        let hist = &self.hist;
        let env_at = |delay: f32| {
            let want = now.checked_sub(Duration::from_secs_f32(delay)).unwrap_or(now);
            hist.iter().rev().find(|h| h.0 <= want).or(hist.front()).map(|h| h.1).unwrap_or(0.0)
        };
        let t = (now - self.opened).as_secs_f32();
        let (bars, bar_op) = bar_heights(env_at, t);
        let width = self.cur_width(now);
        self.place(width, rise);
        let phys = self.win.inner_size();
        let frame = Frame { visual: self.visual, text: &self.text, progress: self.progress, width, opacity, t, bars, bar_op, scale: self.scale, opaque_bg: !self.transparent };
        let pm = paint(&frame, phys.width, phys.height);
        if let (Some(w), Some(h)) = (std::num::NonZeroU32::new(phys.width), std::num::NonZeroU32::new(phys.height)) {
            if self.surf.resize(w, h).is_ok() {
                if let Ok(mut buf) = self.surf.buffer_mut() {
                    for (dst, src) in buf.iter_mut().zip(pm.pixels()) {
                        *dst = (src.alpha() as u32) << 24 | (src.red() as u32) << 16 | (src.green() as u32) << 8 | src.blue() as u32;
                    }
                    let _ = buf.present();
                }
            }
        }
        let next = if self.animating(now) { Some(now + Duration::from_millis(1000 / tk::f("wave.fps") as u64)) } else { self.hide_at };
        Tick { alive: true, next }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn level_maps_range() {
        assert_eq!(level_from_rms(0.0), 0.0);
        assert!(level_from_rms(0.1) > 0.5 && level_from_rms(1.0) <= 1.0);
    }
    #[test]
    fn bezier_endpoints() {
        let c = tk::curve("motion.enterCurve");
        assert!(bezier(c, 0.0).abs() < 1e-3 && (bezier(c, 1.0) - 1.0).abs() < 1e-3);
    }
    #[test]
    fn paints_without_panic() {
        for v in [Visual::Recording, Visual::Processing, Visual::Status(Glyph::Check, tk::color("accent.success"))] {
            let (bars, bar_op) = bar_heights(|_| 0.5, 0.3);
            let f = Frame { visual: v, text: "Вставлено", progress: Some(40), width: 184.0, opacity: 1.0, t: 0.3, bars, bar_op, scale: 1.0, opaque_bg: false };
            let pm = paint(&f, 184, 48);
            assert!(pm.pixels().iter().any(|p| p.alpha() > 0));
        }
    }
}

//! "Assign key" window: a small focused window that reports the next key combination.
use crate::hotkey::{self, Spec};
use crate::overlay::{draw_text, fit_text};
use std::sync::Arc;
use tiny_skia::{Color, Pixmap};
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{Window, WindowId};

pub struct Learn {
    win: Arc<Window>,
    surf: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    mods: ModifiersState,
    msg: Option<String>,
    started: std::time::Instant,
}

pub enum Outcome { Pending, Cancel, Chosen(Spec) }

impl Learn {
    pub fn open(el: &ActiveEventLoop) -> Option<Learn> {
        let attrs = Window::default_attributes().with_title("Dictator").with_inner_size(LogicalSize::new(460.0, 110.0)).with_resizable(false)
            .with_window_level(winit::window::WindowLevel::AlwaysOnTop);
        let win = Arc::new(el.create_window(attrs).ok()?);
        win.focus_window();
        let ctx = softbuffer::Context::new(win.clone()).ok()?;
        let surf = softbuffer::Surface::new(&ctx, win.clone()).ok()?;
        let l = Learn { win, surf, mods: ModifiersState::empty(), msg: None, started: std::time::Instant::now() };
        l.win.request_redraw();
        Some(l)
    }
    pub fn id(&self) -> WindowId { self.win.id() }
    pub fn timeout(&self) -> std::time::Instant { self.started + crate::tokens::ms("limits.learnTimeoutSeconds") * 1000 }

    fn paint(&mut self) {
        let size = self.win.inner_size();
        let (Some(w), Some(h)) = (std::num::NonZeroU32::new(size.width), std::num::NonZeroU32::new(size.height)) else { return };
        let mut pm = Pixmap::new(w.get(), h.get()).unwrap();
        pm.fill(Color::from_rgba8(0x1C, 0x1D, 0x21, 255));
        let s = self.win.scale_factor() as f32;
        let px = 15.0 * s;
        let prompt = fit_text(crate::i18n::t("learnPrompt"), px, size.width as f32 - 32.0 * s);
        draw_text(&mut pm, &prompt, 16.0 * s, 46.0 * s, px, [0xF7, 0xF7, 0xF8, 255]);
        if let Some(m) = &self.msg {
            let m = fit_text(m, 13.0 * s, size.width as f32 - 32.0 * s);
            draw_text(&mut pm, &m, 16.0 * s, 78.0 * s, 13.0 * s, [0xF4, 0xB8, 0x60, 255]);
        }
        if self.surf.resize(w, h).is_ok() {
            if let Ok(mut buf) = self.surf.buffer_mut() {
                for (d, p) in buf.iter_mut().zip(pm.pixels()) { *d = 0xFF00_0000 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32; }
                let _ = buf.present();
            }
        }
    }

    pub fn event(&mut self, e: &WindowEvent) -> Outcome {
        match e {
            WindowEvent::CloseRequested => return Outcome::Cancel,
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::KeyboardInput { event: KeyEvent { physical_key: PhysicalKey::Code(code), logical_key, state: ElementState::Pressed, repeat: false, .. }, .. } => {
                if matches!(logical_key, Key::Named(NamedKey::Escape)) { return Outcome::Cancel; }
                let Some(key) = hotkey::canonical_key(&format!("{code:?}")) else { return Outcome::Pending }; // pure modifiers etc.
                let spec = Spec { ctrl: self.mods.control_key(), alt: self.mods.alt_key(), shift: self.mods.shift_key(), sup: self.mods.super_key(), key };
                if !spec.has_mods() && hotkey::rejected_without_modifier(&spec.key) {
                    self.msg = Some(crate::i18n::t("learnReject").to_string());
                    self.win.request_redraw();
                    return Outcome::Pending;
                }
                return Outcome::Chosen(spec);
            }
            _ => {}
        }
        Outcome::Pending
    }

    pub fn fail(&mut self, msg: &str) { self.msg = Some(msg.to_string()); self.win.request_redraw(); }
}

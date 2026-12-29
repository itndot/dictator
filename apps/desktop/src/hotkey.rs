//! Global hotkey. Spec strings look like "F6" or "Ctrl+Alt+Space" (key names follow W3C codes: KeyA, Digit1, F6, Space…).
//! Windows: RegisterHotKey via global-hotkey. Linux X11: XGrabKey on a blocking thread (no polling). Wayland: see `portal`.
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec { pub ctrl: bool, pub alt: bool, pub shift: bool, pub sup: bool, pub key: String }

impl fmt::Display for Spec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl { write!(f, "Ctrl+")?; }
        if self.alt { write!(f, "Alt+")?; }
        if self.shift { write!(f, "Shift+")?; }
        if self.sup { write!(f, "Super+")?; }
        write!(f, "{}", self.key)
    }
}

impl Spec {
    pub fn parse(s: &str) -> Option<Spec> {
        let mut sp = Spec { ctrl: false, alt: false, shift: false, sup: false, key: String::new() };
        for t in s.split('+') {
            match t.trim().to_lowercase().as_str() {
                "ctrl" | "control" => sp.ctrl = true,
                "alt" | "option" => sp.alt = true,
                "shift" => sp.shift = true,
                "super" | "win" | "cmd" | "meta" => sp.sup = true,
                "" => return None,
                _ => { if !sp.key.is_empty() { return None; } sp.key = canonical_key(t.trim())?; }
            }
        }
        (!sp.key.is_empty()).then_some(sp)
    }
    pub fn has_mods(&self) -> bool { self.ctrl || self.alt || self.shift || self.sup }
    /// Human label for menus ("Ctrl+Alt+Space").
    pub fn label(&self) -> String {
        let mut s = String::new();
        if self.ctrl { s += "Ctrl+"; }
        if self.alt { s += "Alt+"; }
        if self.shift { s += "Shift+"; }
        if self.sup { s += "Super+"; }
        s + &pretty_key(&self.key)
    }
}

fn pretty_key(k: &str) -> String {
    if let Some(l) = k.strip_prefix("Key") { return l.to_string(); }
    if let Some(d) = k.strip_prefix("Digit") { return d.to_string(); }
    k.to_string()
}

const NAMED: &[&str] = &["Space", "Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Pause", "ScrollLock", "PrintScreen", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
    "Backquote", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote", "Comma", "Period", "Slash", "Enter", "Tab", "Backspace", "CapsLock", "NumLock", "Escape"];

pub fn canonical_key(s: &str) -> Option<String> {
    let l = s.to_lowercase();
    if let Some(n) = l.strip_prefix('f') { if let Ok(n) = n.parse::<u32>() { if (1..=24).contains(&n) { return Some(format!("F{n}")); } } }
    if l.len() == 1 {
        let c = l.chars().next().unwrap();
        if c.is_ascii_lowercase() { return Some(format!("Key{}", c.to_ascii_uppercase())); }
        if c.is_ascii_digit() { return Some(format!("Digit{c}")); }
    }
    if let Some(r) = l.strip_prefix("key") { if r.len() == 1 && r.chars().all(|c| c.is_ascii_lowercase()) { return Some(format!("Key{}", r.to_uppercase())); } }
    if let Some(r) = l.strip_prefix("digit") { if r.len() == 1 && r.chars().all(|c| c.is_ascii_digit()) { return Some(format!("Digit{r}")); } }
    NAMED.iter().find(|n| n.to_lowercase() == l).map(|n| n.to_string())
}

/// Keys that would type text if grabbed without a modifier (same policy as the macOS app).
pub fn rejected_without_modifier(key: &str) -> bool {
    key.starts_with("Key") || key.starts_with("Digit") || matches!(key, "Space" | "Enter" | "Tab" | "Backspace" | "Delete" | "Escape" | "Backquote" | "Minus" | "Equal" | "BracketLeft" | "BracketRight" | "Backslash" | "Semicolon" | "Quote" | "Comma" | "Period" | "Slash" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight")
}

#[cfg(target_os = "linux")]
pub use x11::Hotkeys;
#[cfg(not(target_os = "linux"))]
pub use native::Hotkeys;

// ───────────────────────── Windows / macOS (dev) ─────────────────────────
#[cfg(not(target_os = "linux"))]
mod native {
    use super::Spec;
    use global_hotkey::hotkey::HotKey;
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

    pub struct Hotkeys { mgr: GlobalHotKeyManager, cur: Option<HotKey> }

    impl Hotkeys {
        pub fn new(on_press: impl Fn() + Send + Sync + 'static) -> Result<Hotkeys, String> {
            let mgr = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| if e.state == HotKeyState::Pressed { on_press() }));
            Ok(Hotkeys { mgr, cur: None })
        }
        pub fn clear(&mut self) { if let Some(o) = self.cur.take() { let _ = self.mgr.unregister(o); } }
        pub fn set(&mut self, spec: &Spec) -> Result<(), String> {
            let hk: HotKey = spec.to_string().parse().map_err(|e: global_hotkey::hotkey::HotKeyParseError| e.to_string())?;
            let old = self.cur.take();
            if let Some(o) = old { let _ = self.mgr.unregister(o); }
            match self.mgr.register(hk) {
                Ok(()) => { self.cur = Some(hk); Ok(()) }
                Err(e) => { if let Some(o) = old { if self.mgr.register(o).is_ok() { self.cur = Some(o); } } Err(e.to_string()) }
            }
        }
    }
}

// ───────────────────────── Linux X11 ─────────────────────────
#[cfg(target_os = "linux")]
mod x11 {
    use super::Spec;
    use std::sync::{Arc, Mutex};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::*;
    use x11rb::protocol::Event;
    use x11rb::rust_connection::RustConnection;

    pub fn keysym(key: &str) -> Option<u32> {
        if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) { return (1..=24).contains(&n).then(|| 0xffbd + n); }
        if let Some(l) = key.strip_prefix("Key") { return l.chars().next().map(|c| c.to_ascii_lowercase() as u32); }
        if let Some(d) = key.strip_prefix("Digit") { return d.chars().next().map(|c| c as u32); }
        Some(match key {
            "Space" => 0x20, "Insert" => 0xff63, "Delete" => 0xffff, "Home" => 0xff50, "End" => 0xff57, "PageUp" => 0xff55, "PageDown" => 0xff56,
            "Pause" => 0xff13, "ScrollLock" => 0xff14, "PrintScreen" => 0xff61, "ArrowUp" => 0xff52, "ArrowDown" => 0xff54, "ArrowLeft" => 0xff51, "ArrowRight" => 0xff53,
            "Backquote" => 0x60, "Minus" => 0x2d, "Equal" => 0x3d, "BracketLeft" => 0x5b, "BracketRight" => 0x5d, "Backslash" => 0x5c, "Semicolon" => 0x3b,
            "Quote" => 0x27, "Comma" => 0x2c, "Period" => 0x2e, "Slash" => 0x2f, "Enter" => 0xff0d, "Tab" => 0xff09, "Backspace" => 0xff08, "CapsLock" => 0xffe5, "NumLock" => 0xff7f, "Escape" => 0xff1b,
            _ => return None,
        })
    }

    fn keycode(c: &RustConnection, sym: u32) -> Option<u8> {
        let s = c.setup();
        let (min, max) = (s.min_keycode, s.max_keycode);
        let m = c.get_keyboard_mapping(min, max - min + 1).ok()?.reply().ok()?;
        let per = m.keysyms_per_keycode as usize;
        m.keysyms.chunks(per).position(|k| k.contains(&sym)).map(|i| min + i as u8)
    }

    struct Grab { keycode: u8, mods: u16 }

    pub struct Hotkeys { conn: Arc<RustConnection>, root: u32, cur: Arc<Mutex<Option<Grab>>> }

    // CapsLock (Lock) and NumLock (Mod2) must not defeat the grab.
    const LOCKS: [u16; 4] = [0, 2, 16, 18];

    fn mask(s: &Spec) -> u16 {
        let mut m = 0u16;
        if s.shift { m |= u16::from(ModMask::SHIFT); }
        if s.ctrl { m |= u16::from(ModMask::CONTROL); }
        if s.alt { m |= u16::from(ModMask::M1); }
        if s.sup { m |= u16::from(ModMask::M4); }
        m
    }

    impl Hotkeys {
        pub fn new(on_press: impl Fn() + Send + Sync + 'static) -> Result<Hotkeys, String> {
            let (conn, n) = x11rb::connect(None).map_err(|e| e.to_string())?;
            let root = conn.setup().roots[n].root;
            let conn = Arc::new(conn);
            let cur: Arc<Mutex<Option<Grab>>> = Arc::new(Mutex::new(None));
            let (c2, cur2) = (conn.clone(), cur.clone());
            // Blocks in wait_for_event: no timers, no wakeups while idle.
            std::thread::Builder::new().name("x11-hotkey".into()).spawn(move || {
                let mut down = false;
                let mut seen = 0u32;
                log::info!("dictator: hotkey thread started");
                loop {
                    let ev = match c2.wait_for_event() { Ok(e) => e, Err(e) => { log::warn!("dictator: hotkey thread stopped: {e}"); break; } };
                    if seen < 12 { seen += 1; let d = format!("{ev:?}"); log::info!("dictator: x11 event {}", &d[..d.len().min(70)]); }
                    match ev {
                        Event::KeyPress(k) => {
                            let g = cur2.lock().unwrap();
                            if let Some(g) = g.as_ref() {
                                let held = u16::from(k.state) & 0x00ff & !(2 | 16);
                                log::info!("dictator: key event code {} state {:#x} (grab code {} mods {:#x})", k.detail, u16::from(k.state), g.keycode, g.mods);
                                if k.detail == g.keycode && held == g.mods && !down { down = true; on_press(); }
                            }
                        }
                        Event::KeyRelease(k) => { if cur2.lock().unwrap().as_ref().map_or(false, |g| g.keycode == k.detail) { down = false; } }
                        _ => {}
                    }
                }
            }).map_err(|e| e.to_string())?;
            Ok(Hotkeys { conn, root, cur })
        }

        pub fn set(&mut self, spec: &Spec) -> Result<(), String> {
            let sym = keysym(&spec.key).ok_or("unknown key")?;
            let kc = keycode(&self.conn, sym).ok_or("key is not on this keyboard")?;
            let m = mask(spec);
            log::info!("dictator: grabbing keysym {sym:#x} as keycode {kc} mods {m:#x}");
            let old = self.cur.lock().unwrap().take();
            if let Some(o) = &old { self.ungrab(o); }
            let mut ok = true;
            for l in LOCKS {
                let cookie = grab_key(&*self.conn, true, self.root, ModMask::from(m | l), kc, GrabMode::ASYNC, GrabMode::ASYNC).map_err(|e| e.to_string())?;
                if cookie.check().is_err() { ok = false; }
            }
            if !ok {
                for l in LOCKS { let _ = ungrab_key(&*self.conn, kc, self.root, ModMask::from(m | l)); }
                if let Some(o) = old { self.regrab(&o); *self.cur.lock().unwrap() = Some(o); }
                return Err("key is already taken by another program".into());
            }
            *self.cur.lock().unwrap() = Some(Grab { keycode: kc, mods: m });
            self.conn.flush().map_err(|e| e.to_string())?;
            Ok(())
        }

        pub fn clear(&mut self) {
            if let Some(o) = self.cur.lock().unwrap().take() { self.ungrab(&o); }
        }

        fn ungrab(&self, g: &Grab) {
            for l in LOCKS { let _ = ungrab_key(&*self.conn, g.keycode, self.root, ModMask::from(g.mods | l)); }
            let _ = self.conn.flush();
        }
        fn regrab(&self, g: &Grab) {
            for l in LOCKS { let _ = grab_key(&*self.conn, true, self.root, ModMask::from(g.mods | l), g.keycode, GrabMode::ASYNC, GrabMode::ASYNC); }
            let _ = self.conn.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_and_print() {
        let s = Spec::parse("ctrl+alt+space").unwrap();
        assert_eq!(s.to_string(), "Ctrl+Alt+Space");
        assert_eq!(Spec::parse("F6").unwrap().to_string(), "F6");
        assert_eq!(Spec::parse("Ctrl+a").unwrap().label(), "Ctrl+A");
        assert!(Spec::parse("Ctrl+").is_none() && Spec::parse("a+b").is_none());
        assert!(rejected_without_modifier("KeyA") && !rejected_without_modifier("F6") && !rejected_without_modifier("Insert"));
    }
}

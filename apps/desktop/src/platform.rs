//! Platform glue: focus, paste keystroke, work area, notifications. Everything else is portable.
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session { Windows, X11, Wayland, Other }

#[derive(Debug)]
pub enum PasteError {
    /// No way to synthesise keys here (Wayland without wtype/ydotool, macOS dev build): the text stays in the clipboard.
    Unsupported,
    Failed(String),
}

pub fn session() -> Session {
    #[cfg(windows)] { Session::Windows }
    #[cfg(target_os = "linux")]
    {
        let wl = std::env::var("XDG_SESSION_TYPE").map(|v| v == "wayland").unwrap_or(false) || std::env::var_os("WAYLAND_DISPLAY").is_some();
        if wl { Session::Wayland } else if std::env::var_os("DISPLAY").is_some() { Session::X11 } else { Session::Other }
    }
    #[cfg(not(any(windows, target_os = "linux")))] { Session::Other }
}

pub fn find_in_path(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(name)).find(|f| f.is_file()))
}

pub fn notify(title: &str, body: &str) {
    #[cfg(target_os = "linux")]
    if let Some(n) = find_in_path("notify-send") {
        let _ = std::process::Command::new(n).args(["-a", "Dictator", "-t", "4000", title, body]).spawn();
    }
    #[cfg(not(target_os = "linux"))]
    { let _ = (title, body); }
}

pub fn open_path(p: &std::path::Path) {
    #[cfg(windows)] { let _ = std::process::Command::new("explorer").arg(p).spawn(); }
    #[cfg(target_os = "linux")] { let _ = std::process::Command::new("xdg-open").arg(p).spawn(); }
    #[cfg(target_os = "macos")] { let _ = std::process::Command::new("open").arg(p).spawn(); }
}

/// Opens a web page (only addresses the app itself chose: release notes, releases page).
pub fn open_url(url: &str) {
    #[cfg(windows)] { let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn(); }
    #[cfg(target_os = "linux")] { let _ = std::process::Command::new("xdg-open").arg(url).spawn(); }
    #[cfg(target_os = "macos")] { let _ = std::process::Command::new("open").arg(url).spawn(); }
}

/// Shows a file in its folder (selected where the file manager allows it).
pub fn reveal(p: &std::path::Path) {
    #[cfg(windows)] { let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn(); }
    #[cfg(target_os = "linux")]
    { let _ = std::process::Command::new("xdg-open").arg(p.parent().unwrap_or(p)).spawn(); }
    #[cfg(target_os = "macos")] { let _ = std::process::Command::new("open").arg("-R").arg(p).spawn(); }
}

/// The Windows build is a GUI program: to print in a console (`--transcribe`, `--version`) it attaches to the parent's console,
/// unless stdout/stderr are already redirected to a file or a pipe.
pub fn attach_console() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE};
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() || GetStdHandle(STD_ERROR_HANDLE).is_null() { AttachConsole(ATTACH_PARENT_PROCESS); }
    }
}

// ───────────────────────────── Linux ─────────────────────────────
#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::*;
    use x11rb::protocol::xtest::fake_input;
    use x11rb::rust_connection::RustConnection;

    const TERMINALS: &[&str] = &[
        "xterm", "uxterm", "gnome-terminal", "konsole", "xfce4-terminal", "alacritty", "kitty", "terminator", "tilix", "urxvt", "rxvt",
        "st-256color", "wezterm", "foot", "mate-terminal", "lxterminal", "terminology", "guake", "yakuake", "ghostty", "qterminal", "sakura", "termite", "hyper", "tabby", "ptyxis", "kgx", "console",
    ];

    fn connect() -> Option<(RustConnection, usize)> { x11rb::connect(None).ok() }
    fn atom(c: &RustConnection, n: &str) -> Option<u32> { c.intern_atom(false, n.as_bytes()).ok()?.reply().ok().map(|r| r.atom) }

    fn active(c: &RustConnection, root: u32) -> Option<u32> {
        let a = atom(c, "_NET_ACTIVE_WINDOW")?;
        let r = c.get_property(false, root, a, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?;
        let w = r.value32()?.next();
        w.filter(|w| *w != 0)
    }

    pub fn focus_id() -> u64 {
        let Some((c, n)) = connect() else { return 0 };
        active(&c, c.setup().roots[n].root).unwrap_or(0) as u64
    }

    fn class_of(c: &RustConnection, w: u32) -> String {
        let r = c.get_property(false, w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256).ok().and_then(|r| r.reply().ok());
        r.map(|r| String::from_utf8_lossy(&r.value).replace('\0', " ").to_lowercase()).unwrap_or_default()
    }

    pub fn focus_is_terminal() -> bool {
        let Some((c, n)) = connect() else { return false };
        let Some(w) = active(&c, c.setup().roots[n].root) else { return false };
        let cls = class_of(&c, w);
        TERMINALS.iter().any(|t| cls.split_whitespace().any(|p| p == *t || p.starts_with(t)))
    }

    fn keycode(c: &RustConnection, sym: u32) -> Option<u8> {
        let s = c.setup();
        let (min, max) = (s.min_keycode, s.max_keycode);
        let m = c.get_keyboard_mapping(min, max - min + 1).ok()?.reply().ok()?;
        let per = m.keysyms_per_keycode as usize;
        m.keysyms.chunks(per).position(|k| k.contains(&sym)).map(|i| min + i as u8)
    }

    pub fn wait_modifiers_released(timeout: Duration) {
        let Some((c, n)) = connect() else { return };
        let root = c.setup().roots[n].root;
        let end = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < end {
            let Some(q) = c.query_pointer(root).ok().and_then(|r| r.reply().ok()) else { return };
            let held = u16::from(q.mask) & (u16::from(KeyButMask::CONTROL) | u16::from(KeyButMask::MOD1) | u16::from(KeyButMask::MOD4) | u16::from(KeyButMask::SHIFT));
            if held == 0 { return; }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn send_paste(terminal: bool) -> Result<(), PasteError> {
        match session() {
            Session::Wayland => wayland_paste(terminal),
            Session::X11 => x11_paste(terminal),
            _ => Err(PasteError::Unsupported),
        }
    }

    fn x11_paste(terminal: bool) -> Result<(), PasteError> {
        let (c, n) = connect().ok_or_else(|| PasteError::Failed("no X connection".into()))?;
        let root = c.setup().roots[n].root;
        let ctrl = keycode(&c, 0xffe3).ok_or_else(|| PasteError::Failed("no Control key".into()))?;
        let shift = keycode(&c, 0xffe1);
        let v = keycode(&c, 0x76).ok_or_else(|| PasteError::Failed("no V key".into()))?;
        let mut seq: Vec<(u8, u8)> = vec![(KEY_PRESS_EVENT, ctrl)];
        if terminal { if let Some(s) = shift { seq.push((KEY_PRESS_EVENT, s)); } }
        seq.extend([(KEY_PRESS_EVENT, v), (KEY_RELEASE_EVENT, v)]);
        if terminal { if let Some(s) = shift { seq.push((KEY_RELEASE_EVENT, s)); } }
        seq.push((KEY_RELEASE_EVENT, ctrl));
        for (t, k) in seq {
            fake_input(&c, t, k, 0, root, 0, 0, 0).map_err(|e| PasteError::Failed(e.to_string()))?;
        }
        c.flush().map_err(|e| PasteError::Failed(e.to_string()))?;
        let _ = c.get_input_focus().map(|r| r.reply());
        Ok(())
    }

    fn wayland_paste(terminal: bool) -> Result<(), PasteError> {
        use std::process::Command;
        let ok = |s: std::io::Result<std::process::ExitStatus>| s.map(|s| s.success()).unwrap_or(false);
        if let Some(w) = find_in_path("wtype") {
            let mut a: Vec<&str> = vec!["-M", "ctrl"];
            if terminal { a.extend(["-M", "shift"]); }
            a.extend(["-k", "v"]);
            if terminal { a.extend(["-m", "shift"]); }
            a.extend(["-m", "ctrl"]);
            if ok(Command::new(w).args(a).status()) { return Ok(()); }
        }
        if let Some(y) = find_in_path("ydotool") {
            // evdev codes: ctrl 29, shift 42, v 47
            let a: Vec<&str> = if terminal {
                vec!["key", "29:1", "42:1", "47:1", "47:0", "42:0", "29:0"]
            } else { vec!["key", "29:1", "47:1", "47:0", "29:0"] };
            if ok(Command::new(y).args(a).status()) { return Ok(()); }
        }
        Err(PasteError::Unsupported)
    }

    pub fn work_area() -> Option<(i32, i32, i32, i32)> {
        let (c, n) = connect()?;
        let root = c.setup().roots[n].root;
        let a = atom(&c, "_NET_WORKAREA")?;
        let r = c.get_property(false, root, a, AtomEnum::CARDINAL, 0, 4).ok()?.reply().ok()?;
        let v: Vec<u32> = r.value32()?.collect();
        (v.len() >= 4).then(|| (v[0] as i32, v[1] as i32, v[2] as i32, v[3] as i32))
    }

    pub fn has_compositor() -> bool {
        let Some((c, n)) = connect() else { return false };
        let Some(a) = atom(&c, &format!("_NET_WM_CM_S{n}")) else { return false };
        c.get_selection_owner(a).ok().and_then(|r| r.reply().ok()).map(|r| r.owner != 0).unwrap_or(false)
    }
}

// ───────────────────────────── Windows ─────────────────────────────
#[cfg(windows)]
mod imp {
    use super::*;
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub fn focus_id() -> u64 { unsafe { GetForegroundWindow() as usize as u64 } }
    pub fn focus_is_terminal() -> bool { false }

    pub fn wait_modifiers_released(timeout: Duration) {
        let end = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < end {
            let held = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(*k as i32) } < 0);
            if !held { return; }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn key(vk: u16, up: bool) -> INPUT {
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } } }
    }

    /// Ctrl+V as four separate events a few milliseconds apart, with scan codes (closest to a physical keyboard).
    pub fn send_paste(_terminal: bool) -> Result<(), PasteError> {
        let v = b'V' as u16;
        let seq = [key(VK_CONTROL, false), key(v, false), key(v, true), key(VK_CONTROL, true)];
        let mut sent = 0;
        for i in &seq {
            sent += unsafe { SendInput(1, i, std::mem::size_of::<INPUT>() as i32) } as usize;
            std::thread::sleep(Duration::from_millis(8));
        }
        if sent == seq.len() { Ok(()) } else { Err(PasteError::Failed(format!("SendInput injected {sent}/4 (elevated window?)"))) }
    }

    pub fn work_area() -> Option<(i32, i32, i32, i32)> {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) };
        (ok != 0).then(|| (r.left, r.top, r.right - r.left, r.bottom - r.top))
    }

    pub fn has_compositor() -> bool { true }

    /// The overlay must never take focus and should stay out of Alt+Tab.
    pub fn make_no_activate(hwnd: isize) {
        unsafe {
            let h = hwnd as *mut core::ffi::c_void;
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize);
        }
    }

    /// Returns false if another instance already holds the mutex.
    pub fn single_instance() -> bool {
        use windows_sys::Win32::System::Threading::CreateMutexW;
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        let name: Vec<u16> = "Local\\DictatorByItndot\0".encode_utf16().collect();
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            let _ = h; // intentionally leaked for the lifetime of the process
            GetLastError() != ERROR_ALREADY_EXISTS
        }
    }
}

// ───────────────────────────── other (macOS dev builds) ─────────────────────────────
#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    use super::*;
    pub fn focus_id() -> u64 { 0 }
    pub fn focus_is_terminal() -> bool { false }
    pub fn wait_modifiers_released(_t: Duration) {}
    pub fn send_paste(_terminal: bool) -> Result<(), PasteError> { Err(PasteError::Unsupported) }
    pub fn work_area() -> Option<(i32, i32, i32, i32)> { None }
    pub fn has_compositor() -> bool { true }
}

pub use imp::*;

#[cfg(not(windows))]
pub fn single_instance() -> bool { true }
#[cfg(not(windows))]
pub fn make_no_activate(_hwnd: isize) {}

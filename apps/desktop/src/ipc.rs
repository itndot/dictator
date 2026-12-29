//! Single instance and `dictator --toggle` (for Wayland, where apps cannot grab global keys: bind a compositor shortcut to this command).
#[cfg(unix)]
mod imp {
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;

    fn path() -> PathBuf {
        dirs::runtime_dir().unwrap_or_else(crate::settings::data_dir).join("dictator.sock")
    }

    /// True if an instance answered (and was sent `msg`).
    pub fn send(msg: &str) -> bool {
        match UnixStream::connect(path()) {
            Ok(mut s) => { let _ = s.write_all(msg.as_bytes()); true }
            Err(_) => false,
        }
    }

    pub fn listen(on_msg: impl Fn(String) + Send + 'static) -> Result<(), String> {
        let p = path();
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::remove_file(&p);
        let l = UnixListener::bind(&p).map_err(|e| e.to_string())?;
        std::thread::Builder::new().name("ipc".into()).spawn(move || {
            for s in l.incoming().flatten() {
                let mut s = s;
                let mut b = String::new();
                let _ = s.take(64).read_to_string(&mut b);
                on_msg(b);
            }
        }).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(not(unix))]
mod imp {
    pub fn send(_msg: &str) -> bool { false }
    pub fn listen(_on_msg: impl Fn(String) + Send + 'static) -> Result<(), String> { Ok(()) }
}

pub use imp::*;

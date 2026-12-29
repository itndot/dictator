//! Clipboard owner thread: save → set text → Ctrl+V → restore. Only text clipboard contents are preserved.
use crate::platform::{self, PasteError, Session};
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

pub enum Job {
    Insert { text: String, terminal: bool, reply: Box<dyn FnOnce(InsertResult) + Send> },
    Copy(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum InsertResult { Inserted, CopiedOnly, Failed }

pub struct ClipWorker(Sender<Job>);

fn open() -> Option<arboard::Clipboard> { arboard::Clipboard::new().ok() }

fn set_text(cb: &mut Option<arboard::Clipboard>, text: &str) -> bool {
    if cb.is_none() { *cb = open(); }
    if let Some(c) = cb.as_mut() {
        if c.set_text(text.to_string()).is_ok() { return true; }
    }
    // GNOME Wayland has no data-control protocol: fall back to wl-copy when installed.
    if platform::session() == Session::Wayland {
        if let Some(w) = platform::find_in_path("wl-copy") {
            use std::io::Write;
            if let Ok(mut ch) = std::process::Command::new(w).stdin(std::process::Stdio::piped()).spawn() {
                if let Some(mut si) = ch.stdin.take() { let _ = si.write_all(text.as_bytes()); }
                let _ = ch.wait();
                return true;
            }
        }
    }
    false
}

impl ClipWorker {
    pub fn new() -> ClipWorker {
        let (tx, rx) = channel::<Job>();
        std::thread::Builder::new().name("clipboard".into()).spawn(move || {
            let mut cb = open();
            while let Ok(job) = rx.recv() {
                match job {
                    Job::Copy(t) => { set_text(&mut cb, &t); }
                    Job::Insert { text, terminal, reply } => {
                        let old = cb.as_mut().and_then(|c| c.get_text().ok());
                        if !set_text(&mut cb, &text) { log::warn!("dictator: could not set the clipboard"); reply(InsertResult::Failed); continue; }
                        let back = cb.as_mut().and_then(|c| c.get_text().ok()).map(|t| t == text);
                        log::info!("dictator: clipboard set, read-back matches: {back:?}");
                        std::thread::sleep(Duration::from_millis(30));
                        platform::wait_modifiers_released(crate::tokens::ms("limits.modifierWaitMs"));
                        match platform::send_paste(terminal) {
                            Ok(()) => {
                                reply(InsertResult::Inserted);
                                std::thread::sleep(crate::tokens::ms("limits.restoreMs"));
                                if let Some(o) = old { set_text(&mut cb, &o); }
                            }
                            Err(PasteError::Unsupported) => reply(InsertResult::CopiedOnly),
                            Err(PasteError::Failed(m)) => { log::warn!("dictator: paste failed: {m}"); reply(InsertResult::Failed) }
                        }
                    }
                }
            }
        }).expect("clipboard thread");
        ClipWorker(tx)
    }
    pub fn send(&self, j: Job) { let _ = self.0.send(j); }
}

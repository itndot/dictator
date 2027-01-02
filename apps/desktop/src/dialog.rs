//! "Choose a file" dialog. rfd: Win32 dialog on Windows; on Linux the XDG FileChooser portal (no GTK). If the session has no
//! portal, `kdialog` or `zenity` are used when installed. Blocking: call it from a helper thread (on macOS, dev builds, from the main one).
use std::path::PathBuf;

/// Extensions offered in the dialog (anything ffmpeg or symphonia reads; others can be given to `--transcribe`).
pub const EXTENSIONS: &[&str] = &[
    "wav", "mp3", "flac", "ogg", "oga", "opus", "m4a", "aac", "mp4", "m4v", "mov", "mkv", "mka",
    "webm", "avi", "wma", "wmv", "aiff", "aif", "caf", "amr", "3gp", "ts", "mts", "mpg", "mpeg",
    "flv", "ac3",
];

pub fn pick(title: &str) -> Result<Option<PathBuf>, String> {
    #[cfg(target_os = "linux")]
    if !portal_available() {
        return pick_external(title);
    }
    Ok(rfd::FileDialog::new()
        .set_title(title)
        .add_filter("Audio / video", EXTENSIONS)
        .pick_file())
}

#[cfg(target_os = "linux")]
fn portal_available() -> bool {
    use zbus::blocking::{Connection, Proxy};
    let Ok(c) = Connection::session() else {
        return false;
    };
    let Ok(p) = Proxy::new(
        &c,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    ) else {
        return false;
    };
    p.call::<_, _, bool>("NameHasOwner", &("org.freedesktop.portal.Desktop",))
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn pick_external(title: &str) -> Result<Option<PathBuf>, String> {
    use std::process::Command;
    let (exe, args): (PathBuf, Vec<String>) = if let Some(k) = crate::decode::find_tool("kdialog") {
        (
            k,
            vec![
                "--title".into(),
                title.into(),
                "--getopenfilename".into(),
                ".".into(),
            ],
        )
    } else if let Some(z) = crate::decode::find_tool("zenity") {
        (
            z,
            vec!["--file-selection".into(), format!("--title={title}")],
        )
    } else {
        return Err("no file dialog available (no XDG portal, kdialog or zenity)".into());
    };
    let out = Command::new(exe)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(if out.status.success() && !s.is_empty() {
        Some(PathBuf::from(s))
    } else {
        None
    })
}

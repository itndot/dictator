//! Launch at login: HKCU Run key on Windows, an XDG autostart entry on Linux.
#[cfg(windows)]
pub fn set(on: bool) -> Result<(), String> {
    use winreg::{enums::*, RegKey};
    let run = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Software\\Microsoft\\Windows\\CurrentVersion\\Run", KEY_SET_VALUE).map_err(|e| e.to_string())?;
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        run.set_value("Dictator", &format!("\"{}\"", exe.display())).map_err(|e| e.to_string())
    } else {
        let _ = run.delete_value("Dictator");
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn set(on: bool) -> Result<(), String> {
    let dir = dirs::config_dir().ok_or("no config dir")?.join("autostart");
    let file = dir.join("dictator.desktop");
    if !on {
        let _ = std::fs::remove_file(file);
        return Ok(());
    }
    let exe = std::env::var("APPIMAGE").ok().or_else(|| std::env::current_exe().ok().map(|p| p.display().to_string())).ok_or("no exe")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let body = format!("[Desktop Entry]\nType=Application\nName=Dictator\nComment=Local push-to-talk dictation\nExec=\"{exe}\"\nIcon=dictator\nTerminal=false\nX-GNOME-Autostart-enabled=true\n");
    std::fs::write(file, body).map_err(|e| e.to_string())
}

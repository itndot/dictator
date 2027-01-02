//! How this copy of Dictator was installed, and how a verified update file is put in place.
//! Windows (NSIS installer): run the new installer silently; it closes this instance, installs over it and starts the app again.
//! Linux AppImage: replace the file in place (rename in the same folder). Linux deb: no root here, the verified .deb is saved in
//! Downloads and opened with the system installer. Anything else (portable zip, a hand-built binary): a link to the release page.
use crate::update::Asset;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    WindowsInstalled,
    WindowsPortable,
    AppImage(PathBuf),
    Deb,
    Other,
}

/// Key of the manifest's `assets` for this kind of installation.
pub fn asset_key(kind: &Kind) -> Option<String> {
    let arch = std::env::consts::ARCH;
    match kind {
        Kind::WindowsInstalled if arch == "x86_64" => Some("windows-x64-setup".into()),
        Kind::AppImage(_) if arch == "x86_64" || arch == "aarch64" => {
            Some(format!("linux-{arch}-appimage"))
        }
        Kind::Deb if arch == "x86_64" || arch == "aarch64" => Some(format!("linux-{arch}-deb")),
        _ => None,
    }
}

pub fn detect() -> Kind {
    #[cfg(windows)]
    {
        if windows_installed() {
            Kind::WindowsInstalled
        } else {
            Kind::WindowsPortable
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(p) = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .filter(|p| p.is_file())
        {
            return Kind::AppImage(p);
        }
        if is_deb_install() {
            return Kind::Deb;
        }
        Kind::Other
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Kind::Other
    }
}

#[cfg(windows)]
fn windows_installed() -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Ok(k) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Dictator")
    else {
        return false;
    };
    let Ok(icon) = k.get_value::<String, _>("DisplayIcon") else {
        return false;
    };
    icon.trim_matches('"')
        .eq_ignore_ascii_case(&exe.to_string_lossy())
}

#[cfg(target_os = "linux")]
fn is_deb_install() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if !exe.starts_with("/usr/") {
        return false;
    }
    match std::process::Command::new("dpkg")
        .arg("-S")
        .arg(&exe)
        .output()
    {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).starts_with("dictator:"),
        _ => false,
    }
}

pub fn updates_dir() -> PathBuf {
    crate::settings::data_dir().join("updates")
}

/// Leftovers of earlier updates (older than a day) are removed at start.
pub fn cleanup_old() {
    let Ok(rd) = std::fs::read_dir(updates_dir()) else {
        return;
    };
    for e in rd.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map_or(false, |d| d.as_secs() > 86_400);
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

fn file_name_of(a: &Asset) -> String {
    a.url
        .rsplit('/')
        .next()
        .unwrap_or("dictator-update")
        .to_string()
}

/// Where the verified file is downloaded to.
pub fn destination(kind: &Kind, a: &Asset) -> PathBuf {
    let name = file_name_of(a);
    match kind {
        Kind::AppImage(p) => p.with_file_name(format!(
            ".{}.update",
            p.file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Dictator.AppImage".into())
        )),
        Kind::Deb => dirs::download_dir().unwrap_or_else(updates_dir).join(name),
        _ => updates_dir().join(name),
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The installer was started; quit now so that it can replace the files.
    QuitNow,
    /// The AppImage has been replaced; restart to run the new version.
    RestartReady,
    /// The .deb is in Downloads.
    DebReady(PathBuf),
}

/// `file` has already been downloaded and verified.
pub fn apply(kind: &Kind, file: &Path) -> Result<Outcome, String> {
    match kind {
        Kind::WindowsInstalled => {
            spawn_installer(file)?;
            Ok(Outcome::QuitNow)
        }
        Kind::AppImage(target) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| e.to_string())?;
            }
            std::fs::rename(file, target).map_err(|e| e.to_string())?;
            Ok(Outcome::RestartReady)
        }
        Kind::Deb => Ok(Outcome::DebReady(file.to_path_buf())),
        _ => Err("this installation cannot be updated automatically".into()),
    }
}

fn spawn_installer(file: &Path) -> Result<(), String> {
    let mut c = std::process::Command::new(file);
    c.args(["/S", "/UPDATE"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0000_0008 | 0x0000_0200); // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        // Update the copy that is running, wherever the user installed it. NSIS wants `/D=` last and unquoted, even with spaces.
        if let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        {
            c.raw_arg(format!("/D={}", dir.display()));
        }
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Starts the replaced AppImage after this instance has quit (a second instance would refuse to run beside it).
pub fn restart_appimage(path: &Path) {
    let _ = std::process::Command::new("sh")
        .args(["-c", "sleep 1; exec \"$1\"", "sh"])
        .arg(path)
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(url: &str) -> Asset {
        Asset {
            url: url.into(),
            size: 1,
            sha256: String::new(),
            ed_signature: String::new(),
        }
    }

    #[test]
    fn appimage_is_replaced_in_place() {
        let d = std::env::temp_dir().join(format!("dictator-inst-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let target = d.join("Dictator.AppImage");
        std::fs::write(&target, b"old").unwrap();
        let kind = Kind::AppImage(target.clone());
        let tmp = destination(&kind, &asset("https://github.com/itndot/dictator/releases/download/v1/Dictator-1-x86_64.AppImage"));
        assert_eq!(
            tmp.parent(),
            target.parent(),
            "same folder, so the rename is atomic"
        );
        std::fs::write(&tmp, b"new").unwrap();
        assert_eq!(apply(&kind, &tmp).unwrap(), Outcome::RestartReady);
        assert_eq!(std::fs::read(&target).unwrap(), b"new");
        assert!(!tmp.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
                0o755
            );
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn deb_stays_a_file_for_the_system_installer() {
        let a =
            asset("https://github.com/itndot/dictator/releases/download/v1/dictator_1_amd64.deb");
        let dest = destination(&Kind::Deb, &a);
        assert_eq!(dest.file_name().unwrap(), "dictator_1_amd64.deb");
        assert_eq!(
            apply(&Kind::Deb, &dest).unwrap(),
            Outcome::DebReady(dest.clone())
        );
        assert!(apply(&Kind::Other, &dest).is_err());
        assert!(apply(&Kind::WindowsPortable, &dest).is_err());
    }

    #[test]
    fn asset_keys() {
        assert_eq!(asset_key(&Kind::Other), None);
        assert_eq!(asset_key(&Kind::WindowsPortable), None);
        if std::env::consts::ARCH == "x86_64" {
            assert_eq!(asset_key(&Kind::Deb).as_deref(), Some("linux-x86_64-deb"));
            assert_eq!(
                asset_key(&Kind::AppImage("/x".into())).as_deref(),
                Some("linux-x86_64-appimage")
            );
            assert_eq!(
                asset_key(&Kind::WindowsInstalled).as_deref(),
                Some("windows-x64-setup")
            );
        }
    }
}

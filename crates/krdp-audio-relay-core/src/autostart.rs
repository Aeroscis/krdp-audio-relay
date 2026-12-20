//! Per-user autostart helpers for the GUI processes.
//!
//! On Linux this manages XDG autostart `.desktop` entries under
//! `$XDG_CONFIG_HOME/autostart` (falling back to `~/.config/autostart`); a user
//! entry with `Hidden=true` overrides a system-wide `/etc/xdg/autostart`
//! entry installed by the `.deb` package.
//!
//! On Windows it manages a value under
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//!
//! `is_enabled` and `set_enabled` are best-effort: failures are returned as
//! human-readable strings so the GUI can show them.

/// Whether the autostart entry `id` is currently enabled.
///
/// On Linux `id` is the `.desktop` filename (for example
/// `krdp-audio-relay-recv-gui.desktop`). On Windows `id` is the registry value
/// name (for example `KrdpAudioRelayReceiver`).
pub fn is_enabled(id: &str) -> bool {
    platform::is_enabled(id)
}

/// Enable or disable the autostart entry `id` for the current executable.
///
/// `display_name` is used for the desktop entry's `Name` on Linux.
pub fn set_enabled(id: &str, display_name: &str, enable: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current executable: {e}"))?;
    platform::set_enabled(id, display_name, &exe, enable)
}

#[cfg(target_os = "linux")]
mod platform {
    use std::path::{Path, PathBuf};

    fn autostart_dir() -> PathBuf {
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(dir).join("autostart");
        }
        let home = std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        home.join(".config").join("autostart")
    }

    fn desktop_text_hidden(text: &str) -> bool {
        text.lines().any(|line| {
            let line = line.trim();
            line.eq_ignore_ascii_case("Hidden=true")
                || line.eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false")
        })
    }

    pub fn is_enabled(id: &str) -> bool {
        let user = autostart_dir().join(id);
        if let Ok(text) = std::fs::read_to_string(&user) {
            return !desktop_text_hidden(&text);
        }
        Path::new("/etc/xdg/autostart").join(id).exists()
            || Path::new("/usr/share/applications").join(id).exists()
    }

    fn quote_exec(path: &str) -> String {
        let needs_quotes = path
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '\\' | '$' | '`' | ';'));
        if needs_quotes {
            let escaped = path.replace('\\', "\\\\").replace('"', "\\\"");
            format!("\"{escaped}\"")
        } else {
            path.to_string()
        }
    }

    pub fn set_enabled(
        id: &str,
        display_name: &str,
        exe: &Path,
        enable: bool,
    ) -> Result<(), String> {
        let dir = autostart_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(id);
        let content = if enable {
            let exec = quote_exec(&exe.to_string_lossy());
            format!(
                "[Desktop Entry]\n\
                 Type=Application\n\
                 Name={display_name}\n\
                 Comment={display_name}\n\
                 Exec={exec}\n\
                 Terminal=false\n\
                 X-GNOME-Autostart-enabled=true\n\
                 NoDisplay=false\n"
            )
        } else {
            // Hidden=true disables both an existing user entry and a
            // system-wide /etc/xdg/autostart entry of the same name.
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=disabled\n\
             Hidden=true\n\
             X-GNOME-Autostart-enabled=false\n"
                .to_string()
        };
        std::fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::path::Path;
    use std::process::Command;

    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    pub fn is_enabled(id: &str) -> bool {
        Command::new("reg")
            .args(["query", RUN_KEY, "/v", id])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn set_enabled(
        id: &str,
        _display_name: &str,
        exe: &Path,
        enable: bool,
    ) -> Result<(), String> {
        let output = if enable {
            let value = format!("\"{}\"", exe.display());
            Command::new("reg")
                .args([
                    "add", RUN_KEY, "/v", id, "/t", "REG_SZ", "/d", &value, "/f",
                ])
                .output()
        } else {
            Command::new("reg")
                .args(["delete", RUN_KEY, "/v", id, "/f"])
                .output()
        }
        .map_err(|e| format!("reg.exe: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        if !enable && !is_enabled(id) {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod platform {
    use std::path::Path;

    pub fn is_enabled(_id: &str) -> bool {
        false
    }

    pub fn set_enabled(
        _id: &str,
        _display_name: &str,
        _exe: &Path,
        _enable: bool,
    ) -> Result<(), String> {
        Err("autostart is only supported on Linux and Windows".to_string())
    }
}


#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn linux_autostart_toggle_writes_desktop_entry() {
        let tmp = std::env::temp_dir().join(format!(
            "krdp-autostart-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let old = std::env::var_os("XDG_CONFIG_HOME");
        std::env::set_var("XDG_CONFIG_HOME", &tmp);
        let id = "krdp-audio-relay-test-autostart.desktop";
        assert!(!is_enabled(id));
        set_enabled(id, "KRdp Audio Relay Test", true).unwrap();
        assert!(is_enabled(id));
        let text = std::fs::read_to_string(tmp.join("autostart").join(id)).unwrap();
        assert!(text.contains("X-GNOME-Autostart-enabled=true"));
        set_enabled(id, "KRdp Audio Relay Test", false).unwrap();
        assert!(!is_enabled(id));
        let text = std::fs::read_to_string(tmp.join("autostart").join(id)).unwrap();
        assert!(text.contains("Hidden=true"));
        match old {
            Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
            None => std::env::remove_var("XDG_CONFIG_HOME"),
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

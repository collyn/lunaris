//! The Ubuntu dock (dash-to-dock) hides itself while an application's window
//! is streamed from a GNOME session, and is as it was again after.
//!
//! A dock kept on screen takes its side of the screen from every window
//! (its work area): a window there can never be as wide as the viewer's
//! window, so the picture is scaled (blurred) or framed in black. Not kept
//! on screen (it shows when the pointer reaches its edge), a window can
//! take the viewer's size exactly.
//!
//! The user's own value is kept in a file while the dock is hidden, so an
//! agent that stopped before putting it back puts it back when it starts.

#[cfg(target_os = "linux")]
mod imp {
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::Mutex;

    const KEY: &str = "/org/gnome/shell/extensions/dash-to-dock/dock-fixed";

    /// Window streams now; the dock is hidden while there is one.
    static STREAMS: Mutex<usize> = Mutex::new(0);

    /// Holds the dock hidden while it lives.
    pub struct DockHidden(());

    impl Drop for DockHidden {
        fn drop(&mut self) {
            let mut streams = STREAMS.lock().unwrap();
            *streams = streams.saturating_sub(1);
            if *streams == 0 {
                restore();
            }
        }
    }

    /// While the returned value lives (a viewer of `screen`), the dock is
    /// hidden when `screen` is an application's window in a GNOME session.
    pub fn hidden_for(screen: &str) -> Option<DockHidden> {
        if !screen.starts_with("window:") || !gnome() {
            return None;
        }
        let mut streams = STREAMS.lock().unwrap();
        if *streams == 0 {
            hide();
        }
        *streams += 1;
        Some(DockHidden(()))
    }

    /// When the agent starts: a dock left hidden (the agent stopped while
    /// a window was streamed) is put back.
    pub fn restore_left_hidden() {
        if *STREAMS.lock().unwrap() == 0 && gnome() && saved_file().is_some_and(|f| f.exists()) {
            restore();
        }
    }

    fn gnome() -> bool {
        std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .split(':')
            .any(|d| d.eq_ignore_ascii_case("GNOME"))
    }

    fn saved_file() -> Option<PathBuf> {
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
        Some(state.join("lunaris/dock-fixed"))
    }

    fn dconf(args: &[&str]) -> Option<String> {
        let out = Command::new("dconf").args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// Whether the dock is kept on screen now (the user's value, else the
    /// session's default).
    fn kept_on_screen() -> bool {
        let out = Command::new("gsettings").args(["get", "org.gnome.shell.extensions.dash-to-dock", "dock-fixed"]).output();
        matches!(out, Ok(o) if o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "true")
    }

    fn hide() {
        let Some(file) = saved_file() else { return };
        if file.exists() {
            // Hidden already (left by an agent that stopped): what is saved
            // is the user's.
        } else {
            if !kept_on_screen() {
                return;
            }
            // The user's own value ("" when it is the default).
            let Some(own) = dconf(&["read", KEY]) else { return };
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if std::fs::write(&file, &own).is_err() {
                log::warn!("GNOME dock: its setting could not be saved; it stays as it is");
                return;
            }
        }
        if dconf(&["write", KEY, "false"]).is_some() {
            log::info!("GNOME dock hidden while an application's window is streamed");
        }
    }

    fn restore() {
        let Some(file) = saved_file() else { return };
        let Ok(own) = std::fs::read_to_string(&file) else { return };
        let own = own.trim();
        let done = if own.is_empty() { dconf(&["reset", KEY]) } else { dconf(&["write", KEY, own]) };
        if done.is_some() {
            let _ = std::fs::remove_file(&file);
            log::info!("GNOME dock as it was again");
        } else {
            log::warn!("GNOME dock: could not put its setting back (kept in {})", file.display());
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    pub struct DockHidden(());
    pub fn hidden_for(_screen: &str) -> Option<DockHidden> {
        None
    }
    pub fn restore_left_hidden() {}
}

pub use imp::{hidden_for, restore_left_hidden, DockHidden};

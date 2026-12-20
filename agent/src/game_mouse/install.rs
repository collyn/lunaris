//! Installing the game mouse's driver (usbip-win2) when the server asks
//! (`SettingsRequest::InstallGameMouse`), from the setup the Windows
//! installer put beside the agent (scripts/packaging/agent-installer.nsi,
//! `drivers\usbip-win2-setup.exe`): no download, the release CI pinned.
//!
//! Allowed while the server may update this agent (`allow_server_update`:
//! installing software is what an update does; `lunaris-agent set
//! server-update deny` turns both off). The agent runs as SYSTEM, so the
//! setup runs silently with the rights it needs.

use std::path::{Path, PathBuf};

/// Where the installer puts usbip-win2's setup, beside the agent.
pub const SETUP_DIR: &str = "drivers";
pub const SETUP_FILE: &str = "usbip-win2-setup.exe";
/// The SHA-256 of that setup: usbip-win2 0.9.8.1 x64, the release CI
/// bundles (.github/workflows/release.yml checks the same hash; change both).
pub const SETUP_SHA256: &str = "38cad6d4432b52d5bb9409d9ad03b72fdffc4ada4cd3a48fbeca1a2752a8518a";

/// The setup beside the agent `exe`, when it is there.
pub fn bundled_setup_beside(exe: &Path) -> Option<PathBuf> {
    let setup = exe.parent()?.join(SETUP_DIR).join(SETUP_FILE);
    setup.is_file().then_some(setup)
}

/// The setup beside this agent, when it is there.
pub fn bundled_setup() -> Option<PathBuf> {
    bundled_setup_beside(&std::env::current_exe().ok()?)
}

/// The server's administrators may install it here (the setup is there and
/// the server may update this agent).
pub fn offered() -> bool {
    bundled_setup().is_some() && server_may_install()
}

fn server_may_install() -> bool {
    crate::pairing::load_config(crate::pairing::config_path()).map(|c| c.allow_server_update).unwrap_or(false)
}

/// Whether `data` is the pinned setup.
pub fn is_pinned_setup(data: &[u8]) -> bool {
    let digest = updater::verify::sha256(data);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    hex == SETUP_SHA256
}

/// Why it is not done now, before anything runs: `installed` (usbip-win2
/// is there), `setup` (the bundled setup, if any), `allowed`.
pub fn check(installed: bool, setup: Option<&Path>, allowed: bool) -> Result<Option<PathBuf>, (&'static str, String)> {
    if installed {
        // Nothing to do: the answer is that it is there.
        return Ok(None);
    }
    if !allowed {
        return Err((
            common::SETTINGS_NOT_ALLOWED,
            "This computer does not let the server install software (lunaris-agent set server-update allow there).".into(),
        ));
    }
    match setup {
        Some(setup) => Ok(Some(setup.to_path_buf())),
        None => Err((
            common::SETTINGS_FAILED,
            "This computer's Lunaris has no game mouse driver to install: update it with the Windows installer.".into(),
        )),
    }
}

/// Installs usbip-win2, once at a time; `Ok` when it is installed (also
/// when it was already). The servers are then told the game mouse is ready.
#[cfg(target_os = "windows")]
pub fn install(requester: &str) -> Result<(), (&'static str, String)> {
    use std::os::windows::process::CommandExt;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    static RUNNING: Mutex<()> = Mutex::new(());
    let _one = RUNNING.lock().unwrap_or_else(|e| e.into_inner());

    let installed = super::attach::usbip_exe().is_some();
    let Some(setup) = check(installed, bundled_setup().as_deref(), server_may_install())? else {
        return Ok(());
    };
    let data = std::fs::read(&setup).map_err(|e| (common::SETTINGS_FAILED, format!("{}: {e}", setup.display())))?;
    if !is_pinned_setup(&data) {
        log::warn!("Game mouse: {} is not the setup this agent was built with: not run", setup.display());
        return Err((common::SETTINGS_FAILED, "The game mouse driver's setup on that computer is not the one expected: reinstall Lunaris there.".into()));
    }
    drop(data);
    log::info!("Game mouse: installing usbip-win2 from {} (asked for by {requester})", setup.display());
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = std::process::Command::new(&setup)
        // It asks for a restart; the mouse plugs in without one.
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/NOCANCEL", "/SP-"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| (common::SETTINGS_FAILED, format!("usbip-win2 setup: {e}")))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < Duration::from_secs(300) => std::thread::sleep(Duration::from_millis(500)),
            Ok(None) => {
                let _ = child.kill();
                return Err((common::SETTINGS_FAILED, "usbip-win2's setup did not finish in 5 minutes".into()));
            }
            Err(e) => return Err((common::SETTINGS_FAILED, format!("usbip-win2 setup: {e}"))),
        }
    };
    if super::attach::usbip_exe().is_none() {
        log::warn!("Game mouse: usbip-win2's setup ended ({status}) without installing it");
        return Err((common::SETTINGS_FAILED, format!("usbip-win2's setup ended ({status}) without installing it")));
    }
    log::info!("Game mouse: usbip-win2 installed ({status}, {} s)", started.elapsed().as_secs());
    // The servers learn the game mouse is ready; a viewer waiting with it on
    // gets it plugged in now.
    crate::connector::sources::note_sources_changed();
    super::replug();
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn install(_requester: &str) -> Result<(), (&'static str, String)> {
    Err((common::SETTINGS_INVALID, "The game mouse is for Windows computers.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_checked_before_the_setup_runs() {
        let setup = Path::new("C:/Program Files/Lunaris Agent/drivers/usbip-win2-setup.exe");
        // Installed already: done, whatever else.
        assert_eq!(check(true, None, false), Ok(None));
        // Not allowed: refused, even with the setup there.
        assert_eq!(check(false, Some(setup), false).unwrap_err().0, common::SETTINGS_NOT_ALLOWED);
        // No setup beside the agent (an older installer).
        assert_eq!(check(false, None, true).unwrap_err().0, common::SETTINGS_FAILED);
        assert_eq!(check(false, Some(setup), true), Ok(Some(setup.to_path_buf())));
    }

    #[test]
    fn only_the_pinned_setup_runs() {
        assert!(!is_pinned_setup(b"not usbip-win2"));
        assert_eq!(SETUP_SHA256.len(), 64);
    }

    #[test]
    fn the_setup_is_looked_for_beside_the_agent() {
        let dir = std::env::temp_dir().join(format!("lunaris-gm-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(SETUP_DIR)).unwrap();
        let exe = dir.join("lunaris-agent.exe");
        assert_eq!(bundled_setup_beside(&exe), None);
        std::fs::write(dir.join(SETUP_DIR).join(SETUP_FILE), b"x").unwrap();
        assert_eq!(bundled_setup_beside(&exe), Some(dir.join(SETUP_DIR).join(SETUP_FILE)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

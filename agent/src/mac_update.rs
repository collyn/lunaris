//! macOS: the agent installs a release of Lunaris.app by itself (an update
//! asked for from the web, remote_update.rs, or from the menu bar's window,
//! `lunaris-agent update`, self_update.rs).
//!
//! The app was dragged into Applications by the person who uses this Mac
//! and is theirs, as the agent runs as them (a LaunchAgent): it can replace
//! it. Finder cannot while the agent runs ("Lunaris is in use"): the agent
//! is kept running by launchd, so an update by hand needed it stopped first
//! (2026-12-22). Here the release's zip, checked against the signed list of
//! the release (remote_update::fetch_verified), is unpacked beside the app,
//! its signature checked, the two bundles swapped (a rename each: what runs
//! keeps its open files), and the agent and its menu bar helper restarted by
//! launchd from the new bundle. Anything wrong before the swap: the app is
//! left as it was.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::path::{Path, PathBuf};

/// The app's name: only a bundle of this name is replaced.
pub const APP_NAME: &str = "Lunaris.app";

/// The release file that updates this Mac's app.
pub fn release_zip(version: &str) -> String {
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" };
    format!("Lunaris-{version}-macos-{arch}.zip")
}

/// The Lunaris.app bundle that holds `exe` (`<app>/Contents/MacOS/<exe>`).
pub fn app_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && app.file_name()? == APP_NAME).then(|| app.to_path_buf())
}

/// This agent's app, when it runs from one.
pub fn own_app() -> Option<PathBuf> {
    app_of(&std::env::current_exe().ok()?)
}

/// Whether this user can replace `app` (a rename in the folder it is in).
#[cfg(unix)]
pub fn replaceable(app: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Some(dir) = app.parent() else { return false };
    let Ok(dir) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else { return false };
    let Ok(own) = std::ffi::CString::new(app.as_os_str().as_bytes()) else { return false };
    // SAFETY: access(2) on nul-terminated paths.
    unsafe { libc::access(dir.as_ptr(), libc::W_OK) == 0 && libc::access(own.as_ptr(), libc::W_OK) == 0 }
}

#[cfg(not(unix))]
pub fn replaceable(_app: &Path) -> bool {
    false
}

/// Where the new bundle is unpacked, and where the old one goes while they
/// are swapped: beside the app (the same volume, so a rename).
fn staging_of(app: &Path) -> (PathBuf, PathBuf) {
    let dir = app.parent().unwrap_or(Path::new("/Applications"));
    (dir.join(".Lunaris.app.update"), dir.join(".Lunaris.app.old"))
}

/// Puts the unpacked `new` bundle in place of `app`: `app` goes to `old`,
/// `new` to `app`, and `old` is removed. Put back when the second rename fails.
pub fn swap(app: &Path, new: &Path, old: &Path) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(old);
    std::fs::rename(app, old).map_err(|e| format!("{} could not be moved aside ({e})", app.display()))?;
    if let Err(e) = std::fs::rename(new, app) {
        let _ = std::fs::rename(old, app);
        return Err(format!("the new {APP_NAME} could not be put in place ({e})"));
    }
    let _ = std::fs::remove_dir_all(old);
    Ok(())
}

/// Unpacks the checked release `zip` and puts its Lunaris.app in place of
/// `app`.
#[cfg(target_os = "macos")]
pub fn install(zip: &Path, app: &Path) -> Result<(), String> {
    let (staging, old) = staging_of(app);
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
    let result = (|| {
        run("/usr/bin/ditto", &["-x".as_ref(), "-k".as_ref(), zip.as_os_str(), staging.as_os_str()])?;
        let new = staging.join(APP_NAME);
        if !new.join("Contents/MacOS/lunaris-agent").is_file() {
            return Err(format!("the release's zip holds no {APP_NAME} with an agent"));
        }
        // Whole and as signed (the release is signed with the project's
        // certificate, which keeps the permissions macOS gave the app).
        run("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), new.as_os_str()])?;
        swap(app, &new, &old)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

#[cfg(target_os = "macos")]
fn run(program: &str, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let out = std::process::Command::new(program).args(args).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let said = String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect::<String>();
        Err(format!("{program} failed ({}): {said}", out.status))
    }
}

/// launchd's jobs of the agent and its menu bar helper (pairing.rs writes them).
pub const AGENT_JOB: &str = "com.lunaris.agent";
pub const HELPER_JOB: &str = "com.lunaris.approval-helper";

/// Restarts launchd's job `label` of this user from its program (now the
/// new bundle's): `launchctl kickstart -k`. Ends this program when it is
/// that job.
#[cfg(target_os = "macos")]
pub fn kickstart(label: &str) -> Result<(), String> {
    let uid = unsafe { libc::getuid() };
    let target = format!("gui/{uid}/{label}");
    run("/bin/launchctl", &["kickstart".as_ref(), "-k".as_ref(), target.as_ref()])
}

/// After an update asked for from the server: the menu bar helper, then
/// this agent (which ends here) are started again from the new app.
#[cfg(target_os = "macos")]
pub fn restart_from_new_app() {
    if let Err(e) = kickstart(HELPER_JOB) {
        tracing::warn!("The menu bar helper was not restarted after the update: {}", e);
    }
    if let Err(e) = kickstart(AGENT_JOB) {
        tracing::warn!("The agent was not restarted after the update ({}): the new version runs at the next login", e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_file_names_this_mac_s_processor() {
        let name = release_zip("0.11.2");
        assert!(name == "Lunaris-0.11.2-macos-arm64.zip" || name == "Lunaris-0.11.2-macos-x86_64.zip", "{name}");
    }

    #[test]
    fn only_lunaris_app_is_taken_for_the_app() {
        assert_eq!(app_of(Path::new("/Applications/Lunaris.app/Contents/MacOS/lunaris-agent")), Some(PathBuf::from("/Applications/Lunaris.app")));
        assert_eq!(
            app_of(Path::new("/Users/a/Applications/Lunaris.app/Contents/MacOS/lunaris-agent")),
            Some(PathBuf::from("/Users/a/Applications/Lunaris.app"))
        );
        assert_eq!(app_of(Path::new("/Applications/LunarisDev.app/Contents/MacOS/lunaris-agent")), None);
        assert_eq!(app_of(Path::new("/Users/a/lunaris/target/release/lunaris-agent")), None);
        assert_eq!(app_of(Path::new("lunaris-agent")), None);
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lunaris-mac-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_new_bundle_takes_the_old_one_s_place() {
        let dir = temp("swap");
        let app = dir.join(APP_NAME);
        let (new, old) = staging_of(&app);
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(app.join("Contents/v"), "old").unwrap();
        std::fs::create_dir_all(new.join("Contents")).unwrap();
        std::fs::write(new.join("Contents/v"), "new").unwrap();
        swap(&app, &new, &old).unwrap();
        assert_eq!(std::fs::read_to_string(app.join("Contents/v")).unwrap(), "new");
        assert!(!old.exists() && !new.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_swap_leaves_the_app_as_it_was() {
        let dir = temp("put-back");
        let app = dir.join(APP_NAME);
        let (new, old) = staging_of(&app);
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(app.join("Contents/v"), "old").unwrap();
        // Nothing unpacked: the second rename fails.
        assert!(swap(&app, &new, &old).is_err());
        assert_eq!(std::fs::read_to_string(app.join("Contents/v")).unwrap(), "old");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_bundle_in_a_folder_of_one_s_own_can_be_replaced() {
        let dir = temp("own");
        let app = dir.join(APP_NAME);
        std::fs::create_dir_all(&app).unwrap();
        assert!(replaceable(&app));
        assert!(!replaceable(&dir.join("missing").join(APP_NAME)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! `lunaris-agent update`: the person at this computer updates its agent
//! (the tray's window shows when there is a newer release, and a button).
//!
//! `update --check` asks GitHub which release of the project is the latest
//! and says whether it is newer than this agent and how it would be
//! installed here. `update` installs it: the file of that release is
//! downloaded from the project's releases and checked as an update asked
//! for from the server is (remote_update.rs: the Ed25519 signature of the
//! release's checksum list with the key built into this program, the
//! version the list is for, the file's SHA-256); only a file that passes is
//! handed to the system's own installer:
//!
//! * the .deb package: `apt-get install` of the checked file, as root
//!   (through `pkexec`, which asks for the password on the desktop, when
//!   this is not root);
//! * the Windows installer: run silently by a scheduled task as SYSTEM
//!   (from an elevated prompt; the tray asks for one);
//! * the macOS app: Lunaris.app replaced by the release's (mac_update.rs),
//!   then the agent started again by launchd (the tray starts itself again).
//!
//! Installed another way (an AppImage, another package manager, a build),
//! the agent says so and names the releases page: nothing is installed by it.

use std::path::Path;

use crate::remote_update::{fetch_verified, Https};

/// How this agent would install a release by itself: "deb", "windows",
/// "macos", or "page" (it cannot: the releases page is where to get it).
pub fn how() -> &'static str {
    how_for(&crate::build_info::current_install(), cfg!(target_arch = "x86_64"))
}

fn how_for(install: &str, x86_64: bool) -> &'static str {
    match install {
        common::INSTALL_DEB if x86_64 => "deb",
        common::INSTALL_WINDOWS => "windows",
        common::INSTALL_MACOS => "macos",
        _ => "page",
    }
}

/// The .deb of release `version` for this agent, when it was installed from
/// one (update_helper.rs).
pub fn deb_file(version: &str) -> Option<String> {
    (how() == "deb").then(|| file_for("deb", version)).flatten()
}

/// The release file that updates an agent installed as `how`.
fn file_for(how: &str, version: &str) -> Option<String> {
    match how {
        "deb" => Some(format!("lunaris-agent_{version}_amd64.deb")),
        "windows" => Some(crate::remote_update::WINDOWS_INSTALLER.to_string()),
        "macos" => Some(crate::mac_update::release_zip(version)),
        _ => None,
    }
}

/// What `update --check` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub current: String,
    pub latest: String,
    pub newer: bool,
    pub how: &'static str,
    pub page_url: String,
}

impl Check {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "current": self.current,
            "latest": self.latest,
            "newer": self.newer,
            "how": self.how,
            "page": self.page_url,
        })
    }
}

/// This agent's version: its own, or in a development build the one
/// LUNARIS_UPDATE_FROM_VERSION names (to try an update without an old build).
pub(crate) fn current_version() -> String {
    if cfg!(debug_assertions) {
        if let Some(v) = std::env::var("LUNARIS_UPDATE_FROM_VERSION").ok().filter(|v| updater::version::parse(v).is_some()) {
            return v;
        }
    }
    env!("CARGO_PKG_VERSION").to_string()
}

fn judged(current: &str, release: &updater::release::Release, how: &'static str) -> Check {
    Check {
        current: current.to_string(),
        latest: release.version.clone(),
        newer: updater::version::is_newer(current, &release.version),
        how,
        page_url: release.page_url.clone(),
    }
}

/// Asks GitHub for the latest release. Blocking.
pub fn check() -> Result<Check, String> {
    let https = Https::new()?;
    let release = updater::release::parse_latest(&https.latest()?)?;
    Ok(judged(&current_version(), &release, how()))
}

/// Installs the latest release when it is newer; answers its version.
/// Blocking (a download, then the system's installer).
pub fn install(config_path: &str) -> Result<String, String> {
    let found = check()?;
    if !found.newer {
        return Err(format!("this agent ({}) is the latest release: nothing to install", found.current));
    }
    let Some(file) = file_for(found.how, &found.latest) else {
        return Err(format!(
            "this agent cannot update itself (how it was installed, or the system it runs on): get {} from {}",
            found.latest, found.page_url
        ));
    };
    // Not root, and the package's update service is there: it installs,
    // without asking for a password (update_helper.rs).
    #[cfg(target_os = "linux")]
    if found.how == "deb" && unsafe { libc::geteuid() } != 0 && crate::update_helper::available() {
        println!("Asking this computer's update service to install release {}...", found.latest);
        let id = crate::update_helper::request(&found.latest)?;
        crate::update_helper::wait(&id, std::time::Duration::from_secs(15 * 60))?;
        return Ok(found.latest);
    }
    let dir = download_dir(config_path);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    println!("Downloading {file} of release {}...", found.latest);
    let https = Https::new()?;
    let path = fetch_verified(updater::verify::RELEASE_SIGNING_PUBLIC_KEY_B64, &found.latest, &file, &https, &dir).map_err(|r| r.text)?;
    println!("Release {}: the signature and the checksum of {file} are right. Installing...", found.latest);
    let done = run_installer(found.how, &path);
    if found.how != "windows" {
        // The Windows installer runs after this program has ended.
        let _ = std::fs::remove_dir_all(&dir);
    }
    done?;
    Ok(found.latest)
}

/// Where the release is downloaded: `update` beside the config on Windows
/// (%ProgramData%\Lunaris, which only SYSTEM and administrators write);
/// elsewhere a folder of this user's own, as the installer is then run for
/// this user and with this user's consent.
fn download_dir(config_path: &str) -> std::path::PathBuf {
    if cfg!(windows) {
        Path::new(config_path).parent().unwrap_or(Path::new(".")).join("update")
    } else {
        std::env::temp_dir().join(format!("lunaris-agent-update-{}", unsafe_uid()))
    }
}

#[cfg(unix)]
fn unsafe_uid() -> u32 {
    unsafe { libc::geteuid() }
}

#[cfg(not(unix))]
fn unsafe_uid() -> u32 {
    0
}

#[cfg(target_os = "linux")]
fn run_installer(how: &str, file: &Path) -> Result<(), String> {
    if how != "deb" {
        return Err("not on this system".into());
    }
    apt_install(file)
}

/// `apt-get install` of a checked .deb: as root, or through pkexec.
#[cfg(target_os = "linux")]
pub fn apt_install(file: &Path) -> Result<(), String> {
    // apt, not dpkg: what the new version needs is installed with it.
    let root = unsafe { libc::geteuid() } == 0;
    let mut command = if root {
        std::process::Command::new("/usr/bin/apt-get")
    } else {
        let mut pkexec = std::process::Command::new("pkexec");
        pkexec.arg("/usr/bin/apt-get");
        pkexec
    };
    let status = command
        .args(["install", "-y", "--no-install-recommends"])
        .arg(file)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .stdin(std::process::Stdio::null())
        .status()
        .map_err(|e| {
            if root {
                format!("apt-get could not be run: {e}")
            } else {
                format!("pkexec could not be run ({e}): install it with `sudo apt-get install {}`", file.display())
            }
        })?;
    match status.code() {
        Some(0) => Ok(()),
        // pkexec: 126 the password window was closed, 127 not authorised.
        Some(126) | Some(127) if !root => Err("the update was not installed: an administrator's password is needed, and it was not given".into()),
        _ => Err(format!("apt-get did not install the update ({status})")),
    }
}

#[cfg(windows)]
fn run_installer(_how: &str, file: &Path) -> Result<(), String> {
    crate::remote_update::run_installer_task(file)
}

/// The app replaced, then the agent started again from it by launchd (the
/// tray that asked starts itself again once this has answered).
#[cfg(target_os = "macos")]
fn run_installer(how: &str, file: &Path) -> Result<(), String> {
    if how != "macos" {
        return Err("not on this system".into());
    }
    let app = crate::mac_update::own_app().ok_or("this agent does not run from Lunaris.app")?;
    crate::mac_update::install(file, &app)?;
    if let Err(e) = crate::mac_update::kickstart(crate::mac_update::AGENT_JOB) {
        eprintln!("warning: the agent was not restarted ({e}): the new version runs at the next login");
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn run_installer(_how: &str, _file: &Path) -> Result<(), String> {
    Err("not on this system".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_an_agent_updates_itself() {
        assert_eq!(how_for(common::INSTALL_DEB, true), "deb");
        // No .deb of another architecture is released.
        assert_eq!(how_for(common::INSTALL_DEB, false), "page");
        assert_eq!(how_for(common::INSTALL_WINDOWS, true), "windows");
        assert_eq!(how_for(common::INSTALL_MACOS, false), "macos");
        assert!(file_for("macos", "0.11.2").is_some_and(|f| f.starts_with("Lunaris-0.11.2-macos-") && f.ends_with(".zip")));
        for other in [common::INSTALL_APPIMAGE, common::INSTALL_PACKAGE, common::INSTALL_MANUAL] {
            assert_eq!(how_for(other, true), "page");
        }
        assert_eq!(file_for("deb", "0.9.7").as_deref(), Some("lunaris-agent_0.9.7_amd64.deb"));
        assert_eq!(file_for("windows", "0.9.7").as_deref(), Some("lunaris-agent-installer-windows.exe"));
        assert_eq!(file_for("page", "0.9.7"), None);
    }

    #[test]
    fn a_newer_release_is_told_from_the_same_and_an_older_one() {
        let release = |version: &str| updater::release::Release {
            tag: format!("v{version}"),
            version: version.into(),
            notes: String::new(),
            page_url: "https://github.com/collyn/lunaris/releases/tag/v1".into(),
            assets: vec![],
        };
        assert!(judged("0.9.6", &release("0.9.7"), "deb").newer);
        assert!(judged("0.9.6", &release("0.10.0"), "deb").newer);
        assert!(!judged("0.9.6", &release("0.9.6"), "deb").newer);
        assert!(!judged("0.9.7", &release("0.9.6"), "deb").newer);
        let json = judged("0.9.6", &release("0.9.7"), "page").json();
        assert_eq!((json["latest"].as_str(), json["newer"].as_bool(), json["how"].as_str()), (Some("0.9.7"), Some(true), Some("page")));
    }

    /// The real thing, by hand (`cargo test -p agent --lib -- --ignored
    /// a_real_release`): the .deb of a published release is downloaded and
    /// passes the checks.
    #[test]
    #[ignore]
    fn a_real_release_is_downloaded_and_checked() {
        let found = check().unwrap();
        let file = file_for("deb", &found.latest).unwrap();
        let dir = std::env::temp_dir().join(format!("lunaris-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let https = Https::new().unwrap();
        let path = fetch_verified(updater::verify::RELEASE_SIGNING_PUBLIC_KEY_B64, &found.latest, &file, &https, &dir).map_err(|r| r.text).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 1_000_000);
        // A file the list does not name is refused before any download.
        assert!(fetch_verified(updater::verify::RELEASE_SIGNING_PUBLIC_KEY_B64, &found.latest, "nothing.deb", &https, &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

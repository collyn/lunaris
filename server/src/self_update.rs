//! Updating this server from its web page (administrators: Server →
//! Version & updates → Update now).
//!
//! The server names a release, never a file or an address: only a release
//! of the project newer than this server, downloaded from the project's
//! GitHub releases and installed only when the release's Ed25519-signed
//! checksum list (the key built into this program, updater/src/verify.rs)
//! vouches for the file. So whoever holds an administrator's account can
//! make the server run a newer release of the project, and nothing else.
//! `LUNARIS_SELF_UPDATE=off` (server.env) turns it off.
//!
//! How, by the way the server was installed (server_info.rs):
//!
//! * **deb** (the package) and **service** (`lunaris-server install`): the
//!   server runs without root and cannot install. It writes
//!   `update-request.json` into its data folder; the path unit
//!   `lunaris-server-update.path` (root's, from the package or written by
//!   `install`) starts `lunaris-server apply-update` as root, which reads
//!   the request (never through a link), checks and installs the release
//!   (`apt-get install` of the .deb; for `install`, the new binary's own
//!   `install`), and says how it went in `update-status.json`.
//! * **windows**: the service runs as LocalSystem: it downloads and checks
//!   the installer itself and runs it silently from a scheduled task (the
//!   installer stops this service, which would end a child).
//! * docker, another package, run by hand, macOS: not here (the page says
//!   how to update).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tracing::{info, warn};

pub const REQUEST_FILE: &str = "update-request.json";
pub const STATUS_FILE: &str = "update-status.json";
pub const OFF_ENV: &str = "LUNARIS_SELF_UPDATE";
/// The root service's path units: from the package, or written by `install`.
pub const DEB_PATH_UNIT: &str = "/usr/lib/systemd/system/lunaris-server-update.path";
pub const SERVICE_PATH_UNIT: &str = "/etc/systemd/system/lunaris-server-update.path";
pub const SERVICE_UPDATE_UNIT: &str = "/etc/systemd/system/lunaris-server-update.service";
/// Where root downloads the release (root's only).
const CACHE_DIR: &str = "/var/cache/lunaris-server-update";
/// The largest release file taken (the server's are under 10 MB).
const MAX_FILE_BYTES: usize = 128 << 20;
/// An update that said nothing for this long is not in progress any more.
const STALE_MS: i64 = 30 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Request {
    pub id: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Status {
    pub id: String,
    pub version: String,
    /// requested, checking, installing, done, failed
    pub phase: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Unix milliseconds.
    pub at: i64,
}

/// This server's version: its own, or in a development build the one
/// LUNARIS_UPDATE_FROM_VERSION names (to try an update without an old build).
pub(crate) fn own_version() -> String {
    if cfg!(debug_assertions) {
        if let Some(v) = std::env::var("LUNARIS_UPDATE_FROM_VERSION").ok().filter(|v| release_version(v).is_some()) {
            return v;
        }
    }
    env!("CARGO_PKG_VERSION").to_string()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// "0.9.9" from "0.9.9" or "v0.9.9": three numbers and nothing else (it
/// goes into the download address).
pub fn release_version(wanted: &str) -> Option<String> {
    let v = wanted.trim().trim_start_matches('v');
    let parts: Vec<&str> = v.split('.').collect();
    let ok = parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 5 && p.chars().all(|c| c.is_ascii_digit()));
    ok.then(|| v.to_string())
}

/// The release file that updates a server installed as `kind` on `arch`.
pub fn release_file(kind: &str, os: &str, arch: &str, version: &str) -> Option<String> {
    match (kind, os, arch) {
        ("deb", "linux", "x86_64") => Some(format!("lunaris-server_{version}_amd64.deb")),
        ("deb", "linux", "aarch64") => Some(format!("lunaris-server_{version}_arm64.deb")),
        ("service", "linux", "x86_64" | "aarch64") => Some(format!("lunaris-server-linux-{arch}.tar.gz")),
        ("windows", "windows", "x86_64") => Some("lunaris-server-installer-windows.exe".to_string()),
        _ => None,
    }
}

fn kind() -> &'static str {
    crate::server_info::install_kind()
}

/// Whether this server can update itself from the web page; why not otherwise.
pub fn availability() -> Result<(), String> {
    availability_of(
        kind(),
        std::env::var(OFF_ENV).ok().as_deref(),
        updater::verify::signing_configured(updater::verify::RELEASE_SIGNING_PUBLIC_KEY_B64),
        Path::new(DEB_PATH_UNIT).exists() || Path::new("/lib/systemd/system/lunaris-server-update.path").exists(),
        Path::new(SERVICE_PATH_UNIT).exists(),
    )
}

fn availability_of(kind: &str, off: Option<&str>, signed: bool, deb_unit: bool, service_unit: bool) -> Result<(), String> {
    if off.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "0" | "no" | "false")) {
        return Err(format!("Updates from this page are turned off on the server ({OFF_ENV}=off)."));
    }
    if !signed {
        return Err("This build has no release key to check an update with.".into());
    }
    if release_file(kind, std::env::consts::OS, std::env::consts::ARCH, "0.0.0").is_none() {
        return Err("This server was installed in a way it cannot update by itself: follow the steps below.".into());
    }
    let unit = match kind {
        "deb" => deb_unit,
        "service" => service_unit,
        _ => true,
    };
    if !unit {
        return Err("This server's update service is not installed yet (it comes with version 0.9.9): update it once by hand as below, and from then on here.".into());
    }
    Ok(())
}

fn data_dir() -> PathBuf {
    crate::paths::data_dir().unwrap_or_else(|| PathBuf::from("."))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() || meta.len() > 64 * 1024 {
        return None;
    }
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Written whole: a new file (never through a link) renamed over `path`.
/// `owner`: (uid, gid) the file gets (root writes into the server's folder).
fn write_json<T: Serialize>(path: &Path, value: &T, owner: Option<(u32, u32)>) -> Result<(), String> {
    use std::io::Write;
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let result = options.open(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        #[cfg(unix)]
        if let Some((uid, gid)) = owner {
            std::os::unix::fs::fchown(&f, Some(uid), Some(gid))?;
        }
        #[cfg(not(unix))]
        let _ = owner;
        f.sync_all()
    });
    match result.and_then(|_| std::fs::rename(&tmp, path)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(format!("{}: {e}", path.display()))
        }
    }
}

/// The last update's state as this server sees it: a finished one is told
/// by its version being this server's.
pub fn state() -> Option<Status> {
    let mut status: Status = read_json(&data_dir().join(STATUS_FILE))?;
    let own = own_version();
    let own = own.as_str();
    if status.version == own && status.phase != "failed" {
        status.phase = "done".into();
    } else if matches!(status.phase.as_str(), "requested" | "checking" | "installing") && now_ms() - status.at > STALE_MS {
        status.phase = "failed".into();
        status.error = Some(format!("The update to {} did not finish (the server is still {own}).", status.version));
    }
    Some(status)
}

/// What /api/server/info says about it (administrators).
pub fn json() -> Value {
    let mut out = json!({ "supported": availability().is_ok() });
    if let Err(why) = availability() {
        out["why"] = why.into();
    }
    if let Some(state) = state() {
        out["state"] = serde_json::to_value(state).unwrap_or(Value::Null);
    }
    out
}

static BUSY: AtomicBool = AtomicBool::new(false);

/// Starts the update to `version` (the web page's button). Answers the
/// state, or why not.
pub async fn start(version: &str) -> Result<Status, String> {
    availability()?;
    let own = own_version();
    let own = own.as_str();
    let version = release_version(version).ok_or("That is not a release version.")?;
    if !updater::version::is_newer(own, &version) {
        return Err(format!("Version {version} is not newer than this server ({own})."));
    }
    if let Some(s) = state() {
        if matches!(s.phase.as_str(), "requested" | "checking" | "installing") {
            return Err(format!("An update to {} is already being installed.", s.version));
        }
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("An update is already being installed.".into());
    }
    let status = Status { id: uuid::Uuid::new_v4().to_string(), version: version.clone(), phase: "requested".into(), error: None, at: now_ms() };
    let dir = data_dir();
    if let Err(e) = write_json(&dir.join(STATUS_FILE), &status, None) {
        BUSY.store(false, Ordering::SeqCst);
        return Err(format!("The update could not be started ({e})."));
    }
    let started = if kind() == "windows" {
        let status = status.clone();
        tokio::spawn(async move {
            if let Err(e) = windows_update(&status).await {
                warn!("Server update to {}: {}", status.version, e);
                let _ = write_json(&data_dir().join(STATUS_FILE), &Status { phase: "failed".into(), error: Some(e), at: now_ms(), ..status }, None);
                BUSY.store(false, Ordering::SeqCst);
            }
        });
        Ok(())
    } else {
        // The root service takes it from here (lunaris-server-update.path).
        write_json(&dir.join(REQUEST_FILE), &Request { id: status.id.clone(), version: version.clone() }, None)
    };
    if let Err(e) = started {
        BUSY.store(false, Ordering::SeqCst);
        let _ = write_json(&dir.join(STATUS_FILE), &Status { phase: "failed".into(), error: Some(e.clone()), ..status.clone() }, None);
        return Err(format!("The update could not be started ({e})."));
    }
    info!("Server update to {version} started");
    Ok(status)
}

/// Downloads release file `name` of `version` and checks it against the
/// release's signed checksum list; answers its bytes.
async fn fetch_checked(version: &str, name: &str) -> Result<Vec<u8>, String> {
    let sums = crate::install::sums::fetch_and_verify(version)
        .await
        .map_err(|e| format!("The signed checksum list of release {version} could not be had ({e}): nothing is installed."))?;
    let want = updater::verify::expected_digest(&sums, name).map_err(|e| format!("{e}: nothing is installed."))?;
    let url = format!("{}v{version}/{name}", updater::DOWNLOAD_PREFIX);
    let bytes = tokio::time::timeout(std::time::Duration::from_secs(600), crate::install::sums::get(&url, MAX_FILE_BYTES))
        .await
        .map_err(|_| format!("{name} of release {version} took too long to download: nothing is installed."))?
        .map_err(|e| format!("{name} of release {version} could not be downloaded ({e}): nothing is installed."))?;
    if updater::verify::sha256(&bytes) != want {
        return Err(format!("{name} of release {version} does not match its signed checksum: nothing is installed."));
    }
    Ok(bytes)
}

// ── Windows: the service installs itself ──

async fn windows_update(status: &Status) -> Result<(), String> {
    let name = release_file("windows", std::env::consts::OS, std::env::consts::ARCH, &status.version).ok_or("not on this system")?;
    let dir = data_dir();
    let say = |phase: &str| write_json(&dir.join(STATUS_FILE), &Status { phase: phase.into(), at: now_ms(), ..status.clone() }, None);
    say("checking")?;
    let bytes = fetch_checked(&status.version, &name).await?;
    // In the data folder: only SYSTEM and administrators can write there,
    // so nobody swaps the checked file before it runs.
    let update_dir = dir.join("update");
    let _ = std::fs::remove_dir_all(&update_dir);
    std::fs::create_dir_all(&update_dir).map_err(|e| format!("{}: {e}", update_dir.display()))?;
    let installer = update_dir.join(&name);
    std::fs::write(&installer, &bytes).map_err(|e| format!("{}: {e}", installer.display()))?;
    say("installing")?;
    info!("Server update to {}: the installer checks out, it runs now", status.version);
    run_installer_task(&installer)
}

#[cfg(windows)]
fn run_installer_task(installer: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const TASK: &str = "LunarisServerUpdate";
    let schtasks = |args: &[&str]| -> Result<(), String> {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let out = std::process::Command::new(Path::new(&root).join("System32").join("schtasks.exe"))
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("schtasks could not be run: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!("schtasks {} failed: {}", args[0], String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect::<String>()))
        }
    };
    // A task, not a child: the installer stops this service, and the
    // service ends everything it started.
    let run = format!("\"{}\" /S", installer.display());
    schtasks(&["/Create", "/TN", TASK, "/TR", &run, "/SC", "ONCE", "/ST", "00:00", "/RU", "SYSTEM", "/RL", "HIGHEST", "/F"])?;
    schtasks(&["/Run", "/TN", TASK])
}

#[cfg(not(windows))]
fn run_installer_task(_installer: &Path) -> Result<(), String> {
    Err("not on this system".into())
}

// ── Linux: the root service ──

/// The unit `lunaris-server install` writes next to the server's: the data
/// folder of that service is /var/lib/private/lunaris (DynamicUser).
pub fn service_path_unit() -> String {
    "# Updates of the Lunaris server asked for on its web page: the server, which\n\
     # runs without root, writes update-request.json into its data folder and\n\
     # this starts lunaris-server-update.service (server/src/self_update.rs).\n\
     [Unit]\n\
     Description=Lunaris server: watch for update requests\n\
     \n\
     [Path]\n\
     PathExists=/var/lib/private/lunaris/update-request.json\n\
     Unit=lunaris-server-update.service\n\
     \n\
     [Install]\n\
     WantedBy=paths.target\n"
        .to_string()
}

pub fn service_update_unit(bin: &str) -> String {
    format!(
        "# Installs the Lunaris server release asked for on the web page, as root:\n\
         # only a newer release of the project whose signed checksums vouch for it.\n\
         [Unit]\n\
         Description=Lunaris server: install a requested update\n\
         After=network-online.target\n\
         Wants=network-online.target\n\
         \n\
         [Service]\n\
         Type=oneshot\n\
         Environment=LUNARIS_DATA_DIR=/var/lib/private/lunaris\n\
         ExecStart={bin} apply-update\n\
         TimeoutStartSec=20min\n"
    )
}

/// `lunaris-server apply-update`: what the root service runs.
#[cfg(target_os = "linux")]
pub fn apply_command() -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    if unsafe { libc::geteuid() } != 0 {
        return Err("apply-update is for the root service lunaris-server-update".into());
    }
    let dir = data_dir();
    let owner = std::fs::metadata(&dir).map(|m| (m.uid(), m.gid())).ok();
    let request_path = dir.join(REQUEST_FILE);
    let request: Option<Request> = read_json(&request_path);
    // Taken: the path unit would start this again otherwise.
    let _ = std::fs::remove_file(&request_path);
    let Some(request) = request else {
        return Ok(());
    };
    let own = own_version();
    let own = own.as_str();
    let say = |phase: &str, version: &str, error: Option<String>| {
        let status = Status { id: request.id.clone(), version: version.to_string(), phase: phase.into(), error, at: now_ms() };
        if let Err(e) = write_json(&dir.join(STATUS_FILE), &status, owner) {
            eprintln!("The update's state could not be written: {e}");
        }
    };
    let result = (|| -> Result<String, String> {
        let version = release_version(&request.version).ok_or("That is not a release version.")?;
        if !updater::version::is_newer(own, &version) {
            return Err(format!("Version {version} is not newer than this server ({own}): nothing to install."));
        }
        let kind = kind();
        let name = release_file(kind, std::env::consts::OS, std::env::consts::ARCH, &version)
            .ok_or_else(|| format!("This server ({kind}) cannot update itself."))?;
        say("checking", &version, None);
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        let bytes = runtime.block_on(fetch_checked(&version, &name))?;
        println!("Release {version}: the signature and the checksum of {name} are right. Installing...");
        let cache = Path::new(CACHE_DIR);
        let _ = std::fs::remove_dir_all(cache);
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).recursive(true).create(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
        }
        let file = cache.join(&name);
        std::fs::write(&file, &bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        say("installing", &version, None);
        let done = match kind {
            "deb" => apt_install(&file),
            _ => install_from_tarball(&file, cache),
        };
        let _ = std::fs::remove_dir_all(cache);
        done.map(|_| version)
    })();
    match result {
        Ok(version) => {
            say("done", &version, None);
            println!("Release {version} is installed.");
            Ok(())
        }
        Err(e) => {
            say("failed", &request.version.chars().take(20).collect::<String>(), Some(e.clone()));
            Err(e)
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn apply_command() -> Result<(), String> {
    Err("apply-update is for Linux".into())
}

#[cfg(target_os = "linux")]
fn apt_install(file: &Path) -> Result<(), String> {
    // apt, not dpkg: what the new version needs comes with it. The package's
    // postinst restarts the server.
    let status = std::process::Command::new("/usr/bin/apt-get")
        .args(["install", "-y", "--no-install-recommends"])
        .arg(file)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .stdin(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("apt-get could not be run: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("apt-get did not install the update ({status})"))
    }
}

/// The release's tar.gz: its `lunaris-server` runs `install`, which puts
/// itself in /usr/local/bin, rewrites the units and restarts the service
/// (the data and settings stay).
#[cfg(target_os = "linux")]
fn install_from_tarball(file: &Path, cache: &Path) -> Result<(), String> {
    use std::io::Read;
    let gz = flate2::read::GzDecoder::new(std::fs::File::open(file).map_err(|e| e.to_string())?);
    let mut archive = tar::Archive::new(gz);
    let mut binary: Option<Vec<u8>> = None;
    for entry in archive.entries().map_err(|e| format!("the archive could not be read: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        if entry.header().entry_type().is_file() && path.file_name().is_some_and(|n| n == "lunaris-server") {
            let mut data = Vec::new();
            entry.take(MAX_FILE_BYTES as u64).read_to_end(&mut data).map_err(|e| e.to_string())?;
            binary = Some(data);
            break;
        }
    }
    let binary = binary.ok_or("the archive holds no lunaris-server")?;
    let new = cache.join("lunaris-server");
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o700).open(&new).map_err(|e| e.to_string())?;
        f.write_all(&binary).map_err(|e| e.to_string())?;
    }
    let status = std::process::Command::new(&new)
        .arg("install")
        .stdin(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("the new lunaris-server could not be run: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`lunaris-server install` of the new version failed ({status})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_release_versions_go_into_an_address() {
        assert_eq!(release_version("v0.9.9").as_deref(), Some("0.9.9"));
        for bad in ["", "latest", "0.9", "0.9.9-rc1", "../0.9.9", "0.9.9/x", "1.2.3.4", "999999.0.0"] {
            assert_eq!(release_version(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_file_follows_how_it_was_installed() {
        assert_eq!(release_file("deb", "linux", "x86_64", "0.9.9").as_deref(), Some("lunaris-server_0.9.9_amd64.deb"));
        assert_eq!(release_file("deb", "linux", "aarch64", "0.9.9").as_deref(), Some("lunaris-server_0.9.9_arm64.deb"));
        assert_eq!(release_file("service", "linux", "aarch64", "0.9.9").as_deref(), Some("lunaris-server-linux-aarch64.tar.gz"));
        assert_eq!(release_file("windows", "windows", "x86_64", "0.9.9").as_deref(), Some("lunaris-server-installer-windows.exe"));
        for (kind, os) in [("docker", "linux"), ("manual", "linux"), ("package", "linux"), ("service", "macos")] {
            assert_eq!(release_file(kind, os, "x86_64", "0.9.9"), None, "{kind} {os}");
        }
    }

    #[test]
    fn why_not_is_said() {
        let here = |kind| release_file(kind, std::env::consts::OS, std::env::consts::ARCH, "0.0.0").is_some();
        assert!(availability_of("deb", Some("off"), true, true, true).unwrap_err().contains("turned off"));
        assert!(availability_of("deb", None, false, true, true).unwrap_err().contains("release key"));
        assert!(availability_of("docker", None, true, true, true).unwrap_err().contains("cannot update"));
        if here("deb") {
            assert!(availability_of("deb", None, true, false, true).unwrap_err().contains("not installed yet"));
            assert!(availability_of("deb", Some("on"), true, true, false).is_ok());
        }
        if here("service") {
            assert!(availability_of("service", None, true, true, false).is_err());
            assert!(availability_of("service", None, true, false, true).is_ok());
        }
    }

    #[cfg(unix)]
    #[test]
    fn files_are_written_whole_never_through_a_link_and_read_back() {
        let dir = std::env::temp_dir().join(format!("lunaris-self-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(STATUS_FILE);
        let s = Status { id: "a".into(), version: "0.9.9".into(), phase: "checking".into(), error: None, at: 1 };
        write_json(&path, &s, None).unwrap();
        assert_eq!(read_json::<Status>(&path), Some(s.clone()));
        // A link planted where the request is read: not followed.
        let target = dir.join("elsewhere.json");
        std::fs::write(&target, serde_json::to_string(&Request { id: "x".into(), version: "9.9.9".into() }).unwrap()).unwrap();
        std::os::unix::fs::symlink(&target, dir.join(REQUEST_FILE)).unwrap();
        assert_eq!(read_json::<Request>(&dir.join(REQUEST_FILE)), None);
        // Writing over a link replaces the link, not what it points to.
        write_json(&dir.join(REQUEST_FILE), &s, None).unwrap();
        assert!(std::fs::read_to_string(&target).unwrap().contains("9.9.9"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

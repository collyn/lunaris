//! Updating a Linux agent installed from the .deb without root: the agent
//! asks, a small root service of the package installs.
//!
//! The agent runs as the person at the computer (the user service) or as
//! the `lunaris-agent` account (the headless system service): neither can
//! run `apt-get`. The package therefore ships
//!
//! * `/run/lunaris-agent-update/` (tmpfiles, mode 1733: anyone can drop a
//!   file there, nobody can list or touch another's),
//! * `lunaris-agent-update.path`, which starts
//! * `lunaris-agent-update.service` (root, oneshot):
//!   `lunaris-agent update --from-requests`.
//!
//! The agent writes `<uid>.request` there: one line of JSON with a version
//! and an id. The root service reads every request (never following a
//! link), removes them, and then does what `lunaris-agent update` does as
//! root: it installs the release only when it is newer than the installed
//! agent (its own version: it is the installed program), and only the
//! `.deb` of that release whose SHA-256 the release's Ed25519-signed
//! checksum list gives (the key built into this program; remote_update.rs).
//! So whoever can write a request (an administrator of the server, any
//! account on the computer) can make it install a newer release of the
//! project, and nothing else. `systemctl disable --now
//! lunaris-agent-update.path` turns this off on the computer.
//!
//! The service says how it went in `/run/lunaris-agent-update.status`
//! (root's, readable by all): the request's id, the version, and the phase
//! (`checking`, `installing`, `done`, `failed` with why). The asking agent
//! waits for `installing`: from then on the package replaces it and it
//! starts again as the new version.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub const REQUEST_DIR: &str = "/run/lunaris-agent-update";
pub const STATUS_FILE: &str = "/run/lunaris-agent-update.status";
/// Where the root service downloads the release (root's only).
const CACHE_DIR: &str = "/var/cache/lunaris-agent-update";
const PATH_UNITS: [&str; 2] = ["/usr/lib/systemd/system/lunaris-agent-update.path", "/lib/systemd/system/lunaris-agent-update.path"];
const MAX_REQUEST_BYTES: u64 = 4096;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Request {
    pub id: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Status {
    /// The ids of the requests this run answers.
    pub ids: Vec<String>,
    pub version: String,
    /// checking, installing, done, failed
    pub phase: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Whether this computer has the root service (a package from 0.9.9 on).
pub fn available() -> bool {
    cfg!(target_os = "linux") && PATH_UNITS.iter().any(|p| Path::new(p).exists()) && Path::new(REQUEST_DIR).is_dir()
}

/// Writes this account's request for `version`; answers its id.
#[cfg(unix)]
pub fn request(version: &str) -> Result<String, String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let id = uuid::Uuid::new_v4().to_string();
    let uid = unsafe { libc::geteuid() };
    let path = Path::new(REQUEST_DIR).join(format!("{uid}.request"));
    // An earlier request of ours that was not taken yet: replaced.
    if let Ok(meta) = std::fs::symlink_metadata(&path) {
        use std::os::unix::fs::MetadataExt;
        if meta.uid() == uid {
            let _ = std::fs::remove_file(&path);
        }
    }
    let line = serde_json::to_string(&Request { id: id.clone(), version: version.to_string() }).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&path)
        .map_err(|e| format!("the update request could not be written to {} ({e})", path.display()))?;
    // One write: the service never reads half a request.
    file.write_all(format!("{line}\n").as_bytes()).map_err(|e| e.to_string())?;
    Ok(id)
}

#[cfg(not(unix))]
pub fn request(_version: &str) -> Result<String, String> {
    Err("not on this system".into())
}

/// Waits until the root service took request `id` and the package is being
/// installed (Ok) or it failed (Err with why).
pub fn wait(id: &str, timeout: Duration) -> Result<(), String> {
    let started = Instant::now();
    while started.elapsed() < timeout {
        if let Some(status) = read_status(Path::new(STATUS_FILE)) {
            if status.ids.iter().any(|i| i == id) {
                match status.phase.as_str() {
                    "installing" | "done" => return Ok(()),
                    "failed" => return Err(status.error.unwrap_or_else(|| "the update failed".into())),
                    _ => {}
                }
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err("the update service of this computer did not answer in time (`systemctl status lunaris-agent-update` there says why)".into())
}

fn read_status(path: &Path) -> Option<Status> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// The requests in `dir`, each removed once read. Anything else there (a
/// link, a folder, a file too large) is removed unread.
#[cfg(unix)]
pub fn take_requests(dir: &Path) -> Vec<Request> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return out };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        let named = path.extension().is_some_and(|e| e == "request");
        if meta.file_type().is_file() && named && meta.len() <= MAX_REQUEST_BYTES {
            let read = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(&path).ok().and_then(|f| {
                let mut text = String::new();
                f.take(MAX_REQUEST_BYTES).read_to_string(&mut text).ok().map(|_| text)
            });
            if let Some(request) = read.and_then(|t| serde_json::from_str::<Request>(t.trim()).ok()) {
                out.push(request);
            }
        }
        if meta.file_type().is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
    out
}

/// The newest valid version asked for that is newer than `own`, and the
/// ids of every request (all are answered).
pub fn choose(own: &str, requests: &[Request]) -> (Vec<String>, Option<String>) {
    let ids = requests.iter().map(|r| r.id.clone()).collect();
    let best = requests
        .iter()
        .filter_map(|r| crate::remote_update::release_version(&r.version))
        .filter(|v| updater::version::is_newer(own, v))
        .max_by(|a, b| updater::version::parse(a).cmp(&updater::version::parse(b)));
    (ids, best)
}

/// Written whole (a new file renamed over the old one) and readable by all.
#[cfg(unix)]
fn write_status(path: &Path, status: &Status) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let tmp: PathBuf = path.with_extension(format!("tmp{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let Ok(text) = serde_json::to_string(status) else { return };
    let ok = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()));
    if ok.is_ok() {
        let _ = std::fs::rename(&tmp, path);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// `lunaris-agent update --from-requests`: what the root service runs.
#[cfg(target_os = "linux")]
pub fn serve() -> Result<(), String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("--from-requests is for the root service lunaris-agent-update".into());
    }
    // A request being written: a moment to finish.
    std::thread::sleep(Duration::from_millis(300));
    let requests = take_requests(Path::new(REQUEST_DIR));
    if requests.is_empty() {
        return Ok(());
    }
    let own = crate::self_update::current_version();
    let own = own.as_str();
    let (ids, version) = choose(own, &requests);
    let status_path = Path::new(STATUS_FILE);
    let say = |version: &str, phase: &str, error: Option<String>| {
        write_status(status_path, &Status { ids: ids.clone(), version: version.to_string(), phase: phase.to_string(), error });
    };
    let Some(version) = version else {
        let asked = requests.iter().map(|r| r.version.chars().take(20).collect::<String>()).collect::<Vec<_>>().join(", ");
        let why = format!("nothing to install: {asked} is not a release newer than this agent ({own})");
        say(own, "failed", Some(why.clone()));
        return Err(why);
    };
    say(&version, "checking", None);
    let result = (|| -> Result<(), String> {
        let file = crate::self_update::deb_file(&version).ok_or("this agent was not installed from the .deb of this computer's architecture")?;
        let dir = Path::new(CACHE_DIR);
        let _ = std::fs::remove_dir_all(dir);
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).recursive(true).create(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let https = crate::remote_update::Https::new()?;
        let path = crate::remote_update::fetch_verified(updater::verify::RELEASE_SIGNING_PUBLIC_KEY_B64, &version, &file, &https, dir).map_err(|r| r.text)?;
        println!("Release {version}: the signature and the checksum of {file} are right. Installing...");
        say(&version, "installing", None);
        let done = crate::self_update::apt_install(&path);
        let _ = std::fs::remove_dir_all(dir);
        done
    })();
    match result {
        Ok(()) => {
            say(&version, "done", None);
            println!("Release {version} is installed.");
            Ok(())
        }
        Err(e) => {
            say(&version, "failed", Some(e.clone()));
            Err(e)
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn serve() -> Result<(), String> {
    Err("not on this system".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(id: &str, version: &str) -> Request {
        Request { id: id.into(), version: version.into() }
    }

    #[test]
    fn the_newest_valid_newer_version_is_installed_and_every_request_answered() {
        let (ids, v) = choose("0.9.8", &[req("a", "0.9.9"), req("b", "0.10.0"), req("c", "../x"), req("d", "0.9.7")]);
        assert_eq!(ids, ["a", "b", "c", "d"]);
        assert_eq!(v.as_deref(), Some("0.10.0"));
        assert_eq!(choose("0.9.8", &[req("a", "0.9.8"), req("b", "latest")]).1, None);
        assert_eq!(choose("0.9.8", &[]).1, None);
    }

    #[cfg(unix)]
    #[test]
    fn requests_are_taken_once_and_nothing_else_is_followed_or_kept() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("lunaris-update-requests-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("requests");
        std::fs::create_dir_all(&dir).unwrap();
        // Somebody else's file, outside the folder, behind a link.
        let secret = base.join("secret.txt");
        std::fs::write(&secret, r#"{"id":"x","version":"9.9.9"}"#).unwrap();
        std::fs::write(dir.join("1000.request"), "{\"id\":\"a\",\"version\":\"0.9.9\"}\n").unwrap();
        symlink(&secret, dir.join("1001.request")).unwrap();
        std::fs::write(dir.join("1002.request"), "x".repeat(5000)).unwrap();
        std::fs::create_dir(dir.join("1003.request")).unwrap();
        std::fs::write(dir.join("junk"), "{}").unwrap();
        assert_eq!(take_requests(&dir), [req("a", "0.9.9")]);
        // The folder is emptied (the path unit would start again otherwise);
        // the link's target is untouched.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert!(secret.exists());
        assert!(take_requests(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn the_status_is_written_whole_and_read_back() {
        let dir = std::env::temp_dir().join(format!("lunaris-update-status-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("status");
        let s = Status { ids: vec!["a".into()], version: "0.9.9".into(), phase: "failed".into(), error: Some("no".into()) };
        write_status(&path, &s);
        assert_eq!(read_status(&path), Some(s));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Restarting this computer, or only this agent, when someone who may use
//! it asks from the web (`ServerToAgentMessage::Restart`). The viewer's page
//! then waits for the computer to come back and connects again.
//!
//! The person here can turn it off: `lunaris-agent set server-restart deny`
//! (`allow_server_restart` of the config; never changed from the server).
//! The answer goes out first; the restart starts a few seconds later.
//!
//! - The computer: Windows `shutdown /r /f /t 0` (the agent is the service's
//!   SYSTEM process, which may); Linux `systemctl reboot` (logind lets the
//!   user of the active session do it, which is who runs the agent).
//! - The agent: it exits with an error and its service starts it again (the
//!   Windows service relaunches its host, the systemd unit has
//!   `Restart=always`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::AgentMessage;
use tracing::{info, warn};

/// A restart is on its way: later asks are refused.
static STARTED: AtomicBool = AtomicBool::new(false);
/// Time for the answer to reach the server before the restart begins.
const DELAY: Duration = Duration::from_secs(3);

/// Whether this agent says it can be restarted from the web: the computer
/// allows it.
pub fn offered() -> bool {
    crate::pairing::load_config(crate::pairing::config_path()).map(|c| c.allow_server_restart).unwrap_or(false)
}

struct Refusal {
    code: &'static str,
    text: String,
}

fn refuse(code: &'static str, text: impl Into<String>) -> Refusal {
    Refusal { code, text: text.into() }
}

/// What an ask comes to, before anything is done (pure).
fn check(what: &str, allowed: bool, trusted: bool) -> Result<&'static str, Refusal> {
    let what = match what {
        common::RESTART_COMPUTER => common::RESTART_COMPUTER,
        common::RESTART_AGENT => common::RESTART_AGENT,
        _ => return Err(refuse(common::RESTART_INVALID, "Restart what? (computer or agent)")),
    };
    if !trusted {
        return Err(refuse(common::RESTART_NOT_ALLOWED, "This server is not trusted with this computer."));
    }
    if !allowed {
        return Err(refuse(
            common::RESTART_NOT_ALLOWED,
            "This computer does not allow restarts from the server (lunaris-agent set server-restart allow).",
        ));
    }
    Ok(what)
}

/// The answer to an ask; the restart itself follows in a few seconds.
pub fn reply(request_id: String, what: &str, requester: Option<&str>, trusted: bool, config_path: &str) -> AgentMessage {
    let who = requester.unwrap_or("someone");
    let allowed = crate::pairing::load_config(config_path).map(|c| c.allow_server_restart).unwrap_or(false);
    let result = check(what, allowed, trusted).and_then(|what| {
        if STARTED.swap(true, Ordering::SeqCst) {
            return Err(refuse(common::RESTART_FAILED, "A restart is already on its way."));
        }
        Ok(what)
    });
    let (error, code) = match result {
        Ok(what) => {
            info!("Restart of the {} asked for by {} on the server: in {:?}", what, who, DELAY);
            std::thread::spawn(move || {
                std::thread::sleep(DELAY);
                if let Err(e) = restart(what) {
                    warn!("The restart of the {} did not start: {}", what, e);
                    STARTED.store(false, Ordering::SeqCst);
                }
            });
            (None, None)
        }
        Err(r) => {
            warn!("Restart ({:?}) asked for by {} on the server: not done ({}): {}", what.chars().take(16).collect::<String>(), who, r.code, r.text);
            (Some(r.text), Some(r.code.to_string()))
        }
    };
    AgentMessage::RestartAnswer { request_id, error, code }
}

fn restart(what: &str) -> Result<(), String> {
    if what == common::RESTART_AGENT {
        info!("Restarting this agent (its service starts it again)");
        std::process::exit(75);
    }
    restart_computer()
}

#[cfg(windows)]
fn restart_computer() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let system = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let out = std::process::Command::new(system.join("System32").join("shutdown.exe"))
        .args(["/r", "/f", "/t", "0", "/d", "p:0:0", "/c", "Restarted from Lunaris"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(target_os = "linux")]
fn restart_computer() -> Result<(), String> {
    // logind decides (the user of the active session may); inhibitors (an
    // update installing) are respected.
    let out = std::process::Command::new("systemctl").arg("reboot").output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(target_os = "macos")]
fn restart_computer() -> Result<(), String> {
    // The "restart" Apple event to loginwindow: what Apple menu > Restart
    // does for the logged-in user (no administrator needed); apps are asked
    // to quit first, and one with unsaved work may hold it, as on Linux.
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", "tell application \"loginwindow\" to «event aevtrrst»"])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn restart_computer() -> Result<(), String> {
    Err("not on this system".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_are_checked_before_anything_happens() {
        assert_eq!(check("computer", true, true).ok(), Some(common::RESTART_COMPUTER));
        assert_eq!(check("agent", true, true).ok(), Some(common::RESTART_AGENT));
        assert_eq!(check("rm -rf", true, true).err().map(|r| r.code), Some(common::RESTART_INVALID));
        assert_eq!(check("computer", false, true).err().map(|r| r.code), Some(common::RESTART_NOT_ALLOWED));
        assert_eq!(check("computer", true, false).err().map(|r| r.code), Some(common::RESTART_NOT_ALLOWED));
    }

    #[test]
    fn a_refused_ask_is_answered_with_why() {
        let dir = std::env::temp_dir().join(format!("lunaris-restart-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent_config.json");
        let mut config = crate::pairing::AgentConfig::default();
        config.allow_server_restart = false;
        crate::pairing::save_config(&config, path.to_str().unwrap()).unwrap();
        match reply("r1".into(), "computer", Some("bob"), true, path.to_str().unwrap()) {
            AgentMessage::RestartAnswer { request_id, error, code } => {
                assert_eq!(request_id, "r1");
                assert!(error.is_some());
                assert_eq!(code.as_deref(), Some(common::RESTART_NOT_ALLOWED));
            }
            other => panic!("{other:?}"),
        }
        assert!(!STARTED.load(Ordering::SeqCst));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

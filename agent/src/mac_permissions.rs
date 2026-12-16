//! macOS: whether the agent has its two privacy permissions, Screen &
//! System Audio Recording and Accessibility (lunaris-media's
//! macos_permissions), as the tray helper shows them (its permission
//! window, read from agent_status.json, status.rs).
//!
//! A permission turned on in System Settings is not seen by the process
//! that runs: macOS answered "not allowed" to the running agent until it
//! started again (2026-12-16: Accessibility turned on, application windows
//! still refused). A new process of this program is asked instead (`lunaris-agent
//! --mac-permissions`, started by the agent: macOS counts it as the agent),
//! a few seconds apart while one is missing; once one comes on that the
//! running agent does not have, it exits while nobody watches and launchd
//! starts it again (the LaunchAgent keeps it alive).

use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// What macOS lets the agent do.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Granted {
    pub screen_recording: bool,
    pub accessibility: bool,
}

/// The last answer of a new process (None: not asked yet, or not macOS).
static NOW: Mutex<Option<Granted>> = Mutex::new(None);

pub fn current() -> Option<Granted> {
    *NOW.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the agent should start again to have what macOS now allows it:
/// a permission a new process has that this one does not, while nobody
/// watches (a session is not cut for it), and only when launchd starts it
/// again (a LaunchAgent with KeepAlive; one started by hand would just end).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn restart_for(running: Granted, fresh: Granted, viewers: usize, by_launchd: bool) -> bool {
    let gained = (fresh.accessibility && !running.accessibility)
        || (fresh.screen_recording && !running.screen_recording);
    gained && viewers == 0 && by_launchd
}

/// `lunaris-agent --mac-permissions`: one line of JSON, what this new
/// process may do.
#[cfg(target_os = "macos")]
pub fn print() {
    let p = lunaris_media::macos_permissions::current();
    let g = Granted {
        screen_recording: p.screen_recording,
        accessibility: p.accessibility,
    };
    println!("{}", serde_json::to_string(&g).unwrap_or_default());
}

#[cfg(target_os = "macos")]
fn running() -> Granted {
    let p = lunaris_media::macos_permissions::current();
    Granted {
        screen_recording: p.screen_recording,
        accessibility: p.accessibility,
    }
}

/// What a new process of this program is allowed.
#[cfg(target_os = "macos")]
fn fresh() -> Option<Granted> {
    let exe = std::env::current_exe().ok()?;
    let out = std::process::Command::new(exe)
        .arg("--mac-permissions")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .rev()
        .find_map(|l| serde_json::from_str(l.trim()).ok())
}

/// Keeps [`current`] up to date for as long as the agent runs: every 3 s
/// while a permission is missing, every 30 s otherwise (one taken away).
#[cfg(target_os = "macos")]
pub fn watch() {
    let by_launchd = std::env::var("XPC_SERVICE_NAME").is_ok_and(|n| n == "com.lunaris.agent");
    let spawned = std::thread::Builder::new()
        .name("mac-permissions".into())
        .spawn(move || loop {
            let own = running();
            let now = fresh().unwrap_or(own);
            let before = NOW.lock().unwrap_or_else(|e| e.into_inner()).replace(now);
            if before != Some(now) {
                tracing::info!(
                    "macOS permissions: Screen Recording {}, Accessibility {}",
                    now.screen_recording,
                    now.accessibility
                );
            }
            if restart_for(own, now, crate::viewers::count(), by_launchd) {
                tracing::info!("A macOS permission was turned on: starting again to use it");
                std::process::exit(0);
            }
            let all = now.screen_recording && now.accessibility;
            std::thread::sleep(std::time::Duration::from_secs(if all { 30 } else { 3 }));
        });
    if let Err(e) = spawned {
        tracing::warn!("macOS permissions are not watched: {}", e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(screen_recording: bool, accessibility: bool) -> Granted {
        Granted {
            screen_recording,
            accessibility,
        }
    }

    #[test]
    fn a_permission_turned_on_starts_the_agent_again_when_nobody_watches() {
        // Accessibility turned on in System Settings, unseen by the running agent.
        assert!(restart_for(g(true, false), g(true, true), 0, true));
        assert!(restart_for(g(false, true), g(true, true), 0, true));
        // Not in the middle of a session, nor when launchd would not start it again.
        assert!(!restart_for(g(true, false), g(true, true), 1, true));
        assert!(!restart_for(g(true, false), g(true, true), 0, false));
        // Nothing gained: nothing to do (also one taken away).
        assert!(!restart_for(g(true, true), g(true, true), 0, true));
        assert!(!restart_for(g(true, false), g(true, false), 0, true));
        assert!(!restart_for(g(true, true), g(true, false), 0, true));
    }

    #[test]
    fn the_answer_is_one_line_of_json() {
        let line = serde_json::to_string(&g(true, false)).unwrap();
        assert_eq!(line, r#"{"screen_recording":true,"accessibility":false}"#);
        assert_eq!(
            serde_json::from_str::<Granted>(&line).unwrap(),
            g(true, false)
        );
    }
}

//! macOS: the agent's privacy permissions for the permission window
//! (qml/PermissionWindow.qml). The agent writes what macOS lets it do into
//! its status file (agent/src/mac_permissions.rs, `permissions` of
//! agent_status.json): this helper only reads it, since what macOS allows
//! this helper says nothing of the agent.

use std::path::PathBuf;

/// Older than this, the status file says nothing (the agent writes it at
/// least once a minute; agent/src/status.rs STALE_AFTER_S).
const STALE_AFTER_S: u64 = 180;

/// What the window shows, as JSON: `{"missing": [...], "agent": path}`,
/// the permissions the running agent lacks ("accessibility",
/// "screen_recording"; none when not known) and the program to turn on.
pub fn state_json() -> String {
    let missing = status_file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|json| missing_in(&json, now_s()))
        .unwrap_or_default();
    let agent = std::env::current_exe()
        .ok()
        .map(|e| {
            e.with_file_name("lunaris-agent")
                .to_string_lossy()
                .into_owned()
        })
        .unwrap_or_default();
    serde_json::json!({ "missing": missing, "agent": agent }).to_string()
}

/// The permissions the agent of status file `json` lacks, when the file is
/// fresh (an agent that runs) and says.
pub fn missing_in(json: &str, now: u64) -> Vec<&'static str> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let updated = v.get("updated").and_then(|u| u.as_u64()).unwrap_or(0);
    if now.saturating_sub(updated) > STALE_AFTER_S {
        return Vec::new();
    }
    let Some(p) = v.get("permissions").filter(|p| p.is_object()) else {
        return Vec::new();
    };
    let mut missing = Vec::new();
    if p.get("accessibility").and_then(|a| a.as_bool()) == Some(false) {
        missing.push("accessibility");
    }
    if p.get("screen_recording").and_then(|s| s.as_bool()) == Some(false) {
        missing.push("screen_recording");
    }
    missing
}

/// Opens System Settings at the list of `which` ("accessibility" or
/// "screen_recording").
pub fn open_settings(which: &str) {
    let Some(url) = settings_url(which) else {
        return;
    };
    #[cfg(target_os = "macos")]
    if let Err(e) = std::process::Command::new("/usr/bin/open").arg(url).spawn() {
        tracing::warn!("open {}: {}", url, e);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = url;
}

fn settings_url(which: &str) -> Option<&'static str> {
    match which {
        "accessibility" => {
            Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        }
        "screen_recording" => {
            Some("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
        }
        _ => None,
    }
}

/// The agent's status file: beside its config, in this user's
/// Application Support (agent/src/pairing.rs default_config_path).
fn status_file() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/lunaris-agent/agent_status.json"))
}

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_running_agent_lacks_is_read_from_its_status() {
        let file = |updated: u64, permissions: &str| {
            format!(
                r#"{{"pid":1,"version":"0.11.1","started":1,"updated":{updated},"server_url":"","connected":true{permissions}}}"#
            )
        };
        let both = r#","permissions":{"screen_recording":true,"accessibility":false}"#;
        assert_eq!(missing_in(&file(1000, both), 1010), vec!["accessibility"]);
        let none = r#","permissions":{"screen_recording":false,"accessibility":false}"#;
        assert_eq!(
            missing_in(&file(1000, none), 1010),
            vec!["accessibility", "screen_recording"]
        );
        let all = r#","permissions":{"screen_recording":true,"accessibility":true}"#;
        assert!(missing_in(&file(1000, all), 1010).is_empty());
        // Not known (another system, an older agent, not asked yet), a
        // file left by an agent gone long ago, or not JSON: nothing shown.
        assert!(missing_in(&file(1000, ""), 1010).is_empty());
        assert!(missing_in(&file(1000, none), 1000 + 181).is_empty());
        assert!(missing_in("not json", 1010).is_empty());
    }

    #[test]
    fn each_permission_opens_its_own_list() {
        assert!(settings_url("accessibility")
            .unwrap()
            .ends_with("Privacy_Accessibility"));
        assert!(settings_url("screen_recording")
            .unwrap()
            .ends_with("Privacy_ScreenCapture"));
        assert_eq!(settings_url("camera"), None);
    }
}

//! GET /api/server/info: what the web's About and server pages show.
//!
//! Everyone signed in: the server's version and the project's links. Only
//! administrators: whether a newer version exists (update_notice.rs), the
//! ports, the data folder and the server gateway (gateway.rs).

use axum::Json;

use crate::{auth::AuthenticatedUser, paths, update_notice};

pub const WEBSITE: &str = "https://github.com/collyn/lunaris";
pub const ISSUES: &str = "https://github.com/collyn/lunaris/issues";
pub const RELEASES: &str = "https://github.com/collyn/lunaris/releases";

/// Where the database and keys are: LUNARIS_DATA_DIR, else the working directory.
fn data_dir_text() -> String {
    paths::data_dir()
        .or_else(|| std::env::current_dir().ok())
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// How this server was installed, for the Server page's "How to update":
/// "docker", "windows", "deb" (the Debian package), "synology" (the
/// Synology package, in its @appstore folder), "package" (another package in
/// /usr/bin), "service" (`lunaris-server install`, in /usr/local/bin) or
/// "manual" (run from where it was unpacked).
fn install_kind_of(windows: bool, in_docker: bool, exe: &str, deb_installed: bool) -> &'static str {
    if windows {
        "windows"
    } else if in_docker {
        "docker"
    } else if exe.contains("/@appstore/LunarisServer/") || exe.starts_with("/var/packages/LunarisServer/") {
        "synology"
    } else if exe == "/usr/bin/lunaris-server" {
        if deb_installed { "deb" } else { "package" }
    } else if exe == "/usr/local/bin/lunaris-server" {
        "service"
    } else {
        "manual"
    }
}

/// How this program was installed (see install_kind_of).
pub(crate) fn install_kind() -> &'static str {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::canonicalize(&p).ok().or(Some(p)))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    install_kind_of(
        cfg!(windows),
        std::path::Path::new("/.dockerenv").exists(),
        &exe,
        std::path::Path::new("/var/lib/dpkg/info/lunaris-server.list").exists(),
    )
}

fn install_json() -> serde_json::Value {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::canonicalize(&p).ok().or(Some(p)))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let kind = install_kind_of(
        cfg!(windows),
        std::path::Path::new("/.dockerenv").exists(),
        &exe,
        std::path::Path::new("/var/lib/dpkg/info/lunaris-server.list").exists(),
    );
    serde_json::json!({ "kind": kind, "arch": std::env::consts::ARCH })
}

fn update_json(checks: bool, last: Option<update_notice::CheckResult>) -> serde_json::Value {
    let mut out = serde_json::json!({ "checks": checks });
    if let Some(last) = last {
        out["checked_at"] = last.checked_at.into();
        if let Some((version, url)) = last.latest {
            out["available"] = update_notice::is_newer(&version).into();
            out["latest"] = version.into();
            out["url"] = url.into();
        }
        if let Some(error) = last.error {
            out["error"] = error.into();
        }
    }
    out
}

pub fn info_json(admin: bool) -> serde_json::Value {
    let mut out = serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "links": { "website": WEBSITE, "issues": ISSUES, "releases": RELEASES },
    });
    if admin {
        out["update"] = update_json(update_notice::checks(), update_notice::last());
        out["install"] = install_json();
        // Whether "Update now" works here, and the last update (self_update.rs).
        out["self_update"] = crate::self_update::json();
        out["ports"] = crate::ports::json();
        out["data_dir"] = data_dir_text().into();
    }
    out
}

pub async fn info(
    user: AuthenticatedUser,
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::signaling::SignalingState>>,
) -> Json<serde_json::Value> {
    let admin = user.role == "admin";
    if admin {
        update_notice::refresh_if_stale().await;
    }
    let mut out = info_json(admin);
    if admin {
        // The server gateway (gateway.rs): its switch and where it is.
        out["gateway"] = crate::gateway::status(&state);
    }
    Json(out)
}

/// POST /api/admin/server/update-check: asks GitHub now, answers what
/// GET /api/server/info answers (administrators only).
pub async fn check_update(
    user: AuthenticatedUser,
    state: axum::extract::State<std::sync::Arc<crate::signaling::SignalingState>>,
) -> Result<Json<serde_json::Value>, axum::http::StatusCode> {
    if user.role != "admin" {
        return Err(axum::http::StatusCode::FORBIDDEN);
    }
    update_notice::check_on_request().await;
    Ok(info(user, state).await)
}

/// POST /api/admin/server/update {"version"?}: starts updating this server
/// to that release (the latest known one when none is named). Answers the
/// server's info, with the update's state.
pub async fn start_update(
    admin: crate::auth::AdminUser,
    state: axum::extract::State<std::sync::Arc<crate::signaling::SignalingState>>,
    body: Option<Json<serde_json::Value>>,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    let named = body.as_ref().and_then(|b| b.get("version")).and_then(|v| v.as_str()).map(str::to_string);
    let version = match named.or_else(|| update_notice::last().and_then(|l| l.latest.map(|(v, _)| v))) {
        Some(v) => v,
        None => return (axum::http::StatusCode::CONFLICT, Json(serde_json::json!({ "error": "No newer release is known yet: check for updates first." }))).into_response(),
    };
    let result = crate::self_update::start(&version).await;
    state.audit.action(
        &admin.user_id,
        &admin.username,
        crate::audit::kind::SERVER_UPDATE,
        None,
        serde_json::json!({ "version": version, "started": result.is_ok() }),
    );
    match result {
        Ok(_) => Json(info_json(true)).into_response(),
        Err(e) => (axum::http::StatusCode::CONFLICT, Json(serde_json::json!({ "error": e }))).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_admins_see_the_server() {
        let user = info_json(false);
        assert_eq!(user["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(user["links"]["issues"], ISSUES);
        assert!(user.get("data_dir").is_none() && user.get("update").is_none() && user.get("ports").is_none());
        let admin = info_json(true);
        assert!(admin["data_dir"].is_string());
        assert!(admin["ports"]["http"].is_number());
        assert!(admin["update"]["checks"].is_boolean());
    }

    #[test]
    fn update_states() {
        assert_eq!(update_json(false, None), serde_json::json!({ "checks": false }));
        let newer = update_json(
            true,
            Some(update_notice::CheckResult {
                checked_at: 5,
                latest: Some(("999.0.0".into(), "https://example.invalid/r".into())),
                error: None,
            }),
        );
        assert_eq!(newer["available"], true);
        assert_eq!(newer["latest"], "999.0.0");
        assert_eq!(newer["checked_at"], 5);
        let same = update_json(
            true,
            Some(update_notice::CheckResult { checked_at: 6, latest: Some((env!("CARGO_PKG_VERSION").into(), String::new())), error: None }),
        );
        assert_eq!(same["available"], false);
        let failed = update_json(true, Some(update_notice::CheckResult { checked_at: 7, latest: None, error: Some("timed out".into()) }));
        assert_eq!(failed["error"], "timed out");
        assert!(failed.get("available").is_none());
    }
}

#[cfg(test)]
mod install_kind_tests {
    use super::install_kind_of;

    #[test]
    fn how_the_server_was_installed() {
        assert_eq!(install_kind_of(true, false, "C:\\Program Files\\Lunaris Server\\lunaris-server.exe", false), "windows");
        assert_eq!(install_kind_of(false, true, "/usr/local/bin/lunaris-server", false), "docker");
        assert_eq!(install_kind_of(false, false, "/usr/bin/lunaris-server", true), "deb");
        assert_eq!(install_kind_of(false, false, "/volume1/@appstore/LunarisServer/bin/lunaris-server-x86_64", false), "synology");
        assert_eq!(install_kind_of(false, false, "/usr/bin/lunaris-server", false), "package");
        assert_eq!(install_kind_of(false, false, "/usr/local/bin/lunaris-server", false), "service");
        assert_eq!(install_kind_of(false, false, "/home/a/lunaris-server-linux-x86_64/lunaris-server", false), "manual");
    }
}

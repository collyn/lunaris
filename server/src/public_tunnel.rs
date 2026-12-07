//! Access from the internet through a Cloudflare Tunnel (Server page,
//! "Access from the internet"), off by default.
//!
//! The server runs `cloudflared` as a child process that connects out to
//! Cloudflare and brings requests for a public `https://` address to this
//! server's own HTTP port on 127.0.0.1: no port is opened on the router.
//! Two ways:
//!
//! - quick: a "quick tunnel" with a random `*.trycloudflare.com` address,
//!   no account (for a try; the address changes at each start);
//! - token: a tunnel made in the Cloudflare dashboard (Zero Trust →
//!   Networks → Tunnels), with the public hostname pointed at
//!   `http://localhost:<this server's HTTP port>`; its token is given here.
//!
//! The token reaches cloudflared in its environment (`TUNNEL_TOKEN`), not on
//! its command line (where any local user would read it). cloudflared gets
//! a config file of its own (nothing in it routes), so that a `~/.cloudflared/config.yml`
//! of the machine's user cannot change where requests go, and no other
//! environment of the server.
//!
//! Only the web page, the API and the WebSocket signaling go through the
//! tunnel: the picture goes straight between the two computers (WebRTC), or
//! through a TURN relay the viewer can reach (Admin → TURN/STUN servers).
//! Requests come from 127.0.0.1 with the visitor's address in
//! `X-Forwarded-For`, which the sign-in limits use (security::client_ip).

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::watch;
use tracing::{info, warn};

use crate::signaling::SignalingState;

const KEY_MODE: &str = "public_tunnel_mode";
const KEY_TOKEN: &str = "public_tunnel_token";
/// Names the cloudflared program (else PATH and the usual places).
pub const PROGRAM_ENV: &str = "LUNARIS_CLOUDFLARED";

#[cfg(windows)]
const PROGRAM: &str = "cloudflared.exe";
#[cfg(not(windows))]
const PROGRAM: &str = "cloudflared";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Off,
    Quick,
    Token,
}

impl Mode {
    fn parse(v: Option<&str>) -> Mode {
        match v {
            Some("quick") => Mode::Quick,
            Some("token") => Mode::Token,
            _ => Mode::Off,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Quick => "quick",
            Mode::Token => "token",
        }
    }
}

/// What should run.
#[derive(Clone, PartialEq, Eq)]
struct Run {
    mode: Mode,
    token: Option<String>,
    port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Off,
    /// No cloudflared program found.
    NotFound,
    Starting,
    Connected,
    /// It ended or reports errors; started again after a pause.
    Failing,
}

#[derive(Clone)]
struct Status {
    phase: Phase,
    /// The public address (quick tunnels; a token tunnel's is set in the
    /// Cloudflare dashboard).
    url: Option<String>,
    error: Option<String>,
    program: Option<String>,
}

struct Tunnel {
    wish: watch::Sender<Option<Run>>,
    status: Mutex<Status>,
    task: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

static TUNNEL: Lazy<Tunnel> = Lazy::new(|| Tunnel {
    wish: watch::channel(None).0,
    status: Mutex::new(Status { phase: Phase::Off, url: None, error: None, program: None }),
    task: Mutex::new(None),
});

fn set_status(f: impl FnOnce(&mut Status)) {
    let mut s = TUNNEL.status.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut s);
}

/// The `https://….trycloudflare.com` address in a cloudflared log line.
pub fn quick_url(line: &str) -> Option<String> {
    let start = line.find("https://")?;
    let rest = &line[start..];
    let end = rest.find(|c: char| c.is_whitespace() || c == '|' || c == '"').unwrap_or(rest.len());
    let url = &rest[..end];
    let host = url.strip_prefix("https://")?;
    let ok = host.ends_with(".trycloudflare.com")
        && host.len() > ".trycloudflare.com".len()
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    ok.then(|| url.to_string())
}

/// A token as the dashboard shows it (base64 of a small JSON): checked so
/// nothing else ends up in cloudflared's environment.
pub fn valid_token(token: &str) -> bool {
    (32..=4096).contains(&token.len())
        && token.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '-' | '_' | '.'))
}

/// cloudflared's arguments (the token is not among them).
pub fn args(mode: Mode, port: u16, config: &str) -> Vec<String> {
    let mut a: Vec<String> = vec!["--config".into(), config.into(), "tunnel".into(), "--no-autoupdate".into()];
    match mode {
        Mode::Quick => {
            a.push("--url".into());
            a.push(format!("http://127.0.0.1:{port}"));
        }
        Mode::Token => a.push("run".into()),
        Mode::Off => {}
    }
    a
}

fn find_program() -> Option<PathBuf> {
    if let Ok(p) = std::env::var(PROGRAM_ENV) {
        let p = PathBuf::from(p);
        return p.is_file().then_some(p);
    }
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    #[cfg(not(windows))]
    dirs.extend(["/usr/local/bin", "/usr/bin", "/opt/homebrew/bin"].iter().map(PathBuf::from));
    // Cloudflare's MSI installs to Program Files (x86)\cloudflared; winget
    // (machine-wide) links its programs in Program Files\WinGet\Links. The
    // server runs as a service: a user's own winget folder is not seen.
    #[cfg(windows)]
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(pf) = std::env::var_os(var) {
            dirs.push(PathBuf::from(&pf).join("cloudflared"));
            dirs.push(PathBuf::from(&pf).join("WinGet").join("Links"));
        }
    }
    dirs.into_iter().map(|d| d.join(PROGRAM)).find(|p| p.is_file())
}

/// cloudflared's own folder: its HOME and the empty config.
fn tunnel_dir() -> PathBuf {
    crate::paths::data_file("cloudflared")
}

/// Starts the supervisor with what is saved.
pub async fn start(db: &sqlx::SqlitePool, port: u16) {
    let mode = Mode::parse(crate::db::setting(db, KEY_MODE).await.ok().flatten().as_deref());
    let token = crate::db::setting(db, KEY_TOKEN).await.ok().flatten().filter(|t| !t.is_empty());
    if mode != Mode::Off {
        info!("Access from the internet: Cloudflare Tunnel ({}) is on", mode.as_str());
    }
    TUNNEL.wish.send_replace(want(mode, token, port));
    let task = tokio::spawn(supervise());
    *TUNNEL.task.lock().unwrap_or_else(|e| e.into_inner()) = Some(task);
}

fn want(mode: Mode, token: Option<String>, port: u16) -> Option<Run> {
    match mode {
        Mode::Off => None,
        Mode::Token if token.is_none() => None,
        m => Some(Run { mode: m, token: if m == Mode::Token { token } else { None }, port }),
    }
}

/// Ends cloudflared (server shutdown).
pub fn shutdown() {
    TUNNEL.wish.send_replace(None);
    if let Some(task) = TUNNEL.task.lock().unwrap_or_else(|e| e.into_inner()).take() {
        task.abort();
    }
}

async fn supervise() {
    let mut rx = TUNNEL.wish.subscribe();
    let mut pause = Duration::from_secs(3);
    loop {
        let run = rx.borrow_and_update().clone();
        let Some(run) = run else {
            set_status(|s| *s = Status { phase: Phase::Off, url: None, error: None, program: s.program.clone() });
            if rx.changed().await.is_err() {
                return;
            }
            continue;
        };
        let Some(program) = find_program() else {
            set_status(|s| {
                *s = Status { phase: Phase::NotFound, url: None, error: Some("cloudflared is not installed".into()), program: None }
            });
            tokio::select! {
                r = rx.changed() => if r.is_err() { return },
                _ = tokio::time::sleep(Duration::from_secs(30)) => {}
            }
            continue;
        };
        let started = std::time::Instant::now();
        let ended = run_once(&program, &run, &mut rx).await;
        match ended {
            Ended::Changed => {
                pause = Duration::from_secs(3);
                continue;
            }
            Ended::Gone => return,
            Ended::Exited(why) => {
                warn!("Access from the internet: cloudflared ended ({}); starting it again in {:?}", why, pause);
                set_status(|s| {
                    s.phase = Phase::Failing;
                    s.error = Some(s.error.clone().unwrap_or(why));
                });
                // A tunnel that held a while starts again soon; one that
                // keeps failing waits longer each time (at most a minute).
                pause = if started.elapsed() > Duration::from_secs(60) { Duration::from_secs(3) } else { (pause * 2).min(Duration::from_secs(60)) };
                tokio::select! {
                    r = rx.changed() => if r.is_err() { return },
                    _ = tokio::time::sleep(pause) => {}
                }
            }
        }
    }
}

enum Ended {
    Changed,
    Gone,
    Exited(String),
}

async fn run_once(program: &std::path::Path, run: &Run, rx: &mut watch::Receiver<Option<Run>>) -> Ended {
    let dir = tunnel_dir();
    let config = dir.join("config.yml");
    // A config of its own with nothing that routes (an empty file makes
    // cloudflared complain).
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&config, b"no-autoupdate: true\n")) {
        return Ended::Exited(format!("cannot prepare {}: {}", dir.display(), e));
    }
    let mut cmd = Command::new(program);
    cmd.args(args(run.mode, run.port, &config.to_string_lossy()))
        .env_clear()
        .env("HOME", &dir)
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // Windows: SystemRoot for its DNS and certificates, its own folder as
    // profile and temp; no console window (CREATE_NO_WINDOW).
    #[cfg(windows)]
    {
        if let Some(v) = std::env::var_os("SystemRoot") {
            cmd.env("SystemRoot", v);
        }
        for var in ["USERPROFILE", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP"] {
            cmd.env(var, &dir);
        }
        cmd.creation_flags(0x0800_0000);
    }
    if let Some(token) = &run.token {
        cmd.env("TUNNEL_TOKEN", token);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return Ended::Exited(format!("cannot start {}: {}", program.display(), e)),
    };
    info!("Access from the internet: started {} ({})", program.display(), run.mode.as_str());
    set_status(|s| *s = Status { phase: Phase::Starting, url: None, error: None, program: Some(program.display().to_string()) });

    // cloudflared logs to stderr; both are read so neither fills up.
    let mut lines = {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        for out in [child.stderr.take().map(|e| Box::new(e) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stdout.take().map(|o| Box::new(o) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)]
            .into_iter()
            .flatten()
        {
            let tx = tx.clone();
            tokio::spawn(async move {
                let mut r = BufReader::new(out).lines();
                while let Ok(Some(l)) = r.next_line().await {
                    if tx.send(l).is_err() {
                        break;
                    }
                }
            });
        }
        rx
    };

    loop {
        tokio::select! {
            r = rx.changed() => {
                let _ = child.kill().await;
                return if r.is_err() { Ended::Gone } else { Ended::Changed };
            }
            status = child.wait() => {
                return Ended::Exited(match status {
                    Ok(s) => format!("exit {}", s),
                    Err(e) => e.to_string(),
                });
            }
            Some(line) = lines.recv() => {
                if let Some(url) = quick_url(&line) {
                    info!("Access from the internet: {}", url);
                    set_status(|s| s.url = Some(url));
                }
                if line.contains("Registered tunnel connection") {
                    set_status(|s| { s.phase = Phase::Connected; s.error = None; });
                } else if line.contains(" ERR ") {
                    // The text after the level, without cloudflared's time.
                    let text = line.split_once(" ERR ").map(|(_, t)| t.trim().to_string()).unwrap_or(line.clone());
                    warn!("Access from the internet: cloudflared: {}", text);
                    set_status(|s| s.error = Some(text.chars().take(300).collect()));
                }
            }
        }
    }
}

fn status_json(mode: Mode, has_token: bool) -> serde_json::Value {
    let mut s = TUNNEL.status.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // Turned off: off at once (the supervisor stops cloudflared a moment later).
    if mode == Mode::Off {
        s.phase = Phase::Off;
        s.url = None;
        s.error = None;
    }
    let program = s.program.clone().or_else(|| find_program().map(|p| p.display().to_string()));
    serde_json::json!({
        "mode": mode.as_str(),
        "has_token": has_token,
        "phase": s.phase,
        "url": s.url,
        "error": s.error,
        "program": program,
    })
}

async fn saved(db: &sqlx::SqlitePool) -> (Mode, Option<String>) {
    let mode = Mode::parse(crate::db::setting(db, KEY_MODE).await.ok().flatten().as_deref());
    let token = crate::db::setting(db, KEY_TOKEN).await.ok().flatten().filter(|t| !t.is_empty());
    (mode, token)
}

/// The server's HTTP port changed (ports.rs): the tunnel runs again, towards it.
pub async fn retarget(db: &sqlx::SqlitePool, port: u16) {
    let (mode, token) = saved(db).await;
    TUNNEL.wish.send_replace(want(mode, token, port));
}

// GET /api/admin/server/public-access
pub async fn get_public_access(_admin: crate::auth::AdminUser, State(state): State<Arc<SignalingState>>) -> impl IntoResponse {
    let (mode, token) = saved(&state.db).await;
    Json(status_json(mode, token.is_some()))
}

#[derive(Deserialize)]
pub struct PublicAccessChange {
    pub mode: Mode,
    /// A new token (token mode); absent keeps the saved one.
    #[serde(default)]
    pub token: Option<String>,
}

// PUT /api/admin/server/public-access
pub async fn put_public_access(
    admin: crate::auth::AdminUser,
    State(state): State<Arc<SignalingState>>,
    Json(change): Json<PublicAccessChange>,
) -> impl IntoResponse {
    let bad = |msg: &str| (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": msg }))).into_response();
    let (_, mut token) = saved(&state.db).await;
    if let Some(t) = change.token.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        if !valid_token(t) {
            return bad("This is not a Cloudflare Tunnel token (copy it from the tunnel's install command in the Cloudflare dashboard)");
        }
        token = Some(t.to_string());
        if let Err(e) = crate::db::set_setting(&state.db, KEY_TOKEN, t).await {
            warn!("public tunnel token: {}", e);
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Internal Database Error" }))).into_response();
        }
    }
    if change.mode == Mode::Token && token.is_none() {
        return bad("A tunnel token is needed for this mode");
    }
    if let Err(e) = crate::db::set_setting(&state.db, KEY_MODE, change.mode.as_str()).await {
        warn!("public tunnel mode: {}", e);
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Internal Database Error" }))).into_response();
    }
    TUNNEL.wish.send_replace(want(change.mode, token.clone(), crate::ports::current().http));
    info!("Access from the internet: {} set it to {}", admin.username, change.mode.as_str());
    state.audit.action(
        &admin.user_id,
        &admin.username,
        crate::audit::kind::SERVER_SETTINGS,
        None,
        serde_json::json!({ "public_access": change.mode.as_str(), "token_changed": change.token.as_deref().is_some_and(|t| !t.trim().is_empty()) }),
    );
    Json(status_json(change.mode, token.is_some())).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quick_address_is_read_from_the_log() {
        let line = "2026-12-03T11:30:20Z INF |  https://dig-ooo-imaging-burner.trycloudflare.com                                     |";
        assert_eq!(quick_url(line).as_deref(), Some("https://dig-ooo-imaging-burner.trycloudflare.com"));
        assert_eq!(quick_url("INF Requesting new quick Tunnel on trycloudflare.com..."), None);
        assert_eq!(quick_url("see https://developers.cloudflare.com/x"), None);
        assert_eq!(quick_url("https://.trycloudflare.com"), None);
        assert_eq!(quick_url("https://evil.trycloudflare.com.example.org"), None);
    }

    #[test]
    fn the_token_stays_off_the_command_line() {
        let a = args(Mode::Token, 8090, "/data/cloudflared/config.yml");
        assert_eq!(a, vec!["--config", "/data/cloudflared/config.yml", "tunnel", "--no-autoupdate", "run"]);
        let q = args(Mode::Quick, 8091, "c.yml");
        assert_eq!(q[q.len() - 2..], ["--url".to_string(), "http://127.0.0.1:8091".to_string()]);
    }

    #[test]
    fn tokens_are_checked() {
        assert!(valid_token(&"eyJhIjoiYWJjIiwidCI6IjEyMyIsInMiOiJ4eXoifQ==".repeat(2)));
        assert!(!valid_token("short"));
        assert!(!valid_token(&format!("{}\nEVIL=1", "a".repeat(40))));
        assert!(!valid_token(&format!("{} --url x", "a".repeat(40))));
    }

    #[test]
    fn what_runs_follows_the_mode() {
        assert!(want(Mode::Off, Some("t".into()), 1).is_none());
        assert!(want(Mode::Token, None, 1).is_none());
        let quick = want(Mode::Quick, Some("t".into()), 1).unwrap();
        assert_eq!((quick.mode, quick.token), (Mode::Quick, None));
        assert_eq!(want(Mode::Token, Some("t".into()), 1).unwrap().token.as_deref(), Some("t"));
        assert_eq!(Mode::parse(Some("quick")), Mode::Quick);
        assert_eq!(Mode::parse(Some("nope")), Mode::Off);
        assert_eq!(Mode::parse(None), Mode::Off);
    }
}

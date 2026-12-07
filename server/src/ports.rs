//! The ports the server listens on, and changing them from the web page
//! (Server → Ports) while it runs.
//!
//! They come from the environment (`SERVER_PORT`, `LUNARIS_HTTPS_PORT`: the
//! service's settings file, Docker) until an administrator sets others on
//! the web page: those are kept in the database and win from then on.
//! `lunaris-server reset-ports` forgets them (for a server that can no longer
//! be reached on the ports chosen there).
//!
//! A change binds the new port first: one that is taken, or that the server
//! may not use, is refused and nothing changes. Then the new listener takes
//! over and the old one stops accepting; connections that are open stay
//! (the answer to the request itself, sessions that run). Agents and apps
//! that were given the old address keep asking for the old port: they need
//! the new address, which the web page says before it saves.
//!
//! In Docker the ports people reach are the container's published ones
//! (`-p`), so the page shows them without the form.

use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Json, Router};
use serde::Deserialize;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{info, warn};

use crate::signaling::{ConnAddrs, SignalingState};

const KEY_HTTP: &str = "http_port";
/// A port, or "off".
const KEY_HTTPS: &str = "https_port";
const DEFAULT_HTTP: u16 = 8090;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ports {
    pub http: u16,
    /// None: HTTPS is off.
    pub https: Option<u16>,
}

impl Ports {
    fn from_env() -> Self {
        let http = std::env::var("SERVER_PORT").ok().and_then(|p| p.trim().parse().ok()).filter(|p| *p != 0).unwrap_or(DEFAULT_HTTP);
        Self { http, https: crate::tls::env_https_port() }
    }
}

/// What the web page saved over the environment's ports.
fn with_saved(env: Ports, http: Option<&str>, https: Option<&str>) -> Ports {
    let port = |text: &str| text.trim().parse::<u16>().ok().filter(|p| *p != 0);
    Ports {
        http: http.and_then(port).unwrap_or(env.http),
        https: match https.map(str::trim) {
            Some("off") => None,
            Some(text) => port(text).map(Some).unwrap_or(env.https),
            None => env.https,
        },
    }
}

/// Why `wanted` cannot be the ports, in the web page's words.
fn refusal(wanted: Ports) -> Option<&'static str> {
    if wanted.http == 0 || wanted.https == Some(0) {
        Some("A port is a number from 1 to 65535")
    } else if wanted.https == Some(wanted.http) {
        Some("HTTP and HTTPS need two different ports")
    } else {
        None
    }
}

static CURRENT: Mutex<Option<Ports>> = Mutex::new(None);
/// One change at a time.
static CHANGING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Listeners {
    app: Router,
    /// True once the server stops (`finish`).
    stop: watch::Receiver<bool>,
    http: JoinHandle<std::io::Result<()>>,
    https: Option<JoinHandle<()>>,
}

static LISTENERS: Mutex<Option<Listeners>> = Mutex::new(None);

/// The ports in use (the environment's before `load`, as for the commands
/// that do not start the server).
pub fn current() -> Ports {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).unwrap_or_else(Ports::from_env)
}

fn set_current(ports: Ports) {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(ports);
}

/// Whether the web page may change them (not in a container).
fn editable() -> bool {
    !std::path::Path::new("/.dockerenv").exists()
}

/// For GET /api/server/info.
pub fn json() -> serde_json::Value {
    let ports = current();
    serde_json::json!({ "http": ports.http, "https": ports.https, "editable": editable() })
}

/// Reads what the web page saved. Before anything asks for a port.
pub async fn load(db: &sqlx::SqlitePool) {
    let env = Ports::from_env();
    let http = crate::db::setting(db, KEY_HTTP).await.ok().flatten();
    let https = crate::db::setting(db, KEY_HTTPS).await.ok().flatten();
    let ports = with_saved(env, http.as_deref(), https.as_deref());
    if ports != env {
        info!("Ports: {} (HTTP) and {} (HTTPS), as set on the web page's Server tab", ports.http, https_text(ports.https));
    }
    set_current(ports);
}

fn https_text(port: Option<u16>) -> String {
    port.map(|p| p.to_string()).unwrap_or_else(|| "off".into())
}

fn spawn_http(app: Router, listener: tokio::net::TcpListener, mut stop: watch::Receiver<bool>) -> JoinHandle<std::io::Result<()>> {
    tokio::spawn(async move {
        axum::serve(listener, app.into_make_service_with_connect_info::<ConnAddrs>())
            .with_graceful_shutdown(async move {
                let _ = stop.wait_for(|stopping| *stopping).await;
            })
            .await
    })
}

async fn bind_http(port: u16) -> std::io::Result<tokio::net::TcpListener> {
    tokio::net::TcpListener::bind(("0.0.0.0", port)).await
}

/// Starts listening with `app`. A port saved from the web page that cannot
/// be had any more (another program took it meanwhile) does not keep the
/// server from starting: the environment's port is used for this run.
pub async fn start(app: Router, stop: watch::Receiver<bool>) -> std::io::Result<()> {
    let mut ports = current();
    let listener = match bind_http(ports.http).await {
        Ok(listener) => listener,
        Err(e) => {
            let env = Ports::from_env();
            if env.http == ports.http {
                return Err(e);
            }
            warn!("Cannot listen on port {} (set on the web page): {}. Using port {} of the environment for now.", ports.http, e, env.http);
            ports.http = env.http;
            if ports.https == Some(ports.http) {
                ports.https = env.https;
            }
            set_current(ports);
            bind_http(ports.http).await?
        }
    };
    info!("Lunaris Server running on http://0.0.0.0:{}", ports.http);
    let http = spawn_http(app.clone(), listener, stop.clone());
    // HTTPS next to HTTP (tls.rs); stopped with the HTTP server.
    let https = match ports.https {
        Some(port) => match crate::tls::listen(port).await {
            Ok(listening) => Some(tokio::spawn(crate::tls::serve(app.clone(), listening))),
            Err(e) => {
                warn!("HTTPS disabled: {}", e);
                None
            }
        },
        None => None,
    };
    *LISTENERS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Listeners { app, stop, http, https });
    Ok(())
}

/// After the stop signal: waits for the HTTP server to end (its open
/// connections close), stops HTTPS.
pub async fn finish() -> std::io::Result<()> {
    let Some(listeners) = LISTENERS.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return Ok(());
    };
    if let Some(https) = &listeners.https {
        https.abort();
    }
    listeners.http.await.unwrap_or(Ok(()))
}

#[derive(Deserialize)]
pub struct PortsChange {
    pub http: u16,
    /// null turns HTTPS off.
    #[serde(default)]
    pub https: Option<u16>,
}

fn refused(status: StatusCode, error: &str, port: Option<u16>) -> axum::response::Response {
    (status, Json(serde_json::json!({ "error": error, "port": port }))).into_response()
}

// PUT /api/admin/server/ports
pub async fn put_ports(admin: crate::auth::AdminUser, State(state): State<Arc<SignalingState>>, Json(change): Json<PortsChange>) -> impl IntoResponse {
    let wanted = Ports { http: change.http, https: change.https };
    if !editable() {
        return refused(StatusCode::CONFLICT, "In Docker the ports are the ones the container publishes (-p): change them there", None);
    }
    if let Some(why) = refusal(wanted) {
        return refused(StatusCode::BAD_REQUEST, why, None);
    }
    let _one_at_a_time = CHANGING.lock().await;
    let before = current();
    if wanted == before {
        return Json(json()).into_response();
    }
    // The new ports first: nothing changes when one cannot be had.
    let cannot = "This port cannot be used on the server: another program has it, or the server may not use it";
    // A port that only changes sides (HTTPS takes HTTP's) is still held here.
    if wanted.https == Some(before.http) || before.https == Some(wanted.http) {
        return refused(StatusCode::BAD_REQUEST, "Swap the two ports in two steps: one of them is still in use by the other", None);
    }
    let http = if wanted.http != before.http {
        match bind_http(wanted.http).await {
            Ok(listener) => Some(listener),
            Err(e) => {
                info!("Ports: {} asked for HTTP port {}: {}", admin.username, wanted.http, e);
                return refused(StatusCode::CONFLICT, cannot, Some(wanted.http));
            }
        }
    } else {
        None
    };
    let https = match wanted.https.filter(|_| wanted.https != before.https) {
        Some(port) => match crate::tls::listen(port).await {
            Ok(listening) => Some(listening),
            Err(e) => {
                info!("Ports: {} asked for HTTPS port {}: {}", admin.username, port, e);
                return refused(StatusCode::CONFLICT, cannot, Some(port));
            }
        },
        None => None,
    };
    let saved = async {
        crate::db::set_setting(&state.db, KEY_HTTP, &wanted.http.to_string()).await?;
        crate::db::set_setting(&state.db, KEY_HTTPS, &https_text(wanted.https)).await
    };
    if let Err(e) = saved.await {
        warn!("Ports: could not be saved: {}", e);
        return refused(StatusCode::INTERNAL_SERVER_ERROR, "Internal Database Error", None);
    }
    {
        let mut listeners = LISTENERS.lock().unwrap_or_else(|e| e.into_inner());
        let Some(l) = listeners.as_mut() else {
            // Not listening through this module (never while the server runs).
            return refused(StatusCode::INTERNAL_SERVER_ERROR, "The server is stopping", None);
        };
        if let Some(listener) = http {
            let old = std::mem::replace(&mut l.http, spawn_http(l.app.clone(), listener, l.stop.clone()));
            // Stops accepting; its open connections go on (this request's too).
            old.abort();
        }
        if wanted.https != before.https {
            if let Some(old) = l.https.take() {
                old.abort();
            }
            l.https = https.map(|listening| tokio::spawn(crate::tls::serve(l.app.clone(), listening)));
        }
    }
    set_current(wanted);
    if wanted.http != before.http {
        // A quick tunnel points at the HTTP port.
        crate::public_tunnel::retarget(&state.db, wanted.http).await;
    }
    info!(
        "Ports: {} changed them from {} (HTTP) and {} (HTTPS) to {} and {}",
        admin.username,
        before.http,
        https_text(before.https),
        wanted.http,
        https_text(wanted.https)
    );
    state.audit.action(
        &admin.user_id,
        &admin.username,
        crate::audit::kind::SERVER_SETTINGS,
        None,
        serde_json::json!({ "ports": { "http": wanted.http, "https": wanted.https }, "before": { "http": before.http, "https": before.https } }),
    );
    Json(json()).into_response()
}

/// `lunaris-server reset-ports`: forgets the ports set on the web page, so
/// the server listens on the environment's again at its next start.
pub fn run_reset(args: &[String]) -> Result<(), String> {
    if !args.is_empty() {
        return Err("usage: lunaris-server reset-ports".into());
    }
    let (data, _) = crate::backup::command_data_dir(false)?;
    let db = data.join("lunaris.db");
    if !db.exists() {
        return Err(format!("{}: no database there", db.display()));
    }
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let forgotten = rt.block_on(async {
        use sqlx::ConnectOptions;
        let mut conn = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&db)
            .busy_timeout(std::time::Duration::from_secs(10))
            .connect()
            .await
            .map_err(|e| format!("{}: {}", db.display(), e))?;
        sqlx::query("DELETE FROM server_settings WHERE key IN (?, ?)")
            .bind(KEY_HTTP)
            .bind(KEY_HTTPS)
            .execute(&mut conn)
            .await
            .map(|done| done.rows_affected())
            .map_err(|e| format!("{}: {}", db.display(), e))
    })?;
    if forgotten == 0 {
        println!("No ports were set on the web page: the server uses SERVER_PORT and LUNARIS_HTTPS_PORT (8090 and 8443 when unset).");
    } else {
        println!("The ports set on the web page are forgotten. Restart the server: it listens on SERVER_PORT and LUNARIS_HTTPS_PORT again (8090 and 8443 when unset).");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_web_page_saved_wins_over_the_environment() {
        let env = Ports { http: 8090, https: Some(8443) };
        assert_eq!(with_saved(env, None, None), env);
        assert_eq!(with_saved(env, Some("9000"), None), Ports { http: 9000, https: Some(8443) });
        assert_eq!(with_saved(env, Some("9000"), Some("off")), Ports { http: 9000, https: None });
        assert_eq!(with_saved(env, None, Some(" 9443 ")), Ports { http: 8090, https: Some(9443) });
        // HTTPS off in the environment, turned on from the page.
        assert_eq!(with_saved(Ports { http: 8090, https: None }, None, Some("8443")).https, Some(8443));
        // Nonsense in the database is not a port.
        assert_eq!(with_saved(env, Some("0"), Some("many")), env);
        assert_eq!(with_saved(env, Some("70000"), Some("")), env);
    }

    #[test]
    fn two_listeners_need_two_ports() {
        assert_eq!(refusal(Ports { http: 8090, https: Some(8443) }), None);
        assert_eq!(refusal(Ports { http: 80, https: None }), None);
        assert!(refusal(Ports { http: 8443, https: Some(8443) }).is_some());
        assert!(refusal(Ports { http: 0, https: None }).is_some());
        assert!(refusal(Ports { http: 8090, https: Some(0) }).is_some());
    }

    /// The whole change against real sockets: the new port answers, the old
    /// one stops accepting, a connection that was open goes on.
    #[tokio::test]
    async fn a_new_listener_takes_over_and_open_connections_stay() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let app = Router::new().route("/", axum::routing::get(|| async { "here" }));
        let (_stop_tx, stop) = watch::channel(false);
        let old = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let old_addr = old.local_addr().unwrap();
        let old_task = spawn_http(app.clone(), old, stop.clone());
        // Open before the change (keep-alive).
        let mut open = tokio::net::TcpStream::connect(old_addr).await.unwrap();
        async fn ask(stream: &mut tokio::net::TcpStream) -> String {
            stream.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").await.unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 1024];
            while !String::from_utf8_lossy(&got).ends_with("here") {
                let n = tokio::time::timeout(std::time::Duration::from_secs(5), stream.read(&mut buf)).await.unwrap().unwrap();
                assert!(n > 0, "closed");
                got.extend_from_slice(&buf[..n]);
            }
            String::from_utf8_lossy(&got).into_owned()
        }
        assert!(ask(&mut open).await.starts_with("HTTP/1.1 200"));

        let new = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let new_addr = new.local_addr().unwrap();
        let _new_task = spawn_http(app, new, stop);
        old_task.abort();
        let _ = old_task.await;

        assert!(ask(&mut open).await.starts_with("HTTP/1.1 200"), "the open connection still answers");
        assert!(ask(&mut tokio::net::TcpStream::connect(new_addr).await.unwrap()).await.starts_with("HTTP/1.1 200"));
        assert!(tokio::net::TcpStream::connect(old_addr).await.is_err(), "the old port no longer accepts");
    }
}

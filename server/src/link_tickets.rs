//! One-time tickets for `lunaris://connect` links. The web page asks for a
//! ticket for one computer and puts it in the link instead of its sign-in
//! token (a link ends up on a command line, where other processes and logs
//! see it). The desktop app trades the ticket for a token that opens only
//! that computer (`auth::create_host_jwt`) and lasts one sitting.
//!
//! A ticket lasts a minute and works once; only its SHA-256 is stored.
//!
//! The web page that made a ticket can ask what became of it
//! (`/api/links/status`): still waiting (no desktop app took the link: it
//! may not be installed), or opened, and by which version of the app (an
//! old one is told to update). What opened a ticket is remembered for a few
//! minutes, in memory only.

use std::sync::Arc;

use axum::{
    extract::{ConnectInfo, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use sqlx::SqlitePool;
use tracing::{error, info};

use crate::{
    auth::AuthenticatedUser,
    security,
    signaling::{ConnAddrs, SignalingState},
};

pub const TICKET_PREFIX: &str = "lct_";
/// Seconds a ticket can wait for the desktop app.
pub const TICKET_TTL_SECS: i64 = 60;
/// Unused tickets one user may have at a time.
const MAX_LIVE_TICKETS_PER_USER: i64 = 20;
/// Longer input is not a ticket (prefix + 64 hex characters).
const MAX_TICKET_LEN: usize = 128;

const EXPIRED: &str = "This link has expired or was already used. Open it again from the web page.";

#[derive(Deserialize)]
pub struct TicketRequest {
    pub host_id: String,
    /// A source of that host (sources.rs); none = the host's own screen.
    #[serde(default)]
    pub source_id: Option<String>,
}

#[derive(Deserialize)]
pub struct RedeemRequest {
    pub ticket: String,
    /// The desktop app's version and system (apps from 0.9.3 say them).
    #[serde(default)]
    pub client_version: Option<String>,
    #[serde(default)]
    pub client_os: Option<String>,
}

#[derive(Deserialize)]
pub struct StatusRequest {
    pub ticket: String,
}

/// A ticket the desktop app opened: whose it was, and what the app said of
/// itself.
struct Opened {
    user_id: String,
    at: std::time::Instant,
    client_version: Option<String>,
    client_os: Option<String>,
}

/// How long an opened ticket is remembered for `/api/links/status`.
const OPENED_KEEP: std::time::Duration = std::time::Duration::from_secs(300);
/// Opened tickets remembered at once (the oldest go first).
const OPENED_MAX: usize = 2000;

/// Opened tickets by their SHA-256.
static OPENED: std::sync::Mutex<Option<std::collections::HashMap<String, Opened>>> = std::sync::Mutex::new(None);

/// What a desktop app says of itself, as far as it is kept: a short version
/// ("0.9.3") or system name ("linux"), nothing else.
fn app_word(value: Option<&str>) -> Option<String> {
    let v = value?.trim();
    let ok = !v.is_empty() && v.len() <= 32 && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'));
    ok.then(|| v.to_string())
}

fn remember_opened(ticket: &str, user_id: &str, client_version: Option<&str>, client_os: Option<&str>) {
    let now = std::time::Instant::now();
    let mut guard = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(Default::default);
    map.retain(|_, o| now.duration_since(o.at) < OPENED_KEEP);
    if map.len() >= OPENED_MAX {
        if let Some(oldest) = map.iter().min_by_key(|(_, o)| o.at).map(|(k, _)| k.clone()) {
            map.remove(&oldest);
        }
    }
    map.insert(
        security::sha256_hex(ticket),
        Opened { user_id: user_id.to_string(), at: now, client_version: app_word(client_version), client_os: app_word(client_os) },
    );
}

/// POST /api/links/status `{ticket}` → `{state, client_version?, client_os?,
/// latest_version}` for the signed-in user's own ticket. `state` is
/// "waiting" (no desktop app has taken the link yet), "opened" (one did:
/// `client_version` is what it said, absent from apps before 0.9.3) or
/// "expired". `latest_version` is this server's version, which the desktop
/// app is released with.
pub async fn ticket_status(
    user: AuthenticatedUser,
    State(state): State<Arc<SignalingState>>,
    Json(req): Json<StatusRequest>,
) -> Response {
    let ticket = req.ticket.trim();
    if ticket.len() > MAX_TICKET_LEN || !ticket.starts_with(TICKET_PREFIX) {
        return error(StatusCode::BAD_REQUEST, "Not a link ticket");
    }
    let hash = security::sha256_hex(ticket);
    let mut body = serde_json::json!({ "state": "expired", "latest_version": env!("CARGO_PKG_VERSION") });
    {
        let guard = OPENED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(o) = guard.as_ref().and_then(|m| m.get(&hash)).filter(|o| o.user_id == user.user_id && o.at.elapsed() < OPENED_KEEP) {
            body["state"] = "opened".into();
            if let Some(v) = &o.client_version {
                body["client_version"] = v.clone().into();
            }
            if let Some(os) = &o.client_os {
                body["client_os"] = os.clone().into();
            }
            return (StatusCode::OK, Json(body)).into_response();
        }
    }
    let waiting: Result<Option<i64>, _> =
        sqlx::query_scalar("SELECT 1 FROM link_tickets WHERE ticket_hash = ? AND user_id = ? AND expires_at > ?")
            .bind(&hash)
            .bind(&user.user_id)
            .bind(now_secs())
            .fetch_optional(&state.db)
            .await;
    match waiting {
        Ok(Some(_)) => body["state"] = "waiting".into(),
        Ok(None) => {}
        Err(e) => return db_error(e),
    }
    (StatusCode::OK, Json(body)).into_response()
}

fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(serde_json::json!({ "error": message }))).into_response()
}

fn db_error(e: sqlx::Error) -> Response {
    error!("Database error: {}", e);
    error(StatusCode::INTERNAL_SERVER_ERROR, "Internal Database Error")
}

fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

/// A new ticket: the prefix and 32 random bytes as hex.
fn new_ticket() -> String {
    format!("{TICKET_PREFIX}{}", security::random_hex(32))
}

async fn purge_expired(db: &SqlitePool, now: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM link_tickets WHERE expires_at <= ?").bind(now).execute(db).await?;
    Ok(())
}

/// POST /api/links/ticket `{host_id, source_id?}` → `{ticket}`: for a
/// computer the signed-in user may use, or one of its sources.
pub async fn create_ticket(
    user: AuthenticatedUser,
    State(state): State<Arc<SignalingState>>,
    headers: axum::http::HeaderMap,
    Json(req): Json<TicketRequest>,
) -> Response {
    let host_id = req.host_id.trim();
    if host_id.is_empty() || host_id.len() > security::MAX_AGENT_FIELD {
        return error(StatusCode::BAD_REQUEST, "Not a valid computer");
    }
    let source_id = req.source_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if source_id.is_some_and(|s| s.len() > security::MAX_AGENT_FIELD) {
        return error(StatusCode::BAD_REQUEST, "Not a valid computer");
    }
    if !security::may_use_host(&state.db, &user.user_id, host_id).await {
        return error(StatusCode::FORBIDDEN, "You don't have access to this computer.");
    }
    // A source the host has (its sources are open to whoever may use it).
    if let Some(source_id) = source_id {
        let known: Result<Option<i64>, _> =
            sqlx::query_scalar("SELECT 1 FROM host_sources WHERE host_id = ? AND source_id = ?")
                .bind(host_id)
                .bind(source_id)
                .fetch_optional(&state.db)
                .await;
        match known {
            Ok(Some(_)) => {}
            Ok(None) => return error(StatusCode::NOT_FOUND, "No such computer"),
            Err(e) => return db_error(e),
        }
    }
    match issue(&state.db, &user.user_id, host_id, source_id, now_secs()).await {
        Ok(Some(ticket)) => {
            let mut body = serde_json::json!({ "ticket": ticket });
            // The server's own self-signed certificate: the desktop app
            // accepts it by this fingerprint when the link is for this
            // server's HTTPS port (client-qml server_cert.rs).
            if let Some(cert) = crate::tls::served_cert_sha256().filter(|_| crate::tls::self_signed()) {
                body["cert_sha256"] = cert.into();
            }
            // The page was opened at this server's Lunadesk address: the app
            // connects there with TLS inside the tunnel, to this server's
            // own certificate whatever signed it (client-qml server_cert.rs).
            let host = headers.get(axum::http::header::HOST).and_then(|h| h.to_str().ok()).unwrap_or_default();
            if let (Some(cert), true) = (crate::tls::served_cert_sha256(), crate::lunadesk::is_own_address(host).await) {
                body["cert_sha256"] = cert.into();
                body["via"] = "lunadesk".into();
            }
            (StatusCode::OK, Json(body)).into_response()
        }
        Ok(None) => error(StatusCode::TOO_MANY_REQUESTS, "Too many links opened at once. Try again in a minute."),
        Err(e) => db_error(e),
    }
}

/// Stores a ticket for `user_id` and `host_id` (`source_id` of it); None
/// when the user already has too many unused ones.
async fn issue(
    db: &SqlitePool,
    user_id: &str,
    host_id: &str,
    source_id: Option<&str>,
    now: i64,
) -> Result<Option<String>, sqlx::Error> {
    purge_expired(db, now).await?;
    let live: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM link_tickets WHERE user_id = ?")
        .bind(user_id)
        .fetch_one(db)
        .await?;
    if live >= MAX_LIVE_TICKETS_PER_USER {
        return Ok(None);
    }
    let version = crate::auth::token_version(db, user_id).await?;
    let ticket = new_ticket();
    sqlx::query(
        "INSERT INTO link_tickets (ticket_hash, user_id, host_id, source_id, token_version, expires_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(security::sha256_hex(&ticket))
    .bind(user_id)
    .bind(host_id)
    .bind(source_id)
    .bind(version)
    .bind(now + TICKET_TTL_SECS)
    .execute(db)
    .await?;
    Ok(Some(ticket))
}

/// What a good ticket was for.
#[derive(Debug, PartialEq, Eq)]
struct Redeemed {
    user_id: String,
    host_id: String,
    source_id: Option<String>,
    token_version: i64,
}

/// Uses up a ticket (whether or not it is still good: it is gone either way).
async fn consume(db: &SqlitePool, ticket: &str, now: i64) -> Result<Option<Redeemed>, sqlx::Error> {
    purge_expired(db, now).await?;
    let row: Option<(String, String, Option<String>, i64, i64)> = sqlx::query_as(
        "DELETE FROM link_tickets WHERE ticket_hash = ? RETURNING user_id, host_id, source_id, token_version, expires_at",
    )
    .bind(security::sha256_hex(ticket))
    .fetch_optional(db)
    .await?;
    Ok(row
        .filter(|(.., expires_at)| *expires_at > now)
        .map(|(user_id, host_id, source_id, token_version, _)| Redeemed { user_id, host_id, source_id, token_version }))
}

/// POST /api/links/redeem `{ticket}` → `{token, account}` (no sign-in: the
/// ticket is the proof). The token opens only the ticket's computer (or
/// source); `account` is the username it signs in as, so the desktop app
/// can tie what it trusts to that account.
pub async fn redeem_ticket(
    State(state): State<Arc<SignalingState>>,
    ConnectInfo(addrs): ConnectInfo<ConnAddrs>,
    headers: axum::http::HeaderMap,
    Json(req): Json<RedeemRequest>,
) -> Response {
    let instant = std::time::Instant::now();
    let ip_key = security::client_limit_key(addrs.remote.ip(), &headers);
    // Taken before anything is awaited: requests sent at once count too.
    let Some(attempt) = state.link_ticket_limit.try_begin(&ip_key, instant) else {
        return error(StatusCode::TOO_MANY_REQUESTS, "Too many tries. Try again in a few minutes.");
    };
    let ticket = req.ticket.trim();
    let well_formed = ticket.len() <= MAX_TICKET_LEN && ticket.starts_with(TICKET_PREFIX);
    let redeemed = if well_formed {
        match consume(&state.db, ticket, now_secs()).await {
            Ok(r) => r,
            Err(e) => return db_error(e),
        }
    } else {
        None
    };
    let Some(r) = redeemed else {
        attempt.fail();
        return error(StatusCode::UNAUTHORIZED, EXPIRED);
    };
    attempt.succeed();
    // A desktop app took the link: the web page that made it is told so,
    // whatever comes of the sign-in below.
    remember_opened(ticket, &r.user_id, req.client_version.as_deref(), req.client_os.as_deref());

    // The account as login checks it: it must still exist and be active,
    // and nothing may have ended its sessions (new password, two-factor
    // turned off or reset) since the ticket was made. Two-factor sign-in
    // itself was passed by the session that asked for the ticket.
    let user: Option<(String, String, i64, i64)> = match sqlx::query_as(
        "SELECT username, COALESCE(role, 'user'), is_active, token_version FROM users WHERE id = ?",
    )
    .bind(&r.user_id)
    .fetch_optional(&state.db)
    .await
    {
        Ok(u) => u,
        Err(e) => return db_error(e),
    };
    let Some((username, role, _, version)) =
        user.filter(|(_, _, active, version)| *active != 0 && *version == r.token_version)
    else {
        return error(StatusCode::UNAUTHORIZED, EXPIRED);
    };
    // Access to the computer may have been taken away in the meantime.
    if !security::may_use_host(&state.db, &r.user_id, &r.host_id).await {
        return error(StatusCode::FORBIDDEN, "You don't have access to this computer.");
    }
    match crate::auth::create_host_jwt(&r.user_id, &username, &role, version, &r.host_id, r.source_id.as_deref()) {
        Ok(token) => {
            info!("Link ticket used by {} for computer {}", username, r.host_id);
            state.audit.record(crate::audit::Event {
                kind: crate::audit::kind::LINK_OPENED,
                user_id: Some(r.user_id.clone()),
                username: Some(username.clone()),
                host_id: Some(r.host_id.clone()),
                ip: Some(security::canonical_ip(security::client_ip(addrs.remote.ip(), &headers)).to_string()),
                detail: r.source_id.as_ref().map(|s| serde_json::json!({ "source_id": s })).unwrap_or_default(),
                ..Default::default()
            });
            (StatusCode::OK, Json(serde_json::json!({ "token": token, "account": username }))).into_response()
        }
        Err(e) => {
            error!("Token error: {}", e);
            error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to generate token")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::FromRequestParts;

    async fn state() -> Arc<SignalingState> {
        let db = security::tests::test_db().await;
        for (id, name, role, active) in [("u1", "alice", "user", 1), ("u2", "carol", "user", 1), ("boss", "boss", "admin", 1)] {
            sqlx::query("INSERT INTO users (id, username, password_hash, role, is_active) VALUES (?, ?, 'x', ?, ?)")
                .bind(id)
                .bind(name)
                .bind(role)
                .bind(active)
                .execute(&db)
                .await
                .unwrap();
        }
        for sql in [
            "INSERT INTO hosts (id, name, status) VALUES ('h1', 'H1', 'Online'), ('h2', 'H2', 'Online')",
            "INSERT INTO groups (id, name) VALUES ('g1', 'G1')",
            "INSERT INTO host_groups (host_id, group_id) VALUES ('h1', 'g1')",
            "INSERT INTO user_groups (user_id, group_id) VALUES ('u1', 'g1')",
            "INSERT INTO host_sources (host_id, source_id, name, connector, connector_name) VALUES ('h1', 's1', 'S1', 'rdp', 'RDP')",
        ] {
            sqlx::query(sql).execute(&db).await.unwrap();
        }
        Arc::new(SignalingState::new(db, "t".into(), None))
    }

    fn user(id: &str) -> AuthenticatedUser {
        AuthenticatedUser { user_id: id.into(), username: id.into(), role: "user".into() }
    }

    async fn ask(state: &Arc<SignalingState>, uid: &str, host: &str) -> (StatusCode, serde_json::Value) {
        ask_source(state, uid, host, None).await
    }

    async fn ask_source(state: &Arc<SignalingState>, uid: &str, host: &str, source: Option<&str>) -> (StatusCode, serde_json::Value) {
        let req = TicketRequest { host_id: host.into(), source_id: source.map(str::to_string) };
        body(create_ticket(user(uid), State(state.clone()), axum::http::HeaderMap::new(), Json(req)).await).await
    }

    async fn body(r: Response) -> (StatusCode, serde_json::Value) {
        let status = r.status();
        let bytes = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null))
    }

    async fn redeem_from(state: &Arc<SignalingState>, ip: &str, ticket: &str) -> (StatusCode, serde_json::Value) {
        let addrs = ConnAddrs { local: None, remote: format!("{ip}:5000").parse().unwrap() };
        let r = redeem_ticket(
            State(state.clone()),
            ConnectInfo(addrs),
            axum::http::HeaderMap::new(),
            Json(RedeemRequest { ticket: ticket.into(), client_version: None, client_os: None }),
        )
        .await;
        body(r).await
    }

    async fn status(state: &Arc<SignalingState>, uid: &str, ticket: &str) -> serde_json::Value {
        body(ticket_status(user(uid), State(state.clone()), Json(StatusRequest { ticket: ticket.into() })).await).await.1
    }

    #[tokio::test]
    async fn the_page_learns_what_became_of_its_ticket() {
        let state = state().await;
        let (_, made) = ask(&state, "u1", "h1").await;
        let ticket = made["ticket"].as_str().unwrap().to_string();
        // No desktop app took the link yet (it may not be installed).
        let s = status(&state, "u1", &ticket).await;
        assert_eq!(s["state"], "waiting");
        assert_eq!(s["latest_version"], env!("CARGO_PKG_VERSION"));
        // Someone else's ticket says nothing.
        assert_eq!(status(&state, "u2", &ticket).await["state"], "expired");

        let addrs = ConnAddrs { local: None, remote: "192.0.2.9:5000".parse().unwrap() };
        let req = RedeemRequest { ticket: ticket.clone(), client_version: Some("0.9.2".into()), client_os: Some("linux".into()) };
        let r = redeem_ticket(State(state.clone()), ConnectInfo(addrs), axum::http::HeaderMap::new(), Json(req)).await;
        assert_eq!(r.status(), StatusCode::OK);
        let s = status(&state, "u1", &ticket).await;
        assert_eq!((s["state"].as_str(), s["client_version"].as_str(), s["client_os"].as_str()), (Some("opened"), Some("0.9.2"), Some("linux")));
        assert_eq!(status(&state, "u2", &ticket).await["state"], "expired");

        // An app from before it said its version; and one that says nonsense.
        let (_, made) = ask(&state, "u1", "h1").await;
        let old = made["ticket"].as_str().unwrap().to_string();
        assert_eq!(redeem(&state, &old).await.0, StatusCode::OK);
        let s = status(&state, "u1", &old).await;
        assert_eq!(s["state"], "opened");
        assert!(s.get("client_version").is_none());
        assert_eq!(app_word(Some("<script>")), None);
        assert_eq!(app_word(Some(&"1".repeat(40))), None);
        assert_eq!(app_word(Some(" 1.0.0-rc.1 ")).as_deref(), Some("1.0.0-rc.1"));

        // Never made, or not a ticket.
        assert_eq!(status(&state, "u1", &format!("{TICKET_PREFIX}{}", "0".repeat(64))).await["state"], "expired");
        let r = ticket_status(user("u1"), State(state.clone()), Json(StatusRequest { ticket: "nope".into() })).await;
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    }

    async fn redeem(state: &Arc<SignalingState>, ticket: &str) -> (StatusCode, serde_json::Value) {
        redeem_from(state, "192.0.2.1", ticket).await
    }

    async fn ticket_for(state: &Arc<SignalingState>, uid: &str, host: &str) -> String {
        let (status, b) = ask(state, uid, host).await;
        assert_eq!(status, StatusCode::OK, "{b}");
        b["ticket"].as_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn issue_stores_only_a_hash_and_redeems_once() {
        let state = state().await;
        let ticket = ticket_for(&state, "u1", "h1").await;
        assert!(ticket.starts_with(TICKET_PREFIX));
        assert_eq!(ticket.len(), TICKET_PREFIX.len() + 64);
        assert!(ticket.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'), "URL-safe");
        let stored: Vec<String> = sqlx::query_scalar("SELECT ticket_hash FROM link_tickets").fetch_all(&state.db).await.unwrap();
        assert_eq!(stored, vec![security::sha256_hex(&ticket)]);

        let (status, b) = redeem(&state, &ticket).await;
        assert_eq!(status, StatusCode::OK, "{b}");
        let claims = crate::auth::verify_jwt(b["token"].as_str().unwrap()).unwrap();
        assert_eq!(claims.sub, "u1");
        assert_eq!(claims.host.as_deref(), Some("h1"));
        assert_eq!(claims.source, None);
        // The account it signs in as, for the desktop app.
        assert_eq!(b["account"], "alice");

        // Single use.
        assert_eq!(redeem(&state, &ticket).await.0, StatusCode::UNAUTHORIZED);
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM link_tickets").fetch_one(&state.db).await.unwrap();
        assert_eq!(left, 0);
    }

    #[tokio::test]
    async fn a_source_ticket_names_that_source() {
        let state = state().await;
        let (status, b) = ask_source(&state, "u1", "h1", Some("s1")).await;
        assert_eq!(status, StatusCode::OK, "{b}");
        let (status, b) = redeem(&state, b["ticket"].as_str().unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{b}");
        let claims = crate::auth::verify_jwt(b["token"].as_str().unwrap()).unwrap();
        assert_eq!((claims.host.as_deref(), claims.source.as_deref()), (Some("h1"), Some("s1")));
        // A source the host doesn't have, or of a host the user may not use.
        assert_eq!(ask_source(&state, "u1", "h1", Some("s9")).await.0, StatusCode::NOT_FOUND);
        assert_eq!(ask_source(&state, "u2", "h1", Some("s1")).await.0, StatusCode::FORBIDDEN);
        assert_eq!(ask_source(&state, "u1", "h1", Some(&"s".repeat(200))).await.0, StatusCode::BAD_REQUEST);
        // Blank = the host's own screen.
        assert_eq!(ask_source(&state, "u1", "h1", Some(" ")).await.0, StatusCode::OK);
    }

    #[tokio::test]
    async fn only_for_computers_the_user_may_use() {
        let state = state().await;
        assert_eq!(ask(&state, "u1", "h2").await.0, StatusCode::FORBIDDEN);
        assert_eq!(ask(&state, "u2", "h1").await.0, StatusCode::FORBIDDEN);
        assert_eq!(ask(&state, "u1", "").await.0, StatusCode::BAD_REQUEST);
        assert_eq!(ask(&state, "u1", &"h".repeat(200)).await.0, StatusCode::BAD_REQUEST);
        // Access taken away before the ticket is used.
        let ticket = ticket_for(&state, "u1", "h1").await;
        sqlx::query("DELETE FROM user_groups WHERE user_id = 'u1'").execute(&state.db).await.unwrap();
        assert_eq!(redeem(&state, &ticket).await.0, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn expired_tickets_fail_and_are_purged() {
        let state = state().await;
        let now = now_secs();
        let old = issue(&state.db, "u1", "h1", None, now - TICKET_TTL_SECS - 1).await.unwrap().unwrap();
        let fresh = issue(&state.db, "u1", "h1", None, now).await.unwrap().unwrap();
        // Exactly at expiry it is no longer good.
        assert_eq!(consume(&state.db, &fresh, now + TICKET_TTL_SECS).await.unwrap(), None);
        assert_eq!(redeem(&state, &old).await.0, StatusCode::UNAUTHORIZED);
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM link_tickets").fetch_one(&state.db).await.unwrap();
        assert_eq!(left, 0);
        // A good one just before expiry.
        let t = issue(&state.db, "u1", "h1", Some("s1"), now).await.unwrap().unwrap();
        let r = consume(&state.db, &t, now + TICKET_TTL_SECS - 1).await.unwrap().unwrap();
        assert_eq!(r, Redeemed { user_id: "u1".into(), host_id: "h1".into(), source_id: Some("s1".into()), token_version: 0 });
    }

    #[tokio::test]
    async fn disabled_or_signed_out_users_cannot_redeem() {
        let state = state().await;
        let t = ticket_for(&state, "u1", "h1").await;
        sqlx::query("UPDATE users SET is_active = 0 WHERE id = 'u1'").execute(&state.db).await.unwrap();
        assert_eq!(redeem(&state, &t).await.0, StatusCode::UNAUTHORIZED);
        sqlx::query("UPDATE users SET is_active = 1 WHERE id = 'u1'").execute(&state.db).await.unwrap();
        // Sessions ended (new password, two-factor off) after the ticket was made.
        let t = ticket_for(&state, "u1", "h1").await;
        crate::auth::revoke_sessions(&state, "u1").await.unwrap();
        assert_eq!(redeem(&state, &t).await.0, StatusCode::UNAUTHORIZED);
        // Deleted user: the ticket goes with it.
        let t = ticket_for(&state, "u1", "h1").await;
        sqlx::query("DELETE FROM users WHERE id = 'u1'").execute(&state.db).await.unwrap();
        assert_eq!(redeem(&state, &t).await.0, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn issuing_and_guessing_are_limited() {
        let state = state().await;
        for _ in 0..MAX_LIVE_TICKETS_PER_USER {
            ticket_for(&state, "u1", "h1").await;
        }
        assert_eq!(ask(&state, "u1", "h1").await.0, StatusCode::TOO_MANY_REQUESTS);
        // Others are not affected.
        ticket_for(&state, "boss", "h2").await;

        let good = ticket_for(&state, "boss", "h1").await;
        for _ in 0..10 {
            assert_eq!(redeem_from(&state, "192.0.2.9", "lct_nope").await.0, StatusCode::UNAUTHORIZED);
        }
        assert_eq!(redeem_from(&state, "192.0.2.9", &good).await.0, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(redeem_from(&state, "192.0.2.10", &"x".repeat(5000)).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(redeem_from(&state, "192.0.2.10", &good).await.0, StatusCode::OK);
    }

    /// Guesses sent at once: at most the limit of them reach the database.
    #[tokio::test]
    async fn concurrent_guesses_are_limited() {
        let state = state().await;
        let guesses = (0..40).map(|i| {
            let state = state.clone();
            async move { redeem_from(&state, "192.0.2.77", &format!("lct_{i:064}")).await.0 }
        });
        let codes = futures_util::future::join_all(guesses).await;
        let evaluated = codes.iter().filter(|c| **c == StatusCode::UNAUTHORIZED).count();
        let refused = codes.iter().filter(|c| **c == StatusCode::TOO_MANY_REQUESTS).count();
        assert!(evaluated <= 10, "{evaluated} guesses were checked");
        assert_eq!(evaluated + refused, 40);
        let good = ticket_for(&state, "boss", "h1").await;
        assert_eq!(redeem_from(&state, "192.0.2.77", &good).await.0, StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn a_host_token_opens_no_http_api() {
        let state = state().await;
        let t = ticket_for(&state, "boss", "h1").await;
        let token = redeem(&state, &t).await.1["token"].as_str().unwrap().to_string();
        let mut parts = axum::http::Request::builder()
            .header("Authorization", format!("Bearer {token}"))
            .body(())
            .unwrap()
            .into_parts()
            .0;
        let refused = AuthenticatedUser::from_request_parts(&mut parts, &state).await.err().unwrap();
        assert_eq!(refused.0, StatusCode::FORBIDDEN);
        assert!(crate::auth::AdminUser::from_request_parts(&mut parts, &state).await.is_err());
        // And it can't make more tickets (that takes an AuthenticatedUser).
    }
}

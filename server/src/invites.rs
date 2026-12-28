//! One-time invite links: someone without an account watches (or controls)
//! one computer for a while.
//!
//! Administrators create a link for a computer
//! (POST /api/hosts/{id}/invites; listing and revoking are theirs too): how
//! long it lasts, how many people may
//! open it, whether they may control the computer, and whether the person
//! at the computer must accept them first (on by default). Only the
//! token's SHA-256 is kept; the link carries the token after `#`, so it is
//! in no server log and no Referer.
//!
//! Opening it (POST /api/invites/redeem with the token and a name) makes a
//! guest: a sign-in token for that one computer (`Claims::host`), refused
//! by every other API like a link ticket's, whose subject is
//! `invite:<invite id>:<guest id>`. A guest never signs a browser into an
//! account (the web page keeps the token for the tab only).
//!
//! A guest's access (`guest_access`) lasts while the invite is not revoked,
//! not expired, and its creator may still use the computer: revoking it, its
//! end, or the creator losing access ends the guests' sessions
//! (`end_sessions_without_access`, also run by `start_sweeper`). Guests get
//! no file transfer, and a view-only guest's input never reaches the
//! computer (the agent drops it: `IncomingSession::view_only`); computers
//! whose agent cannot do that (`AgentBuild::guests`) cannot be shared.

use std::sync::Arc;
use std::time::Duration;

use axum::{
    extract::{ConnectInfo, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::SqlitePool;
use tracing::{error, info};

use crate::auth::AdminUser;
use crate::security::{self, HostAccess};
use crate::signaling::{ConnAddrs, SignalingState};

pub const TOKEN_PREFIX: &str = "lnv_";
const MAX_TOKEN_LEN: usize = 128;
/// Subject prefix of a guest's sign-in.
pub const GUEST_PREFIX: &str = "invite:";
/// How long an invite may last, in minutes.
pub const MIN_MINUTES: i64 = 5;
pub const MAX_MINUTES: i64 = 7 * 24 * 60;
/// How many people may open one invite.
pub const MAX_USES: i64 = 20;
/// Invites one user may have running at once.
const MAX_LIVE_PER_USER: i64 = 20;
const MAX_LABEL: usize = 64;
/// Ended invites are deleted this long after their end.
const PURGE_AFTER_SECS: i64 = 7 * 86_400;

/// Longest guest name kept, in characters.
pub const MAX_GUEST_NAME: usize = 24;
/// Longest creator name in a guest's label, in characters.
const MAX_CREATOR_NAME: usize = 20;

/// A name a guest typed, as it is kept and shown: no control or
/// direction-changing characters (which can make text read backwards in
/// the question at the computer), runs of spaces made one, short.
pub fn clean_guest_name(name: &str) -> String {
    // Direction marks and invisible ones, the Arabic letter mark U+061C too
    // (issue #11): none may turn the question around or hide a part of it.
    let bidi = |c: char| matches!(c, '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}');
    let words: Vec<&str> = name.split(|c: char| c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    words
        .join(" ")
        .chars()
        .filter(|&c| !c.is_control() && !bidi(c))
        // The name is shown in double quotes (label_for): none inside it.
        .map(|c| if c == '"' { '\'' } else { c })
        .take(MAX_GUEST_NAME)
        .collect::<String>()
        .trim()
        .to_string()
}

/// What the person at the computer is shown for a guest. "Guest" and what
/// it may do come first, so no name can push them out of the question (the
/// agent shows at most 64 characters of a name) or pass for a user of the
/// server; the name is in quotes, so "Ann, view only" cannot read as what a
/// guest who may control may do (issue #11).
pub fn label_for(name: &str, creator: Option<&str>, view_only: bool) -> String {
    let may = if view_only { "view only" } else { "may control" };
    match creator {
        Some(c) => format!("Guest ({}) \"{}\", invited by {}", may, name, c.chars().take(MAX_CREATOR_NAME).collect::<String>()),
        None => format!("Guest ({}) \"{}\"", may, name),
    }
}

/// Whether `user_id` is a guest's (`invite:<invite>:<guest>`).
pub fn is_guest(user_id: &str) -> bool {
    user_id.starts_with(GUEST_PREFIX)
}

/// The invite id of a guest's subject.
fn invite_of(user_id: &str) -> Option<&str> {
    let rest = user_id.strip_prefix(GUEST_PREFIX)?;
    let (invite, guest) = rest.split_once(':')?;
    (!invite.is_empty() && !guest.is_empty()).then_some(invite)
}

fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

fn hash(token: &str) -> String {
    security::sha256_hex(token)
}

/// What a guest may do, from its invite.
#[derive(Debug, Clone, PartialEq)]
pub struct Terms {
    pub host_id: String,
    pub allow_control: bool,
    pub ask_first: bool,
    /// What the person at the computer is shown: "Guest Ann (invited by bob)".
    pub label: String,
}

#[derive(sqlx::FromRow)]
struct InviteRow {
    host_id: String,
    created_by: String,
    allow_control: bool,
    ask_first: bool,
    expires_at: i64,
    revoked: bool,
}

async fn invite_row(db: &SqlitePool, invite_id: &str) -> Result<Option<InviteRow>, sqlx::Error> {
    sqlx::query_as("SELECT host_id, created_by, allow_control, ask_first, expires_at, revoked FROM invites WHERE id = ?")
        .bind(invite_id)
        .fetch_optional(db)
        .await
}

/// The computer a guest may use now, if any (security::host_access).
pub async fn guest_access(db: &SqlitePool, user_id: &str) -> Result<HostAccess, sqlx::Error> {
    let Some(invite_id) = invite_of(user_id) else { return Ok(HostAccess::None) };
    let Some(row) = invite_row(db, invite_id).await? else { return Ok(HostAccess::None) };
    if row.revoked || now_secs() >= row.expires_at || is_guest(&row.created_by) {
        return Ok(HostAccess::None);
    }
    // The creator must still be allowed to use it.
    if !Box::pin(security::host_access(db, &row.created_by)).await?.allows(&row.host_id) {
        return Ok(HostAccess::None);
    }
    Ok(HostAccess::Some(std::iter::once(row.host_id).collect()))
}

/// A guest's name and its creator's: "Guest Ann (invited by bob)".
pub async fn guest_label(db: &SqlitePool, user_id: &str) -> Option<String> {
    let invite_id = invite_of(user_id)?;
    let guest_id = user_id.rsplit(':').next()?;
    let (name, creator, control): (String, Option<String>, bool) = sqlx::query_as(
        "SELECT g.name, u.username, i.allow_control FROM invite_guests g JOIN invites i ON i.id = g.invite_id
         LEFT JOIN users u ON u.id = i.created_by WHERE g.id = ? AND g.invite_id = ?",
    )
    .bind(guest_id)
    .bind(invite_id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()?;
    Some(match creator {
        Some(c) => label_for(&name, Some(&c), !control),
        None => label_for(&name, None, !control),
    })
}

/// What a guest may do in a session it asks for (None: not a guest, or no
/// longer allowed).
pub async fn terms(db: &SqlitePool, user_id: &str) -> Option<Terms> {
    let invite_id = invite_of(user_id)?;
    let row = invite_row(db, invite_id).await.ok()??;
    if !guest_access(db, user_id).await.ok()?.allows(&row.host_id) {
        return None;
    }
    let label = guest_label(db, user_id).await.unwrap_or_else(|| "A guest".into());
    Some(Terms { host_id: row.host_id, allow_control: row.allow_control, ask_first: row.ask_first, label })
}

/// Whether the agent of `host_id` takes guests (says `AgentBuild::guests`).
pub(crate) async fn takes_guests(db: &SqlitePool, host_id: &str) -> bool {
    sqlx::query_scalar::<_, Option<bool>>("SELECT agent_guests FROM hosts WHERE id = ?")
        .bind(host_id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .flatten()
        == Some(true)
}

/// Every 30 s: guests whose invite ended lose their sessions; hourly, ended
/// invites are deleted.
pub fn start_sweeper(state: Arc<SignalingState>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(30));
        // None: not yet. (Not "an hour ago": on Windows the clock starts with
        // the computer, and there is no such moment in its first hour.)
        let mut purged_at: Option<std::time::Instant> = None;
        loop {
            tick.tick().await;
            // Invites ended a week ago go, with their guests (the access log
            // keeps what happened).
            if purged_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(3600)) {
                purged_at = Some(std::time::Instant::now());
                let cutoff = now_secs() - PURGE_AFTER_SECS;
                let _ = sqlx::query("DELETE FROM invite_guests WHERE invite_id IN (SELECT id FROM invites WHERE expires_at < ?)")
                    .bind(cutoff)
                    .execute(&state.db)
                    .await;
                let _ = sqlx::query("DELETE FROM invites WHERE expires_at < ?").bind(cutoff).execute(&state.db).await;
            }
            let any_guest = state.client_connections.read().unwrap().values().any(|u| is_guest(u));
            if any_guest {
                crate::signaling::end_sessions_without_access(&state).await;
            }
        }
    });
}

fn refused(status: StatusCode, code: &str, message: &str) -> Response {
    (status, Json(json!({ "error": message, "code": code }))).into_response()
}

fn db_error(e: sqlx::Error) -> Response {
    error!("Database error: {}", e);
    refused(StatusCode::INTERNAL_SERVER_ERROR, "database", "Internal Database Error")
}

#[derive(Deserialize)]
pub struct CreateBody {
    #[serde(default)]
    pub label: String,
    pub minutes: i64,
    #[serde(default = "one")]
    pub max_uses: i64,
    #[serde(default)]
    pub allow_control: bool,
    #[serde(default = "yes")]
    pub ask_first: bool,
}

fn one() -> i64 {
    1
}
fn yes() -> bool {
    true
}

/// POST /api/hosts/{id}/invites
pub async fn create(user: AdminUser, Path(host_id): Path<String>, State(state): State<Arc<SignalingState>>, Json(body): Json<CreateBody>) -> Response {
    if state.gateway.is_gateway(&host_id) || host_id.starts_with("address:") {
        return refused(StatusCode::CONFLICT, "not_supported", "This computer cannot be shared with an invite.");
    }
    if !(MIN_MINUTES..=MAX_MINUTES).contains(&body.minutes) || !(1..=MAX_USES).contains(&body.max_uses) {
        return refused(StatusCode::BAD_REQUEST, "invalid", "Choose how long the link lasts and how many people may open it.");
    }
    if !takes_guests(&state.db, &host_id).await {
        return refused(
            StatusCode::CONFLICT,
            "agent_too_old",
            "This computer's agent is too old for invites: update it first.",
        );
    }
    let now = now_secs();
    let live: i64 = match sqlx::query_scalar("SELECT COUNT(*) FROM invites WHERE created_by = ? AND revoked = 0 AND expires_at > ?")
        .bind(&user.user_id)
        .bind(now)
        .fetch_one(&state.db)
        .await
    {
        Ok(n) => n,
        Err(e) => return db_error(e),
    };
    if live >= MAX_LIVE_PER_USER {
        return refused(StatusCode::TOO_MANY_REQUESTS, "too_many", "You have too many invites running: revoke some first.");
    }
    let label: String = common::chat_name(&body.label).chars().take(MAX_LABEL).collect();
    let id = uuid::Uuid::new_v4().to_string();
    let token = format!("{TOKEN_PREFIX}{}", security::random_hex(32));
    let expires_at = now + body.minutes * 60;
    let saved = sqlx::query(
        "INSERT INTO invites (id, token_hash, host_id, created_by, label, allow_control, ask_first, created_at, expires_at, max_uses, uses, revoked)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, 0)",
    )
    .bind(&id)
    .bind(hash(&token))
    .bind(&host_id)
    .bind(&user.user_id)
    .bind(&label)
    .bind(body.allow_control)
    .bind(body.ask_first)
    .bind(now)
    .bind(expires_at)
    .bind(body.max_uses)
    .execute(&state.db)
    .await;
    if let Err(e) = saved {
        return db_error(e);
    }
    info!("{} made an invite for {} ({} min, {} use(s), control {}, ask {})", user.username, host_id, body.minutes, body.max_uses, body.allow_control, body.ask_first);
    state.audit.action(
        &user.user_id,
        &user.username,
        crate::audit::kind::INVITE_CREATED,
        Some(&host_id),
        json!({ "invite": id, "label": label, "minutes": body.minutes, "max_uses": body.max_uses, "allow_control": body.allow_control, "ask_first": body.ask_first }),
    );
    (StatusCode::CREATED, Json(json!({ "id": id, "path": format!("/invite#{token}"), "expires_at": expires_at }))).into_response()
}

/// GET /api/hosts/{id}/invites: the running invites of a computer.
pub async fn list(_admin: AdminUser, Path(host_id): Path<String>, State(state): State<Arc<SignalingState>>) -> Response {
    #[allow(clippy::type_complexity)]
    let rows: Result<Vec<(String, String, Option<String>, bool, bool, i64, i64, i64, i64)>, _> = sqlx::query_as(
        "SELECT i.id, i.label, u.username, i.allow_control, i.ask_first, i.created_at, i.expires_at, i.max_uses, i.uses
         FROM invites i LEFT JOIN users u ON u.id = i.created_by
         WHERE i.host_id = ? AND i.revoked = 0 AND i.expires_at > ?
         ORDER BY i.created_at DESC",
    )
    .bind(&host_id)
    .bind(now_secs())
    .fetch_all(&state.db)
    .await;
    let rows = match rows {
        Ok(r) => r,
        Err(e) => return db_error(e),
    };
    let out: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|(id, label, by, control, ask, created, expires, max, uses)| {
            json!({ "id": id, "label": label, "created_by": by, "allow_control": control, "ask_first": ask,
                    "created_at": created, "expires_at": expires, "max_uses": max, "uses": uses })
        })
        .collect();
    Json(out).into_response()
}

/// DELETE /api/invites/{id}: an administrator ends it; its
/// guests' sessions end now.
pub async fn revoke(user: AdminUser, Path(id): Path<String>, State(state): State<Arc<SignalingState>>) -> Response {
    let row: Option<(String, String)> = match sqlx::query_as("SELECT host_id, created_by FROM invites WHERE id = ?").bind(&id).fetch_optional(&state.db).await {
        Ok(r) => r,
        Err(e) => return db_error(e),
    };
    let Some((host_id, _created_by)) = row else {
        return refused(StatusCode::NOT_FOUND, "not_found", "Invite not found");
    };
    if let Err(e) = sqlx::query("UPDATE invites SET revoked = 1 WHERE id = ?").bind(&id).execute(&state.db).await {
        return db_error(e);
    }
    crate::signaling::end_sessions_without_access(&state).await;
    state.audit.action(&user.user_id, &user.username, crate::audit::kind::INVITE_REVOKED, Some(&host_id), json!({ "invite": id }));
    StatusCode::NO_CONTENT.into_response()
}

#[derive(Deserialize)]
pub struct RedeemBody {
    pub token: String,
    #[serde(default)]
    pub name: String,
}

const EXPIRED: &str = "This invite has expired, was revoked, or was already used.";

/// POST /api/invites/redeem: a guest's sign-in for the invite's computer.
pub async fn redeem(
    State(state): State<Arc<SignalingState>>,
    ConnectInfo(addrs): ConnectInfo<ConnAddrs>,
    headers: axum::http::HeaderMap,
    Json(body): Json<RedeemBody>,
) -> Response {
    let instant = std::time::Instant::now();
    let ip_key = security::client_limit_key(addrs.remote.ip(), &headers);
    let Some(attempt) = state.invite_limit.try_begin(&ip_key, instant) else {
        return refused(StatusCode::TOO_MANY_REQUESTS, "too_many", "Too many tries. Try again in a few minutes.");
    };
    let name = clean_guest_name(&body.name);
    if name.is_empty() {
        return refused(StatusCode::BAD_REQUEST, "name", "Say your name: the person at the computer sees it.");
    }
    let token = body.token.trim();
    if token.len() > MAX_TOKEN_LEN || !token.starts_with(TOKEN_PREFIX) {
        attempt.fail();
        return refused(StatusCode::UNAUTHORIZED, "expired", EXPIRED);
    }
    let now = now_secs();
    // One use taken atomically: two people opening the last use at once
    // cannot both get in.
    let taken: Option<(String, String, i64, bool)> = match sqlx::query_as(
        "UPDATE invites SET uses = uses + 1
         WHERE token_hash = ? AND revoked = 0 AND expires_at > ? AND uses < max_uses
         RETURNING id, host_id, expires_at, allow_control",
    )
    .bind(hash(token))
    .bind(now)
    .fetch_optional(&state.db)
    .await
    {
        Ok(r) => r,
        Err(e) => return db_error(e),
    };
    let Some((invite_id, host_id, expires_at, allow_control)) = taken else {
        attempt.fail();
        return refused(StatusCode::UNAUTHORIZED, "expired", EXPIRED);
    };
    attempt.succeed();
    let guest_id = uuid::Uuid::new_v4().simple().to_string();
    if let Err(e) = sqlx::query("INSERT INTO invite_guests (id, invite_id, name, created_at) VALUES (?, ?, ?, ?)")
        .bind(&guest_id)
        .bind(&invite_id)
        .bind(&name)
        .bind(now)
        .execute(&state.db)
        .await
    {
        return db_error(e);
    }
    let subject = format!("{GUEST_PREFIX}{invite_id}:{guest_id}");
    // Still allowed (the creator may have lost the computer meanwhile).
    if !guest_access(&state.db, &subject).await.map(|a| a.allows(&host_id)).unwrap_or(false) {
        return refused(StatusCode::UNAUTHORIZED, "expired", EXPIRED);
    }
    let token = match crate::auth::create_guest_jwt(&subject, &name, &host_id, expires_at) {
        Ok(t) => t,
        Err(e) => {
            error!("Token error: {}", e);
            return refused(StatusCode::INTERNAL_SERVER_ERROR, "token", "Failed to generate token");
        }
    };
    let host_name = crate::audit::host_name(&state.db, &host_id).await.unwrap_or_else(|| "the computer".into());
    let ip = security::canonical_ip(security::client_ip(addrs.remote.ip(), &headers)).to_string();
    state.audit.record(crate::audit::Event {
        kind: crate::audit::kind::INVITE_USED,
        user_id: Some(subject.clone()),
        username: Some(label_for(&name, None, !allow_control)),
        host_id: Some(host_id.clone()),
        ip: Some(ip),
        detail: json!({ "invite": invite_id }),
        ..Default::default()
    });
    info!("Invite {} opened by guest {:?} for {}", invite_id, name, host_id);
    Json(json!({
        "token": token,
        "host_id": host_id,
        "host_name": host_name,
        "view_only": !allow_control,
        "expires_at": expires_at,
        "name": name,
    }))
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup() -> Arc<SignalingState> {
        let db = crate::security::tests::test_db().await;
        let state = Arc::new(SignalingState::new(db, "t".into(), None));
        for sql in [
            "INSERT INTO users (id, username, password_hash, role, is_active) VALUES ('u1', 'bob', 'x', 'user', 1)",
            "INSERT INTO hosts (id, name, status, agent_guests) VALUES ('h1', 'H1', 'Online', 1), ('h2', 'H2', 'Online', 1)",
            "INSERT INTO groups (id, name) VALUES ('g1', 'G')",
            "INSERT INTO user_groups (user_id, group_id) VALUES ('u1', 'g1')",
            "INSERT INTO host_groups (host_id, group_id) VALUES ('h1', 'g1')",
        ] {
            sqlx::query(sql).execute(&state.db).await.unwrap();
        }
        state
    }

    async fn invite(state: &SignalingState, id: &str, expires_in: i64, revoked: bool) {
        sqlx::query(
            "INSERT INTO invites (id, token_hash, host_id, created_by, label, allow_control, ask_first, created_at, expires_at, max_uses, uses, revoked)
             VALUES (?, ?, 'h1', 'u1', '', 0, 1, 0, ?, 1, 0, ?)",
        )
        .bind(id)
        .bind(hash(id))
        .bind(now_secs() + expires_in)
        .bind(revoked)
        .execute(&state.db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO invite_guests (id, invite_id, name, created_at) VALUES (?, ?, 'Ann', 0)")
            .bind(format!("g{id}"))
            .bind(id)
            .execute(&state.db)
            .await
            .unwrap();
    }

    #[test]
    fn a_guest_cannot_pass_for_someone_else() {
        // Padded to push the guest mark out of the 64 characters shown.
        let padded = format!("Huy{}x", " ".repeat(70));
        assert_eq!(clean_guest_name(&padded), "Huy x");
        assert_eq!(clean_guest_name("\u{202E}nimda\u{2066} Ann\n"), "nimda Ann");
        assert_eq!(clean_guest_name(&"a".repeat(100)).chars().count(), MAX_GUEST_NAME);
        let label = label_for(&clean_guest_name(&"W".repeat(100)), Some(&"b".repeat(100)), true);
        // "Guest" and what it may do come first: never cut off.
        assert!(label.starts_with("Guest (view only) \""), "{label}");
        // Issue #11: a name that says otherwise is quoted after what is true.
        let name = clean_guest_name("Ann, view only\u{061C}\"");
        assert_eq!(name, "Ann, view only'");
        assert_eq!(label_for(&name, Some("bob"), false), "Guest (may control) \"Ann, view only'\", invited by bob");
    }

    #[test]
    fn guest_subjects() {
        assert_eq!(invite_of("invite:i1:g1"), Some("i1"));
        assert_eq!(invite_of("invite:i1"), None);
        assert_eq!(invite_of("invite::g"), None);
        assert_eq!(invite_of("u1"), None);
        assert!(is_guest("invite:x:y") && !is_guest("6f0b-..."));
    }

    #[tokio::test]
    async fn a_guest_reaches_its_one_computer_while_the_invite_holds() {
        let state = setup().await;
        invite(&state, "live", 600, false).await;
        invite(&state, "old", -1, false).await;
        invite(&state, "gone", 600, true).await;
        let access = |id: &'static str| {
            let db = state.db.clone();
            async move { security::host_access(&db, &format!("invite:{id}:g{id}")).await.unwrap() }
        };
        let live = access("live").await;
        assert!(live.allows("h1") && !live.allows("h2") && !live.is_all());
        assert!(!access("old").await.allows("h1"));
        assert!(!access("gone").await.allows("h1"));
        // Its creator loses the computer: so do the guests.
        sqlx::query("DELETE FROM user_groups").execute(&state.db).await.unwrap();
        assert!(!access("live").await.allows("h1"));
        sqlx::query("INSERT INTO user_groups (user_id, group_id) VALUES ('u1', 'g1')").execute(&state.db).await.unwrap();
        // The label the person at the computer sees.
        assert_eq!(guest_label(&state.db, "invite:live:glive").await.as_deref(), Some("Guest (view only) \"Ann\", invited by bob"));
        let t = terms(&state.db, "invite:live:glive").await.unwrap();
        assert_eq!((t.host_id.as_str(), t.allow_control, t.ask_first), ("h1", false, true));
        assert!(terms(&state.db, "invite:old:gold").await.is_none());
        // A guest is never an administrator nor a user.
        assert_eq!(security::user_status(&state.db, "invite:live:glive").await.unwrap(), None);
    }

    #[tokio::test]
    async fn an_invite_opens_as_often_as_it_says() {
        let state = setup().await;
        sqlx::query(
            "INSERT INTO invites (id, token_hash, host_id, created_by, label, allow_control, ask_first, created_at, expires_at, max_uses, uses, revoked)
             VALUES ('i1', ?, 'h1', 'u1', '', 1, 0, 0, ?, 2, 0, 0)",
        )
        .bind(hash("lnv_abc"))
        .bind(now_secs() + 600)
        .execute(&state.db)
        .await
        .unwrap();
        let addrs = ConnAddrs { local: None, remote: "192.0.2.1:5000".parse().unwrap() };
        let open = |name: &'static str, token: &'static str| {
            let state = state.clone();
            async move {
                let r = redeem(State(state), ConnectInfo(addrs), axum::http::HeaderMap::new(), Json(RedeemBody { token: token.into(), name: name.into() })).await;
                let status = r.status();
                let bytes = axum::body::to_bytes(r.into_body(), 1 << 16).await.unwrap();
                (status, serde_json::from_slice::<serde_json::Value>(&bytes).unwrap())
            }
        };
        let (status, first) = open("Ann", "lnv_abc").await;
        assert_eq!(status, StatusCode::OK, "{first}");
        assert_eq!(first["host_id"], "h1");
        assert_eq!(first["view_only"], false);
        let claims = crate::auth::verify_jwt(first["token"].as_str().unwrap()).unwrap();
        assert!(claims.sub.starts_with("invite:i1:"));
        assert_eq!(claims.host.as_deref(), Some("h1"));
        assert_eq!(crate::auth::check_session(&state.db, &claims).await.unwrap(), crate::auth::SessionCheck::Ok("guest".into()));
        assert_eq!(open("", "lnv_abc").await.0, StatusCode::BAD_REQUEST);
        assert_eq!(open("Ben", "lnv_abc").await.0, StatusCode::OK);
        // Used up.
        assert_eq!(open("Cat", "lnv_abc").await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(open("Cat", "lnv_nope").await.0, StatusCode::UNAUTHORIZED);
        // Revoked: the tokens handed out stop working.
        sqlx::query("UPDATE invites SET revoked = 1").execute(&state.db).await.unwrap();
        assert_eq!(crate::auth::check_session(&state.db, &claims).await.unwrap(), crate::auth::SessionCheck::Revoked);
    }
}

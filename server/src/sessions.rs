//! Sign-ins (sessions): each sign-in is a row of `user_sessions` (when,
//! from where, which browser, how, last used) and its token names it
//! (`Claims::sid`). Administrators list them all and end any; everyone may
//! list and end their own. Ending one makes its token useless at once and
//! closes its open connections (a running stream ends too). Signing out
//! everywhere (a new password, two-step sign-in turned off) ends them all
//! (`auth::revoke_sessions`).
//!
//! Tokens from before this existed have no session: they work until they
//! expire, and are not listed.
//!
//! Against a stolen token (taken from a browser profile, malware):
//! - a sign-in is used from the browser that made it: a request from
//!   another browser or system (`device_login::browser_of`, so updates that
//!   change the version do not count) ends it at once;
//! - a sign-in unused for `LUNARIS_SESSION_IDLE_DAYS` (3) days ends;
//! - a sign-in from a browser and network never seen for that account
//!   leaves a notice for its owner ("Not me" ends it) and is marked as a
//!   new device in the lists.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::{error, info};

use crate::auth::{AdminUser, AuthenticatedUser};
use crate::signaling::SignalingState;

/// "Last used" is written at most this often (seconds).
const TOUCH_EVERY: i64 = 60;

/// Seconds a sign-in may go unused (`LUNARIS_SESSION_IDLE_DAYS`, default 3;
/// 0 turns it off).
fn idle_limit() -> Option<i64> {
    static LIMIT: once_cell::sync::Lazy<Option<i64>> = once_cell::sync::Lazy::new(|| {
        let days: f64 = std::env::var("LUNARIS_SESSION_IDLE_DAYS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(3.0);
        (days > 0.0).then(|| (days * 86_400.0) as i64)
    });
    *LIMIT
}

/// Why a sign-in ended by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// Used from another browser or system than the one that signed in.
    OtherBrowser { was: String, now: String },
    /// Not used for longer than the idle limit.
    Idle,
    Expired,
}

impl Ended {
    fn reason(&self) -> &'static str {
        match self {
            Ended::OtherBrowser { .. } => "other_browser",
            Ended::Idle => "idle",
            Ended::Expired => "expired",
        }
    }
}

pub enum Touch {
    Ok,
    /// Not there (ended by someone, signed out everywhere).
    Gone,
    /// Ended now (and removed).
    Ended(Ended),
}

/// What a request from `user_agent` (None: not checked) means for the
/// sign-in that last used `stored_agent` at `last_seen` (pure).
pub fn judge(stored_agent: &str, last_seen: i64, expires: i64, now: i64, idle: Option<i64>, user_agent: Option<&str>) -> Option<Ended> {
    if expires < now {
        return Some(Ended::Expired);
    }
    if idle.is_some_and(|limit| now - last_seen > limit) {
        return Some(Ended::Idle);
    }
    if let Some(agent) = user_agent {
        let was = crate::device_login::browser_of(stored_agent);
        let now_b = crate::device_login::browser_of(agent);
        // A sign-in made without a browser name (a script, first start) is
        // not tied to one.
        if was != "?" && was != now_b {
            return Some(Ended::OtherBrowser { was, now: now_b });
        }
    }
    None
}

/// Whether sign-in `sid` of `user_id` is still on, for a request from
/// `user_agent`; notes it as used now. A sign-in that ends here is removed.
pub async fn touch(db: &sqlx::SqlitePool, sid: &str, user_id: &str, user_agent: Option<&str>) -> Result<Touch, sqlx::Error> {
    let now = chrono::Utc::now().timestamp();
    let row: Option<(i64, i64, String)> =
        sqlx::query_as("SELECT last_seen_at, expires_at, user_agent FROM user_sessions WHERE id = ? AND user_id = ?")
            .bind(sid)
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    let Some((last_seen, expires, stored_agent)) = row else { return Ok(Touch::Gone) };
    if let Some(why) = judge(&stored_agent, last_seen, expires, now, idle_limit(), user_agent) {
        sqlx::query("DELETE FROM user_sessions WHERE id = ?").bind(sid).execute(db).await?;
        return Ok(Touch::Ended(why));
    }
    if now - last_seen >= TOUCH_EVERY {
        sqlx::query("UPDATE user_sessions SET last_seen_at = ? WHERE id = ?").bind(now).bind(sid).execute(db).await?;
    }
    Ok(Touch::Ok)
}

/// A sign-in ended by itself (`touch`): its connections close, and the
/// access log says why (another browser is what a stolen token looks like).
pub fn ended_by_itself(state: &SignalingState, claims: &crate::auth::Claims, why: &Ended) {
    let Some(sid) = &claims.sid else { return };
    state.close_session_connections(sid);
    match why {
        Ended::OtherBrowser { was, now } => tracing::warn!(
            "Sign-in of {} ended: used from {} while it was made on {} (a copied token?)",
            claims.username, now, was
        ),
        _ => info!("Sign-in of {} ended ({})", claims.username, why.reason()),
    }
    let mut detail = serde_json::json!({ "session_ended": sid, "reason": why.reason() });
    if let Ended::OtherBrowser { was, now } = why {
        detail["was"] = was.clone().into();
        detail["now"] = now.clone().into();
    }
    state.audit.action(&claims.sub, &claims.username, crate::audit::kind::SIGNED_OUT_EVERYWHERE, None, detail);
}

/// The network part of an address: IPv4 /24, IPv6 /64 (a phone or a home
/// keeps it while its own address changes).
pub fn network_of(ip: &str) -> String {
    match ip.parse::<std::net::IpAddr>().map(crate::security::canonical_ip) {
        Ok(std::net::IpAddr::V4(v4)) => {
            let o = v4.octets();
            format!("{}.{}.{}.0/24", o[0], o[1], o[2])
        }
        Ok(std::net::IpAddr::V6(v6)) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
        Err(_) => ip.to_string(),
    }
}

/// Keeps a new sign-in: its row, the device it came from, and a notice for
/// its owner when that browser and network were never seen for the
/// account (not for the first sign-in ever, nor the first start). Returns
/// its id.
pub async fn create(db: &sqlx::SqlitePool, user_id: &str, sign_in: &crate::auth::SignIn, expires: i64) -> Result<String, sqlx::Error> {
    let sid = crate::security::random_hex(16);
    let now = chrono::Utc::now().timestamp();
    // Sign-ins that ended by themselves go.
    let _ = sqlx::query("DELETE FROM user_sessions WHERE expires_at < ?").bind(now).execute(db).await;
    let browser = crate::device_login::browser_of(&sign_in.user_agent);
    let network = sign_in.ip.as_deref().map(network_of).unwrap_or_default();
    // All or nothing: a sign-in that could not be kept must not make its
    // device known (its next sign-in would then leave no notice).
    let mut tx = db.begin().await?;
    let seen_any: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_devices WHERE user_id = ?").bind(user_id).fetch_one(&mut *tx).await?;
    let known: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_devices WHERE user_id = ? AND browser = ? AND network = ?")
        .bind(user_id)
        .bind(&browser)
        .bind(&network)
        .fetch_one(&mut *tx)
        .await?;
    let new_device = seen_any > 0 && known == 0 && sign_in.method != "setup";
    sqlx::query(
        "INSERT INTO user_sessions (id, user_id, created_at, last_seen_at, expires_at, ip, user_agent, method, new_device) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&sid)
    .bind(user_id)
    .bind(now)
    .bind(now)
    .bind(expires)
    .bind(&sign_in.ip)
    .bind(&sign_in.user_agent)
    .bind(&sign_in.method)
    .bind(new_device)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO user_devices (user_id, browser, network, first_seen, last_seen) VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(user_id, browser, network) DO UPDATE SET last_seen = excluded.last_seen",
    )
    .bind(user_id)
    .bind(&browser)
    .bind(&network)
    .bind(now)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    if new_device {
        sqlx::query(
            "INSERT INTO user_notices (id, user_id, created_at, session_id, browser, ip, method) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(crate::security::random_hex(12))
        .bind(user_id)
        .bind(now)
        .bind(&sid)
        .bind(&browser)
        .bind(&sign_in.ip)
        .bind(&sign_in.method)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    if new_device {
        info!("New sign-in of user {} from a device not seen before ({}, {})", user_id, browser, network);
    }
    Ok(sid)
}

/// The sign-in of the request's own token, to mark it "this one".
pub fn own_sid(headers: &HeaderMap) -> Option<String> {
    let token = headers.get("Authorization")?.to_str().ok()?.strip_prefix("Bearer ")?;
    crate::auth::verify_jwt(token).ok()?.sid
}

fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(serde_json::json!({ "error": message }))).into_response()
}

fn db_error(e: sqlx::Error) -> Response {
    error!("Database error: {}", e);
    error(StatusCode::INTERNAL_SERVER_ERROR, "Internal Database Error")
}

type Row = (String, String, String, String, i64, i64, i64, Option<String>, String, String, bool);

async fn rows(db: &sqlx::SqlitePool, user_id: Option<&str>) -> Result<Vec<Row>, sqlx::Error> {
    let now = chrono::Utc::now().timestamp();
    // Unused too long: ended at its next use, and not listed meanwhile.
    let used_since = idle_limit().map(|l| now - l).unwrap_or(i64::MIN);
    // Active accounts' sign-ins that have not expired.
    let sql = "SELECT s.id, s.user_id, u.username, COALESCE(u.role, 'user'), s.created_at, s.last_seen_at, s.expires_at, s.ip, s.user_agent, s.method, s.new_device \
               FROM user_sessions s JOIN users u ON u.id = s.user_id \
               WHERE s.expires_at >= ? AND s.last_seen_at >= ? AND u.is_active != 0 AND (? IS NULL OR s.user_id = ?) \
               ORDER BY s.last_seen_at DESC";
    sqlx::query_as(sql).bind(now).bind(used_since).bind(user_id).bind(user_id).fetch_all(db).await
}

fn to_json(rows: Vec<Row>, own: Option<&str>, online: &std::collections::HashSet<String>) -> serde_json::Value {
    serde_json::Value::Array(
        rows.into_iter()
            .map(|(id, user_id, username, role, created, last_seen, expires, ip, agent, method, new_device)| {
                serde_json::json!({
                    "id": id,
                    "user_id": user_id,
                    "username": username,
                    "role": role,
                    "created_at": created,
                    "last_seen_at": last_seen,
                    "expires_at": expires,
                    "ip": ip,
                    "browser": crate::device_login::browser_of(&agent),
                    "user_agent": agent,
                    "method": method,
                    "current": own == Some(id.as_str()),
                    "new_device": new_device,
                    "connected": online.contains(&id),
                })
            })
            .collect(),
    )
}

// GET /api/admin/sessions
pub async fn list_all(_admin: AdminUser, headers: HeaderMap, State(state): State<Arc<SignalingState>>) -> Response {
    match rows(&state.db, None).await {
        Ok(r) => Json(to_json(r, own_sid(&headers).as_deref(), &state.connected_sessions())).into_response(),
        Err(e) => db_error(e),
    }
}

// GET /api/auth/sessions
pub async fn list_own(user: AuthenticatedUser, headers: HeaderMap, State(state): State<Arc<SignalingState>>) -> Response {
    match rows(&state.db, Some(&user.user_id)).await {
        Ok(r) => Json(to_json(r, own_sid(&headers).as_deref(), &state.connected_sessions())).into_response(),
        Err(e) => db_error(e),
    }
}

/// Ends sign-in `sid` (of `only_user` when given): gone, its connections closed.
async fn end(state: &SignalingState, sid: &str, only_user: Option<&str>) -> Result<Option<(String, String)>, sqlx::Error> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT s.user_id, u.username FROM user_sessions s JOIN users u ON u.id = s.user_id WHERE s.id = ? AND (? IS NULL OR s.user_id = ?)",
    )
    .bind(sid)
    .bind(only_user)
    .bind(only_user)
    .fetch_optional(&state.db)
    .await?;
    if row.is_some() {
        sqlx::query("DELETE FROM user_sessions WHERE id = ?").bind(sid).execute(&state.db).await?;
        state.close_session_connections(sid);
    }
    Ok(row)
}

// DELETE /api/admin/sessions/{id}
pub async fn end_any(admin: AdminUser, State(state): State<Arc<SignalingState>>, Path(sid): Path<String>) -> Response {
    match end(&state, &sid, None).await {
        Ok(Some((user_id, username))) => {
            info!("{} ended a sign-in of {}", admin.username, username);
            state.audit.action(
                &admin.user_id,
                &admin.username,
                crate::audit::kind::SIGNED_OUT_EVERYWHERE,
                None,
                serde_json::json!({ "session_ended": sid, "of_user": username, "of_user_id": user_id }),
            );
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(None) => error(StatusCode::NOT_FOUND, "This sign-in has already ended"),
        Err(e) => db_error(e),
    }
}

// DELETE /api/auth/sessions/{id}
pub async fn end_own(user: AuthenticatedUser, State(state): State<Arc<SignalingState>>, Path(sid): Path<String>) -> Response {
    match end(&state, &sid, Some(&user.user_id)).await {
        Ok(Some(_)) => {
            state.audit.action(
                &user.user_id,
                &user.username,
                crate::audit::kind::SIGNED_OUT_EVERYWHERE,
                None,
                serde_json::json!({ "session_ended": sid }),
            );
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(None) => error(StatusCode::NOT_FOUND, "This sign-in has already ended"),
        Err(e) => db_error(e),
    }
}

// GET /api/auth/notices
/// The owner's unread notices of sign-ins from new devices.
pub async fn notices(user: AuthenticatedUser, State(state): State<Arc<SignalingState>>) -> Response {
    let rows: Result<Vec<(String, i64, String, String, Option<String>, String)>, _> = sqlx::query_as(
        "SELECT id, created_at, session_id, browser, ip, method FROM user_notices WHERE user_id = ? AND seen = 0 ORDER BY created_at DESC LIMIT 20",
    )
    .bind(&user.user_id)
    .fetch_all(&state.db)
    .await;
    match rows {
        Ok(rows) => Json(
            rows.into_iter()
                .map(|(id, created, sid, browser, ip, method)| {
                    serde_json::json!({ "id": id, "created_at": created, "session_id": sid, "browser": browser, "ip": ip, "method": method })
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(e) => db_error(e),
    }
}

#[derive(serde::Deserialize)]
pub struct NoticeAnswer {
    /// true: it was me; false: it was not (that sign-in ends).
    pub mine: bool,
}

// POST /api/auth/notices/{id}
pub async fn answer_notice(
    user: AuthenticatedUser,
    State(state): State<Arc<SignalingState>>,
    Path(id): Path<String>,
    Json(answer): Json<NoticeAnswer>,
) -> Response {
    let sid: Option<String> = match sqlx::query_scalar("SELECT session_id FROM user_notices WHERE id = ? AND user_id = ?")
        .bind(&id)
        .bind(&user.user_id)
        .fetch_optional(&state.db)
        .await
    {
        Ok(s) => s,
        Err(e) => return db_error(e),
    };
    let Some(sid) = sid else { return error(StatusCode::NOT_FOUND, "Not found") };
    if let Err(e) = sqlx::query("UPDATE user_notices SET seen = 1 WHERE id = ?").bind(&id).execute(&state.db).await {
        return db_error(e);
    }
    let mut ended = false;
    if !answer.mine {
        ended = match end(&state, &sid, Some(&user.user_id)).await {
            Ok(r) => r.is_some(),
            Err(e) => return db_error(e),
        };
        tracing::warn!("{} said a new sign-in was not theirs; it was ended", user.username);
        state.audit.action(
            &user.user_id,
            &user.username,
            crate::audit::kind::SIGNED_OUT_EVERYWHERE,
            None,
            serde_json::json!({ "session_ended": sid, "reason": "not_me" }),
        );
    }
    Json(serde_json::json!({ "ok": true, "ended": ended })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn state() -> Arc<SignalingState> {
        let db = crate::security::tests::test_db().await;
        sqlx::query("DELETE FROM users").execute(&db).await.unwrap();
        for (id, role) in [("a1", "admin"), ("u1", "user"), ("u2", "user")] {
            sqlx::query("INSERT INTO users (id, username, password_hash, role, is_active) VALUES (?, ?, 'x', ?, 1)")
                .bind(id)
                .bind(id)
                .bind(role)
                .execute(&db)
                .await
                .unwrap();
        }
        Arc::new(SignalingState::new(db, "t".into(), None))
    }

    fn sign_in(method: &str) -> crate::auth::SignIn {
        crate::auth::SignIn {
            ip: Some("192.168.1.9".into()),
            user_agent: "Mozilla/5.0 (Windows NT 10.0) Firefox/140.0".into(),
            method: method.into(),
        }
    }

    async fn accepted(state: &SignalingState, token: &str) -> bool {
        let claims = crate::auth::verify_jwt(token).unwrap();
        crate::auth::check_session(&state.db, &claims).await.unwrap() == crate::auth::SessionCheck::Ok("user".into())
            || crate::auth::check_session(&state.db, &claims).await.unwrap() == crate::auth::SessionCheck::Ok("admin".into())
    }

    #[tokio::test]
    async fn a_sign_in_is_listed_and_can_be_ended() {
        let state = state().await;
        let t1 = crate::auth::start_session(&state.db, "u1", "u1", "user", 0, &sign_in("password")).await.unwrap();
        let t2 = crate::auth::start_session(&state.db, "u1", "u1", "user", 0, &sign_in("qr")).await.unwrap();
        let other = crate::auth::start_session(&state.db, "u2", "u2", "user", 0, &sign_in("password")).await.unwrap();
        assert!(accepted(&state, &t1).await && accepted(&state, &t2).await && accepted(&state, &other).await);

        let all = rows(&state.db, None).await.unwrap();
        assert_eq!(all.len(), 3);
        let mine = rows(&state.db, Some("u1")).await.unwrap();
        assert_eq!(mine.len(), 2);
        let json = to_json(mine, crate::auth::verify_jwt(&t1).unwrap().sid.as_deref(), &Default::default());
        let current: Vec<bool> = json.as_array().unwrap().iter().map(|s| s["current"].as_bool().unwrap()).collect();
        assert_eq!(current.iter().filter(|c| **c).count(), 1);
        assert_eq!(json[0]["browser"], "Firefox · Windows");

        // Ending one: its token stops, the other goes on.
        let sid1 = crate::auth::verify_jwt(&t1).unwrap().sid.unwrap();
        assert!(end(&state, &sid1, None).await.unwrap().is_some());
        assert!(!accepted(&state, &t1).await);
        assert!(accepted(&state, &t2).await);
        // Someone may not end another user's sign-in as their own.
        let sid_other = crate::auth::verify_jwt(&other).unwrap().sid.unwrap();
        assert!(end(&state, &sid_other, Some("u1")).await.unwrap().is_none());
        assert!(accepted(&state, &other).await);

        // Signing out everywhere ends them all.
        crate::auth::revoke_sessions(&state, "u1").await.unwrap();
        assert!(rows(&state.db, Some("u1")).await.unwrap().is_empty());
        // Tokens from before sign-ins were kept still work until they expire.
        let old = crate::auth::create_jwt("u2", "u2", "user", 0).unwrap();
        assert!(accepted(&state, &old).await);
    }

    #[test]
    fn a_sign_in_ends_on_another_browser_idleness_or_expiry() {
        let chrome_win = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
        let chrome_win_newer = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";
        let firefox_win = "Mozilla/5.0 (Windows NT 10.0; rv:140.0) Gecko/20100101 Firefox/140.0";
        let day = 86_400;
        let (now, exp) = (1_000_000, 2_000_000);
        // Same browser (a newer version too): fine.
        assert_eq!(judge(chrome_win, now, exp, now, Some(3 * day), Some(chrome_win_newer)), None);
        // Another browser, or a script: ended.
        assert!(matches!(judge(chrome_win, now, exp, now, Some(3 * day), Some(firefox_win)), Some(Ended::OtherBrowser { .. })));
        assert!(matches!(judge(chrome_win, now, exp, now, Some(3 * day), Some("python-requests/2.32")), Some(Ended::OtherBrowser { .. })));
        assert!(matches!(judge(chrome_win, now, exp, now, Some(3 * day), Some("")), Some(Ended::OtherBrowser { .. })));
        // Not checked (no request browser), or made without one: fine.
        assert_eq!(judge(chrome_win, now, exp, now, Some(3 * day), None), None);
        assert_eq!(judge("", now, exp, now, Some(3 * day), Some(firefox_win)), None);
        // Unused for longer than the limit; no limit.
        assert_eq!(judge(chrome_win, now - 4 * day, exp, now, Some(3 * day), Some(chrome_win)), Some(Ended::Idle));
        assert_eq!(judge(chrome_win, now - 4 * day, exp, now, None, Some(chrome_win)), None);
        // Expired.
        assert_eq!(judge(chrome_win, now, now - 1, now, None, None), Some(Ended::Expired));
    }

    #[test]
    fn networks_are_the_first_part_of_the_address() {
        assert_eq!(network_of("192.168.10.69"), "192.168.10.0/24");
        assert_eq!(network_of("::ffff:192.168.10.69"), "192.168.10.0/24");
        assert_eq!(network_of("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2::/64");
        assert_eq!(network_of("weird"), "weird");
    }

    #[tokio::test]
    async fn a_new_device_leaves_a_notice_and_not_me_ends_it() {
        let state = state().await;
        let at = |ip: &str, agent: &str| crate::auth::SignIn { ip: Some(ip.into()), user_agent: agent.into(), method: "password".into() };
        let win = "Mozilla/5.0 (Windows NT 10.0) Chrome/140.0";
        let android = "Mozilla/5.0 (Linux; Android 14) Chrome/140.0 Mobile";
        let notices = |state: &SignalingState| {
            let db = state.db.clone();
            async move { sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM user_notices WHERE user_id = 'u1' AND seen = 0").fetch_one(&db).await.unwrap() }
        };
        // The first sign-in ever: no notice.
        crate::auth::start_session(&state.db, "u1", "u1", "user", 0, &at("192.168.1.5", win)).await.unwrap();
        assert_eq!(notices(&state).await, 0);
        // Same browser, same network (another address in it): no notice.
        crate::auth::start_session(&state.db, "u1", "u1", "user", 0, &at("192.168.1.77", win)).await.unwrap();
        assert_eq!(notices(&state).await, 0);
        // Another browser, or another network: a notice, and marked new.
        let phone = crate::auth::start_session(&state.db, "u1", "u1", "user", 0, &at("203.0.113.9", android)).await.unwrap();
        assert_eq!(notices(&state).await, 1);
        let listed = rows(&state.db, Some("u1")).await.unwrap();
        assert_eq!(listed.iter().filter(|r| r.10).count(), 1);
        // Again from it: known now.
        crate::auth::start_session(&state.db, "u1", "u1", "user", 0, &at("203.0.113.50", android)).await.unwrap();
        assert_eq!(notices(&state).await, 1);

        // "Not me": that sign-in ends.
        let (id, sid): (String, String) = sqlx::query_as("SELECT id, session_id FROM user_notices WHERE user_id = 'u1'").fetch_one(&state.db).await.unwrap();
        assert_eq!(Some(sid.clone()), crate::auth::verify_jwt(&phone).unwrap().sid);
        let user = AuthenticatedUser { user_id: "u1".into(), username: "u1".into(), role: "user".into() };
        let r = answer_notice(user, State(state.clone()), Path(id), Json(NoticeAnswer { mine: false })).await;
        assert_eq!(r.status(), StatusCode::OK);
        assert!(!accepted(&state, &phone).await);
        assert_eq!(notices(&state).await, 0);
        // Another user's notice cannot be answered.
        let other = AuthenticatedUser { user_id: "u2".into(), username: "u2".into(), role: "user".into() };
        let r = answer_notice(other, State(state.clone()), Path("nope".into()), Json(NoticeAnswer { mine: false })).await;
        assert_eq!(r.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_copied_token_used_from_another_browser_ends() {
        let state = state().await;
        let win = "Mozilla/5.0 (Windows NT 10.0) Chrome/140.0";
        let token = crate::auth::start_session(&state.db, "u1", "u1", "user", 0, &sign_in_with(win)).await.unwrap();
        let claims = crate::auth::verify_jwt(&token).unwrap();
        let ok = crate::auth::check_session_from(&state.db, &claims, Some(win)).await.unwrap();
        assert_eq!(ok, crate::auth::SessionCheck::Ok("user".into()));
        let stolen = crate::auth::check_session_from(&state.db, &claims, Some("curl/8.5")).await.unwrap();
        assert!(matches!(stolen, crate::auth::SessionCheck::Ended(Ended::OtherBrowser { .. })));
        // Gone for its owner too: the copy cannot have been the only one using it.
        let after = crate::auth::check_session_from(&state.db, &claims, Some(win)).await.unwrap();
        assert_eq!(after, crate::auth::SessionCheck::Revoked);
    }

    fn sign_in_with(agent: &str) -> crate::auth::SignIn {
        crate::auth::SignIn { ip: Some("10.0.0.2".into()), user_agent: agent.into(), method: "password".into() }
    }
}

#[cfg(test)]
mod migration_tests {
    /// A database from the build before `new_device` gets the column, and
    /// sign-ins work on it.
    #[tokio::test]
    async fn an_older_sessions_table_gets_its_new_column() {
        let dir = std::env::temp_dir().join(format!("lunaris-sessions-migration-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let url = format!("sqlite://{}?mode=rwc", dir.join("old.db").display());
        {
            let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect(&url).await.unwrap();
            sqlx::query("CREATE TABLE user_sessions (id TEXT PRIMARY KEY, user_id TEXT NOT NULL, created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, ip TEXT, user_agent TEXT NOT NULL DEFAULT '', method TEXT NOT NULL DEFAULT '')")
                .execute(&pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO user_sessions (id, user_id, created_at, last_seen_at, expires_at) VALUES ('s1', 'u1', 1, 1, 9999999999)")
                .execute(&pool)
                .await
                .unwrap();
            pool.close().await;
        }
        let pool = crate::db::init_db(&url).await.unwrap();
        let cols: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info('user_sessions')").fetch_all(&pool).await.unwrap();
        assert!(cols.iter().any(|c| c == "new_device"));
        let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_sessions WHERE id = 's1' AND new_device = 0").fetch_one(&pool).await.unwrap();
        assert_eq!(kept, 1);
        let sign_in = crate::auth::SignIn { ip: Some("10.0.0.1".into()), user_agent: "Mozilla/5.0 Firefox/140.0".into(), method: "password".into() };
        assert!(super::create(&pool, "u1", &sign_in, 9_999_999_999).await.is_ok());
        pool.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}

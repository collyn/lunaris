//! Signing in a device with a QR code or a short code, as on a TV: the
//! device that wants to sign in shows a code (and a QR code of a link with
//! it); someone already signed in elsewhere (a phone) scans it or types the
//! code, sees which device asks, and approves. The device then gets a
//! sign-in of that person, like a password sign-in.
//!
//! - `POST /api/auth/device/start` (no account): a new request, with its code
//!   (8 letters, `BCDF-GHJK`), a secret poll token and the QR picture. It
//!   lasts 5 minutes; at most 5 open requests per address.
//! - `POST /api/auth/device/poll` (the poll token): waiting, denied, expired,
//!   or the sign-in (handed out once; the request is then gone).
//! - `GET /api/auth/device/{code}` (signed in): which device asks (address,
//!   browser, when). Wrong codes count against the one who types them.
//! - `POST /api/auth/device/{code}/approve` (signed in): yes or no.
//!
//! Only accounts signed in in full may approve: a guest's or a link's token
//! is refused by `AuthenticatedUser`. The sign-in is the approver's, made
//! when the device collects it (their current role, and refused if they
//! were disabled or signed out everywhere meanwhile). Two-step sign-in was
//! passed by the approver. Requests live in memory only: a restart ends them.
//!
//! The risk of this kind of sign-in is being asked to approve someone
//! else's device ("scan this to get access"): the page that approves says
//! plainly that it signs THAT device in as you, shows its address and
//! browser, and asks to check the code on its screen.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use once_cell::sync::Lazy;
use serde::Deserialize;
use tracing::{error, info};

use crate::auth::AuthenticatedUser;
use crate::security::{self, FailureLimiter};
use crate::signaling::{ConnAddrs, SignalingState};

/// How long a request waits for an approval.
const TTL: Duration = Duration::from_secs(300);
/// How often the device asks (seconds), told to it.
const POLL_SECS: u64 = 2;
const MAX_PER_ADDRESS: usize = 5;
/// Open requests from one network (IPv4 /24, IPv6 /64): someone with many
/// addresses cannot take all of `MAX_REQUESTS`.
const MAX_PER_NETWORK: usize = 20;
const MAX_REQUESTS: usize = 500;
/// The code's letters: no vowels (no words), no look-alikes (0/O, 1/I).
const ALPHABET: &[u8] = b"BCDFGHJKLMNPQRSTVWXZ";
const CODE_LEN: usize = 8;
pub const POLL_PREFIX: &str = "ldl_";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Answer {
    Waiting,
    Denied,
    Approved { user_id: String, username: String },
}

struct Request {
    poll_hash: String,
    expires: Instant,
    created: Instant,
    created_unix: i64,
    /// The device's address (for the approver and the log) and the key its
    /// request counts under.
    ip: String,
    ip_key: String,
    agent: String,
    /// Asked for through the Lunadesk public address: the account must have
    /// two-step sign-in, like a password sign-in there (lunadesk.rs).
    public: bool,
    answer: Answer,
}

/// Said to the approver and to the device when the device asked through the
/// public address and the account has no two-step sign-in.
const PUBLIC_NEEDS_MFA: &str = "This device asked through the server's public address, which needs two-step sign-in, and this account does not have it yet. Turn on two-step sign-in in your account settings, then sign the device in again.";

static REQUESTS: Lazy<Mutex<HashMap<String, Request>>> = Lazy::new(|| Mutex::new(HashMap::new()));
/// Codes typed that were wrong, per approver: ten in five minutes, then a pause.
static LOOKUP_LIMIT: Lazy<FailureLimiter> = Lazy::new(FailureLimiter::standard);
/// Devices one account may sign in: ten in ten minutes (a taken-over
/// sign-in cannot hand out sign-ins without end).
static APPROVE_LIMIT: Lazy<FailureLimiter> = Lazy::new(|| FailureLimiter::new(10, Duration::from_secs(600), 10_000));

fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(serde_json::json!({ "error": message }))).into_response()
}

/// A new code (`BCDF-GHJK`).
fn new_code() -> String {
    let mut out = String::with_capacity(CODE_LEN + 1);
    while out.len() < CODE_LEN + 1 {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).expect("OS random source unavailable");
        for x in b {
            // Uniform: 240 is a multiple of 20.
            if x < 240 && out.len() < CODE_LEN + 1 {
                if out.len() == 4 {
                    out.push('-');
                }
                out.push(ALPHABET[(x % 20) as usize] as char);
            }
        }
    }
    out
}

/// What was typed or scanned, as stored: letters only, upper case, the dash
/// put back. None when it cannot be a code.
pub fn normalize_code(input: &str) -> Option<String> {
    let letters: String = input.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
    if letters.len() != CODE_LEN || !letters.bytes().all(|b| ALPHABET.contains(&b)) {
        return None;
    }
    Some(format!("{}-{}", &letters[..4], &letters[4..]))
}

/// The link in the QR code: the page the device was opened at, with the
/// code. Only an http(s) origin is used (it is the device's own page).
pub fn approve_link(base: &str, code: &str) -> Option<String> {
    let base = base.trim().trim_end_matches('/');
    let ok = (base.starts_with("https://") || base.starts_with("http://"))
        && base.len() <= 300
        && !base.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '?' | '#' | '"' | '<' | '>'));
    ok.then(|| format!("{base}/?login_code={code}"))
}

/// The browser in a User-Agent, in a few words, for the approver.
pub fn browser_of(agent: &str) -> String {
    let os = if agent.contains("Android") {
        "Android"
    } else if agent.contains("iPhone") || agent.contains("iPad") {
        "iOS"
    } else if agent.contains("Windows") {
        "Windows"
    } else if agent.contains("Mac OS X") || agent.contains("Macintosh") {
        "macOS"
    } else if agent.contains("CrOS") {
        "ChromeOS"
    } else if agent.contains("Linux") {
        "Linux"
    } else {
        ""
    };
    let browser = if agent.contains("Edg/") {
        "Edge"
    } else if agent.contains("OPR/") {
        "Opera"
    } else if agent.contains("Firefox/") {
        "Firefox"
    } else if agent.contains("Chrome/") || agent.contains("CriOS/") {
        "Chrome"
    } else if agent.contains("Safari/") {
        "Safari"
    } else if agent.contains("Lunaris") {
        "Lunaris"
    } else {
        ""
    };
    match (browser, os) {
        ("", "") => "?".into(),
        (b, "") => b.into(),
        ("", o) => o.into(),
        (b, o) => format!("{b} · {o}"),
    }
}

fn sweep(map: &mut HashMap<String, Request>, now: Instant) {
    map.retain(|_, r| r.expires > now);
}

#[derive(Deserialize, Default)]
pub struct StartRequest {
    /// The page's origin, for the QR code's link.
    #[serde(default)]
    pub base: Option<String>,
}

// POST /api/auth/device/start
pub async fn start(
    ConnectInfo(addrs): ConnectInfo<ConnAddrs>,
    via_lunadesk: Option<axum::Extension<crate::lunadesk::ViaLunadesk>>,
    headers: HeaderMap,
    body: Option<Json<StartRequest>>,
) -> Response {
    let ip_key = security::client_limit_key(addrs.remote.ip(), &headers);
    let ip = security::canonical_ip(security::client_ip(addrs.remote.ip(), &headers)).to_string();
    let agent: String = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .chars()
        .take(300)
        .collect();
    let base = body.and_then(|Json(b)| b.base).unwrap_or_default();
    let public = crate::lunadesk::came_through(addrs.remote, via_lunadesk.is_some());
    let now = Instant::now();
    let poll = format!("{POLL_PREFIX}{}", security::random_hex(32));
    let code = {
        let mut map = REQUESTS.lock().unwrap_or_else(|e| e.into_inner());
        sweep(&mut map, now);
        let network = crate::sessions::network_of(&ip);
        if map.len() >= MAX_REQUESTS
            || map.values().filter(|r| r.ip_key == ip_key).count() >= MAX_PER_ADDRESS
            || map.values().filter(|r| crate::sessions::network_of(&r.ip) == network).count() >= MAX_PER_NETWORK
        {
            return error(StatusCode::TOO_MANY_REQUESTS, "Too many sign-in codes were asked for. Try again in a few minutes.");
        }
        let mut code = new_code();
        while map.contains_key(&code) {
            code = new_code();
        }
        map.insert(
            code.clone(),
            Request {
                poll_hash: security::sha256_hex(&poll),
                expires: now + TTL,
                created: now,
                created_unix: chrono::Utc::now().timestamp(),
                ip,
                ip_key,
                agent,
                public,
                answer: Answer::Waiting,
            },
        );
        code
    };
    let link = approve_link(&base, &code);
    let qr = crate::mfa::qr_data_url(link.as_deref().unwrap_or(&code));
    Json(serde_json::json!({
        "code": code,
        "poll_token": poll,
        "expires_in": TTL.as_secs(),
        "interval": POLL_SECS,
        "link": link,
        "qr": qr,
    }))
    .into_response()
}

#[derive(Deserialize)]
pub struct PollRequest {
    pub poll_token: String,
}

// POST /api/auth/device/poll
pub async fn poll(State(state): State<Arc<SignalingState>>, Json(req): Json<PollRequest>) -> Response {
    if !req.poll_token.starts_with(POLL_PREFIX) || req.poll_token.len() > 128 {
        return Json(serde_json::json!({ "status": "expired" })).into_response();
    }
    let hash = security::sha256_hex(&req.poll_token);
    let now = Instant::now();
    let found = {
        let mut map = REQUESTS.lock().unwrap_or_else(|e| e.into_inner());
        sweep(&mut map, now);
        let code = map.iter().find(|(_, r)| security::ct_eq(&r.poll_hash, &hash)).map(|(c, _)| c.clone());
        match code {
            None => None,
            Some(code) => match map[&code].answer.clone() {
                // The sign-in is handed out once.
                Answer::Approved { .. } => map.remove(&code).map(|r| (r.answer, (r.ip, r.agent, r.public))),
                Answer::Denied => {
                    map.remove(&code);
                    Some((Answer::Denied, Default::default()))
                }
                Answer::Waiting => Some((Answer::Waiting, Default::default())),
            },
        }
    };
    match found {
        None => Json(serde_json::json!({ "status": "expired" })).into_response(),
        Some((Answer::Waiting, _)) => Json(serde_json::json!({ "status": "waiting" })).into_response(),
        Some((Answer::Denied, _)) => Json(serde_json::json!({ "status": "denied" })).into_response(),
        Some((Answer::Approved { user_id, username }, (ip, agent, public))) => {
            // Made now, from the account as it is now.
            let row: Option<(String, i64, i64)> =
                match sqlx::query_as("SELECT COALESCE(role, 'user'), is_active, token_version FROM users WHERE id = ?")
                    .bind(&user_id)
                    .fetch_optional(&state.db)
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        error!("Database error: {}", e);
                        return error(StatusCode::INTERNAL_SERVER_ERROR, "Internal Database Error");
                    }
                };
            // Disabled meanwhile: no sign-in.
            let Some((role, _, version)) = row.filter(|(_, active, _)| *active != 0) else {
                return Json(serde_json::json!({ "status": "denied" })).into_response();
            };
            // Through the public address: as for a password sign-in there.
            if public && !has_mfa(&state, &user_id).await {
                state.audit.login_failed(&username, Some(ip), "two_factor_required");
                return Json(serde_json::json!({ "status": "denied", "error": PUBLIC_NEEDS_MFA, "code": "two_factor_required" })).into_response();
            }
            let sign_in = crate::auth::SignIn { ip: Some(ip.clone()), user_agent: agent, method: "qr".into() };
            let token = match crate::auth::start_session(&state.db, &user_id, &username, &role, version, &sign_in).await {
                Ok(t) => t,
                Err(e) => {
                    error!("Token error: {}", e);
                    return error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to generate token");
                }
            };
            state.audit.login(&user_id, &username, Some(ip), "qr");
            info!("{} signed a device in with a sign-in code", username);
            Json(serde_json::json!({ "status": "approved", "token": token, "username": username, "role": role })).into_response()
        }
    }
}

/// Whether two addresses are on one network (same IPv4 /24 or IPv6 /64).
pub fn same_network(a: &str, b: &str) -> bool {
    crate::sessions::network_of(a) == crate::sessions::network_of(b)
}

/// A request's facts for the approver (at `approver_ip`).
fn describe(code: &str, r: &Request, now: Instant, approver_ip: &str) -> serde_json::Value {
    serde_json::json!({
        "code": code,
        "ip": r.ip,
        "your_ip": approver_ip,
        // Not on the approver's network: the device is somewhere else, the
        // usual sign of a code someone sent ("scan this").
        "same_network": same_network(&r.ip, approver_ip),
        "browser": browser_of(&r.agent),
        "created_at": r.created_unix,
        "age_secs": now.saturating_duration_since(r.created).as_secs(),
        "expires_in": r.expires.saturating_duration_since(now).as_secs(),
    })
}

/// The open request of `input`, for `user` (wrong codes count against them).
fn lookup<T>(user: &AuthenticatedUser, input: &str, f: impl FnOnce(&str, &mut Request, Instant) -> T) -> Result<T, Response> {
    if user.role == "guest" {
        return Err(error(StatusCode::FORBIDDEN, "A guest cannot sign other devices in"));
    }
    let now = Instant::now();
    let key = format!("device-login\n{}", user.user_id);
    let Some(attempt) = LOOKUP_LIMIT.try_begin(&key, now) else {
        return Err(error(StatusCode::TOO_MANY_REQUESTS, "Too many wrong codes. Try again in a few minutes."));
    };
    let mut map = REQUESTS.lock().unwrap_or_else(|e| e.into_inner());
    sweep(&mut map, now);
    let Some(code) = normalize_code(input).filter(|c| map.get(c).is_some_and(|r| r.answer == Answer::Waiting)) else {
        attempt.fail();
        return Err(error(StatusCode::NOT_FOUND, "No device is waiting with this code (it lasts 5 minutes). Check the code on the device's screen."));
    };
    attempt.succeed();
    let r = map.get_mut(&code).expect("looked up above");
    Ok(f(&code, r, now))
}

// GET /api/auth/device/{code}
pub async fn info(
    user: AuthenticatedUser,
    ConnectInfo(addrs): ConnectInfo<ConnAddrs>,
    headers: HeaderMap,
    Path(code): Path<String>,
) -> Response {
    let me = security::canonical_ip(security::client_ip(addrs.remote.ip(), &headers)).to_string();
    match lookup(&user, &code, |c, r, now| describe(c, r, now, &me)) {
        Ok(v) => Json(v).into_response(),
        Err(e) => e,
    }
}

#[derive(Deserialize)]
pub struct ApproveRequest {
    pub approve: bool,
}

// POST /api/auth/device/{code}/approve
pub async fn approve(
    user: AuthenticatedUser,
    State(state): State<Arc<SignalingState>>,
    ConnectInfo(addrs): ConnectInfo<ConnAddrs>,
    headers: HeaderMap,
    Path(code): Path<String>,
    Json(req): Json<ApproveRequest>,
) -> Response {
    // Only from a kept sign-in (sessions.rs): it is tied to its browser and
    // listed, so a copied token cannot be turned into fresh sign-ins.
    if crate::sessions::own_sid(&headers).is_none() {
        return error(StatusCode::FORBIDDEN, "Sign in again on this device to approve other devices");
    }
    let by_ip = security::canonical_ip(security::client_ip(addrs.remote.ip(), &headers)).to_string();
    let approve_attempt = if req.approve {
        match APPROVE_LIMIT.try_begin(&user.user_id, Instant::now()) {
            Some(a) => Some(a),
            None => return error(StatusCode::TOO_MANY_REQUESTS, "Too many devices were signed in from this account. Try again later."),
        }
    } else {
        None
    };
    // Known before the code is looked up (the database cannot be asked
    // inside it): would this account be refused a sign-in through the public address?
    let refused_if_public = req.approve && !has_mfa(&state, &user.user_id).await;
    let mut refused = false;
    let answer = if req.approve {
        Answer::Approved { user_id: user.user_id.clone(), username: user.username.clone() }
    } else {
        Answer::Denied
    };
    let device = match lookup(&user, &code, |c, r, now| {
        if refused_if_public && r.public {
            refused = true;
        } else {
            r.answer = answer;
        }
        describe(c, r, now, &by_ip)
    }) {
        Ok(d) => d,
        Err(e) => return e,
    };
    if refused {
        if let Some(a) = approve_attempt {
            a.succeed();
        }
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({ "error": PUBLIC_NEEDS_MFA, "code": "two_factor_required" }))).into_response();
    }
    // Every approval counts against the account's allowance.
    if let Some(a) = approve_attempt {
        a.fail();
    }
    state.audit.action(
        &user.user_id,
        &user.username,
        crate::audit::kind::LOGIN,
        None,
        serde_json::json!({
            "device_login": if req.approve { "approved" } else { "denied" },
            "device_ip": device["ip"],
            "device_browser": device["browser"],
            "same_network": device["same_network"],
            "approved_from": by_ip,
        }),
    );
    Json(serde_json::json!({ "ok": true, "approved": req.approve })).into_response()
}

/// Two-step sign-in is on for the account, or not needed: the rule is off.
/// A database error counts as "not on" (refused rather than let through).
async fn has_mfa(state: &SignalingState, user_id: &str) -> bool {
    !crate::lunadesk::requires_mfa(&state.db).await || matches!(crate::mfa::is_enabled(&state.db, user_id).await, Ok(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_eight_unambiguous_letters() {
        for _ in 0..200 {
            let c = new_code();
            assert_eq!(c.len(), 9);
            assert_eq!(&c[4..5], "-");
            assert!(c.bytes().filter(|b| *b != b'-').all(|b| ALPHABET.contains(&b)), "{c}");
            assert_eq!(normalize_code(&c).as_deref(), Some(c.as_str()));
        }
        assert_ne!(new_code(), new_code());
    }

    #[test]
    fn typed_codes_are_tidied() {
        assert_eq!(normalize_code(" bcdf ghjk ").as_deref(), Some("BCDF-GHJK"));
        assert_eq!(normalize_code("BCDF-GHJK").as_deref(), Some("BCDF-GHJK"));
        assert_eq!(normalize_code("BCDFGHJ"), None);
        assert_eq!(normalize_code("BCDF-GHJKL"), None);
        assert_eq!(normalize_code("ABCD-EFGH"), None); // vowels are never in a code
        assert_eq!(normalize_code("../../etc"), None);
    }

    #[test]
    fn the_link_is_the_page_with_the_code() {
        assert_eq!(approve_link("https://lunaris.example/", "BCDF-GHJK").as_deref(), Some("https://lunaris.example/?login_code=BCDF-GHJK"));
        assert_eq!(approve_link("http://192.168.1.5:8090", "BCDF-GHJK").as_deref(), Some("http://192.168.1.5:8090/?login_code=BCDF-GHJK"));
        assert_eq!(approve_link("javascript:alert(1)", "X"), None);
        assert_eq!(approve_link("https://a.example/?x=1", "X"), None);
        assert_eq!(approve_link("https://a.example\"><svg", "X"), None);
        assert_eq!(approve_link("", "X"), None);
    }

    #[test]
    fn browsers_are_named() {
        let android = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Mobile Safari/537.36";
        assert_eq!(browser_of(android), "Chrome · Android");
        let mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
        assert_eq!(browser_of(mac), "Safari · macOS");
        assert_eq!(browser_of("Mozilla/5.0 (Windows NT 10.0) Gecko/20100101 Firefox/140.0"), "Firefox · Windows");
        assert_eq!(browser_of("curl/8"), "?");
    }
}

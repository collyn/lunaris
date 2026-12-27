//! The access log: who signed in, who opened which computer and for how
//! long, who moved files, and what administrators changed. Administrators
//! read it on the web page (GET /api/admin/audit); rows older than the
//! retention (server setting `audit_retention_days`, 180 days by default)
//! are removed.
//!
//! Rows are written by one task from a queue, so the signaling paths that
//! record events never wait on the database. A row keeps the user's and
//! the computer's names as they were, so it still reads right after either
//! is renamed or removed. Chat text and the clipboard are never logged;
//! a file sent in the chat is logged by its name and size.
//!
//! Sessions: a stream session is recorded when the server hands it to the
//! computer, the decision of the person at the computer when asked, and its
//! end with how long it lasted and why. A new request on the same
//! connection for the same computer (new stream settings) continues the
//! session. A connection that goes away ends whatever it still had, so an
//! end the signaling forgot to report is still logged.
//!
//! Connections that do not pass through this server (direct connections
//! to an agent on the LAN) are not in this log.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use tokio::sync::{mpsc, oneshot};
use tracing::{error, info, warn};

use crate::auth::AdminUser;
use crate::signaling::SignalingState;

pub const RETENTION_KEY: &str = "audit_retention_days";
pub const DEFAULT_RETENTION_DAYS: i64 = 180;
pub const MIN_RETENTION_DAYS: i64 = 1;
pub const MAX_RETENTION_DAYS: i64 = 3650;
/// How often old rows are removed.
const PRUNE_EVERY: Duration = Duration::from_secs(6 * 3600);
/// Rows one page of the log has at most.
pub const MAX_PAGE: i64 = 500;
/// Rows one export has at most.
pub const MAX_EXPORT: i64 = 100_000;

/// What happened (the `kind` column). The web page names them.
pub mod kind {
    pub const LOGIN: &str = "login";
    pub const LOGIN_FAILED: &str = "login_failed";
    /// The desktop app opened a computer with a link ticket.
    pub const LINK_OPENED: &str = "link_opened";
    pub const SESSION_START: &str = "session_start";
    /// The person at the computer accepted, denied or did not answer.
    pub const SESSION_ACCESS: &str = "session_access";
    pub const SESSION_END: &str = "session_end";
    pub const FILES_START: &str = "files_start";
    pub const FILES_END: &str = "files_end";
    pub const CHAT_FILE: &str = "chat_file";
    pub const USER_CREATED: &str = "user_created";
    pub const USER_CHANGED: &str = "user_changed";
    pub const USER_DELETED: &str = "user_deleted";
    pub const SIGNED_OUT_EVERYWHERE: &str = "signed_out_everywhere";
    pub const MFA_ENABLED: &str = "mfa_enabled";
    pub const MFA_DISABLED: &str = "mfa_disabled";
    pub const MFA_RESET: &str = "mfa_reset";
    pub const GROUP_CREATED: &str = "group_created";
    pub const GROUP_CHANGED: &str = "group_changed";
    pub const GROUP_DELETED: &str = "group_deleted";
    pub const HOST_REMOVED: &str = "host_removed";
    pub const HOST_RENAMED: &str = "host_renamed";
    pub const HOST_KEY_RESET: &str = "host_key_reset";
    pub const HOST_UPDATE: &str = "host_update";
    /// The server was updated from its web page (self_update.rs).
    pub const SERVER_UPDATE: &str = "server_update";
    /// Wake-on-LAN packets were sent for the computer.
    pub const HOST_WAKE: &str = "host_wake";
    /// The computer, or its agent, was restarted from the web.
    pub const HOST_RESTART: &str = "host_restart";
    pub const HOST_SETTINGS: &str = "host_settings";
    pub const INSTALL_TOKEN_CREATED: &str = "install_token_created";
    pub const INSTALL_TOKEN_REVOKED: &str = "install_token_revoked";
    pub const BACKUP_DOWNLOADED: &str = "backup_downloaded";
    pub const SERVER_SETTINGS: &str = "server_settings";
    pub const INVITE_CREATED: &str = "invite_created";
    /// A guest opened an invite link.
    pub const INVITE_USED: &str = "invite_used";
    pub const INVITE_REVOKED: &str = "invite_revoked";
}

/// Why a session ended (`reason` of `session_end` / `files_end`).
pub mod reason {
    /// The viewer closed it.
    pub const CLOSED: &str = "closed";
    /// An administrator ended it from another viewer's Sessions list.
    pub const ENDED_BY_ADMIN: &str = "ended_by_admin";
    /// The viewer's connection to the server went away.
    pub const DISCONNECTED: &str = "disconnected";
    /// The computer ended it (the person at it, or the agent).
    pub const HOST_ENDED: &str = "host_ended";
    /// The computer's agent went away or was disconnected.
    pub const HOST_GONE: &str = "host_gone";
    /// The user lost access to the computer.
    pub const ACCESS_REMOVED: &str = "access_removed";
    /// The user's sessions were ended (signed out, disabled, new password).
    pub const SIGNED_OUT: &str = "signed_out";
    /// Another session took the computer (an agent that runs one session).
    pub const REPLACED: &str = "replaced";
    /// The connection opened another computer instead.
    pub const SWITCHED: &str = "switched";
    /// The computer could not be reached when the session was handed to it.
    pub const UNREACHABLE: &str = "unreachable";
}

/// One row to write. `username` / host name are looked up when not given.
#[derive(Debug, Clone, Default)]
pub struct Event {
    pub kind: &'static str,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub host_id: Option<String>,
    /// The computer's name when the caller has it (it is about to be removed).
    pub host_name: Option<String>,
    pub ip: Option<String>,
    pub detail: Value,
    /// Unix milliseconds.
    pub at: i64,
}

/// Names seen lately, for rows written after a user or computer is gone (a
/// removed computer's sessions end after its row went).
#[derive(Default)]
struct Names {
    users: HashMap<String, String>,
    hosts: HashMap<String, String>,
}

/// Names kept at most (each map); older ones are dropped all at once.
const MAX_NAMES: usize = 10_000;

impl Names {
    fn keep(map: &mut HashMap<String, String>, id: &str, name: &str) {
        if map.len() >= MAX_NAMES && !map.contains_key(id) {
            map.clear();
        }
        map.insert(id.to_string(), name.to_string());
    }
}

enum Job {
    Write(Event),
    #[cfg_attr(not(test), allow(dead_code))]
    Flush(oneshot::Sender<()>),
}

struct Conn {
    user_id: String,
    ip: Option<String>,
    /// "web" or "app" (`set_client`); "" not said.
    client: String,
}

#[derive(Clone)]
struct Open {
    host_id: String,
    user_id: String,
    started: i64,
    /// The computer shown through the host (a stream's; None: its screen).
    source_id: Option<String>,
}

/// A stream session open now (`Audit::streams_on`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenStream {
    pub conn_id: String,
    pub user_id: String,
    pub ip: Option<String>,
    pub client: String,
    pub started: i64,
}

pub struct Audit {
    tx: mpsc::UnboundedSender<Job>,
    /// Until `start` takes it (tests write with `flush`).
    rx: Mutex<Option<mpsc::UnboundedReceiver<Job>>>,
    conns: Mutex<HashMap<String, Conn>>,
    streams: Mutex<HashMap<String, Open>>,
    files: Mutex<HashMap<String, Open>>,
    names: Arc<Mutex<Names>>,
}

impl Default for Audit {
    fn default() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        Self {
            tx,
            rx: Mutex::new(Some(rx)),
            conns: Mutex::default(),
            streams: Mutex::default(),
            files: Mutex::default(),
            names: Arc::default(),
        }
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// A name someone typed (a username at sign-in): no control characters, 64
/// bytes at most.
pub fn clean_name(name: &str) -> String {
    common::chat_name(name)
}

impl Audit {
    /// Starts the task that writes rows and removes old ones.
    pub fn start(&self, db: SqlitePool) {
        let Some(mut rx) = self.rx.lock().unwrap().take() else { return };
        let names = self.names.clone();
        tokio::spawn(async move {
            let mut prune = tokio::time::interval(PRUNE_EVERY);
            loop {
                tokio::select! {
                    job = rx.recv() => match job {
                        Some(Job::Write(event)) => write(&db, &names, event).await,
                        Some(Job::Flush(done)) => { let _ = done.send(()); }
                        None => break,
                    },
                    _ = prune.tick() => prune_old(&db).await,
                }
            }
        });
    }

    /// Writes everything recorded so far (tests).
    #[cfg(test)]
    pub async fn flush(&self, db: &SqlitePool) {
        let pending: Option<Vec<Job>> = {
            let mut guard = self.rx.lock().unwrap();
            guard.as_mut().map(|rx| std::iter::from_fn(|| rx.try_recv().ok()).collect())
        };
        match pending {
            Some(jobs) => {
                for job in jobs {
                    if let Job::Write(event) = job {
                        write(db, &self.names, event).await;
                    }
                }
            }
            // The writer task runs: wait until it got this far.
            None => {
                let (done, wait) = oneshot::channel();
                let _ = self.tx.send(Job::Flush(done));
                let _ = wait.await;
            }
        }
    }

    pub fn record(&self, mut event: Event) {
        if event.at == 0 {
            event.at = now_ms();
        }
        let _ = self.tx.send(Job::Write(event));
    }

    /// An administrator's (or a user's own) change.
    pub fn action(&self, user_id: &str, username: &str, kind: &'static str, host_id: Option<&str>, detail: Value) {
        self.record(Event {
            kind,
            user_id: Some(user_id.to_string()),
            username: Some(username.to_string()),
            host_id: host_id.map(str::to_string),
            detail,
            ..Default::default()
        });
    }

    pub fn login(&self, user_id: &str, username: &str, ip: Option<String>, method: &str) {
        self.record(Event {
            kind: kind::LOGIN,
            user_id: Some(user_id.to_string()),
            username: Some(username.to_string()),
            ip,
            detail: json!({ "method": method }),
            ..Default::default()
        });
    }

    /// A refused sign-in. `username` is what was typed (it may be no account).
    pub fn login_failed(&self, username: &str, ip: Option<String>, why: &str) {
        self.record(Event {
            kind: kind::LOGIN_FAILED,
            username: Some(clean_name(username)),
            ip,
            detail: json!({ "reason": why }),
            ..Default::default()
        });
    }

    /// A client WebSocket of `user_id` from `ip` opened.
    pub fn conn_opened(&self, conn_id: &str, user_id: &str, ip: Option<String>) {
        self.conns.lock().unwrap().insert(conn_id.to_string(), Conn { user_id: user_id.to_string(), ip, client: String::new() });
    }

    /// What the connection `conn_id` is ("web" or "app"), for the Sessions list.
    pub fn set_client(&self, conn_id: &str, client: &str) {
        if let Some(conn) = self.conns.lock().unwrap().get_mut(conn_id) {
            conn.client = client.to_string();
        }
    }

    /// The stream sessions open on `host_id` showing `source_id` (None: its
    /// own screen), oldest first.
    pub fn streams_on(&self, host_id: &str, source_id: Option<&str>) -> Vec<OpenStream> {
        let streams = self.streams.lock().unwrap();
        let conns = self.conns.lock().unwrap();
        let mut list: Vec<OpenStream> = streams
            .iter()
            .filter(|(_, o)| o.host_id == host_id && o.source_id.as_deref() == source_id)
            .map(|(conn_id, o)| {
                let conn = conns.get(conn_id);
                OpenStream {
                    conn_id: conn_id.clone(),
                    user_id: o.user_id.clone(),
                    ip: conn.and_then(|c| c.ip.clone()),
                    client: conn.map(|c| c.client.clone()).unwrap_or_default(),
                    started: o.started,
                }
            })
            .collect();
        list.sort_by(|a, b| a.started.cmp(&b.started).then_with(|| a.conn_id.cmp(&b.conn_id)));
        list
    }

    /// The host and source of the stream session of `conn_id`, if it has one.
    pub fn stream_of(&self, conn_id: &str) -> Option<(String, Option<String>)> {
        self.streams.lock().unwrap().get(conn_id).map(|o| (o.host_id.clone(), o.source_id.clone()))
    }

    /// The connection went away: what it still had ends now.
    pub fn conn_closed(&self, conn_id: &str) {
        self.stream_ended(conn_id, reason::DISCONNECTED);
        self.files_ended(conn_id, reason::DISCONNECTED);
        self.conns.lock().unwrap().remove(conn_id);
    }

    fn conn_event(&self, conn_id: &str, kind: &'static str, user_id: &str, host_id: &str, detail: Value) -> Event {
        let ip = self.conns.lock().unwrap().get(conn_id).and_then(|c| c.ip.clone());
        Event {
            kind,
            user_id: Some(user_id.to_string()),
            host_id: Some(host_id.to_string()),
            ip,
            detail,
            ..Default::default()
        }
    }

    fn user_of(&self, conn_id: &str) -> Option<String> {
        self.conns.lock().unwrap().get(conn_id).map(|c| c.user_id.clone())
    }

    /// The server handed a stream session of `conn_id` on `host_id` to the
    /// computer. The same computer again on the same connection (new
    /// settings) is the same session.
    pub fn stream_started(&self, conn_id: &str, host_id: &str, source_id: Option<&str>, took_over: bool) {
        let Some(user_id) = self.user_of(conn_id) else { return };
        let previous = self.streams.lock().unwrap().get(conn_id).cloned();
        if let Some(previous) = previous {
            if previous.host_id == host_id {
                return;
            }
            self.stream_ended(conn_id, reason::SWITCHED);
        }
        let started = now_ms();
        self.streams.lock().unwrap().insert(
            conn_id.to_string(),
            Open { host_id: host_id.to_string(), user_id: user_id.clone(), started, source_id: source_id.map(str::to_string) },
        );
        let mut detail = json!({ "conn": conn_id });
        if let Some(source) = source_id {
            detail["source_id"] = json!(source);
        }
        if took_over {
            detail["took_over"] = json!(true);
        }
        let mut event = self.conn_event(conn_id, kind::SESSION_START, &user_id, host_id, detail);
        event.at = started;
        self.record(event);
    }

    /// What the person at the computer said about the session of `conn_id`
    /// ("accepted", "denied", "timeout").
    pub fn stream_access(&self, conn_id: &str, host_id: &str, status: &str) {
        if !matches!(status, "accepted" | "denied" | "timeout") {
            return;
        }
        let open = self.streams.lock().unwrap().get(conn_id).cloned();
        let Some(open) = open.filter(|o| o.host_id == host_id) else { return };
        let event = self.conn_event(conn_id, kind::SESSION_ACCESS, &open.user_id, host_id, json!({ "conn": conn_id, "status": status }));
        self.record(event);
    }

    /// The stream session of `conn_id` (if it has one) ended.
    pub fn stream_ended(&self, conn_id: &str, why: &str) {
        let open = self.streams.lock().unwrap().remove(conn_id);
        if let Some(open) = open {
            self.ended(conn_id, kind::SESSION_END, open, why);
        }
    }

    /// Every session and file session on `host_id` ended (its agent went away).
    pub fn host_sessions_ended(&self, host_id: &str, why: &str) {
        let on_host = |map: &Mutex<HashMap<String, Open>>| -> Vec<String> {
            map.lock().unwrap().iter().filter(|(_, o)| o.host_id == host_id).map(|(c, _)| c.clone()).collect()
        };
        for conn in on_host(&self.streams) {
            self.stream_ended(&conn, why);
        }
        for conn in on_host(&self.files) {
            self.files_ended(&conn, why);
        }
    }

    pub fn files_started(&self, conn_id: &str, host_id: &str, source_id: Option<&str>) {
        let Some(user_id) = self.user_of(conn_id) else { return };
        // One file session per connection: a new one ends the one before.
        self.files_ended(conn_id, reason::SWITCHED);
        let started = now_ms();
        self.files.lock().unwrap().insert(
            conn_id.to_string(),
            Open { host_id: host_id.to_string(), user_id: user_id.clone(), started, source_id: source_id.map(str::to_string) },
        );
        let mut detail = json!({ "conn": conn_id });
        if let Some(source) = source_id {
            detail["source_id"] = json!(source);
        }
        let mut event = self.conn_event(conn_id, kind::FILES_START, &user_id, host_id, detail);
        event.at = started;
        self.record(event);
    }

    pub fn files_ended(&self, conn_id: &str, why: &str) {
        let open = self.files.lock().unwrap().remove(conn_id);
        if let Some(open) = open {
            self.ended(conn_id, kind::FILES_END, open, why);
        }
    }

    fn ended(&self, conn_id: &str, kind: &'static str, open: Open, why: &str) {
        let at = now_ms();
        let seconds = ((at - open.started).max(0) + 500) / 1000;
        let mut event =
            self.conn_event(conn_id, kind, &open.user_id, &open.host_id, json!({ "conn": conn_id, "reason": why, "seconds": seconds }));
        event.at = at;
        self.record(event);
    }

    /// A file named in a chat line of `host_id`: by a user's connection
    /// (`conn_id`), or by the person at the computer (None).
    pub fn chat_file(&self, conn_id: Option<&str>, host_id: &str, name: &str, size: u64) {
        let detail = json!({ "name": name, "size": size, "from_host": conn_id.is_none() });
        let event = match conn_id.and_then(|c| self.user_of(c).map(|u| (c, u))) {
            Some((conn, user)) => self.conn_event(conn, kind::CHAT_FILE, &user, host_id, detail),
            None => Event { kind: kind::CHAT_FILE, host_id: Some(host_id.to_string()), detail, ..Default::default() },
        };
        self.record(event);
    }
}

async fn write(db: &SqlitePool, names: &Mutex<Names>, event: Event) {
    let username = match (&event.username, &event.user_id) {
        (Some(name), _) => Some(name.clone()),
        (None, Some(id)) if crate::invites::is_guest(id) => crate::invites::guest_label(db, id).await,
        (None, Some(id)) => match sqlx::query_scalar::<_, String>("SELECT username FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
        {
            Some(name) => Some(name),
            None => names.lock().unwrap().users.get(id).cloned(),
        },
        _ => None,
    };
    if let (Some(id), Some(name)) = (&event.user_id, &username) {
        Names::keep(&mut names.lock().unwrap().users, id, name);
    }
    let host_name = match (&event.host_name, &event.host_id) {
        (Some(name), _) => Some(name.clone()),
        (None, Some(id)) => match host_name(db, id).await {
            Some(name) => Some(name),
            None => names.lock().unwrap().hosts.get(id).cloned(),
        },
        _ => None,
    };
    if let (Some(id), Some(name)) = (&event.host_id, &host_name) {
        Names::keep(&mut names.lock().unwrap().hosts, id, name);
    }
    let detail = if event.detail.is_null() { None } else { Some(event.detail.to_string()) };
    let result = sqlx::query(
        "INSERT INTO audit_events (at, kind, user_id, username, host_id, host_name, ip, detail) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(event.at)
    .bind(event.kind)
    .bind(&event.user_id)
    .bind(username)
    .bind(&event.host_id)
    .bind(host_name)
    .bind(&event.ip)
    .bind(detail)
    .execute(db)
    .await;
    if let Err(e) = result {
        error!("Could not write to the access log: {}", e);
    }
}

pub(crate) async fn host_name(db: &SqlitePool, host_id: &str) -> Option<String> {
    sqlx::query_scalar::<_, String>(concat!("SELECT ", crate::db::host_name_sql!(), " FROM hosts h WHERE h.id = ?"))
        .bind(host_id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
}

pub async fn retention_days(db: &SqlitePool) -> i64 {
    sqlx::query_scalar::<_, String>("SELECT value FROM server_settings WHERE key = ?")
        .bind(RETENTION_KEY)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|d| (MIN_RETENTION_DAYS..=MAX_RETENTION_DAYS).contains(d))
        .unwrap_or(DEFAULT_RETENTION_DAYS)
}

async fn prune_old(db: &SqlitePool) {
    let days = retention_days(db).await;
    let cutoff = now_ms() - days * 86_400_000;
    match sqlx::query("DELETE FROM audit_events WHERE at < ?").bind(cutoff).execute(db).await {
        Ok(done) if done.rows_affected() > 0 => {
            info!("Access log: removed {} row(s) older than {} days", done.rows_affected(), days)
        }
        Ok(_) => {}
        Err(e) => warn!("Access log: could not remove old rows: {}", e),
    }
}

// --- Reading it (administrators) ---

#[derive(Deserialize, Default)]
pub struct Filter {
    pub host_id: Option<String>,
    pub user_id: Option<String>,
    /// Comma-separated kinds, or a group: "sessions", "logins", "changes".
    pub kinds: Option<String>,
    /// Unix milliseconds, inclusive.
    pub since: Option<i64>,
    /// Unix milliseconds, exclusive.
    pub until: Option<i64>,
    /// Rows with a smaller id only (the next page).
    pub before_id: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Row {
    pub id: i64,
    pub at: i64,
    pub kind: String,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub host_id: Option<String>,
    pub host_name: Option<String>,
    pub ip: Option<String>,
    pub detail: Value,
}

const SESSION_KINDS: &[&str] = &[
    kind::SESSION_START,
    kind::SESSION_ACCESS,
    kind::SESSION_END,
    kind::FILES_START,
    kind::FILES_END,
    kind::CHAT_FILE,
];
const LOGIN_KINDS: &[&str] = &[kind::LOGIN, kind::LOGIN_FAILED, kind::LINK_OPENED];

/// The kinds a filter names; None = all. Unknown words are left out (only
/// plain words reach the query, and they are bound, never spliced).
fn kinds_of(filter: &str) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    let mut changes = false;
    for word in filter.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        match word {
            "sessions" => out.extend(SESSION_KINDS.iter().map(|k| k.to_string())),
            "logins" => out.extend(LOGIN_KINDS.iter().map(|k| k.to_string())),
            "changes" => changes = true,
            w if w.len() <= 40 && w.chars().all(|c| c.is_ascii_lowercase() || c == '_') => out.push(w.to_string()),
            _ => {}
        }
    }
    if changes {
        // Everything that is neither a session nor a sign-in.
        return Some(vec![format!("!{}", out.join(","))]);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

pub async fn query(db: &SqlitePool, filter: &Filter, max: i64) -> Result<Vec<Row>, sqlx::Error> {
    let mut sql = String::from("SELECT id, at, kind, user_id, username, host_id, host_name, ip, detail FROM audit_events WHERE 1 = 1");
    let mut binds: Vec<Value> = Vec::new();
    if let Some(h) = filter.host_id.as_deref().filter(|s| !s.is_empty()) {
        sql.push_str(" AND host_id = ?");
        binds.push(json!(h));
    }
    if let Some(u) = filter.user_id.as_deref().filter(|s| !s.is_empty()) {
        sql.push_str(" AND user_id = ?");
        binds.push(json!(u));
    }
    match filter.kinds.as_deref().and_then(kinds_of) {
        Some(kinds) if kinds.len() == 1 && kinds[0].starts_with('!') => {
            // "changes": not a session or sign-in kind (plus any others named).
            let named: Vec<&str> = kinds[0][1..].split(',').filter(|k| !k.is_empty()).collect();
            let skip: Vec<&str> = SESSION_KINDS.iter().chain(LOGIN_KINDS.iter()).copied().collect();
            sql.push_str(" AND (kind NOT IN (");
            sql.push_str(&vec!["?"; skip.len()].join(", "));
            sql.push(')');
            binds.extend(skip.iter().map(|k| json!(k)));
            if !named.is_empty() {
                sql.push_str(" OR kind IN (");
                sql.push_str(&vec!["?"; named.len()].join(", "));
                sql.push(')');
                binds.extend(named.iter().map(|k| json!(k)));
            }
            sql.push(')');
        }
        Some(kinds) => {
            sql.push_str(" AND kind IN (");
            sql.push_str(&vec!["?"; kinds.len()].join(", "));
            sql.push(')');
            binds.extend(kinds.iter().map(|k| json!(k)));
        }
        None => {}
    }
    if let Some(since) = filter.since {
        sql.push_str(" AND at >= ?");
        binds.push(json!(since));
    }
    if let Some(until) = filter.until {
        sql.push_str(" AND at < ?");
        binds.push(json!(until));
    }
    if let Some(before) = filter.before_id {
        sql.push_str(" AND id < ?");
        binds.push(json!(before));
    }
    let limit = filter.limit.unwrap_or(100).clamp(1, max);
    sql.push_str(" ORDER BY id DESC LIMIT ?");
    binds.push(json!(limit));

    let mut q = sqlx::query_as::<_, (i64, i64, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)>(
        // Only fixed text and "?" placeholders are put together; every value is bound.
        sqlx::AssertSqlSafe(sql),
    );
    for b in &binds {
        q = match b {
            Value::Number(n) => q.bind(n.as_i64().unwrap_or_default()),
            Value::String(s) => q.bind(s.clone()),
            _ => q,
        };
    }
    let rows = q.fetch_all(db).await?;
    Ok(rows
        .into_iter()
        .map(|(id, at, kind, user_id, username, host_id, host_name, ip, detail)| Row {
            id,
            at,
            kind,
            user_id,
            username,
            host_id,
            host_name,
            ip,
            detail: detail.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or(Value::Null),
        })
        .collect())
}

fn db_error(e: sqlx::Error) -> Response {
    error!("Database error: {}", e);
    (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "Internal Database Error" }))).into_response()
}

/// GET /api/admin/audit: a page of the log, newest first.
pub async fn list(_admin: AdminUser, Query(filter): Query<Filter>, State(state): State<Arc<SignalingState>>) -> Response {
    match query(&state.db, &filter, MAX_PAGE).await {
        Ok(rows) => {
            let limit = filter.limit.unwrap_or(100).clamp(1, MAX_PAGE);
            let next = if rows.len() as i64 == limit { rows.last().map(|r| r.id) } else { None };
            Json(json!({ "events": rows, "next_before_id": next })).into_response()
        }
        Err(e) => db_error(e),
    }
}

/// A CSV field: quoted, and a leading = + - @ made harmless for
/// spreadsheets (names and file names come from users).
fn csv_field(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
    format!("\"{}\"", s.replace('"', "\"\""))
}

pub fn to_csv(rows: &[Row]) -> String {
    let mut out = String::from("time_utc,kind,user,host,ip,detail\n");
    for r in rows {
        let time = chrono::DateTime::from_timestamp_millis(r.at).map(|t| t.to_rfc3339()).unwrap_or_default();
        let detail = if r.detail.is_null() { String::new() } else { r.detail.to_string() };
        let fields = [
            time,
            r.kind.clone(),
            r.username.clone().unwrap_or_default(),
            r.host_name.clone().or_else(|| r.host_id.clone()).unwrap_or_default(),
            r.ip.clone().unwrap_or_default(),
            detail,
        ];
        out.push_str(&fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

/// GET /api/admin/audit/export: the rows a filter finds, as CSV.
pub async fn export(admin: AdminUser, Query(mut filter): Query<Filter>, State(state): State<Arc<SignalingState>>) -> Response {
    filter.limit = Some(filter.limit.unwrap_or(MAX_EXPORT));
    match query(&state.db, &filter, MAX_EXPORT).await {
        Ok(rows) => {
            info!("Access log exported by {} ({} rows)", admin.username, rows.len());
            (
                [
                    (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                    (header::CONTENT_DISPOSITION, "attachment; filename=\"lunaris-access-log.csv\""),
                ],
                to_csv(&rows),
            )
                .into_response()
        }
        Err(e) => db_error(e),
    }
}

#[derive(Deserialize)]
pub struct SettingsBody {
    pub retention_days: i64,
}

/// GET /api/admin/audit/settings
pub async fn get_settings(_admin: AdminUser, State(state): State<Arc<SignalingState>>) -> Response {
    Json(json!({
        "retention_days": retention_days(&state.db).await,
        "min_days": MIN_RETENTION_DAYS,
        "max_days": MAX_RETENTION_DAYS,
    }))
    .into_response()
}

/// PUT /api/admin/audit/settings
pub async fn put_settings(admin: AdminUser, State(state): State<Arc<SignalingState>>, Json(body): Json<SettingsBody>) -> Response {
    if !(MIN_RETENTION_DAYS..=MAX_RETENTION_DAYS).contains(&body.retention_days) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": format!("Keep the log for {MIN_RETENTION_DAYS} to {MAX_RETENTION_DAYS} days.") })),
        )
            .into_response();
    }
    let before = retention_days(&state.db).await;
    let saved = sqlx::query("INSERT INTO server_settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
        .bind(RETENTION_KEY)
        .bind(body.retention_days.to_string())
        .execute(&state.db)
        .await;
    if let Err(e) = saved {
        return db_error(e);
    }
    if before != body.retention_days {
        state.audit.action(
            &admin.user_id,
            &admin.username,
            kind::SERVER_SETTINGS,
            None,
            json!({ "audit_retention_days": { "from": before, "to": body.retention_days } }),
        );
    }
    Json(json!({ "retention_days": body.retention_days })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn db() -> SqlitePool {
        crate::security::tests::test_db().await
    }

    async fn all(db: &SqlitePool) -> Vec<Row> {
        query(db, &Filter { limit: Some(MAX_PAGE), ..Default::default() }, MAX_PAGE).await.unwrap()
    }

    #[tokio::test]
    async fn a_session_is_logged_from_start_to_end_with_its_length() {
        let db = db().await;
        sqlx::query("INSERT INTO users (id, username, password_hash) VALUES ('u1', 'alice', 'x')").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO hosts (id, name, status) VALUES ('h1', 'Office PC', 'online')").execute(&db).await.unwrap();
        let audit = Audit::default();
        audit.conn_opened("c1", "u1", Some("10.0.0.5".into()));
        audit.stream_started("c1", "h1", None, false);
        audit.stream_access("c1", "h1", "waiting");
        audit.stream_access("c1", "h1", "accepted");
        // New settings on the same connection: the same session.
        audit.stream_started("c1", "h1", None, false);
        audit.conn_closed("c1");
        // Nothing left to end.
        audit.stream_ended("c1", reason::CLOSED);
        audit.flush(&db).await;

        let rows = all(&db).await;
        let kinds: Vec<&str> = rows.iter().rev().map(|r| r.kind.as_str()).collect();
        assert_eq!(kinds, [kind::SESSION_START, kind::SESSION_ACCESS, kind::SESSION_END]);
        for r in &rows {
            assert_eq!(r.username.as_deref(), Some("alice"));
            assert_eq!(r.host_name.as_deref(), Some("Office PC"));
            assert_eq!(r.ip.as_deref(), Some("10.0.0.5"));
        }
        assert_eq!(rows[1].detail["status"], "accepted");
        assert_eq!(rows[0].detail["reason"], reason::DISCONNECTED);
        assert!(rows[0].detail["seconds"].as_i64().is_some());
    }

    #[tokio::test]
    async fn the_names_stay_after_the_user_and_computer_are_gone() {
        let db = db().await;
        sqlx::query("INSERT INTO users (id, username, password_hash) VALUES ('u1', 'alice', 'x')").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO hosts (id, name, status, display_name) VALUES ('h1', 'pc', 'online', 'Den PC')").execute(&db).await.unwrap();
        let audit = Audit::default();
        audit.conn_opened("c1", "u1", None);
        audit.files_started("c1", "h1", Some("s1"));
        audit.host_sessions_ended("h1", reason::HOST_GONE);
        audit.flush(&db).await;
        sqlx::query("DELETE FROM hosts").execute(&db).await.unwrap();
        sqlx::query("DELETE FROM users").execute(&db).await.unwrap();
        let rows = all(&db).await;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].kind, kind::FILES_END);
        assert_eq!(rows[0].detail["reason"], reason::HOST_GONE);
        assert_eq!(rows[1].detail["source_id"], "s1");
        assert!(rows.iter().all(|r| r.username.as_deref() == Some("alice") && r.host_name.as_deref() == Some("Den PC")));
    }

    #[tokio::test]
    async fn another_computer_on_the_same_connection_ends_the_first_session() {
        let db = db().await;
        let audit = Audit::default();
        audit.conn_opened("c1", "u1", None);
        audit.stream_started("c1", "h1", None, false);
        audit.stream_started("c1", "h2", None, true);
        audit.flush(&db).await;
        let rows = all(&db).await;
        let got: Vec<(&str, Option<&str>)> = rows.iter().rev().map(|r| (r.kind.as_str(), r.host_id.as_deref())).collect();
        assert_eq!(got, [(kind::SESSION_START, Some("h1")), (kind::SESSION_END, Some("h1")), (kind::SESSION_START, Some("h2"))]);
        assert_eq!(rows[1].detail["reason"], reason::SWITCHED);
        assert_eq!(rows[0].detail["took_over"], true);
    }

    #[tokio::test]
    async fn a_typed_username_is_cleaned() {
        let db = db().await;
        let audit = Audit::default();
        audit.login_failed(&format!("ad\u{7}min\r\n{}", "x".repeat(200)), Some("1.2.3.4".into()), "password");
        audit.flush(&db).await;
        let rows = all(&db).await;
        let name = rows[0].username.clone().unwrap();
        assert!(name.starts_with("admin") && name.len() <= common::CHAT_MAX_NAME && !name.chars().any(char::is_control));
        assert_eq!(rows[0].user_id, None);
    }

    #[tokio::test]
    async fn filters_and_pages() {
        let db = db().await;
        let audit = Audit::default();
        audit.login("u1", "alice", None, "password");
        audit.login_failed("bob", None, "password");
        audit.action("u1", "alice", kind::USER_CREATED, None, json!({ "target": "carol" }));
        audit.conn_opened("c1", "u1", None);
        audit.stream_started("c1", "h1", None, false);
        audit.stream_started("c1", "h2", None, false);
        audit.flush(&db).await;

        let q = |kinds: &str, host: Option<&str>| Filter {
            kinds: Some(kinds.into()),
            host_id: host.map(str::to_string),
            limit: Some(100),
            ..Default::default()
        };
        assert_eq!(query(&db, &q("logins", None), MAX_PAGE).await.unwrap().len(), 2);
        assert_eq!(query(&db, &q("changes", None), MAX_PAGE).await.unwrap().len(), 1);
        assert_eq!(query(&db, &q("sessions", Some("h1")), MAX_PAGE).await.unwrap().len(), 2);
        assert_eq!(query(&db, &q("login_failed", None), MAX_PAGE).await.unwrap()[0].username.as_deref(), Some("bob"));
        // Words that are not kinds are dropped, never put in the query.
        assert_eq!(query(&db, &q("x' OR 1=1 --", None), MAX_PAGE).await.unwrap().len(), 6);

        let first = query(&db, &Filter { limit: Some(4), ..Default::default() }, MAX_PAGE).await.unwrap();
        assert_eq!(first.len(), 4);
        let rest = query(&db, &Filter { limit: Some(4), before_id: first.last().map(|r| r.id), ..Default::default() }, MAX_PAGE).await.unwrap();
        assert_eq!(rest.len(), 2);
        assert!(rest[0].id < first[3].id);
    }

    #[tokio::test]
    async fn old_rows_go() {
        let db = db().await;
        let audit = Audit::default();
        audit.record(Event { kind: kind::LOGIN, at: now_ms() - 200 * 86_400_000, ..Default::default() });
        audit.record(Event { kind: kind::LOGIN, ..Default::default() });
        audit.flush(&db).await;
        prune_old(&db).await;
        assert_eq!(all(&db).await.len(), 1);
    }

    #[test]
    fn csv_cannot_carry_a_formula() {
        let row = Row {
            id: 1,
            at: 0,
            kind: "chat_file".into(),
            user_id: None,
            username: Some("=HYPERLINK(\"x\")".into()),
            host_id: Some("h1".into()),
            host_name: None,
            ip: None,
            detail: json!({ "name": "a\"b" }),
        };
        let csv = to_csv(&[row]);
        let line = csv.lines().nth(1).unwrap();
        assert!(line.contains("\"'=HYPERLINK(\"\"x\"\")\""), "{line}");
        assert!(line.contains("\"h1\""));
    }
}

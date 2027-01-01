//! The computers of a signed-in account, for the app's home window
//! (home_bridge.rs): the server's list (GET /api/hosts), the favourites and
//! "last used" this app keeps for each account on each server, waking a
//! computer (POST /api/hosts/{id}/wake), and the session a computer's stream
//! or file manager is opened with from the sign-in.
//!
//! No Qt here. The requests are made as the signed-in account
//! (`account::SignedIn::request_text`): with the token in `Authorization:
//! Bearer`, as the server's `AuthenticatedUser` wants it
//! (server/src/auth.rs), never logged, and with the app's own User-Agent,
//! which the server ties the sign-in to.
//!
//! Favourites and last used are kept like the web page keeps them in the
//! browser (web/src/favourites.ts), in `home_hosts.json` beside
//! `client_config.json`: `{ "<user>@<server>": { "favourites": ["<id>"],
//! "recent": { "<id>": <seconds since 1970> } } }`. A missing or damaged
//! file is an empty one.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::{HostInfo, HostStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::account::{ErrorKind as AccountKind, Method, SignedIn};
use crate::bridge::AppArgs;

/// The most computers remembered as used (web/src/favourites.ts).
pub const MAX_RECENT: usize = 30;
const MAX_FAVOURITES: usize = 500;
const MAX_ID_LEN: usize = 300;
const LISTS_FILE: &str = "home_hosts.json";

/// The name a session shows when its computer has none.
const DEFAULT_HOST_NAME: &str = "Desktop • Host";

// ---------------------------------------------------------------- errors

/// Why a request to the server gave nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The sign-in is no longer accepted (401): ask to sign in again.
    SignedOut,
    /// The server said no for another reason (no access, already on, …).
    Refused,
    /// No answer: wrong address, server down, no network, certificate not accepted.
    Unreachable,
    /// An answer that could not be used (server error, not a Lunaris server).
    Server,
}

/// A failed request: its kind, and an English sentence for the person
/// (shown through `I18n.t`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostsError {
    pub kind: ErrorKind,
    pub message: String,
}

impl HostsError {
    fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        HostsError { kind, message: message.into() }
    }

    /// True when the person has to sign in again.
    pub fn signed_out(&self) -> bool {
        self.kind == ErrorKind::SignedOut
    }
}

impl std::fmt::Display for HostsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for HostsError {}

pub const MSG_SIGNED_OUT: &str = "Session ended. Sign in again.";
pub const MSG_UNREACHABLE: &str = "The server can't be reached.";
pub const MSG_BAD_ANSWER: &str = "The server's answer could not be read.";
pub const MSG_BAD_ADDRESS: &str = "This is not a server address.";
pub const MSG_LIST_FAILED: &str = "Could not load the computers";
pub const MSG_WAKE_FAILED: &str = "Could not send the wake-up";
pub const MSG_WAKE_SENT: &str = "Wake-up sent. It can take a minute to come online.";

// ------------------------------------------------------------- addresses

/// `base_url` as the address requests are sent to: http or https (ws and
/// wss name the same server), without a trailing slash. None when it is
/// not a server address.
pub fn http_base(base_url: &str) -> Option<String> {
    let mut u = url::Url::parse(base_url.trim()).ok()?;
    let scheme = match u.scheme() {
        "http" | "ws" => "http",
        "https" | "wss" => "https",
        _ => return None,
    };
    u.host_str().filter(|h| !h.is_empty())?;
    // All four are "special" schemes: the change is allowed.
    u.set_scheme(scheme).ok()?;
    u.set_query(None);
    u.set_fragment(None);
    Some(u.as_str().trim_end_matches('/').to_string())
}

/// A path segment, percent-encoded (ids such as `address:10.0.0.5:47990`).
pub(crate) fn encode_segment(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// What the server said in a refusal: `{"error": "…"}` (handlers) or plain
/// text (the sign-in check).
pub(crate) fn refusal_text(body: &str) -> Option<String> {
    let body = body.trim();
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        return v.get("error").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    }
    // Plain text only: never a proxy's HTML page.
    (!body.is_empty() && body.len() <= 200 && !body.contains('<')).then(|| body.to_string())
}

/// The error for an answer with `status` (not 2xx) and `body`; `fallback`
/// when the server gave no sentence of its own.
fn error_of(status: u16, body: &str, fallback: &str) -> HostsError {
    match status {
        // Only the server's own "no longer signed in" (account.rs
        // `says_signed_out`): a 401 of something else on the way (a captive
        // portal, a router's page) must not end the saved sign-in.
        401 if crate::account::says_signed_out(status, body) => HostsError::new(ErrorKind::SignedOut, MSG_SIGNED_OUT),
        401 => HostsError::new(ErrorKind::Server, fallback),
        400..=499 => HostsError::new(ErrorKind::Refused, refusal_text(body).unwrap_or_else(|| fallback.to_string())),
        _ => HostsError::new(ErrorKind::Server, fallback),
    }
}

/// Asks the server as `account` (account.rs: the app's own User-Agent,
/// which the server ties the sign-in to, and the certificate accepted for
/// a server with its own); the status and body of the answer.
async fn send(account: &SignedIn, method: Method, path: &str) -> Result<(u16, String), HostsError> {
    account.request_text(method, path, None).await.map_err(|e| match e.kind {
        AccountKind::BadAddress => HostsError::new(ErrorKind::Unreachable, MSG_BAD_ADDRESS),
        // The server shows another certificate than the one agreed to.
        AccountKind::CertificateNotTrusted => HostsError::new(ErrorKind::Unreachable, e.message),
        _ => HostsError::new(ErrorKind::Unreachable, MSG_UNREACHABLE),
    })
}

// ------------------------------------------------------------- the list

/// The computers the account may use, as the server lists them
/// (`hosts_handler` in server/src/lib.rs).
pub async fn fetch_host_infos(account: &SignedIn) -> Result<Vec<HostInfo>, HostsError> {
    let (status, body) = send(account, Method::GET, "/api/hosts").await?;
    if !(200..300).contains(&status) {
        return Err(error_of(status, &body, MSG_LIST_FAILED));
    }
    serde_json::from_str(&body).map_err(|_| HostsError::new(ErrorKind::Server, MSG_BAD_ANSWER))
}

/// The computers of the account, as the home window shows them: with the
/// favourites and last used of `lists`, in the order of `sort_hosts`.
pub async fn fetch_hosts(account: &SignedIn, lists: &Lists) -> Result<Vec<Host>, HostsError> {
    let infos = fetch_host_infos(account).await?;
    Ok(arrange(&infos, &fetch_sources(account).await, lists))
}

/// A computer a Lunaris computer shows through a connector (RDP, VNC,
/// RustDesk, Sunshine…), as the server lists it (`SourceEntry` in
/// server/src/sources.rs).
#[derive(Clone, Debug, Deserialize)]
pub struct Source {
    pub host_id: String,
    #[serde(default)]
    pub host_name: String,
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// The id of its type ("vnc", "sunshine"…).
    #[serde(default)]
    pub connector: String,
    #[serde(default)]
    pub connector_name: String,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub capabilities: Option<common::ConnectorCapabilitiesMsg>,
    #[serde(default)]
    pub address: Option<String>,
}

/// None from a server without them (an old one), or when they could not be
/// read: the Lunaris computers are listed all the same.
async fn fetch_sources(account: &SignedIn) -> Vec<Source> {
    match send(account, Method::GET, "/api/sources").await {
        Ok((status, body)) if (200..300).contains(&status) => serde_json::from_str(&body).unwrap_or_default(),
        Ok((status, _)) => {
            tracing::warn!("The computers of other kinds were not listed (HTTP {})", status);
            Vec::new()
        }
        Err(e) => {
            tracing::warn!("The computers of other kinds were not listed: {}", e.message);
            Vec::new()
        }
    }
}

/// One computer in the home window's state (the `hosts` entries of
/// `HomeBridge.state()`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Host {
    pub id: String,
    pub name: String,
    /// "Online" | "Offline" | "Busy".
    pub status: String,
    /// "windows" | "linux" | "macos" | "" (not known).
    pub os: String,
    /// Its agent's version, "" when not known.
    pub version: String,
    pub addresses: Vec<String>,
    pub favourite: bool,
    /// Seconds since 1970, 0 = never opened from this app.
    pub last_used: u64,
    pub can_wake: bool,
    pub needs_approval: bool,
    /// How it is reached when it is not a Lunaris computer ("VNC",
    /// "RustDesk"…), "" for one that is.
    pub kind: String,
    /// The id of that type ("vnc", "sunshine"…), "" for a Lunaris computer.
    pub connector: String,
    /// The Lunaris computer it is reached through, "" for none.
    pub via: String,
    pub can_files: bool,
    /// Its agent takes a restart, and an update, from the server.
    pub can_restart: bool,
    pub can_update: bool,
    /// Its game mouse's driver can be installed from here.
    pub can_game_mouse: bool,
    /// The address it was added by, "" for a computer that connects itself.
    pub address: String,
    /// The name it gives itself, when it was renamed on the server.
    pub agent_name: String,
    /// The ID it is called by through Lunadesk, "" when the server does not
    /// know one: a computer called by that ID is this one.
    pub lunadesk_id: String,
    /// The key it proved that ID with (`keep_known_id`).
    #[serde(skip)]
    pub lunadesk_key: Option<[u8; 32]>,
}

/// The list's id of a source: its computer's, then its own.
pub fn source_key(host_id: &str, source_id: &str) -> String {
    format!("{host_id}/{source_id}")
}

/// The computer, and the source on it, that an id of the list names.
pub fn split_key(id: &str) -> (&str, Option<&str>) {
    match id.split_once('/') {
        Some((host, source)) if !source.is_empty() => (host, Some(source)),
        _ => (id, None),
    }
}

impl Host {
    pub fn of_source(source: &Source) -> Host {
        Host {
            id: source_key(&source.host_id, &source.id),
            name: if source.name.trim().is_empty() { source.id.clone() } else { source.name.clone() },
            status: if source.online { "Online" } else { "Offline" }.to_string(),
            os: String::new(),
            version: String::new(),
            addresses: source.address.iter().filter(|a| !a.is_empty()).cloned().collect(),
            favourite: false,
            last_used: 0,
            can_wake: false,
            needs_approval: false,
            // "RustDesk (by IP address)": how it was added says little here.
            kind: source.connector_name.split(" (").next().unwrap_or("").trim().to_string(),
            connector: source.connector.trim().to_ascii_lowercase(),
            via: source.host_name.clone(),
            // Not known (its computer is away): offered, as on the web page.
            can_files: source.capabilities.is_none_or(|c| c.files),
            can_restart: false,
            can_update: false,
            can_game_mouse: false,
            address: String::new(),
            agent_name: String::new(),
            lunadesk_id: String::new(),
            lunadesk_key: None,
        }
    }

    /// As the server lists it, nothing local yet.
    pub fn of(info: &HostInfo) -> Host {
        let said = info.agent.as_ref().and_then(|a| Some((a.lunadesk_id.as_deref()?, a.lunadesk_proof.as_deref()?)));
        let proven = said.and_then(|(id, proof)| Some((id.to_string(), id_handshake::id::proven_key(id, &info.id, proof)?)));
        let (lunadesk_id, lunadesk_key) = proven.unzip();
        let status = match info.status {
            HostStatus::Online => "Online",
            HostStatus::Offline => "Offline",
            HostStatus::Busy => "Busy",
        };
        let os = info.agent.as_ref().map(|a| a.os.trim().to_ascii_lowercase()).unwrap_or_default();
        Host {
            id: info.id.clone(),
            name: if info.name.trim().is_empty() { info.id.clone() } else { info.name.clone() },
            status: status.to_string(),
            os: if matches!(os.as_str(), "windows" | "linux" | "macos") { os } else { String::new() },
            version: info.agent.as_ref().map(|a| a.version.trim().to_string()).unwrap_or_default(),
            addresses: info.addresses.clone(),
            favourite: false,
            last_used: 0,
            can_wake: info.can_wake,
            needs_approval: info.needs_approval,
            kind: String::new(),
            connector: String::new(),
            via: String::new(),
            can_files: true,
            can_restart: info.agent.as_ref().is_some_and(|a| a.remote_restart == Some(true)),
            can_update: info.agent.as_ref().is_some_and(|a| a.remote_update == Some(true)),
            can_game_mouse: info.agent.as_ref().is_some_and(|a| a.game_mouse.as_deref() == Some(common::GAME_MOUSE_INSTALLABLE)),
            address: info.address.clone().unwrap_or_default(),
            agent_name: info.agent_name.clone().unwrap_or_default(),
            lunadesk_id: lunadesk_id.unwrap_or_default(),
            lunadesk_key,
        }
    }

    /// Its ID stays only when this app was at that ID before and saw the same
    /// key there (`seen`). An ID is short enough for someone on the same
    /// server to make another key with it, whose computer would else open in
    /// place of the one meant. Until then the ID leads to the computer itself.
    pub fn keep_known_id(&mut self, seen: impl Fn(&str) -> Option<[u8; 32]>) {
        if self.lunadesk_key.is_none() || seen(&self.lunadesk_id) != self.lunadesk_key {
            (self.lunadesk_id, self.lunadesk_key) = (String::new(), None);
        }
    }

    fn offline(&self) -> bool {
        self.status == "Offline"
    }
}

/// The server's list as the home window shows it: without the server's own
/// gateway (it has no screen; the web page leaves it out too), with the
/// computers of other kinds (`sources`), each with
/// its favourite mark and last use, sorted.
pub fn arrange(infos: &[HostInfo], sources: &[Source], lists: &Lists) -> Vec<Host> {
    let mut hosts: Vec<Host> = infos
        .iter()
        .filter(|info| !info.gateway)
        .map(Host::of)
        .chain(sources.iter().map(Host::of_source))
        .map(|mut host| {
            host.favourite = lists.favourites.iter().any(|f| *f == host.id);
            host.last_used = lists.recent.get(&host.id).copied().unwrap_or(0);
            host
        })
        .collect();
    sort_hosts(&mut hosts);
    hosts
}

/// Favourites first, then the ones that are on (online or busy) before
/// the ones that are off, then by name (`natural_cmp`).
pub fn sort_hosts(hosts: &mut [Host]) {
    hosts.sort_by(|a, b| {
        b.favourite
            .cmp(&a.favourite)
            .then(a.offline().cmp(&b.offline()))
            .then_with(|| natural_cmp(&a.name, &b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// The `hosts` array of the home window's state.
pub fn hosts_json(hosts: &[Host]) -> Value {
    serde_json::to_value(hosts).unwrap_or_else(|_| json!([]))
}

/// Names in the order a person expects: letters without regard to case,
/// numbers by their value ("pc2" before "PC10").
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let a: Vec<char> = a.trim().chars().flat_map(char::to_lowercase).collect();
    let b: Vec<char> = b.trim().chars().flat_map(char::to_lowercase).collect();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let (start_a, start_b) = (i, j);
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            // Without the leading zeros a longer number is a larger one.
            let digits = |s: &[char]| s.iter().skip_while(|c| **c == '0').copied().collect::<Vec<char>>();
            let (na, nb) = (digits(&a[start_a..i]), digits(&b[start_b..j]));
            let by_value = na.len().cmp(&nb.len()).then_with(|| na.cmp(&nb));
            if by_value != Ordering::Equal {
                return by_value;
            }
        } else {
            if a[i] != b[j] {
                return a[i].cmp(&b[j]);
            }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j)).then_with(|| a.cmp(&b))
}

// ------------------------------------------------------------------ wake

/// Asks the server to turn the computer on over the network
/// (server/src/wake.rs). The sentence to show: sent (and through which
/// computers), or in the error why not, in the server's own words.
pub async fn wake(account: &SignedIn, host_id: &str) -> Result<String, HostsError> {
    let (status, body) = send(account, Method::POST, &format!("/api/hosts/{}/wake", encode_segment(host_id))).await?;
    if !(200..300).contains(&status) {
        return Err(error_of(status, &body, MSG_WAKE_FAILED));
    }
    let relays: Vec<String> = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| v.get("relays").and_then(Value::as_array).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|r| r.as_str().map(str::to_string))
        .collect();
    Ok(if relays.is_empty() {
        MSG_WAKE_SENT.to_string()
    } else {
        format!("Wake-up sent (also through {}). It can take a minute to come online.", relays.join(", "))
    })
}

// ------------------------------------------- favourites and last used

/// What this app remembers of an account's computers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    /// Ids of the favourite computers, in the order they were added.
    pub favourites: Vec<String>,
    /// `{ id: when it was last opened from this app (seconds since 1970) }`.
    pub recent: BTreeMap<String, u64>,
}

/// The account on the server the lists are kept for (the same form as the
/// web's `accountKey`): "anna@server.example:8443".
pub fn account_key(username: &str, server: &str) -> String {
    let server = server.trim().to_lowercase();
    let server = match server.split_once("://") {
        Some((scheme, rest)) if !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphabetic()) => rest,
        _ => server.as_str(),
    };
    format!("{}@{}", username.trim().to_lowercase(), server.trim_end_matches('/'))
}

/// Where the lists are kept: `home_hosts.json` in the app's private folder.
pub fn lists_path() -> PathBuf {
    crate::bridge::app_config_file(LISTS_FILE)
}

fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID_LEN
}

/// Every account's lists in `path`; none when it is missing or damaged.
fn load_all(path: &Path) -> Map<String, Value> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// The usable part of one account's entry.
fn lists_of(entry: Option<&Value>) -> Lists {
    let mut lists = Lists::default();
    let Some(entry) = entry else { return lists };
    for id in entry.get("favourites").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        if id_ok(id) && !lists.favourites.iter().any(|f| f == id) {
            lists.favourites.push(id.to_string());
        }
    }
    for (id, when) in entry.get("recent").and_then(Value::as_object).into_iter().flatten() {
        if let Some(when) = when.as_u64().filter(|w| *w > 0 && id_ok(id)) {
            lists.recent.insert(id.clone(), when);
        }
    }
    lists
}

/// The lists of `account` (`account_key`) in `path`; empty when the file is
/// missing or damaged.
pub fn load_lists(path: &Path, account: &str) -> Lists {
    lists_of(load_all(path).get(account))
}

/// Puts `lists` in `path` for `account`; the other accounts' lists stay.
fn save_lists(path: &Path, account: &str, lists: &Lists) {
    let mut all = load_all(path);
    all.insert(account.to_string(), json!({ "favourites": lists.favourites, "recent": lists.recent }));
    match serde_json::to_vec_pretty(&Value::Object(all)) {
        Ok(text) => {
            if let Err(e) = crate::secure_fs::write_private(path, &text) {
                eprintln!("The favourite computers could not be kept: {e}");
            }
        }
        Err(e) => eprintln!("The favourite computers could not be kept: {e}"),
    }
}

/// Makes the computer `id` a favourite of `account`, or no longer one;
/// the lists as they are now.
pub fn set_favourite(path: &Path, account: &str, id: &str, on: bool) -> Lists {
    let mut lists = load_lists(path, account);
    let was = lists.favourites.iter().any(|f| f == id);
    if on == was || (on && !id_ok(id)) {
        return lists;
    }
    if on {
        lists.favourites.push(id.to_string());
        if lists.favourites.len() > MAX_FAVOURITES {
            let extra = lists.favourites.len() - MAX_FAVOURITES;
            lists.favourites.drain(..extra);
        }
    } else {
        lists.favourites.retain(|f| f != id);
    }
    save_lists(path, account, &lists);
    lists
}

/// Remembers that `account` opened the computer `id` at `when` (seconds
/// since 1970); the oldest beyond `MAX_RECENT` are forgotten. The lists as
/// they are now.
pub fn record_used(path: &Path, account: &str, id: &str, when: u64) -> Lists {
    let mut lists = load_lists(path, account);
    if !id_ok(id) || when == 0 {
        return lists;
    }
    lists.recent.insert(id.to_string(), when);
    if lists.recent.len() > MAX_RECENT {
        let mut by_time: Vec<(String, u64)> = lists.recent.iter().map(|(k, v)| (k.clone(), *v)).collect();
        by_time.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        by_time.truncate(MAX_RECENT);
        lists.recent = by_time.into_iter().collect();
    }
    save_lists(path, account, &lists);
    lists
}

/// Now, as `record_used` wants it.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ------------------------------------------------------ opening a computer

/// The session that opens the computer `host_id` of the server at
/// `base_url` with the sign-in `token`: what a `lunaris://` link gives once
/// its ticket is traded (deeplink.rs), with the link's default picture
/// (1920x1080, 60 fps, 8000 kbit/s, h264; `stream_memory` then puts in what
/// the person chose for this computer before).
///
/// `server_url` is the server's WebSocket address (`ws://` or `wss://`,
/// no path): the stream and the file manager add
/// `/ws/client?token=<token>` themselves, the address the web page opens
/// (StreamPlayer.tsx, fileSession.ts). The sign-in token opens it as it
/// does for the web page. Clipboard and files are on (`untrusted` false):
/// the person signed in to this server in this app.
///
/// None when the address is not a server's, or the token or id is empty.
pub fn session_args(base_url: &str, token: &str, host_id: &str, host_name: &str) -> Option<AppArgs> {
    let base = http_base(base_url)?;
    let token = token.trim();
    let host_id = host_id.trim();
    // "direct" is the app's name for a computer reached by its own address
    // (bridge.rs `direct_address`), never a computer of a server.
    if token.is_empty() || !id_ok(host_id) || host_id == "direct" {
        return None;
    }
    let host_name = host_name.trim();
    let render_backend = crate::bridge::render_backend_from_disable_cuda(false);
    Some(AppArgs {
        host_id: host_id.to_string(),
        server_url: crate::bridge::signaling_ws_base(&base),
        token: token.to_string(),
        width: 1920,
        height: 1080,
        // This screen's own rate, and what the network carries.
        fps: 0,
        bitrate: 0,
        codec: "h264".to_string(),
        app_id: None,
        mouse_queue_limit: 256,
        host_name: if host_name.is_empty() { DEFAULT_HOST_NAME.to_string() } else { host_name.chars().take(256).collect() },
        disable_cuda: false,
        render_backend,
        input_protocol: "webrtc".to_string(),
        encoder: None,
        display_id: None,
        source_id: None,
        source_no_files: false,
        untrusted: false,
        link_stream: None,
        connection_path: Default::default(),
    })
}

/// Opens the file connection of `args`'s computer (files.rs), without a
/// stream: what `StreamBridge.files_open_current()` does for the session
/// being shown. The window still has to show the file manager page.
pub fn open_files(args: AppArgs) {
    crate::files::open(args.server_url, args.token, args.host_id, args.host_name, args.source_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computers_of_other_kinds_are_listed_with_the_rest() {
        let sources: Vec<Source> = serde_json::from_str(r#"[
            {"host_id":"g","host_name":"huypc","id":"mac-1","name":"mac","connector":"vnc","connector_name":"VNC","online":true,"address":"10.0.0.5:5900","capabilities":{"input":true}},
            {"host_id":"g","host_name":"huypc","id":"den-2","name":"","connector":"rustdesk","connector_name":"RustDesk (by IP address)","online":false}]"#).unwrap();
        let mut lists = Lists::default();
        lists.favourites.push("g/den-2".into());
        let shown = arrange(&[], &sources, &lists);
        let of = |h: &Host| (h.id.clone(), h.name.clone(), h.kind.clone(), h.status.clone(), h.can_files);
        assert_eq!(of(&shown[0]), ("g/den-2".into(), "den-2".into(), "RustDesk".into(), "Offline".into(), true));
        assert_eq!(of(&shown[1]), ("g/mac-1".into(), "mac".into(), "VNC".into(), "Online".into(), false));
        assert_eq!((shown[0].connector.as_str(), shown[1].connector.as_str()), ("rustdesk", "vnc"));
        assert_eq!((shown[1].via.as_str(), shown[1].addresses.as_slice()), ("huypc", &["10.0.0.5:5900".to_string()][..]));
        assert_eq!(split_key("g/mac-1"), ("g", Some("mac-1")));
        assert_eq!(split_key("g"), ("g", None));
    }
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A server that answers one request with `status` and `body`, and
    /// gives the request's head: (base URL, the head once it came).
    async fn serve_once(status: &str, content_type: &str, body: &str) -> (String, tokio::sync::oneshot::Receiver<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut head = Vec::new();
            let mut buf = [0u8; 2048];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                match socket.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => head.extend_from_slice(&buf[..n]),
                }
            }
            let _ = socket.write_all(answer.as_bytes()).await;
            let _ = socket.shutdown().await;
            let _ = tx.send(String::from_utf8_lossy(&head).to_string());
        });
        (base, rx)
    }

    /// The account `token` signs in at the server `base`.
    fn account(base: &str, token: &str) -> SignedIn {
        SignedIn { base_url: base.to_string(), token: token.to_string(), username: "anna".into(), role: "user".into() }
    }

    /// What `hosts_handler` answers (the field names of `common::HostInfo`
    /// as serde writes them): a Windows computer that is on, a renamed
    /// Linux one in use, one that is off and can be woken, one added by
    /// address without its password, an agent from before `agent` was
    /// sent, and the server's gateway.
    const HOSTS_ANSWER: &str = r#"[
      {"id":"3f2c7a1e-9b7d-4c35-8a53-0d1c6b1f2a10","name":"Office PC","status":"Online","ip_address":"203.0.113.7",
       "server_codec_mode_support":65793,"agent_connected":true,"addresses":["192.168.10.45","100.64.0.3"],
       "needs_approval":false,
       "agent":{"version":"0.11.2","os":"windows","install":"service","game_mouse":"ready","remote_update":true,"remote_restart":true,"guests":true}},
      {"id":"b81d0c55-1111-4222-8333-444455556666","name":"render 10","status":"Busy","ip_address":null,
       "server_codec_mode_support":null,"agent_connected":true,"addresses":["10.0.0.2"],"needs_approval":false,
       "agent_name":"ubuntu-box","agent":{"version":"0.11.0","os":"linux","install":"deb"}},
      {"id":"c0ffee00-aaaa-4bbb-8ccc-ddddeeeeffff","name":"Render 2","status":"Offline","ip_address":"198.51.100.9",
       "server_codec_mode_support":null,"agent_connected":false,"addresses":["192.168.10.52"],"needs_approval":false,
       "agent":{"version":"0.10.4","os":"macos","install":"app"},"can_wake":true},
      {"id":"address:10.0.0.77:47990","name":"Lab","status":"Offline","ip_address":null,"server_codec_mode_support":null,
       "agent_connected":false,"address":"10.0.0.77:47990","link_error":"connecting…","needs_approval":true},
      {"id":"0ld0ld00-0000-4000-8000-000000000001","name":"attic","status":"Online","ip_address":null,
       "server_codec_mode_support":null,"agent_connected":true,"needs_approval":false},
      {"id":"gateway-1","name":"Server gateway","status":"Online","ip_address":null,"server_codec_mode_support":null,
       "agent_connected":true,"needs_approval":false,"gateway":true,
       "agent":{"version":"0.11.2","os":"linux","install":"server"}}
    ]"#;

    const OFFICE: &str = "3f2c7a1e-9b7d-4c35-8a53-0d1c6b1f2a10";
    const RENDER_2: &str = "c0ffee00-aaaa-4bbb-8ccc-ddddeeeeffff";

    #[tokio::test]
    async fn the_servers_list_becomes_the_home_windows_hosts() {
        let (base, request) = serve_once("200 OK", "application/json", HOSTS_ANSWER).await;
        let mut lists = Lists::default();
        lists.favourites.push(RENDER_2.to_string());
        lists.recent.insert(OFFICE.to_string(), 1_800_000_000);
        // A trailing slash on the address changes nothing.
        let hosts = fetch_hosts(&account(&format!("{base}/"), "tok-123"), &lists).await.unwrap();

        let head = request.await.unwrap();
        assert!(head.starts_with("GET /api/hosts HTTP/1.1\r\n"), "{head}");
        assert!(head.to_ascii_lowercase().contains("authorization: bearer tok-123\r\n"), "{head}");
        // The app's own name: the server ends a sign-in used with another one.
        assert!(head.to_ascii_lowercase().contains(&format!("user-agent: {}\r\n", crate::account::user_agent().to_ascii_lowercase())), "{head}");

        // The favourite first (though off), then those on by name, then off; no gateway.
        let names: Vec<&str> = hosts.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["Render 2", "attic", "Office PC", "render 10", "Lab"]);

        let value = hosts_json(&hosts);
        assert_eq!(
            value[2],
            json!({
                "id": OFFICE, "name": "Office PC", "status": "Online", "os": "windows", "version": "0.11.2",
                "addresses": ["192.168.10.45", "100.64.0.3"], "favourite": false, "lastUsed": 1_800_000_000u64,
                "canWake": false, "needsApproval": false, "kind": "", "connector": "", "via": "", "canFiles": true,
                "canRestart": true, "canUpdate": true, "canGameMouse": false, "address": "", "agentName": "", "lunadeskId": ""
            })
        );
        assert_eq!(value[0]["favourite"], json!(true));
        assert_eq!(value[0]["canWake"], json!(true));
        assert_eq!(value[0]["os"], json!("macos"));
        assert_eq!(value[3]["status"], json!("Busy"));
        assert_eq!(value[4]["needsApproval"], json!(true));
        assert_eq!((&value[4]["id"], &value[4]["address"]), (&json!("address:10.0.0.77:47990"), &json!("10.0.0.77:47990")));
        assert_eq!((&value[3]["agentName"], &value[3]["canRestart"]), (&json!("ubuntu-box"), &json!(false)));
        // An agent from before it said what it is.
        assert_eq!((value[1]["os"].as_str(), value[1]["version"].as_str(), value[1]["addresses"].as_array().map(Vec::len)), (Some(""), Some(""), Some(0)));
    }

    fn host(name: &str, status: &str, favourite: bool) -> Host {
        Host {
            id: name.to_string(),
            name: name.to_string(),
            status: status.to_string(),
            os: String::new(),
            version: String::new(),
            addresses: Vec::new(),
            favourite,
            last_used: 0,
            can_wake: false,
            needs_approval: false, kind: String::new(), connector: String::new(), via: String::new(), can_files: true,
            can_restart: false, can_update: false, can_game_mouse: false, address: String::new(), agent_name: String::new(),
            lunadesk_id: String::new(), lunadesk_key: None,
        }
    }

    #[test]
    fn an_id_is_the_servers_computer_only_with_the_key_seen_there() {
        use id_handshake::{hex, id};
        let key = id::signing_key(&[9u8; 32]);
        let public = id::public_key(&key);
        let own = id::id_of(&public);
        let of = |host: &str, said: &str| {
            let proof = format!("{}.{}", hex::encode(&public), hex::encode(&id::sign_host(&key, "h1")));
            let info = json!({ "id": host, "name": "A", "status": "Online", "ip_address": null, "server_codec_mode_support": null, "agent_connected": true, "needs_approval": false,
                "agent": { "version": "0.12.3", "os": "linux", "install": "deb", "lunadesk_id": said, "lunadesk_proof": proof } });
            Host::of(&serde_json::from_value(info).unwrap())
        };
        let kept = |mut host: Host, seen: Option<[u8; 32]>| {
            host.keep_known_id(|asked| seen.filter(|_| asked == own));
            host.lunadesk_id
        };
        assert_eq!(kept(of("h1", &own), Some(public)), own);
        assert_eq!(kept(of("h1", &own), Some([7; 32])), "", "another key with the same ID");
        assert_eq!(kept(of("h1", &own), None), "", "never used from here");
        // The server is not believed either.
        assert_eq!(of("h2", &own).lunadesk_id, "");
        assert_eq!(of("h1", "123456789012").lunadesk_id, "");
    }

    #[test]
    fn favourites_then_on_then_by_name() {
        let mut hosts = vec![
            host("pc10", "Online", false),
            host("PC2", "Busy", false),
            host("alpha", "Offline", false),
            host("zeta", "Offline", true),
            host("Beta", "Online", true),
            host("pc2b", "Online", false),
        ];
        sort_hosts(&mut hosts);
        let names: Vec<&str> = hosts.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["Beta", "zeta", "PC2", "pc2b", "pc10", "alpha"]);
    }

    #[test]
    fn names_compare_like_a_person_reads_them() {
        assert_eq!(natural_cmp("pc2", "PC10"), Ordering::Less);
        assert_eq!(natural_cmp("PC10", "pc9"), Ordering::Greater);
        assert_eq!(natural_cmp("pc007", "pc7a"), Ordering::Less);
        assert_eq!(natural_cmp("Älva", "älva"), Ordering::Equal);
        assert_eq!(natural_cmp("a", "ab"), Ordering::Less);
        assert_eq!(natural_cmp("b", "A"), Ordering::Greater);
        // Longer than any integer type.
        assert_eq!(natural_cmp("n99999999999999999999999999", "n100000000000000000000000000"), Ordering::Less);
    }

    #[tokio::test]
    async fn a_refused_sign_in_asks_to_sign_in_again() {
        // The sign-in check answers in plain text (server/src/auth.rs).
        let (base, _) = serve_once("401 Unauthorized", "text/plain; charset=utf-8", "Session ended. Sign in again.").await;
        let err = fetch_hosts(&account(&base, "old"), &Lists::default()).await.unwrap_err();
        assert_eq!(err.kind, ErrorKind::SignedOut);
        assert!(err.signed_out());
        assert_eq!(err.message, MSG_SIGNED_OUT);

        let (base, _) = serve_once("401 Unauthorized", "text/plain; charset=utf-8", "Invalid Token").await;
        assert_eq!(wake(&account(&base, "old"), "h1").await.unwrap_err().kind, ErrorKind::SignedOut);
    }

    #[tokio::test]
    async fn other_refusals_and_bad_answers_are_not_a_sign_out() {
        // A link's token (one computer only) is refused the list.
        let (base, _) = serve_once("403 Forbidden", "text/plain; charset=utf-8", "This sign-in only opens one computer").await;
        let err = fetch_hosts(&account(&base, "t"), &Lists::default()).await.unwrap_err();
        assert_eq!((err.kind, err.message.as_str()), (ErrorKind::Refused, "This sign-in only opens one computer"));

        let (base, _) = serve_once("500 Internal Server Error", "application/json", r#"{"error":"Internal Database Error"}"#).await;
        let err = fetch_hosts(&account(&base, "t"), &Lists::default()).await.unwrap_err();
        assert_eq!((err.kind, err.message.as_str()), (ErrorKind::Server, MSG_LIST_FAILED));

        // Something else answers at that address.
        let (base, _) = serve_once("200 OK", "text/html", "<html>It works!</html>").await;
        let err = fetch_hosts(&account(&base, "t"), &Lists::default()).await.unwrap_err();
        assert_eq!((err.kind, err.message.as_str()), (ErrorKind::Server, MSG_BAD_ANSWER));

        let (base, _) = serve_once("404 Not Found", "text/html", "<html>nginx</html>").await;
        let err = fetch_hosts(&account(&base, "t"), &Lists::default()).await.unwrap_err();
        assert_eq!((err.kind, err.message.as_str()), (ErrorKind::Refused, MSG_LIST_FAILED));
    }

    /// The saved sign-in is the person's: only the Lunaris server's own
    /// "no longer signed in" ends it.
    #[tokio::test]
    async fn an_answer_that_is_not_the_servers_refusal_keeps_the_sign_in() {
        for (status, kind, body) in [
            ("401 Unauthorized", "text/html", "<html><body>Sign in to the hotel's network</body></html>"),
            ("401 Unauthorized", "text/plain", ""),
            ("403 Forbidden", "text/plain", "Forbidden"),
            ("404 Not Found", "text/html", "<html>nginx</html>"),
            ("502 Bad Gateway", "text/html", "<html>Bad gateway</html>"),
        ] {
            let (base, _) = serve_once(status, kind, body).await;
            let err = fetch_hosts(&account(&base, "t"), &Lists::default()).await.unwrap_err();
            assert!(!err.signed_out(), "{status} {body:?}");
            let (base, _) = serve_once(status, kind, body).await;
            assert!(!wake(&account(&base, "t"), "h1").await.unwrap_err().signed_out(), "{status} {body:?}");
        }
    }

    #[tokio::test]
    async fn a_server_that_is_not_there_is_unreachable() {
        // A port nothing listens on any more.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let err = fetch_hosts(&account(&base, "t"), &Lists::default()).await.unwrap_err();
        assert_eq!((err.kind, err.message.as_str()), (ErrorKind::Unreachable, MSG_UNREACHABLE));
        assert!(!err.signed_out());
        assert_eq!(wake(&account(&base, "t"), "h1").await.unwrap_err().kind, ErrorKind::Unreachable);

        let err = fetch_hosts(&account("not an address", "t"), &Lists::default()).await.unwrap_err();
        assert_eq!((err.kind, err.message.as_str()), (ErrorKind::Unreachable, MSG_BAD_ADDRESS));
    }

    #[tokio::test]
    async fn waking_says_what_happened() {
        let (base, request) = serve_once("200 OK", "application/json", r#"{"sent":true,"from_server":true,"relays":[]}"#).await;
        assert_eq!(wake(&account(&base, "tok"), "address:10.0.0.77:47990").await.unwrap(), MSG_WAKE_SENT);
        let head = request.await.unwrap();
        assert!(head.starts_with("POST /api/hosts/address%3A10.0.0.77%3A47990/wake HTTP/1.1\r\n"), "{head}");
        assert!(head.to_ascii_lowercase().contains("authorization: bearer tok\r\n"), "{head}");

        let (base, _) = serve_once("200 OK", "application/json", r#"{"sent":true,"from_server":false,"relays":["Office PC","NAS"]}"#).await;
        assert_eq!(
            wake(&account(&base, "tok"), "h1").await.unwrap(),
            "Wake-up sent (also through Office PC, NAS). It can take a minute to come online."
        );

        // The server's own words for a refusal (server/src/wake.rs `refused`).
        let (base, _) = serve_once("409 Conflict", "application/json", r#"{"error":"This computer is already on.","code":"online"}"#).await;
        let err = wake(&account(&base, "tok"), "h1").await.unwrap_err();
        assert_eq!((err.kind, err.message.as_str()), (ErrorKind::Refused, "This computer is already on."));

        let (base, _) = serve_once("429 Too Many Requests", "application/json", r#"{"error":"Already sent: wait a few seconds.","code":"too_soon"}"#).await;
        assert_eq!(wake(&account(&base, "tok"), "h1").await.unwrap_err().message, "Already sent: wait a few seconds.");

        let (base, _) = serve_once("502 Bad Gateway", "text/html", "<html>bad gateway</html>").await;
        let err = wake(&account(&base, "tok"), "h1").await.unwrap_err();
        assert_eq!((err.kind, err.message.as_str()), (ErrorKind::Server, MSG_WAKE_FAILED));
    }

    /// A folder of its own for a test's files.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lunaris-hosts-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_account_is_named_like_on_the_web() {
        assert_eq!(account_key(" Anna ", "https://Server.Example:8443/"), "anna@server.example:8443");
        assert_eq!(account_key("anna", "server.example:8443"), "anna@server.example:8443");
        assert_eq!(account_key("anna", "ws://10.0.0.1:3000//"), "anna@10.0.0.1:3000");
    }

    #[test]
    fn favourites_and_last_used_are_kept_for_each_account() {
        let dir = scratch("round-trip");
        let path = dir.join(LISTS_FILE);
        let anna = account_key("anna", "https://server.example");
        let bob = account_key("bob", "https://server.example");

        // Nothing kept yet: empty, and reading makes no file.
        assert_eq!(load_lists(&path, &anna), Lists::default());
        assert!(!path.exists());

        set_favourite(&path, &anna, "h1", true);
        set_favourite(&path, &anna, "h2", true);
        let lists = set_favourite(&path, &anna, "h1", true);
        assert_eq!(lists.favourites, ["h1", "h2"]);
        set_favourite(&path, &bob, "h9", true);
        record_used(&path, &anna, "h2", 1_800_000_000);
        let lists = record_used(&path, &anna, "h3", 1_800_000_500);
        assert_eq!(lists.recent.get("h2"), Some(&1_800_000_000));

        let lists = set_favourite(&path, &anna, "h1", false);
        assert_eq!(lists.favourites, ["h2"]);
        // Taking away what is not there changes nothing.
        assert_eq!(set_favourite(&path, &anna, "nope", false), lists);

        // Read again from the file: each account its own.
        let read = load_lists(&path, &anna);
        assert_eq!(read.favourites, ["h2"]);
        assert_eq!(read.recent, BTreeMap::from([("h2".to_string(), 1_800_000_000), ("h3".to_string(), 1_800_000_500)]));
        assert_eq!(load_lists(&path, &bob).favourites, ["h9"]);
        assert!(load_lists(&path, &bob).recent.is_empty());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_last_used_are_remembered() {
        let dir = scratch("recent");
        let path = dir.join(LISTS_FILE);
        let mut lists = Lists::default();
        for n in 0..(MAX_RECENT as u64 + 5) {
            lists = record_used(&path, "a@s", &format!("h{n}"), 1000 + n);
        }
        assert_eq!(lists.recent.len(), MAX_RECENT);
        assert!(!lists.recent.contains_key("h4") && lists.recent.contains_key("h5"));
        // Opened again: its time moves, nothing is counted twice.
        let lists = record_used(&path, "a@s", "h5", 9999);
        assert_eq!((lists.recent.len(), lists.recent["h5"]), (MAX_RECENT, 9999));
        assert_eq!(load_lists(&path, "a@s"), lists);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_file_is_an_empty_one_and_nothing_else_is_touched() {
        let dir = scratch("broken");
        let path = dir.join(LISTS_FILE);
        let neighbour = dir.join("trusted_servers.json");
        std::fs::write(&neighbour, "[\"https://server.example:443\"]").unwrap();

        for broken in ["{ not json", "", "[1,2,3]", "\"text\"", "null"] {
            std::fs::write(&path, broken).unwrap();
            assert_eq!(load_lists(&path, "a@s"), Lists::default(), "{broken:?}");
        }

        // Parts that make no sense are left out, the rest is used.
        std::fs::write(
            &path,
            r#"{"a@s":{"favourites":["h1",7,"","h1",null,"h2"],"recent":{"h1":1800000000,"h2":"soon","h3":-4,"h4":0,"":5}},
                "b@s":"nonsense","c@s":{"favourites":"h1","recent":[1]}}"#,
        )
        .unwrap();
        let lists = load_lists(&path, "a@s");
        assert_eq!(lists.favourites, ["h1", "h2"]);
        assert_eq!(lists.recent, BTreeMap::from([("h1".to_string(), 1_800_000_000)]));
        assert_eq!(load_lists(&path, "b@s"), Lists::default());
        assert_eq!(load_lists(&path, "c@s"), Lists::default());

        // Writing over a damaged file works, and leaves the folder's other files alone.
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(set_favourite(&path, "a@s", "h1", true).favourites, ["h1"]);
        assert_eq!(load_lists(&path, "a@s").favourites, ["h1"]);
        assert_eq!(std::fs::read_to_string(&neighbour).unwrap(), "[\"https://server.example:443\"]");
        let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        names.sort();
        assert_eq!(names, [LISTS_FILE, "trusted_servers.json"]);

        // A place that cannot be written to (its folder is a file): no
        // panic, the answer still comes, and that file stays as it was.
        let nowhere = neighbour.join(LISTS_FILE);
        assert_eq!(set_favourite(&nowhere, "a@s", "h1", true).favourites, ["h1"]);
        assert_eq!(load_lists(&nowhere, "a@s"), Lists::default());
        assert_eq!(std::fs::read_to_string(&neighbour).unwrap(), "[\"https://server.example:443\"]");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_session_of_a_signed_in_computer() {
        let args = session_args("https://server.example:8443/", "jwt.sign.in", OFFICE, "Office PC").unwrap();
        assert_eq!(args.server_url, "wss://server.example:8443");
        assert_eq!(args.token, "jwt.sign.in");
        assert_eq!(args.host_id, OFFICE);
        assert_eq!(args.host_name, "Office PC");
        assert!(!args.untrusted);
        assert_eq!((args.width, args.height, args.fps, args.bitrate, args.codec.as_str()), (1920, 1080, 0, 0, "h264"));
        assert_eq!((args.app_id, args.display_id.as_deref(), args.source_id.as_deref(), args.encoder.as_deref()), (None, None, None, None));
        assert_eq!(args.input_protocol, "webrtc");
        assert_eq!(args.render_backend, crate::bridge::RENDER_BACKEND_AUTO_GPU);
        assert!(args.link_stream.is_none());
        // What the stream then opens (bridge.rs `run_webrtc_client_task`).
        assert_eq!(format!("{}/ws/client", crate::bridge::signaling_ws_base(&args.server_url)), "wss://server.example:8443/ws/client");

        assert_eq!(session_args("http://10.0.0.1:3000", "t", "h", "").unwrap().server_url, "ws://10.0.0.1:3000");
        assert_eq!(session_args("http://10.0.0.1:3000", "t", "h", "  ").unwrap().host_name, DEFAULT_HOST_NAME);
        assert_eq!(session_args("wss://server.example/", "t", "h", "n").unwrap().server_url, "wss://server.example");
        // The same server as a link's, for the app's trust and certificate checks.
        assert!(crate::deeplink::same_server(&args.server_url, "https://SERVER.example:8443"));

        assert!(session_args("server.example", "t", "h", "n").is_none());
        assert!(session_args("ftp://server.example", "t", "h", "n").is_none());
        assert!(session_args("https://server.example", " ", "h", "n").is_none());
        assert!(session_args("https://server.example", "t", "", "n").is_none());
        assert!(session_args("https://server.example", "t", "direct", "n").is_none());
    }

    #[test]
    fn addresses_requests_go_to() {
        assert_eq!(http_base(" https://Server.Example/ ").as_deref(), Some("https://server.example"));
        assert_eq!(http_base("wss://s:8443").as_deref(), Some("https://s:8443"));
        assert_eq!(http_base("ws://s/base/?x=1#y").as_deref(), Some("http://s/base"));
        assert_eq!(http_base("file:///etc/passwd"), None);
        assert_eq!(encode_segment("a b/ç"), "a%20b%2F%C3%A7");
    }
}

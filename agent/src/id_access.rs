//! ID access: a viewer signed in to Lunadesk reaches this computer by its ID
//! and password, through the Lunadesk hub, without a Lunaris server.
//!
//! Protocol: `docs/id-protocol.md` of lunaris-space; what both ends compute
//! is in the crate `id-handshake`. The agent stays registered at the hub
//! (`/v1/id/agent`); for each viewer the hub offers, it opens a socket of its
//! own (`/v1/id/answer`), checks the password with a PAKE (the hub learns
//! nothing it could test passwords against) and then speaks the client
//! protocol of `/ws/client` inside sealed records. Only signaling crosses
//! the hub; the picture, sound and input go over WebRTC, straight between
//! the two computers (STUN only: no relay, so some networks cannot connect).
//!
//! Less than a direct or server session may do (plan §4.3): the screen and
//! its sound, the pointer and keyboard, clipboard text. No files, apps,
//! sources, controllers, chat, microphone or WebTransport (`from_viewer`,
//! `to_viewer`, and bridge.rs for the client ids of `CLIENT_PREFIX`).
//!
//! Off by default, and changed only here (`lunaris-agent id`): by default
//! only the accounts added through the owner link may connect. Wrong
//! passwords lock out the account and the address, then pause ID access,
//! then turn it off (`Guard`).

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use common::{ClientMessage, RtcIceServer, ServerToClientMessage, SignalingMessage};
use futures_util::{SinkExt, StreamExt};
use id_handshake::handshake::{refusal, Agent, Message as Hs};
use id_handshake::record::{Channel, MAX_PLAINTEXT};
use id_handshake::rng::SeededRng;
use id_handshake::{hex, id, password};
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tracing::{debug, error, info, warn};

use crate::hub::{from_direct_client, Hub};
use crate::pairing::AgentConfig;

/// Lunadesk's hub, when the config names none.
pub const DEFAULT_HUB: &str = "wss://tunnel.lunadesk.net";
/// Where the owner link points.
pub const APP_URL: &str = "https://app.lunadesk.net";
/// The session logic's ids of ID viewers start with this (bridge.rs holds
/// their sessions to what ID access allows).
pub(crate) const CLIENT_PREFIX: &str = "id-";

/// The largest frame either socket takes (the hub's own limit).
const MAX_FRAME: usize = 64 * 1024;
/// Hub messages before the registration and the session's start.
const HUB_REPLY: Duration = Duration::from_secs(10);
/// The whole password check, from `ready` to `ok`.
const HANDSHAKE_TIME: Duration = Duration::from_secs(15);
/// A password check never answers sooner than this.
const HANDSHAKE_LEAST: Duration = Duration::from_secs(1);
/// Pings to the hub while registered (it closes after 60 s of silence);
/// the settings are read again at each.
const AGENT_PING: Duration = Duration::from_secs(25);
/// An empty record each way at least this often (the hub closes a session
/// silent for 120 s).
const KEEPALIVE: Duration = Duration::from_secs(30);
/// How often an open session looks at the settings again (ID access turned
/// off, a new password, the account taken off the list: it ends).
const SETTINGS_CHECK: Duration = Duration::from_secs(10);
/// The longest session.
const SESSION_MOST: Duration = Duration::from_secs(12 * 3600);
/// Signaling messages a viewer may send per 10 s (a session's set-up is
/// some tens: SDP, candidates, capabilities).
const SIGNALS_PER_10S: u32 = 400;
/// How long an owner link works.
const CLAIM_SECONDS: u64 = 600;
/// Reconnecting to the hub: from this, doubled up to RETRY_MOST.
const RETRY_FIRST: Duration = Duration::from_secs(5);
const RETRY_MOST: Duration = Duration::from_secs(300);

/// Failed passwords from one account / one address within STRIKE_WINDOW
/// before it is locked out (LOCK_FIRST, doubled each time up to LOCK_MOST).
const ACCOUNT_FAILS: usize = 3;
const ADDRESS_FAILS: usize = 5;
const STRIKE_WINDOW: Duration = Duration::from_secs(15 * 60);
const LOCK_FIRST: Duration = Duration::from_secs(15 * 60);
const LOCK_MOST: Duration = Duration::from_secs(24 * 3600);
/// Failures from everyone in an hour that pause ID access for an hour.
const HOUR_FAILS: usize = 10;
const PAUSE: Duration = Duration::from_secs(3600);
/// Failures from everyone in a day that turn ID access off.
const DAY_FAILS: usize = 50;
const DAY: Duration = Duration::from_secs(24 * 3600);
/// Accounts and addresses remembered.
const TRACKED: usize = 4096;

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Whether `client_id` is an ID viewer's (bridge.rs).
pub(crate) fn is_id_client(client_id: &str) -> bool {
    client_id.starts_with(CLIENT_PREFIX)
}

// ---------------------------------------------------------------------------
// Settings

/// The hub's base address (`wss://host[:port]`), without a trailing slash.
fn hub_base(config: &AgentConfig) -> String {
    let hub = config.id_access_hub.trim().trim_end_matches('/');
    if hub.is_empty() { DEFAULT_HUB.to_string() } else { hub.to_string() }
}

/// The ID key of the config; None when it has none (or a broken one).
fn signing_key(config: &AgentConfig) -> Option<ed25519_key::Key> {
    hex::decode::<32>(config.id_access_key.trim()).map(|secret| ed25519_key::Key::new(&secret))
}

/// The key, its ID, kept together.
mod ed25519_key {
    use id_handshake::id;

    #[derive(Clone)]
    pub(crate) struct Key {
        pub(crate) signing: ed25519_dalek::SigningKey,
        pub(crate) public: [u8; 32],
        pub(crate) id: String,
    }

    impl Key {
        pub(crate) fn new(secret: &[u8; 32]) -> Self {
            let signing = id::signing_key(secret);
            let public = id::public_key(&signing);
            Key { id: id::id_of(&public), signing, public }
        }
    }
}

/// This computer's ID, when it has a key.
pub fn computer_id(config: &AgentConfig) -> Option<String> {
    signing_key(config).map(|k| k.id)
}

/// Gives the config an ID key and a generated password when it lacks them;
/// whether anything changed.
pub(crate) fn ensure_ready(config: &mut AgentConfig) -> bool {
    let mut changed = false;
    if signing_key(config).is_none() {
        config.id_access_key = hex::encode(&random::<32>());
        changed = true;
    }
    if config.id_access_password.trim().is_empty() {
        config.id_access_password = generate_password();
        config.id_access_password_chosen = false;
        changed = true;
    }
    changed
}

fn random<const N: usize>() -> [u8; N] {
    crate::pairing::random_bytes(N).try_into().expect("N bytes")
}

/// A new password: 12 symbols, 60 bits.
pub(crate) fn generate_password() -> String {
    password::generate(&random::<8>()).to_string()
}

/// Whether a password the person here chose is good enough: at least 12
/// characters, zxcvbn score 3 or more (its lists hold the common and leaked
/// passwords), not containing the ID or a name of this computer or user,
/// not the direct-access password.
pub(crate) fn check_chosen(chosen: &str, id: &str, names: &[String], direct_password: &str) -> Result<(), String> {
    let normal = password::normalize(chosen);
    let count = normal.chars().count();
    if count < 12 {
        return Err("the password needs at least 12 characters (spaces do not count)".into());
    }
    if count > 128 {
        return Err("the password may have at most 128 characters".into());
    }
    let lower = normal.to_lowercase();
    let digits: String = id.chars().filter(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() && lower.contains(&digits[..digits.len().min(6)]) {
        return Err("the password must not contain this computer's ID".into());
    }
    for name in names.iter().map(|n| n.trim().to_lowercase()).filter(|n| n.chars().count() >= 3) {
        if lower.contains(&name) {
            return Err("the password must not contain the computer's or the user's name".into());
        }
    }
    if !direct_password.trim().is_empty() && *password::normalize(direct_password) == *normal {
        return Err("the ID password must differ from the direct-access password".into());
    }
    let inputs: Vec<&str> = names.iter().map(String::as_str).chain([id, "lunaris", "lunadesk"]).collect();
    let strength = zxcvbn::zxcvbn(&normal, &inputs);
    if strength.score() < zxcvbn::Score::Three {
        return Err("the password is too easy to guess: use a longer one, or `random`".into());
    }
    Ok(())
}

/// Account codes are 16 characters of lowercase base32.
pub(crate) fn valid_account(code: &str) -> bool {
    code.len() == 16 && code.bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7'))
}

fn allowed(config: &AgentConfig, account: &str) -> bool {
    valid_account(account) && (config.id_access_any_account || config.id_access_accounts.iter().any(|a| a == account))
}

fn load() -> Option<AgentConfig> {
    match crate::pairing::load_config(crate::pairing::config_path()) {
        Ok(config) => Some(config),
        Err(e) => {
            warn!("ID access: the config could not be read ({e})");
            None
        }
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn sha256(data: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, data).as_ref().try_into().expect("32 bytes")
}

fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Whether `code` is the owner link's, not expired.
fn claim_matches(stored: &str, code: &[u8; 16], now: u64) -> bool {
    let Some((digest, expiry)) = stored.trim().split_once('.') else { return false };
    let (Some(digest), Ok(expiry)) = (hex::decode::<32>(digest), expiry.parse::<u64>()) else { return false };
    now < expiry && same(&digest, &sha256(code))
}

/// A short form of an account code for logs and the tray.
fn short(account: &str) -> String {
    account.chars().take(4).collect::<String>() + "…"
}

// ---------------------------------------------------------------------------
// Lockouts

/// Addresses are counted as direct.rs counts them: IPv4 as is, IPv6 by its
/// /64 (one host usually owns a whole /64).
fn addr_key(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(_) => ip,
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => {
                let s = v6.segments();
                IpAddr::V6(std::net::Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
            }
        },
    }
}

#[derive(Default)]
struct Strikes {
    fails: VecDeque<Instant>,
    locked_until: Option<Instant>,
    /// Lockouts so far: each one is twice as long.
    level: u32,
}

impl Strikes {
    fn locked(&self, now: Instant) -> bool {
        self.locked_until.is_some_and(|t| now < t)
    }

    /// Nothing worth keeping (no lockout, no recent failure).
    fn idle(&self, now: Instant) -> bool {
        !self.locked(now)
            && self.fails.back().is_none_or(|t| now.saturating_duration_since(*t) >= STRIKE_WINDOW)
            && self.locked_until.is_none_or(|t| now.saturating_duration_since(t) >= LOCK_MOST)
    }

    fn fail(&mut self, now: Instant, limit: usize) {
        if self.locked_until.is_some_and(|t| now.saturating_duration_since(t) >= LOCK_MOST) {
            self.level = 0;
            self.locked_until = None;
        }
        while self.fails.front().is_some_and(|t| now.saturating_duration_since(*t) >= STRIKE_WINDOW) {
            self.fails.pop_front();
        }
        self.fails.push_back(now);
        if self.fails.len() >= limit {
            let lock = LOCK_FIRST.saturating_mul(1 << self.level.min(10)).min(LOCK_MOST);
            self.level += 1;
            self.fails.clear();
            self.locked_until = Some(now + lock);
        }
    }

    fn refund(&mut self) {
        self.fails.pop_back();
    }
}

/// Wrong passwords: per account, per address, and from everyone.
#[derive(Default)]
pub(crate) struct Guard {
    accounts: HashMap<String, Strikes>,
    addresses: HashMap<IpAddr, Strikes>,
    hour: VecDeque<Instant>,
    day: VecDeque<Instant>,
    paused_until: Option<Instant>,
}

/// What a failure led to.
#[derive(Debug, PartialEq)]
pub(crate) enum Failed {
    Counted,
    /// DAY_FAILS in a day: ID access is to be turned off.
    TurnOff,
}

fn entry<'a, K: std::hash::Hash + Eq + Clone>(map: &'a mut HashMap<K, Strikes>, key: &K, now: Instant) -> Option<&'a mut Strikes> {
    if !map.contains_key(key) && map.len() >= TRACKED {
        map.retain(|_, s| !s.idle(now));
        if map.len() >= TRACKED {
            return None;
        }
    }
    Some(map.entry(key.clone()).or_default())
}

impl Guard {
    /// Whether `account` from `ip` may try a password now. Fails closed
    /// when too many others are remembered.
    pub(crate) fn may_try(&mut self, account: &str, ip: IpAddr, now: Instant) -> bool {
        if self.paused_until.is_some_and(|t| now < t) {
            return false;
        }
        let ip = addr_key(ip);
        let account_ok = entry(&mut self.accounts, &account.to_string(), now).is_some_and(|s| !s.locked(now));
        let address_ok = entry(&mut self.addresses, &ip, now).is_some_and(|s| !s.locked(now));
        account_ok && address_ok
    }

    /// A password check failed (or may still: counted before the answer).
    pub(crate) fn fail(&mut self, account: &str, ip: IpAddr, now: Instant) -> Failed {
        let ip = addr_key(ip);
        if let Some(s) = entry(&mut self.accounts, &account.to_string(), now) {
            s.fail(now, ACCOUNT_FAILS);
        }
        if let Some(s) = entry(&mut self.addresses, &ip, now) {
            s.fail(now, ADDRESS_FAILS);
        }
        while self.hour.front().is_some_and(|t| now.saturating_duration_since(*t) >= PAUSE) {
            self.hour.pop_front();
        }
        while self.day.front().is_some_and(|t| now.saturating_duration_since(*t) >= DAY) {
            self.day.pop_front();
        }
        self.hour.push_back(now);
        self.day.push_back(now);
        if self.hour.len() >= HOUR_FAILS {
            self.paused_until = Some(now + PAUSE);
            self.hour.clear();
        }
        if self.day.len() >= DAY_FAILS {
            self.day.clear();
            return Failed::TurnOff;
        }
        Failed::Counted
    }

    /// The right password after all: the failure counted in advance goes.
    pub(crate) fn refund(&mut self, account: &str, ip: IpAddr) {
        let ip = addr_key(ip);
        if let Some(s) = self.accounts.get_mut(account) {
            s.refund();
        }
        if let Some(s) = self.addresses.get_mut(&ip) {
            s.refund();
        }
        self.hour.pop_back();
        self.day.pop_back();
    }

    pub(crate) fn paused(&self, now: Instant) -> bool {
        self.paused_until.is_some_and(|t| now < t)
    }
}

/// The guard of this process: kept while the agent's local parts start
/// again, so a restart does not undo a lockout.
fn guard() -> &'static Mutex<Guard> {
    static GUARD: OnceLock<Mutex<Guard>> = OnceLock::new();
    GUARD.get_or_init(Mutex::default)
}

fn turn_off(why: &str) {
    error!("ID access turned OFF: {why}. Turn it on again with `lunaris-agent id on` after checking who tried");
    let path = crate::pairing::config_path();
    let current = load().unwrap_or_default();
    if let Err(e) = crate::pairing::update_config_file(path, &current, |c| c.id_access_enabled = false) {
        error!("ID access could not be turned off in {path}: {e}");
    }
}

// ---------------------------------------------------------------------------
// What an ID viewer may send and hear

/// A viewer's message as the session logic takes it, or None when ID access
/// does not allow it: only a stream of this computer's screen (no app,
/// source, window or microphone) and what sets it up.
pub(crate) fn from_viewer(sig: SignalingMessage, conn_id: &str, ice: &[String], requester: &str) -> Option<SignalingMessage> {
    use SignalingMessage::*;
    match sig {
        RequestSession { ref app_id, ref source_id, ref display_id, .. }
            if app_id.unwrap_or(0) != 0
                || source_id.as_deref().is_some_and(|s| !s.is_empty())
                || display_id.as_deref().is_some_and(|d| d.starts_with("window:")) =>
        {
            None
        }
        sig @ RequestSession { .. } => {
            let mut incoming = from_direct_client(sig, conn_id)?;
            if let IncomingSession { microphone, ice_servers, requester: who, .. } = &mut incoming {
                *microphone = None;
                *ice_servers = stun_servers(ice);
                *who = Some(requester.to_string());
            }
            Some(incoming)
        }
        sig @ (Sdp { .. } | IceCandidate { .. } | EndSession { .. } | GetCapabilities { .. }) => {
            let mut sig = from_direct_client(sig, conn_id)?;
            if let Sdp { webtransport_port, webtransport_cert_hash, webtransport_token, ice_servers, .. } = &mut sig {
                *webtransport_port = None;
                *webtransport_cert_hash = None;
                *webtransport_token = None;
                *ice_servers = None;
            }
            Some(sig)
        }
        _ => None,
    }
}

/// The hub's STUN servers for the session; None (the agent's defaults) when
/// it gave none. Anything but STUN is dropped: no relay.
fn stun_servers(ice: &[String]) -> Option<Vec<RtcIceServer>> {
    let urls: Vec<String> = ice
        .iter()
        .filter(|u| (u.starts_with("stun:") || u.starts_with("stuns:")) && u.len() <= 256)
        .take(8)
        .cloned()
        .collect();
    (!urls.is_empty()).then(|| vec![RtcIceServer { urls, username: None, credential: None }])
}

/// What of the session logic's messages an ID viewer hears.
pub(crate) fn to_viewer(sig: SignalingMessage) -> Option<SignalingMessage> {
    use SignalingMessage::*;
    match sig {
        Sdp { target_id, sdp, .. } => Some(Sdp {
            target_id,
            sdp,
            ice_servers: None,
            webtransport_port: None,
            webtransport_cert_hash: None,
            webtransport_token: None,
        }),
        CapabilitiesResponse { target_id, displays, encoders, gpu_info, host_os, .. } => Some(CapabilitiesResponse {
            target_id,
            displays,
            encoders,
            gpu_info,
            host_os,
            sources: Vec::new(),
            game_mouse: None,
        }),
        sig @ (IceCandidate { .. }
        | EndSession { .. }
        | EncoderStatus { .. }
        | AccessRequest { .. }
        | SourceStatus { .. }
        | Error { .. }) => Some(sig),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// The hub

type HubSocket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn ws_config() -> tokio_tungstenite::tungstenite::protocol::WebSocketConfig {
    tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME))
        .max_frame_size(Some(MAX_FRAME))
}

async fn dial(base: &str, path: &str) -> Res<HubSocket> {
    let url = format!("{base}{path}");
    let (ws, _) = tokio::time::timeout(HUB_REPLY, tokio_tungstenite::connect_async_with_config(url, Some(ws_config()), true))
        .await
        .map_err(|_| "the hub did not answer")??;
    Ok(ws)
}

async fn send_json(ws: &mut HubSocket, value: Value) -> Res<()> {
    ws.send(WsMessage::Text(value.to_string().into())).await?;
    Ok(())
}

/// The next text message, within `wait`.
async fn next_json(ws: &mut HubSocket, wait: Duration) -> Res<Value> {
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        let frame = tokio::time::timeout_at(deadline, ws.next()).await.map_err(|_| "the hub did not answer in time")?;
        match frame {
            Some(Ok(WsMessage::Text(text))) => return Ok(serde_json::from_str(&text)?),
            Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
            Some(Ok(_)) => return Err("unexpected message from the hub".into()),
            Some(Err(e)) => return Err(e.into()),
            None => return Err("the hub closed the connection".into()),
        }
    }
}

/// The next binary message, within the deadline.
async fn next_binary(ws: &mut HubSocket, deadline: tokio::time::Instant) -> Res<Vec<u8>> {
    loop {
        match tokio::time::timeout_at(deadline, ws.next()).await.map_err(|_| "the viewer took too long")? {
            Some(Ok(WsMessage::Binary(bytes))) => return Ok(bytes.to_vec()),
            Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
            Some(Ok(_)) | None => return Err("the session was closed".into()),
            Some(Err(e)) => return Err(e.into()),
        }
    }
}

async fn send_hs(ws: &mut HubSocket, msg: &Hs) -> Res<()> {
    ws.send(WsMessage::Binary(msg.to_json().into_bytes().into())).await?;
    Ok(())
}

fn field<'a>(v: &'a Value, name: &str) -> &'a str {
    v.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// Keeps this computer registered at the hub while ID access is on (read
/// again from the config file: `lunaris-agent id off` stops it without a
/// restart, a new key registers the new ID).
pub(crate) async fn run(hub: Arc<Hub>, inbound_tx: mpsc::UnboundedSender<SignalingMessage>) {
    let mut failures = 0u32;
    loop {
        let Some(config) = load() else { return };
        if !config.id_access_enabled {
            info!("ID access is off");
            return;
        }
        let Some(key) = signing_key(&config) else {
            error!("ID access: the config has no ID key; turn it on with `lunaris-agent id on`");
            return;
        };
        let started = Instant::now();
        match serve_hub(&config, key, &hub, &inbound_tx).await {
            Ok(Stop::Off) => {
                info!("ID access was turned off");
                return;
            }
            Ok(Stop::Again) => failures = 0,
            Err(e) => {
                if started.elapsed() > Duration::from_secs(120) {
                    failures = 0;
                }
                warn!("ID access: the connection to the hub ended ({e}); trying again");
            }
        }
        let wait = RETRY_FIRST.saturating_mul(1 << failures.min(6)).min(RETRY_MOST);
        // Up to a fifth more, so many computers do not come back at once.
        let jitter = wait.mul_f64(f64::from(random::<1>()[0]) / 255.0 / 5.0);
        tokio::time::sleep(wait + jitter).await;
        failures += 1;
    }
}

enum Stop {
    /// ID access was turned off.
    Off,
    /// The key changed: register again.
    Again,
}

async fn serve_hub(config: &AgentConfig, key: ed25519_key::Key, hub: &Arc<Hub>, inbound_tx: &mpsc::UnboundedSender<SignalingMessage>) -> Res<Stop> {
    let base = hub_base(config);
    let mut ws = dial(&base, "/v1/id/agent").await?;
    let challenge = next_json(&mut ws, HUB_REPLY).await?;
    let nonce = hex::decode::<32>(field(&challenge, "nonce")).filter(|_| field(&challenge, "t") == "challenge").ok_or("no challenge from the hub")?;
    let sig = id::sign_register(&key.signing, &nonce);
    send_json(
        &mut ws,
        json!({"t": "register", "id": key.id, "key": hex::encode(&key.public), "sig": hex::encode(&sig), "version": env!("CARGO_PKG_VERSION")}),
    )
    .await?;
    let reply = next_json(&mut ws, HUB_REPLY).await?;
    match field(&reply, "t") {
        "registered" => {}
        "refused" if field(&reply, "code") == "id_taken" => {
            return Err("another computer with the same ID key is registered (a copied config?)".into());
        }
        _ => return Err(format!("the hub refused the registration ({})", field(&reply, "code")).into()),
    }
    info!("ID access: on, this computer's ID is {} (hub {})", id::display(&key.id), base);

    // A session or a password check under way: one at a time.
    let busy = Arc::new(AtomicBool::new(false));
    let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + AGENT_PING, AGENT_PING);
    loop {
        tokio::select! {
            frame = ws.next() => {
                let text = match frame {
                    Some(Ok(WsMessage::Text(text))) => text,
                    Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
                    Some(Ok(WsMessage::Close(_))) | None => return Err("closed by the hub".into()),
                    Some(Ok(_)) => return Err("unexpected message from the hub".into()),
                    Some(Err(e)) => return Err(e.into()),
                };
                let msg: Value = serde_json::from_str(&text)?;
                let Some(now) = load() else { continue };
                if !now.id_access_enabled {
                    return Ok(Stop::Off);
                }
                match field(&msg, "t") {
                    "incoming" => {
                        let (Some(session), Ok(ip)) = (hex::decode::<16>(field(&msg, "session")), field(&msg, "ip").parse::<IpAddr>()) else {
                            continue;
                        };
                        let account = field(&msg, "account").to_string();
                        if !allowed(&now, &account) {
                            info!("ID access: account {} (from {}) is not allowed here: not answered", short(&account), ip);
                            continue;
                        }
                        let may = {
                            let mut g = guard().lock().unwrap();
                            if g.paused(Instant::now()) {
                                warn!("ID access: paused after many wrong passwords; account {} from {} not answered", short(&account), ip);
                                false
                            } else {
                                g.may_try(&account, ip, Instant::now())
                            }
                        };
                        if !may {
                            info!("ID access: account {} from {} is locked out after wrong passwords: not answered", short(&account), ip);
                            continue;
                        }
                        if busy.swap(true, Ordering::SeqCst) {
                            info!("ID access: a session is already open or being set up; account {} from {} not answered", short(&account), ip);
                            continue;
                        }
                        let ctx = SessionCtx {
                            base: base.clone(),
                            key: key.clone(),
                            session,
                            account,
                            ip,
                            hub: hub.clone(),
                            inbound_tx: inbound_tx.clone(),
                            _busy: Busy(busy.clone()),
                        };
                        tokio::spawn(async move {
                            let (account, ip) = (short(&ctx.account), ctx.ip);
                            if let Err(e) = answer(ctx).await {
                                info!("ID access: session of account {} from {} ended: {}", account, ip, e);
                            }
                        });
                    }
                    "claim" => {
                        let account = field(&msg, "account").to_string();
                        let Some(code) = hex::decode::<16>(field(&msg, "code")) else { continue };
                        let ok = valid_account(&account) && claim_matches(&now.id_access_claim, &code, now_unix());
                        if ok {
                            let path = crate::pairing::config_path();
                            let saved = crate::pairing::update_config_file(path, &now, |c| {
                                c.id_access_claim.clear();
                                if !c.id_access_accounts.contains(&account) {
                                    c.id_access_accounts.push(account.clone());
                                }
                            });
                            match saved {
                                Ok(()) => warn!("ID access: account {} added through the owner link; it may connect with the password", short(&account)),
                                Err(e) => error!("ID access: the owner's account could not be saved: {e}"),
                            }
                        } else {
                            info!("ID access: an owner link that is wrong or expired was used (account {})", short(&account));
                        }
                        send_json(&mut ws, json!({"t": "claimed", "code": hex::encode(&code), "ok": ok})).await?;
                    }
                    _ => debug!("ID access: unknown message from the hub ignored"),
                }
            }
            _ = ping.tick() => {
                ws.send(WsMessage::Ping(Default::default())).await?;
                let Some(now) = load() else { continue };
                if !now.id_access_enabled {
                    let _ = ws.close(None).await;
                    return Ok(Stop::Off);
                }
                if signing_key(&now).map(|k| k.id) != Some(key.id.clone()) || hub_base(&now) != base {
                    info!("ID access: the ID key or the hub changed; registering again");
                    let _ = ws.close(None).await;
                    return Ok(Stop::Again);
                }
            }
        }
    }
}

/// Clears the busy mark when the session (or its set-up) ends.
struct Busy(Arc<AtomicBool>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

struct SessionCtx {
    base: String,
    key: ed25519_key::Key,
    session: [u8; 16],
    account: String,
    ip: IpAddr,
    hub: Arc<Hub>,
    inbound_tx: mpsc::UnboundedSender<SignalingMessage>,
    _busy: Busy,
}

/// One offered session: the answer socket, the password check, then the
/// session itself.
async fn answer(ctx: SessionCtx) -> Res<()> {
    let mut ws = dial(&ctx.base, "/v1/id/answer").await?;
    let sig = id::sign_answer(&ctx.key.signing, &ctx.session);
    send_json(&mut ws, json!({"t": "answer", "id": ctx.key.id, "session": hex::encode(&ctx.session), "sig": hex::encode(&sig)})).await?;
    let ready = next_json(&mut ws, HUB_REPLY).await?;
    if field(&ready, "t") != "ready" || hex::decode::<16>(field(&ready, "session")) != Some(ctx.session) {
        return Err(format!("the hub did not start it ({})", field(&ready, "code")).into());
    }
    let ice: Vec<String> = ready
        .get("ice")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|u| u.as_str().map(str::to_string)).collect())
        .unwrap_or_default();

    let Some(config) = load() else { return Err("the config could not be read".into()) };
    let password = config.id_access_password.clone();
    let channel = match handshake(&mut ws, &ctx, &password).await {
        Ok(channel) => channel,
        Err(e) => {
            let _ = ws.close(None).await;
            return Err(e);
        }
    };
    serve_session(ws, channel, &ctx, &ice, &password).await;
    Ok(())
}

/// The agent's side of the v3 handshake. A wrong password counts against
/// the account and the address from the moment the answer that depends on
/// it is sent; only a correct confirmation takes that back.
async fn handshake(ws: &mut HubSocket, ctx: &SessionCtx, password: &str) -> Res<Channel> {
    let started = tokio::time::Instant::now();
    let deadline = started + HANDSHAKE_TIME;
    let mut rng = SeededRng::new(&crate::pairing::random_bytes(64));
    let hello = Hs::from_json(&next_binary(ws, deadline).await?)?;
    let (mut agent, challenge) = match Agent::on_hello(&ctx.key.signing, &ctx.session, rng.bytes(), &hello) {
        Ok(done) => done,
        Err(id_handshake::Error::Version) => {
            send_hs(ws, &Hs::Refused { code: refusal::VERSION.into() }).await?;
            return Err("the viewer speaks another version".into());
        }
        Err(e) => return Err(e.into()),
    };
    send_hs(ws, &challenge).await?;
    let pake = Hs::from_json(&next_binary(ws, deadline).await?)?;
    if matches!(pake, Hs::Abort) {
        return Err("the viewer stopped (this computer's key was not the one it expected)".into());
    }
    if guard().lock().unwrap().fail(&ctx.account, ctx.ip, Instant::now()) == Failed::TurnOff {
        turn_off(&format!("{DAY_FAILS} wrong passwords within a day"));
    }
    let reply = agent.on_pake(&pake, password, &mut rng)?;
    send_hs(ws, &reply).await?;
    let confirm = Hs::from_json(&next_binary(ws, deadline).await?)?;
    let result = agent.on_confirm(&confirm);
    tokio::time::sleep_until(started + HANDSHAKE_LEAST).await;
    match result {
        Ok(channel) => {
            guard().lock().unwrap().refund(&ctx.account, ctx.ip);
            send_hs(ws, &Hs::Ok).await?;
            Ok(channel)
        }
        Err(_) => {
            warn!("ID access: wrong password from account {} at {}", short(&ctx.account), ctx.ip);
            send_hs(ws, &Hs::Refused { code: refusal::PASSWORD.into() }).await?;
            Err("wrong password".into())
        }
    }
}

/// What ends with an ID session, however it ends.
struct SessionGone {
    hub: Arc<Hub>,
    inbound_tx: mpsc::UnboundedSender<SignalingMessage>,
    conn_id: String,
}

impl Drop for SessionGone {
    fn drop(&mut self) {
        self.hub.remove_direct_client(&self.conn_id);
        let _ = self.inbound_tx.send(SignalingMessage::EndSession { target_id: self.conn_id.clone() });
    }
}

/// Signaling inside sealed records, until either side stops, the session
/// is 12 h old, or the settings no longer let this viewer in.
async fn serve_session(ws: HubSocket, channel: Channel, ctx: &SessionCtx, ice: &[String], password: &str) {
    let conn_id = format!("{CLIENT_PREFIX}{}", uuid::Uuid::new_v4());
    let requester = format!("Lunadesk ID: account {} at {}", short(&ctx.account), ctx.ip);
    warn!("ID access: {} connected ({})", requester, conn_id);
    let (tx, mut rx) = mpsc::unbounded_channel::<ServerToClientMessage>();
    ctx.hub.add_direct_client(conn_id.clone(), tx);
    let _gone = SessionGone { hub: ctx.hub.clone(), inbound_tx: ctx.inbound_tx.clone(), conn_id: conn_id.clone() };
    let Channel { mut sealer, mut opener } = channel;
    let (mut write, mut read) = ws.split();
    let ends = tokio::time::sleep(SESSION_MOST);
    tokio::pin!(ends);
    let mut keepalive = tokio::time::interval_at(tokio::time::Instant::now() + KEEPALIVE, KEEPALIVE);
    let mut check = tokio::time::interval_at(tokio::time::Instant::now() + SETTINGS_CHECK, SETTINGS_CHECK);
    let (mut window, mut signals) = (Instant::now(), 0u32);
    let why = loop {
        tokio::select! {
            frame = read.next() => {
                let record = match frame {
                    Some(Ok(WsMessage::Binary(bytes))) => bytes,
                    Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
                    _ => break "closed by the viewer or the hub",
                };
                let Ok(plain) = opener.open(&record) else { break "a record that does not open" };
                if plain.is_empty() {
                    continue;
                }
                if window.elapsed() >= Duration::from_secs(10) {
                    (window, signals) = (Instant::now(), 0);
                }
                signals += 1;
                if signals > SIGNALS_PER_10S {
                    break "too many messages";
                }
                let Ok(ClientMessage::Signaling(sig)) = serde_json::from_slice::<ClientMessage>(&plain) else {
                    debug!("ID access: a message that is not the client protocol, ignored");
                    continue;
                };
                match from_viewer(sig, &conn_id, ice, &requester) {
                    Some(sig) => {
                        if ctx.inbound_tx.send(sig).is_err() {
                            break "the agent stopped";
                        }
                    }
                    None => debug!("ID access: a message ID access does not allow, dropped"),
                }
            }
            out = rx.recv() => {
                let Some(ServerToClientMessage::Signaling(sig)) = out else { break "the agent stopped" };
                let Some(sig) = to_viewer(sig) else { continue };
                let Ok(text) = serde_json::to_vec(&ServerToClientMessage::Signaling(sig)) else { continue };
                if text.len() > MAX_PLAINTEXT {
                    warn!("ID access: a message of {} bytes is too large for a record, dropped", text.len());
                    continue;
                }
                let Ok(record) = sealer.seal(&text) else { break "too many records" };
                if write.send(WsMessage::Binary(record.into())).await.is_err() {
                    break "the connection was lost";
                }
            }
            _ = keepalive.tick() => {
                let Ok(record) = sealer.seal(&[]) else { break "too many records" };
                if write.send(WsMessage::Binary(record.into())).await.is_err() {
                    break "the connection was lost";
                }
            }
            _ = check.tick() => {
                if let Some(now) = load() {
                    if !now.id_access_enabled {
                        break "ID access was turned off";
                    }
                    if now.id_access_password != password {
                        break "the ID password changed";
                    }
                    if !allowed(&now, &ctx.account) {
                        break "the account is no longer allowed";
                    }
                }
            }
            _ = &mut ends => break "12 hours, the longest session",
        }
    };
    let _ = write.close().await;
    warn!("ID access: {} disconnected ({}: {})", requester, conn_id, why);
}

// ---------------------------------------------------------------------------
// `lunaris-agent id`

#[derive(clap::Subcommand, Debug)]
pub enum IdCommand {
    /// Show the ID, whether ID access is on, and who may connect
    Status {
        /// Also print the ID password
        #[arg(long)]
        show_password: bool,
    },
    /// Turn ID access on (makes the ID and a password the first time)
    On,
    /// Turn ID access off (open ID sessions end within seconds)
    Off,
    /// A new ID password: `random`, or `-` to read one you choose from stdin
    Password { value: String },
    /// Print the owner link: opened while signed in to Lunadesk, it lets
    /// that account connect (valid 10 minutes, once)
    Claim,
    /// Let a Lunadesk account connect, by its account code (Account page)
    Allow { code: String },
    /// Take an account off the list (`all`: every one)
    Forget { code: String },
    /// Any signed-in Lunadesk account that knows the password may connect: on|off
    AnyAccount { value: String },
    /// Clipboard text in ID sessions: on|off
    Clipboard { value: String },
    /// A new ID (a new key): the old ID stops working
    NewId,
    /// The hub's address (testing only)
    #[command(hide = true)]
    Hub { url: String },
}

fn on_off(value: &str) -> Res<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" => Ok(true),
        "off" | "false" | "no" | "0" => Ok(false),
        other => Err(format!("expected on or off, not {other:?}").into()),
    }
}

fn read_secret(what: &str) -> Res<String> {
    use std::io::{BufRead, IsTerminal};
    if std::io::stdin().is_terminal() {
        eprintln!("{what} (then Enter):");
    }
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    let line = line.trim_end_matches(['\r', '\n']).to_string();
    if line.is_empty() {
        return Err(format!("no {what} on stdin").into());
    }
    Ok(line)
}

/// The names a chosen password must not contain.
fn names(config: &AgentConfig) -> Vec<String> {
    let mut names = vec![config.name.clone()];
    if let Ok(host) = hostname::get() {
        names.push(host.to_string_lossy().into_owned());
    }
    for var in ["USER", "USERNAME", "SUDO_USER"] {
        if let Ok(user) = std::env::var(var) {
            names.push(user);
        }
    }
    names.retain(|n| !n.trim().is_empty());
    names
}

/// Makes the change in `config`; what to print.
fn apply(config: &mut AgentConfig, action: &IdCommand, stdin: impl FnOnce(&str) -> Res<String>) -> Res<String> {
    Ok(match action {
        IdCommand::Status { .. } => String::new(),
        IdCommand::On => {
            ensure_ready(config);
            config.id_access_enabled = true;
            let id = computer_id(config).unwrap_or_default();
            let mut out = format!("ID access on. ID: {}", id::display(&id));
            if config.id_access_accounts.is_empty() && !config.id_access_any_account {
                out.push_str("\nNobody may connect yet: run `lunaris-agent id claim` and open the link while signed in to Lunadesk.");
            }
            out
        }
        IdCommand::Off => {
            config.id_access_enabled = false;
            "ID access off.".into()
        }
        IdCommand::Password { value } => {
            ensure_ready(config);
            match value.trim() {
                "random" => {
                    config.id_access_password = generate_password();
                    config.id_access_password_chosen = false;
                    format!("New ID password: {}", password::display(&config.id_access_password))
                }
                "-" => {
                    let chosen = stdin("the new ID password")?;
                    let id = computer_id(config).unwrap_or_default();
                    check_chosen(&chosen, &id, &names(config), &config.direct_password)?;
                    config.id_access_password = password::normalize(&chosen).to_string();
                    config.id_access_password_chosen = true;
                    "ID password changed.".into()
                }
                _ => return Err("the password is `random` or `-` (read from stdin, not given on the command line)".into()),
            }
        }
        IdCommand::Claim => {
            ensure_ready(config);
            let code = random::<16>();
            config.id_access_claim = format!("{}.{}", hex::encode(&sha256(&code)), now_unix() + CLAIM_SECONDS);
            let id = computer_id(config).unwrap_or_default();
            let mut out = format!(
                "Open this link within 10 minutes, signed in to Lunadesk with the account that may connect:\n{APP_URL}/id/claim#{id}.{}",
                hex::encode(&code)
            );
            if !config.id_access_enabled {
                out.push_str("\nID access is off: turn it on first (`lunaris-agent id on`), the link works only while it is on.");
            }
            out
        }
        IdCommand::Allow { code } => {
            let code = code.trim().to_ascii_lowercase();
            if !valid_account(&code) {
                return Err("an account code is 16 letters and digits (Lunadesk, Account page)".into());
            }
            if !config.id_access_accounts.contains(&code) {
                config.id_access_accounts.push(code.clone());
            }
            format!("Account {code} may connect.")
        }
        IdCommand::Forget { code } => {
            let code = code.trim().to_ascii_lowercase();
            if code == "all" {
                config.id_access_accounts.clear();
                "No account may connect now.".into()
            } else {
                let before = config.id_access_accounts.len();
                config.id_access_accounts.retain(|a| *a != code);
                if before == config.id_access_accounts.len() {
                    return Err(format!("{code} is not on the list").into());
                }
                format!("Account {code} taken off the list.")
            }
        }
        IdCommand::AnyAccount { value } => {
            config.id_access_any_account = on_off(value)?;
            if config.id_access_any_account {
                "Any signed-in Lunadesk account that knows the password may connect now. Only the password protects this computer.".into()
            } else {
                "Only the accounts on the list may connect.".into()
            }
        }
        IdCommand::Clipboard { value } => {
            config.id_access_clipboard = on_off(value)?;
            format!("Clipboard in ID sessions: {}.", if config.id_access_clipboard { "on" } else { "off" })
        }
        IdCommand::NewId => {
            config.id_access_key = hex::encode(&random::<32>());
            config.id_access_claim.clear();
            format!("New ID: {}. The old one no longer reaches this computer.", id::display(&computer_id(config).unwrap_or_default()))
        }
        IdCommand::Hub { url } => {
            let url = url.trim().trim_end_matches('/');
            if !(url.is_empty() || url.starts_with("wss://") || url.starts_with("ws://127.0.0.1") || url.starts_with("ws://localhost")) {
                return Err("the hub is wss://… (plain ws:// only on this computer)".into());
            }
            config.id_access_hub = url.to_string();
            format!("Hub: {}", hub_base(config))
        }
    })
}

/// One line for `lunaris-agent status`.
pub(crate) fn status_line(config: &AgentConfig) -> String {
    if !config.id_access_enabled {
        return "off (`lunaris-agent id on`)".into();
    }
    let who = if config.id_access_any_account {
        "any signed-in Lunadesk account".to_string()
    } else {
        format!("{} account(s)", config.id_access_accounts.len())
    };
    format!("on, ID {} ({who}; `lunaris-agent id status`)", id::display(&computer_id(config).unwrap_or_default()))
}

/// `lunaris-agent id ACTION`.
pub fn cli(config_path: &str, action: &IdCommand) -> Res<()> {
    let exists = std::path::Path::new(config_path).exists();
    let mut config = if exists {
        crate::pairing::load_config(config_path).map_err(|e| format!("cannot read {config_path}: {e}"))?
    } else {
        crate::pairing::new_config()
    };
    if let IdCommand::Status { show_password } = action {
        let id = computer_id(&config);
        println!("ID access:  {}", if config.id_access_enabled { "on" } else { "off" });
        println!("ID:         {}", id.as_deref().map(id::display).unwrap_or_else(|| "none yet (made by `id on`)".into()));
        if config.id_access_password.is_empty() {
            println!("Password:   none yet");
        } else if *show_password {
            println!("Password:   {}", password::display(&config.id_access_password));
        } else {
            println!("Password:   set, {} (--show-password shows it)", if config.id_access_password_chosen { "chosen" } else { "generated" });
        }
        if config.id_access_any_account {
            println!("Who:        any signed-in Lunadesk account that knows the password");
        } else if config.id_access_accounts.is_empty() {
            println!("Who:        nobody yet (`lunaris-agent id claim`)");
        } else {
            println!("Who:        {}", config.id_access_accounts.join(", "));
        }
        println!("Clipboard:  {}", if config.id_access_clipboard { "on" } else { "off" });
        println!("Hub:        {}", hub_base(&config));
        return Ok(());
    }
    let out = apply(&mut config, action, read_secret)?;
    if let Some(dir) = std::path::Path::new(config_path).parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    crate::pairing::save_config(&config, config_path)?;
    println!("{out}");
    if matches!(action, IdCommand::On) && matches!(crate::status::read(config_path), crate::status::Seen::Running(_)) {
        println!("Restart the running agent to start ID access (it stops by itself when turned off).");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{RtcIceCandidate, RtcSdpType, RtcSessionDescription};

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn request(app: Option<u32>, source: Option<&str>, display: Option<&str>) -> SignalingMessage {
        serde_json::from_value(json!({"type": "RequestSession", "payload": {
            "host_id": "x", "width": 1920, "height": 1080, "fps": 60, "bitrate": 8000, "codec": "h264",
            "app_id": app, "encoder": null, "display_id": display, "source_id": source, "microphone": true
        }}))
        .unwrap()
    }

    #[test]
    fn only_a_plain_screen_session_passes() {
        let stun = vec!["stun:stun.l.google.com:19302".to_string(), "turn:relay.example:3478".to_string()];
        match from_viewer(request(None, None, None), "id-1", &stun, "who") {
            Some(SignalingMessage::IncomingSession { client_id, microphone, ice_servers, requester, .. }) => {
                assert_eq!(client_id, "id-1");
                assert_eq!(microphone, None, "never the microphone");
                assert_eq!(ice_servers.unwrap()[0].urls, vec!["stun:stun.l.google.com:19302".to_string()], "no relay");
                assert_eq!(requester.as_deref(), Some("who"));
            }
            other => panic!("{other:?}"),
        }
        assert!(from_viewer(request(Some(3), None, None), "id-1", &stun, "w").is_none(), "no apps");
        assert!(from_viewer(request(None, Some("vnc1"), None), "id-1", &stun, "w").is_none(), "no sources");
        assert!(from_viewer(request(None, None, Some("window:42")), "id-1", &stun, "w").is_none(), "no windows");
        assert!(from_viewer(request(Some(0), Some(""), Some("1")), "id-1", &stun, "w").is_some());
    }

    #[test]
    fn files_apps_and_stopping_others_are_dropped() {
        use SignalingMessage::*;
        for sig in [
            RequestFileSession { host_id: "x".into(), source_id: None },
            RequestProbe { host_id: "x".into() },
            GetAppList { target_id: "x".into() },
            StopActiveStream { target_id: "x".into() },
            ChatMessage { host_id: "x".into(), id: "1".into(), text: "hi".into(), file: None, from: None, from_host: false, sender: None, sent_at: None },
        ] {
            assert!(from_viewer(sig, "id-1", &[], "w").is_none());
        }
        let sdp = Sdp {
            target_id: "x".into(),
            sdp: RtcSessionDescription { ty: RtcSdpType::Answer, sdp: "v=0".into() },
            ice_servers: None,
            webtransport_port: Some(1),
            webtransport_cert_hash: Some("h".into()),
            webtransport_token: Some("t".into()),
        };
        match from_viewer(sdp, "id-1", &[], "w") {
            Some(Sdp { target_id, webtransport_port: None, webtransport_cert_hash: None, .. }) => assert_eq!(target_id, "id-1"),
            other => panic!("{other:?}"),
        }
        let ice = IceCandidate { target_id: "x".into(), candidate: RtcIceCandidate { candidate: "c".into(), sdp_mid: None, sdp_mline_index: None, username_fragment: None } };
        assert!(matches!(from_viewer(ice, "id-1", &[], "w"), Some(IceCandidate { target_id, .. }) if target_id == "id-1"));
    }

    #[test]
    fn the_viewer_hears_no_webtransport_sources_or_apps() {
        use SignalingMessage::*;
        let offer = Sdp {
            target_id: "id-1".into(),
            sdp: RtcSessionDescription { ty: RtcSdpType::Offer, sdp: "v=0".into() },
            ice_servers: None,
            webtransport_port: Some(55200),
            webtransport_cert_hash: Some("h".into()),
            webtransport_token: Some("secret".into()),
        };
        assert!(matches!(to_viewer(offer), Some(Sdp { webtransport_port: None, webtransport_token: None, .. })));
        let caps: SignalingMessage = serde_json::from_value(json!({"type": "CapabilitiesResponse", "payload": {
            "target_id": "id-1", "displays": [], "encoders": ["h264"], "gpu_info": null, "host_os": "linux",
            "sources": [{"id": "s", "name": "NAS"}], "game_mouse": "usbip"
        }}))
        .unwrap();
        assert!(matches!(to_viewer(caps), Some(CapabilitiesResponse { ref sources, game_mouse: None, .. }) if sources.is_empty()));
        assert!(to_viewer(AppListResponse { target_id: "id-1".into(), apps: vec![], current_game_id: 0 }).is_none());
    }

    #[test]
    fn an_account_is_locked_after_three_wrong_passwords_and_longer_each_time() {
        let mut g = Guard::default();
        let t0 = Instant::now();
        for i in 0..3 {
            assert!(g.may_try("aaaaaaaaaaaaaaaa", ip("10.0.0.1"), t0), "try {i}");
            g.fail("aaaaaaaaaaaaaaaa", ip(&format!("10.0.0.{}", i + 1)), t0);
        }
        assert!(!g.may_try("aaaaaaaaaaaaaaaa", ip("10.9.9.9"), t0));
        assert!(g.may_try("bbbbbbbbbbbbbbbb", ip("10.9.9.9"), t0), "others go on");
        let t1 = t0 + LOCK_FIRST + Duration::from_secs(1);
        assert!(g.may_try("aaaaaaaaaaaaaaaa", ip("10.9.9.9"), t1));
        for _ in 0..3 {
            g.fail("aaaaaaaaaaaaaaaa", ip("10.9.9.8"), t1);
        }
        assert!(!g.may_try("aaaaaaaaaaaaaaaa", ip("10.9.9.7"), t1 + LOCK_FIRST + Duration::from_secs(1)), "doubled");
    }

    #[test]
    fn an_address_is_locked_after_five_and_ipv6_counts_by_its_64() {
        let mut g = Guard::default();
        let t0 = Instant::now();
        for i in 0..5 {
            g.fail(&format!("acct{i:012}"), ip(&format!("2001:db8::{}", i + 1)), t0);
        }
        assert!(!g.may_try("zzzzzzzzzzzzzzzz", ip("2001:db8::ffff"), t0));
        assert!(g.may_try("zzzzzzzzzzzzzzzz", ip("2001:db9::1"), t0));
    }

    #[test]
    fn a_right_password_takes_its_failure_back() {
        let mut g = Guard::default();
        let t0 = Instant::now();
        for _ in 0..10 {
            g.fail("aaaaaaaaaaaaaaaa", ip("10.0.0.1"), t0);
            g.refund("aaaaaaaaaaaaaaaa", ip("10.0.0.1"));
        }
        assert!(g.may_try("aaaaaaaaaaaaaaaa", ip("10.0.0.1"), t0));
        assert!(!g.paused(t0));
    }

    #[test]
    fn many_failures_pause_then_turn_off() {
        let mut g = Guard::default();
        let t0 = Instant::now();
        for i in 0..HOUR_FAILS {
            assert_eq!(g.fail(&format!("a{i:015}"), ip(&format!("10.1.{}.1", i)), t0), Failed::Counted);
        }
        assert!(g.paused(t0));
        assert!(!g.may_try("bbbbbbbbbbbbbbbb", ip("10.2.0.1"), t0));
        assert!(!g.paused(t0 + PAUSE + Duration::from_secs(1)));
        let mut last = Failed::Counted;
        for i in HOUR_FAILS..DAY_FAILS {
            last = g.fail(&format!("a{i:015}"), ip(&format!("10.3.{}.1", i)), t0 + PAUSE * 2);
        }
        assert_eq!(last, Failed::TurnOff);
    }

    #[test]
    fn owner_links_work_once_and_not_after_ten_minutes() {
        let code = [7u8; 16];
        let stored = format!("{}.{}", hex::encode(&sha256(&code)), 1000 + CLAIM_SECONDS);
        assert!(claim_matches(&stored, &code, 1000));
        assert!(!claim_matches(&stored, &[8u8; 16], 1000));
        assert!(!claim_matches(&stored, &code, 1000 + CLAIM_SECONDS));
        assert!(!claim_matches("", &code, 1000));
    }

    #[test]
    fn chosen_passwords_must_be_strong() {
        let names = vec!["huy-desktop".to_string(), "huy".to_string()];
        let id = "484727191271";
        assert!(check_chosen("short", id, &names, "").is_err());
        assert!(check_chosen("password1234", id, &names, "").is_err(), "common");
        assert!(check_chosen("abc484727191271xyz", id, &names, "").is_err(), "contains the ID");
        assert!(check_chosen("huy-desktop-quartz-lamp", id, &names, "").is_err(), "contains a name");
        assert!(check_chosen("violet quartz lamp ninety", id, &names, "violetquartzlampninety").is_err(), "the direct password");
        assert!(check_chosen("violet quartz lamp ninety", id, &names, "").is_ok());
    }

    #[test]
    fn the_cli_turns_on_with_a_generated_password_and_nobody_allowed() {
        let mut config = crate::pairing::new_config();
        let out = apply(&mut config, &IdCommand::On, |_| unreachable!()).unwrap();
        assert!(config.id_access_enabled);
        assert_eq!(computer_id(&config).unwrap().len(), 12);
        assert_eq!(config.id_access_password.len(), 12);
        assert!(config.id_access_accounts.is_empty() && !config.id_access_any_account);
        assert!(config.id_access_clipboard);
        assert!(out.contains("Nobody may connect yet"));
        let first_id = computer_id(&config);
        apply(&mut config, &IdCommand::On, |_| unreachable!()).unwrap();
        assert_eq!(computer_id(&config), first_id, "the ID stays");
        assert!(apply(&mut config, &IdCommand::Allow { code: "not-a-code".into() }, |_| unreachable!()).is_err());
        apply(&mut config, &IdCommand::Allow { code: "ABCDEFGHIJKLMNOP".into() }, |_| unreachable!()).unwrap();
        assert!(allowed(&config, "abcdefghijklmnop"));
        assert!(!allowed(&config, "bbcdefghijklmnop"));
        apply(&mut config, &IdCommand::Claim, |_| unreachable!()).unwrap();
        assert!(!config.id_access_claim.is_empty());
        assert!(apply(&mut config, &IdCommand::Password { value: "hunter2".into() }, |_| unreachable!()).is_err());
        assert!(apply(&mut config, &IdCommand::Password { value: "-".into() }, |_| Ok("password1234".into())).is_err());
        apply(&mut config, &IdCommand::Password { value: "-".into() }, |_| Ok("violet quartz lamp ninety".into())).unwrap();
        assert_eq!(config.id_access_password, "violetquartzlampninety");
        assert!(config.id_access_password_chosen);
        apply(&mut config, &IdCommand::NewId, |_| unreachable!()).unwrap();
        assert_ne!(computer_id(&config), first_id);
        // The default config: off, and nothing of ID access written.
        let fresh = serde_json::to_value(crate::pairing::new_config()).unwrap();
        assert!(fresh.get("id_access_enabled").is_none() && fresh.get("id_access_key").is_none());
    }
}

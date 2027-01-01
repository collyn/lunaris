//! ID access: a viewer reaches this computer by its ID and password, through
//! the Lunadesk hub, without a Lunaris server.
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
//! its sound, the pointer and keyboard, clipboard text, and files and chat
//! while the person here leaves them on (`SessionFeatures`). No apps,
//! sources, controllers, game mouse, microphone or WebTransport
//! (`from_viewer`, `to_viewer`, `input_allowed`, and bridge.rs for the client
//! ids of `CLIENT_PREFIX`). A session ends after 30 minutes without input.
//!
//! Who may ask (the password decides after that): anyone (`guests`, what the
//! app turns on), any signed-in Lunadesk account, or only the accounts added
//! through the owner link. A viewer without an account is known by the ID of
//! its own key, which it proves to the hub and again to this computer
//! (`Card`); one ID can be blocked.
//!
//! Off by default, and changed only here (`lunaris-agent id`). Wrong
//! passwords lock out who sent them and their address (`Guard`). A password
//! chosen by a person is also protected from guessing by many: too many
//! failures leave only the viewers who were in before. Nothing a stranger
//! does turns ID access off: that would let anyone who knows an ID cut its
//! owner off.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

use crate::hub::{from_direct_client, target_of, with_target, Hub};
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
pub(crate) const KEEPALIVE: Duration = Duration::from_secs(30);
/// How often an open session looks at the settings again (ID access turned
/// off, a new password, the account taken off the list: it ends).
const SETTINGS_CHECK: Duration = Duration::from_secs(10);
/// The longest session.
const SESSION_MOST: Duration = Duration::from_secs(12 * 3600);
/// A session with no input (pointer, keys, typed text) for this long ends:
/// someone who walked away does not leave the screen open to the hub's
/// side of the world.
const IDLE_MOST: Duration = Duration::from_secs(30 * 60);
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
/// Failures from everyone in an hour that pause ID access for an hour, for
/// those who were never in; only with a chosen password (a generated one has
/// 60 bits: guessing it is hopeless however many try).
const HOUR_FAILS: usize = 10;
const PAUSE: Duration = Duration::from_secs(3600);
/// Failures from everyone in a day that pause it for a day, the same way.
const DAY_FAILS: usize = 50;
const DAY: Duration = Duration::from_secs(24 * 3600);
/// Accounts and addresses remembered.
const TRACKED: usize = 4096;
/// Viewers remembered as having been in, and those blocked, at most.
const KNOWN_MOST: usize = 200;
const BLOCKED_MOST: usize = 1000;
/// Password checks at once: a stranger who only knocks does not keep the
/// others waiting. One session is open at a time.
const CHECKS_AT_ONCE: usize = 3;
/// The hub's version from which it takes `guests` and `busy` (§4.1).
const HUB_GUESTS: u64 = 2;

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

/// Who asks, as the hub says: a Lunadesk account, the ID of the viewer's own
/// key, or both.
#[derive(Debug, Clone, Default, PartialEq)]
struct Caller {
    account: Option<String>,
    viewer: Option<String>,
}

impl Caller {
    fn read(msg: &Value) -> Option<Caller> {
        let account = Some(field(msg, "account")).filter(|a| valid_account(a)).map(str::to_string);
        let viewer = id::parse(field(msg, "viewer"));
        (account.is_some() || viewer.is_some()).then_some(Caller { account, viewer })
    }

    /// What its wrong passwords count under: the account when there is one
    /// (a new key costs nothing, a new account does).
    fn key(&self) -> &str {
        self.account.as_deref().or(self.viewer.as_deref()).unwrap_or_default()
    }

    /// Whether it was in before, with the right password.
    fn known(&self, config: &AgentConfig) -> bool {
        config.id_access_known.iter().any(|k| Some(k) == self.viewer.as_ref() || Some(k) == self.account.as_ref())
    }
}

impl std::fmt::Display for Caller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.viewer, &self.account) {
            (Some(viewer), _) => write!(f, "ID {}", id::display(viewer)),
            (None, Some(account)) => write!(f, "account {}", short(account)),
            (None, None) => write!(f, "nobody"),
        }
    }
}

fn allowed(config: &AgentConfig, caller: &Caller) -> bool {
    if caller.viewer.as_ref().is_some_and(|v| config.id_access_blocked.contains(v)) {
        return false;
    }
    (config.id_access_guests && caller.viewer.is_some())
        || caller.account.as_ref().is_some_and(|a| config.id_access_any_account || config.id_access_accounts.contains(a))
}

/// Remembers that `caller` was in; whether this was its first time.
fn remember(path: &str, config: &AgentConfig, caller: &Caller) -> bool {
    if caller.known(config) {
        return false;
    }
    let Some(key) = caller.viewer.clone().or(caller.account.clone()) else { return true };
    let saved = crate::pairing::update_config_file(path, config, |c| {
        c.id_access_known.retain(|k| *k != key);
        c.id_access_known.push(key.clone());
        let over = c.id_access_known.len().saturating_sub(KNOWN_MOST);
        c.id_access_known.drain(..over);
    });
    if let Err(e) = saved {
        warn!("ID access: who connected could not be remembered: {e}");
    }
    true
}

fn load(path: &str) -> Option<AgentConfig> {
    match crate::pairing::load_config(path) {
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
    /// Whether `account` (or viewer ID) from `ip` may try a password now;
    /// a pause does not hold for one that was in before (`known`). Fails
    /// closed when too many others are remembered.
    pub(crate) fn may_try(&mut self, account: &str, ip: IpAddr, known: bool, now: Instant) -> bool {
        if !known && self.paused(now) {
            return false;
        }
        let ip = addr_key(ip);
        let account_ok = entry(&mut self.accounts, &account.to_string(), now).is_some_and(|s| !s.locked(now));
        let address_ok = entry(&mut self.addresses, &ip, now).is_some_and(|s| !s.locked(now));
        account_ok && address_ok
    }

    /// A password check failed (or may still: counted before the answer).
    /// `chosen`: the password is one a person chose, which many together
    /// could guess: everyone's failures count.
    pub(crate) fn fail(&mut self, account: &str, ip: IpAddr, chosen: bool, now: Instant) {
        let ip = addr_key(ip);
        if let Some(s) = entry(&mut self.accounts, &account.to_string(), now) {
            s.fail(now, ACCOUNT_FAILS);
        }
        if let Some(s) = entry(&mut self.addresses, &ip, now) {
            s.fail(now, ADDRESS_FAILS);
        }
        if !chosen {
            return;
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
            self.paused_until = Some(now + DAY);
        }
    }

    /// The right password after all: the failure counted in advance goes.
    pub(crate) fn refund(&mut self, account: &str, ip: IpAddr, chosen: bool) {
        let ip = addr_key(ip);
        if let Some(s) = self.accounts.get_mut(account) {
            s.refund();
        }
        if let Some(s) = self.addresses.get_mut(&ip) {
            s.refund();
        }
        if chosen {
            self.hour.pop_back();
            self.day.pop_back();
        }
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

// ---------------------------------------------------------------------------
// The viewer's input (bridge.rs gives an ID session's data channels to
// `filter_input`)

type InputItem = (crate::input::InboundPacket, Arc<std::sync::atomic::AtomicU32>);

/// What of the viewer's input an ID session lets through: the pointer, the
/// keys, typed text and touch. Not the game mouse (on Windows it plugs in a
/// USB mouse), controllers or the window commands of app streams.
pub(crate) fn input_allowed(packet: &crate::input::InboundPacket) -> bool {
    use crate::input::InboundPacket::*;
    matches!(
        packet,
        MouseMove { .. } | MousePosition { .. } | MouseButton { .. } | HighResScroll { .. } | Scroll { .. } | Key { .. } | Text { .. } | Touch { .. }
    )
}

/// When each ID session (by its client id) last had input.
fn last_input() -> &'static Mutex<HashMap<String, Instant>> {
    static LAST: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    LAST.get_or_init(Default::default)
}

/// The client id of the file session of ID session `conn_id`, which shares
/// its connection.
fn files_client(conn_id: &str) -> String {
    format!("{conn_id}{FILES_SUFFIX}")
}

const FILES_SUFFIX: &str = "-files";

/// Files move for `client` (a file session's id): an ID session that sends
/// or gets them is not idle.
pub(crate) fn note_files(client: &str) {
    if let Some(conn_id) = client.strip_suffix(FILES_SUFFIX) {
        note_input(conn_id);
    }
}

fn note_input(conn_id: &str) {
    if let Some(at) = last_input().lock().unwrap().get_mut(conn_id) {
        *at = Instant::now();
    }
}

/// How long the session has had no input (since it began, before any).
fn idle_for(conn_id: &str) -> Duration {
    last_input().lock().unwrap().get(conn_id).map(Instant::elapsed).unwrap_or_default()
}

/// The sender an ID session's data channels put their input into: what
/// `input_allowed` lets through goes on to `to`, and counts as the
/// viewer's activity.
pub(crate) fn filter_input(conn_id: String, to: mpsc::UnboundedSender<InputItem>) -> mpsc::UnboundedSender<InputItem> {
    let (tx, mut rx) = mpsc::unbounded_channel::<InputItem>();
    tokio::spawn(async move {
        while let Some(item) = rx.recv().await {
            if !input_allowed(&item.0) {
                debug!("ID access: input an ID session may not send, dropped");
                continue;
            }
            note_input(&conn_id);
            if to.send(item).is_err() {
                break;
            }
        }
    });
    tx
}

// ---------------------------------------------------------------------------
// What an ID viewer may send and hear

/// A viewer's message as the session logic takes it, or None when ID access
/// does not allow it: only a stream of this computer's screen (no app,
/// source, window or microphone) and what sets it up; with `files`, a file
/// session of this computer's own files too (addressed to
/// `common::FILES_TARGET`). Chat lines are taken before this.
pub(crate) fn from_viewer(sig: SignalingMessage, conn_id: &str, ice: &[String], requester: &str, files: bool) -> Option<SignalingMessage> {
    use SignalingMessage::*;
    let of_files = crate::hub::target_of(&sig) == Some(common::FILES_TARGET);
    match sig {
        RequestFileSession { source_id, .. } if files && source_id.as_deref().unwrap_or_default().is_empty() => Some(IncomingFileSession {
            client_id: files_client(conn_id),
            ice_servers: stun_servers(ice),
            requester: Some(requester.to_string()),
            source_id: None,
        }),
        sig @ (Sdp { .. } | IceCandidate { .. } | EndSession { .. }) if of_files => {
            files.then(|| from_direct_client(sig, &files_client(conn_id))).flatten()
        }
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
        CapabilitiesResponse { target_id, displays, encoders, gpu_info, host_os, codecs, .. } => Some(CapabilitiesResponse {
            target_id,
            displays,
            encoders,
            gpu_info,
            host_os,
            sources: Vec::new(),
            game_mouse: None,
            codecs,
        }),
        sig @ (IceCandidate { .. }
        | EndSession { .. }
        | EncoderStatus { .. }
        | AccessRequest { .. }
        | SourceStatus { .. }
        | SessionFeatures { .. }
        | ChatMessage { .. }
        | Error { .. }) => Some(sig),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// The hub

pub(crate) type HubSocket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn ws_config() -> tokio_tungstenite::tungstenite::protocol::WebSocketConfig {
    tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME))
        .max_frame_size(Some(MAX_FRAME))
}

pub(crate) async fn dial(base: &str, path: &str) -> Res<HubSocket> {
    let url = format!("{base}{path}");
    let (ws, _) = tokio::time::timeout(HUB_REPLY, tokio_tungstenite::connect_async_with_config(url, Some(ws_config()), true))
        .await
        .map_err(|_| "the hub did not answer")??;
    Ok(ws)
}

pub(crate) async fn send_json(ws: &mut HubSocket, value: Value) -> Res<()> {
    ws.send(WsMessage::Text(value.to_string().into())).await?;
    Ok(())
}

/// The next text message, within `wait`.
pub(crate) async fn next_json(ws: &mut HubSocket, wait: Duration) -> Res<Value> {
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
pub(crate) async fn next_binary(ws: &mut HubSocket, deadline: tokio::time::Instant) -> Res<Vec<u8>> {
    loop {
        match tokio::time::timeout_at(deadline, ws.next()).await.map_err(|_| "the viewer took too long")? {
            Some(Ok(WsMessage::Binary(bytes))) => return Ok(bytes.to_vec()),
            Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
            Some(Ok(_)) | None => return Err("the session was closed".into()),
            Some(Err(e)) => return Err(e.into()),
        }
    }
}

pub(crate) async fn send_hs(ws: &mut HubSocket, msg: &Hs) -> Res<()> {
    ws.send(WsMessage::Binary(msg.to_json().into_bytes().into())).await?;
    Ok(())
}

pub(crate) fn field<'a>(v: &'a Value, name: &str) -> &'a str {
    v.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// Keeps this computer registered at the hub while ID access is on (read
/// again from the config file: `lunaris-agent id off` stops it without a
/// restart, a new key registers the new ID).
pub(crate) async fn run(hub: Arc<Hub>, inbound_tx: mpsc::UnboundedSender<SignalingMessage>) {
    run_with(crate::pairing::config_path(), hub, inbound_tx).await
}

/// Whether the hub has this computer registered now.
static ONLINE: AtomicBool = AtomicBool::new(false);

/// Clears [`ONLINE`] when the connection to the hub ends.
struct Online;

impl Drop for Online {
    fn drop(&mut self) {
        ONLINE.store(false, Ordering::SeqCst);
    }
}

/// How often the config is looked at: while ID access is off, and for what
/// changes while it is on.
const OFF_LOOK: Duration = Duration::from_secs(4);

/// The config file ID access runs from (set by [`run_with`]): sessions read
/// what may pass from it when they start, not from the agent's copy of
/// the config, so `lunaris-agent id clipboard off` holds from the next
/// session on.
static CONFIG_PATH: Mutex<Option<&'static str>> = Mutex::new(None);

/// Whether an ID session starting now gets clipboard text: as the config
/// file says now; no when it cannot be read.
pub(crate) fn clipboard_allowed() -> bool {
    let path = *CONFIG_PATH.lock().unwrap_or_else(|e| e.into_inner());
    path.is_some_and(clipboard_in)
}

/// Whether an ID session may move files now: as the config file says now.
fn files_allowed(path: &str) -> bool {
    load(path).is_some_and(|c| c.id_access_files && c.allow_file_transfer)
}

fn clipboard_in(path: &str) -> bool {
    load(path).is_some_and(|c| c.id_access_clipboard)
}

/// The ID and its proof for the server (`AgentBuild::lunadesk_proof`), as
/// of the config last read.
static FOR_THE_SERVER: Mutex<Option<(String, String)>> = Mutex::new(None);

/// This computer's ID and the proof that it is its own, for the server it
/// belongs to; None before it has one. Said while ID access is off too: it
/// is the same computer.
pub(crate) fn for_the_server() -> Option<(String, String)> {
    FOR_THE_SERVER.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn proof_for_the_server(config: &AgentConfig) -> Option<(String, String)> {
    let key = signing_key(config)?;
    let proof = format!("{}.{}", hex::encode(&key.public), hex::encode(&id::sign_host(&key.signing, &config.client_unique_id)));
    Some((key.id, proof))
}

/// The servers hear of the ID, once, whenever it is another one.
fn tell_the_server(config: Option<&AgentConfig>) {
    let Some(now) = config.map(proof_for_the_server) else { return };
    let mut said = FOR_THE_SERVER.lock().unwrap_or_else(|e| e.into_inner());
    if *said != now {
        *said = now;
        drop(said);
        crate::connector::sources::note_sources_changed();
    }
}

async fn run_with(path: &'static str, hub: Arc<Hub>, inbound_tx: mpsc::UnboundedSender<SignalingMessage>) {
    *CONFIG_PATH.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
    let mut failures = 0u32;
    // Said once each time it is found off (or without a key), not every
    // few seconds.
    let mut said_off = false;
    loop {
        // Off: looked at again every few seconds, so `lunaris-agent id on`
        // (or the tray's switch) starts it without a restart.
        let config = load(path);
        tell_the_server(config.as_ref());
        let Some(config) = config.filter(|c| c.by_id()) else {
            if !said_off {
                info!("ID access is off");
                said_off = true;
            }
            tokio::time::sleep(OFF_LOOK).await;
            continue;
        };
        let Some(key) = signing_key(&config) else {
            if !said_off {
                error!("ID access: the config has no ID key; turn it on with `lunaris-agent id on`");
                said_off = true;
            }
            tokio::time::sleep(OFF_LOOK).await;
            continue;
        };
        said_off = false;
        let started = Instant::now();
        match serve_hub(path, &config, key, &hub, &inbound_tx).await {
            Ok(Stop::Off) => {
                info!("ID access was turned off");
                failures = 0;
                continue;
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

async fn serve_hub(path: &'static str, config: &AgentConfig, key: ed25519_key::Key, hub: &Arc<Hub>, inbound_tx: &mpsc::UnboundedSender<SignalingMessage>) -> Res<Stop> {
    let base = hub_base(config);
    let mut ws = dial(&base, "/v1/id/agent").await?;
    let challenge = next_json(&mut ws, HUB_REPLY).await?;
    let nonce = hex::decode::<32>(field(&challenge, "nonce")).filter(|_| field(&challenge, "t") == "challenge").ok_or("no challenge from the hub")?;
    let sig = id::sign_register(&key.signing, &nonce);
    send_json(
        &mut ws,
        json!({"t": "register", "id": key.id, "key": hex::encode(&key.public), "sig": hex::encode(&sig), "version": env!("CARGO_PKG_VERSION"), "v": HUB_GUESTS, "guests": config.id_access_guests}),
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

    ONLINE.store(true, Ordering::SeqCst);
    let _online = Online;
    let hub_guests = reply.get("v").and_then(Value::as_u64).unwrap_or(0) >= HUB_GUESTS;
    let mut guests = config.id_access_guests;
    let room = Arc::new(Room::default());
    let mut look = tokio::time::interval_at(tokio::time::Instant::now() + OFF_LOOK, OFF_LOOK);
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
                let Some(now) = load(path) else { continue };
                if !now.by_id() {
                    return Ok(Stop::Off);
                }
                match field(&msg, "t") {
                    "incoming" => {
                        let (Some(session), Ok(ip)) = (hex::decode::<16>(field(&msg, "session")), field(&msg, "ip").parse::<IpAddr>()) else {
                            continue;
                        };
                        let Some(caller) = Caller::read(&msg) else { continue };
                        if !allowed(&now, &caller) {
                            info!("ID access: {caller} (from {ip}) is not allowed here: not answered");
                            continue;
                        }
                        if !guard().lock().unwrap().may_try(caller.key(), ip, caller.known(&now), Instant::now()) {
                            info!("ID access: {caller} from {ip} may not try now, after wrong passwords: not answered");
                            continue;
                        }
                        let Some(checking) = Checking::take(&room) else {
                            info!("ID access: a session is already open, or several are being set up; {caller} from {ip} turned away");
                            if hub_guests {
                                send_json(&mut ws, json!({"t": "busy", "session": hex::encode(&session)})).await?;
                            }
                            continue;
                        };
                        let ctx = SessionCtx {
                            path,
                            base: base.clone(),
                            key: key.clone(),
                            session,
                            caller,
                            ip,
                            hub: hub.clone(),
                            inbound_tx: inbound_tx.clone(),
                        };
                        tokio::spawn(async move {
                            let (caller, ip) = (ctx.caller.clone(), ctx.ip);
                            if let Err(e) = answer(ctx, checking).await {
                                info!("ID access: session of {caller} from {ip} ended: {e}");
                            }
                        });
                    }
                    "claim" => {
                        let account = field(&msg, "account").to_string();
                        let Some(code) = hex::decode::<16>(field(&msg, "code")) else { continue };
                        let ok = valid_account(&account) && claim_matches(&now.id_access_claim, &code, now_unix());
                        if ok {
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
            _ = ping.tick() => ws.send(WsMessage::Ping(Default::default())).await?,
            _ = look.tick() => {
                let Some(now) = load(path) else { continue };
                if !now.by_id() {
                    let _ = ws.close(None).await;
                    return Ok(Stop::Off);
                }
                if signing_key(&now).map(|k| k.id) != Some(key.id.clone()) || hub_base(&now) != base {
                    info!("ID access: the ID key or the hub changed; registering again");
                    let _ = ws.close(None).await;
                    return Ok(Stop::Again);
                }
                if hub_guests && now.id_access_guests != guests {
                    guests = now.id_access_guests;
                    send_json(&mut ws, json!({"t": "guests", "on": guests})).await?;
                }
            }
        }
    }
}

/// Password checks under way, and whether a session is open.
#[derive(Default)]
struct Room {
    checks: AtomicUsize,
    open: AtomicBool,
}

/// One password check of the room.
struct Checking(Arc<Room>);

impl Checking {
    fn take(room: &Arc<Room>) -> Option<Checking> {
        if room.open.load(Ordering::SeqCst) {
            return None;
        }
        let checking = Checking(room.clone());
        (room.checks.fetch_add(1, Ordering::SeqCst) < CHECKS_AT_ONCE).then_some(checking)
    }

    /// The password was right: the room's one session, unless another was
    /// first.
    fn open(&self) -> Option<Opened> {
        (!self.0.open.swap(true, Ordering::SeqCst)).then(|| Opened(self.0.clone()))
    }
}

impl Drop for Checking {
    fn drop(&mut self) {
        self.0.checks.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The room's open session.
struct Opened(Arc<Room>);

impl Drop for Opened {
    fn drop(&mut self) {
        self.0.open.store(false, Ordering::SeqCst);
    }
}

struct SessionCtx {
    /// The config file.
    path: &'static str,
    base: String,
    key: ed25519_key::Key,
    session: [u8; 16],
    caller: Caller,
    ip: IpAddr,
    hub: Arc<Hub>,
    inbound_tx: mpsc::UnboundedSender<SignalingMessage>,
}

/// One offered session: the answer socket, the password check, then the
/// session itself.
async fn answer(ctx: SessionCtx, checking: Checking) -> Res<()> {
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

    let Some(config) = load(ctx.path) else { return Err("the config could not be read".into()) };
    let password = config.id_access_password.clone();
    let let_in = async {
        let (mut channel, opened) = handshake(&mut ws, &ctx, &config, &checking).await?;
        let name = match &ctx.caller.viewer {
            Some(viewer) => read_card(&mut ws, &mut channel, &ctx, viewer).await?,
            None => String::new(),
        };
        Res::Ok((channel, opened, name))
    };
    let (channel, _opened, name) = match let_in.await {
        Ok(done) => done,
        Err(e) => {
            let _ = ws.close(None).await;
            return Err(e);
        }
    };
    drop(checking);
    let first_time = remember(ctx.path, &config, &ctx.caller);
    serve_session(ws, channel, &ctx, &ice, &password, &name, first_time).await;
    Ok(())
}

/// The first record of a viewer with an ID of its own: its key's signature
/// for this session (the hub's word is not taken for it), and its name.
async fn read_card(ws: &mut HubSocket, channel: &mut Channel, ctx: &SessionCtx, viewer: &str) -> Res<String> {
    let record = next_binary(ws, tokio::time::Instant::now() + HUB_REPLY).await?;
    let card = id::Card::from_json(&channel.opener.open(&record)?)?;
    if card.verify(&ctx.session, &ctx.key.id)? != viewer {
        return Err("the viewer's ID is not the one the hub named".into());
    }
    Ok(crate::direct::clean_name(&card.name))
}

/// The agent's side of the v3 handshake. A wrong password counts against
/// the account and the address from the moment the answer that depends on
/// it is sent; only a correct confirmation takes that back.
async fn handshake(ws: &mut HubSocket, ctx: &SessionCtx, config: &AgentConfig, checking: &Checking) -> Res<(Channel, Opened)> {
    let (password, chosen) = (config.id_access_password.as_str(), config.id_access_password_chosen);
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
    let may = {
        // Asked again: others were checked at the same time.
        let mut g = guard().lock().unwrap();
        let may = g.may_try(ctx.caller.key(), ctx.ip, ctx.caller.known(config), Instant::now());
        if may {
            g.fail(ctx.caller.key(), ctx.ip, chosen, Instant::now());
        }
        may
    };
    if !may {
        send_hs(ws, &Hs::Refused { code: refusal::LOCKED.into() }).await?;
        return Err("locked out after wrong passwords".into());
    }
    let reply = agent.on_pake(&pake, password, &mut rng)?;
    send_hs(ws, &reply).await?;
    let confirm = Hs::from_json(&next_binary(ws, deadline).await?)?;
    let result = agent.on_confirm(&confirm);
    tokio::time::sleep_until(started + HANDSHAKE_LEAST).await;
    match result {
        Ok(channel) => {
            guard().lock().unwrap().refund(ctx.caller.key(), ctx.ip, chosen);
            let Some(opened) = checking.open() else {
                send_hs(ws, &Hs::Refused { code: refusal::BUSY.into() }).await?;
                return Err("another session opened first".into());
            };
            send_hs(ws, &Hs::Ok).await?;
            Ok((channel, opened))
        }
        Err(_) => {
            warn!("ID access: wrong password from {} at {}", ctx.caller, ctx.ip);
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
    /// It had a file session.
    files: bool,
}

impl SessionGone {
    fn end_files(&mut self) {
        if std::mem::take(&mut self.files) {
            let files = files_client(&self.conn_id);
            self.hub.remove_direct_client(&files);
            let _ = self.inbound_tx.send(SignalingMessage::EndSession { target_id: files });
        }
    }
}

impl Drop for SessionGone {
    fn drop(&mut self) {
        self.end_files();
        crate::chat::viewer_left(&self.conn_id);
        last_input().lock().unwrap().remove(&self.conn_id);
        crate::viewers::forget_caller(&self.conn_id);
        self.hub.remove_direct_client(&self.conn_id);
        let _ = self.inbound_tx.send(SignalingMessage::EndSession { target_id: self.conn_id.clone() });
    }
}

/// Signaling inside sealed records, until either side stops, the session
/// is 12 h old, or the settings no longer let this viewer in.
async fn serve_session(ws: HubSocket, channel: Channel, ctx: &SessionCtx, ice: &[String], password: &str, name: &str, first_time: bool) {
    let conn_id = format!("{CLIENT_PREFIX}{}", uuid::Uuid::new_v4());
    // The ID is proved; the name is what the viewer calls itself.
    let requester = match (&ctx.caller.viewer, name) {
        (Some(viewer), "") => format!("ID {}", id::display(viewer)),
        (Some(viewer), name) => format!("{name} (ID {})", id::display(viewer)),
        (None, _) => format!("Lunadesk ID: {} at {}", ctx.caller, ctx.ip),
    };
    warn!("ID access: {} connected from {} ({}){}", requester, ctx.ip, conn_id, if first_time { ", for the first time" } else { "" });
    let (tx, mut rx) = mpsc::unbounded_channel::<ServerToClientMessage>();
    last_input().lock().unwrap().insert(conn_id.clone(), Instant::now());
    // Read once, as the session starts: someone being asked about cannot
    // make the question go by turning it off from the other side.
    let asked_about = first_time && load(ctx.path).is_none_or(|c| c.id_access_ask_new);
    crate::viewers::note_caller(&conn_id, ctx.caller.viewer.as_deref().unwrap_or_default(), asked_about);
    let features = |files| ServerToClientMessage::Signaling(SignalingMessage::SessionFeatures { target_id: conn_id.clone(), files, chat: true });
    let mut files_said = files_allowed(ctx.path);
    let _ = tx.send(features(files_said));
    crate::chat::viewer_joined(&conn_id, tx.clone());
    ctx.hub.add_direct_client(conn_id.clone(), tx.clone());
    let mut gone = SessionGone { hub: ctx.hub.clone(), inbound_tx: ctx.inbound_tx.clone(), conn_id: conn_id.clone(), files: false };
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
                if let SignalingMessage::ChatMessage { id, text, file, .. } = sig {
                    note_input(&conn_id);
                    crate::chat::from_viewer(&conn_id, &requester, &id, &text, file.as_ref());
                    continue;
                }
                let asks_files = matches!(sig, SignalingMessage::RequestFileSession { .. });
                let files = files_allowed(ctx.path);
                if asks_files && !files {
                    let denied = SignalingMessage::AccessRequest { target_id: common::FILES_TARGET.into(), status: "denied".into() };
                    let _ = tx.send(ServerToClientMessage::Signaling(denied));
                    continue;
                }
                match from_viewer(sig, &conn_id, ice, &requester, files) {
                    Some(sig) => {
                        let of_files = target_of(&sig).is_some_and(|t| t.ends_with(FILES_SUFFIX));
                        if asks_files {
                            gone.files = true;
                            // The hub addresses what it gives a client in
                            // its own way: said here whose it is.
                            let (files_tx, mut files_rx) = mpsc::unbounded_channel::<ServerToClientMessage>();
                            let all = tx.clone();
                            tokio::spawn(async move {
                                while let Some(ServerToClientMessage::Signaling(sig)) = files_rx.recv().await {
                                    // What is for everyone comes by the
                                    // stream's own way already.
                                    if target_of(&sig).is_some() {
                                        let _ = all.send(ServerToClientMessage::Signaling(with_target(sig, common::FILES_TARGET)));
                                    }
                                }
                            });
                            ctx.hub.add_direct_client(files_client(&conn_id), files_tx);
                        } else if of_files && matches!(sig, SignalingMessage::EndSession { .. }) {
                            gone.end_files();
                            continue;
                        } else if of_files && !gone.files {
                            continue;
                        }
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
                // The file session's, on this same connection.
                let of_files = target_of(&sig) == Some(common::FILES_TARGET);
                // The computer ended the stream (the person here pressed
                // Disconnect, or a server stopped every stream): an ID
                // session is that one stream, so it ends too, after the
                // viewer is told.
                let ended = !of_files && matches!(sig, SignalingMessage::EndSession { .. });
                let Ok(text) = serde_json::to_vec(&ServerToClientMessage::Signaling(sig)) else { continue };
                if text.len() > MAX_PLAINTEXT {
                    warn!("ID access: a message of {} bytes is too large for a record, dropped", text.len());
                    continue;
                }
                let Ok(record) = sealer.seal(&text) else { break "too many records" };
                if write.send(WsMessage::Binary(record.into())).await.is_err() {
                    break "the connection was lost";
                }
                if ended {
                    break "the computer ended the session";
                }
            }
            _ = keepalive.tick() => {
                let Ok(record) = sealer.seal(&[]) else { break "too many records" };
                if write.send(WsMessage::Binary(record.into())).await.is_err() {
                    break "the connection was lost";
                }
            }
            _ = check.tick() => {
                if idle_for(&conn_id) >= IDLE_MOST {
                    break "30 minutes without input";
                }
                if let Some(now) = load(ctx.path) {
                    if !now.by_id() {
                        break "ID access was turned off";
                    }
                    if now.id_access_password != password {
                        break "the ID password changed";
                    }
                    if !allowed(&now, &ctx.caller) {
                        break "the viewer is no longer allowed";
                    }
                    // Files turned on or off here during the session.
                    let files = now.id_access_files && now.allow_file_transfer;
                    if files != files_said {
                        files_said = files;
                        let _ = tx.send(features(files));
                        if !files {
                            gone.end_files();
                        }
                    }
                }
            }
            _ = &mut ends => break "12 hours, the longest session",
        }
    };
    // Ended here: the viewer is told, not left with a picture that stands
    // still (nothing when it was told, or is gone).
    let end = ServerToClientMessage::Signaling(SignalingMessage::EndSession { target_id: conn_id.clone() });
    if let Some(record) = serde_json::to_vec(&end).ok().and_then(|text| sealer.seal(&text).ok()) {
        let _ = write.send(WsMessage::Binary(record.into())).await;
    }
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
    On {
        /// Anyone who has the ID and the password may connect, without a
        /// Lunadesk account (the same as `guests on`)
        #[arg(long)]
        guests: bool,
        /// Also start the agent, now and with the system, when it does not
        /// run (what the app's switch does)
        #[arg(long)]
        start: bool,
    },
    /// Turn ID access off (open ID sessions end within seconds)
    Off,
    /// A new ID password: `random`, or `-` to read one you choose from stdin
    /// (`@file`: from the first line of that file)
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
    /// Anyone who has the ID and the password may connect, without a
    /// Lunadesk account: on|off
    Guests { value: String },
    /// Never let the viewer with this ID connect
    Block { id: String },
    /// Let a blocked ID connect again (`all`: every one)
    Unblock { id: String },
    /// Clipboard text in ID sessions: on|off
    Clipboard { value: String },
    /// Files both ways in ID sessions: on|off
    Files { value: String },
    /// Ask at this computer about someone who connects for the first time: on|off
    AskNew { value: String },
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

/// The chosen password: from stdin (`-`), or the first line of a file
/// (`@file`: the tray on Windows, which runs the agent as administrator
/// without a stdin).
fn read_secret(from: &str) -> Res<String> {
    use std::io::{BufRead, IsTerminal};
    let what = "the new ID password";
    let mut line = String::new();
    if let Some(file) = from.strip_prefix('@') {
        let text = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
        line = text.lines().next().unwrap_or_default().to_string();
    } else {
        if std::io::stdin().is_terminal() {
            eprintln!("{what} (then Enter):");
        }
        std::io::stdin().lock().read_line(&mut line)?;
    }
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
        IdCommand::On { guests, .. } => {
            ensure_ready(config);
            config.id_access_enabled = true;
            config.id_access_guests |= *guests;
            let id = computer_id(config).unwrap_or_default();
            let mut out = format!("ID access on. ID: {}", id::display(&id));
            if !config.id_access_guests && config.id_access_accounts.is_empty() && !config.id_access_any_account {
                out.push_str("\nNobody may connect yet: run `lunaris-agent id guests on` to let in anyone who has the password, or `lunaris-agent id claim` and open the link while signed in to Lunadesk.");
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
                from if from == "-" || from.starts_with('@') => {
                    let chosen = stdin(from)?;
                    let id = computer_id(config).unwrap_or_default();
                    check_chosen(&chosen, &id, &names(config), &config.direct_password)?;
                    config.id_access_password = password::normalize(&chosen).to_string();
                    config.id_access_password_chosen = true;
                    "ID password changed.".into()
                }
                _ => return Err("the password is `random`, `-` (read from stdin) or `@file`, not given on the command line".into()),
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
        IdCommand::Guests { value } => {
            config.id_access_guests = on_off(value)?;
            if config.id_access_guests {
                "Anyone who has this computer's ID and password may connect now.".into()
            } else {
                "Only Lunadesk accounts allowed here may connect now.".into()
            }
        }
        IdCommand::Block { id: who } => {
            let who = id::parse(who).ok_or("an ID is 12 digits")?;
            config.id_access_known.retain(|k| *k != who);
            if !config.id_access_blocked.contains(&who) {
                if config.id_access_blocked.len() >= BLOCKED_MOST {
                    config.id_access_blocked.remove(0);
                }
                config.id_access_blocked.push(who.clone());
            }
            format!("ID {} is blocked.", id::display(&who))
        }
        IdCommand::Unblock { id: who } => {
            if who.trim() == "all" {
                config.id_access_blocked.clear();
                "No ID is blocked now.".into()
            } else {
                let who = id::parse(who).ok_or("an ID is 12 digits")?;
                config.id_access_blocked.retain(|b| *b != who);
                format!("ID {} is not blocked.", id::display(&who))
            }
        }
        IdCommand::Clipboard { value } => {
            config.id_access_clipboard = on_off(value)?;
            format!("Clipboard in ID sessions: {} (from the next ID session).", if config.id_access_clipboard { "on" } else { "off" })
        }
        IdCommand::Files { value } => {
            config.id_access_files = on_off(value)?;
            match (config.id_access_files, config.allow_file_transfer) {
                (true, false) => "Files in ID sessions: on, but file transfer is off on this computer (`lunaris-agent set file-transfer on`).".into(),
                (true, true) => "Files in ID sessions: on.".into(),
                (false, _) => "Files in ID sessions: off.".into(),
            }
        }
        IdCommand::AskNew { value } => {
            config.id_access_ask_new = on_off(value)?;
            format!("Ask here about someone who connects for the first time: {} (from the next ID session).", if config.id_access_ask_new { "on" } else { "off" })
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

/// The password as it is read out: a generated one in groups of four, a
/// chosen one as it is.
fn shown_password(config: &AgentConfig) -> String {
    if config.id_access_password_chosen {
        config.id_access_password.clone()
    } else {
        password::display(&config.id_access_password)
    }
}

/// The ID access state for the tray's window (approval channel), from the
/// config file at `path`; the password only when `password`. None when the
/// file cannot be read.
pub(crate) fn helper_state(path: &str, password: bool) -> Option<approval_channel::IdState> {
    let config = load(path)?;
    Some(approval_channel::IdState {
        enabled: config.by_id(),
        id: computer_id(&config).unwrap_or_default(),
        password_set: !config.id_access_password.is_empty(),
        password: (password && !config.id_access_password.is_empty()).then(|| shown_password(&config)),
        chosen: config.id_access_password_chosen,
        accounts: config.id_access_accounts.clone(),
        any_account: config.id_access_any_account,
        guests: config.id_access_guests,
        online: config.by_id() && ONLINE.load(Ordering::SeqCst),
        blocked: config.id_access_blocked.clone(),
        clipboard: config.id_access_clipboard,
        files: Some(config.id_access_files),
        ask_new: Some(config.id_access_ask_new),
        all_off: config.remote_control_off,
    })
}

/// One line for `lunaris-agent status`.
pub(crate) fn status_line(config: &AgentConfig) -> String {
    if config.id_access_enabled && config.remote_control_off {
        return "off while remote control is off (`lunaris-agent set remote-control on`)".into();
    }
    if !config.id_access_enabled {
        return "off (`lunaris-agent id on`)".into();
    }
    let who = if config.id_access_guests {
        "anyone who has the password".to_string()
    } else if config.id_access_any_account {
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
            println!("Password:   {}", shown_password(&config));
        } else {
            println!("Password:   set, {} (--show-password shows it)", if config.id_access_password_chosen { "chosen" } else { "generated" });
        }
        if config.id_access_guests {
            println!("Who:        anyone who has the ID and the password");
        } else if config.id_access_any_account {
            println!("Who:        any signed-in Lunadesk account that knows the password");
        } else if config.id_access_accounts.is_empty() {
            println!("Who:        nobody yet (`lunaris-agent id claim`)");
        } else {
            println!("Who:        {}", config.id_access_accounts.join(", "));
        }
        if !config.id_access_blocked.is_empty() {
            println!("Blocked:    {}", config.id_access_blocked.iter().map(|b| id::display(b)).collect::<Vec<_>>().join(", "));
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
    if matches!(action, IdCommand::On { start: true, .. }) {
        start_agent(config_path)?;
    }
    Ok(())
}

/// Starts the agent of `config_path` now and with the system from then on,
/// when it does not run: a computer that never joined a server has nothing
/// that did it before.
fn start_agent(config_path: &str) -> Res<()> {
    if matches!(crate::status::read(config_path), crate::status::Seen::Running(_)) {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    println!("{}", crate::autostart::enable_user_start(config_path)?);
    #[cfg(target_os = "macos")]
    crate::pairing::enable_macos_login_start();
    #[cfg(target_os = "windows")]
    crate::win_service::install_service(config_path)?;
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
        match from_viewer(request(None, None, None), "id-1", &stun, "who", true) {
            Some(SignalingMessage::IncomingSession { client_id, microphone, ice_servers, requester, .. }) => {
                assert_eq!(client_id, "id-1");
                assert_eq!(microphone, None, "never the microphone");
                assert_eq!(ice_servers.unwrap()[0].urls, vec!["stun:stun.l.google.com:19302".to_string()], "no relay");
                assert_eq!(requester.as_deref(), Some("who"));
            }
            other => panic!("{other:?}"),
        }
        assert!(from_viewer(request(Some(3), None, None), "id-1", &stun, "w", true).is_none(), "no apps");
        assert!(from_viewer(request(None, Some("vnc1"), None), "id-1", &stun, "w", true).is_none(), "no sources");
        assert!(from_viewer(request(None, None, Some("window:42")), "id-1", &stun, "w", true).is_none(), "no windows");
        assert!(from_viewer(request(Some(0), Some(""), Some("1")), "id-1", &stun, "w", true).is_some());
    }

    #[test]
    fn files_apps_and_stopping_others_are_dropped() {
        use SignalingMessage::*;
        for sig in [
            RequestFileSession { host_id: "x".into(), source_id: Some("nas".into()) },
            RequestProbe { host_id: "x".into() },
            GetAppList { target_id: "x".into() },
            StopActiveStream { target_id: "x".into() },
            ChatMessage { host_id: "x".into(), id: "1".into(), text: "hi".into(), file: None, from: None, from_host: false, sender: None, sent_at: None },
        ] {
            assert!(from_viewer(sig, "id-1", &[], "w", true).is_none());
        }
        let sdp = Sdp {
            target_id: "x".into(),
            sdp: RtcSessionDescription { ty: RtcSdpType::Answer, sdp: "v=0".into() },
            ice_servers: None,
            webtransport_port: Some(1),
            webtransport_cert_hash: Some("h".into()),
            webtransport_token: Some("t".into()),
        };
        match from_viewer(sdp, "id-1", &[], "w", true) {
            Some(Sdp { target_id, webtransport_port: None, webtransport_cert_hash: None, .. }) => assert_eq!(target_id, "id-1"),
            other => panic!("{other:?}"),
        }
        let ice = IceCandidate { target_id: "x".into(), candidate: RtcIceCandidate { candidate: "c".into(), sdp_mid: None, sdp_mline_index: None, username_fragment: None } };
        assert!(matches!(from_viewer(ice, "id-1", &[], "w", true), Some(IceCandidate { target_id, .. }) if target_id == "id-1"));
    }

    #[test]
    fn files_go_beside_the_stream_under_an_id_of_their_own() {
        use SignalingMessage::*;
        let ask = || RequestFileSession { host_id: "x".into(), source_id: None };
        assert!(from_viewer(ask(), "id-1", &[], "w", false).is_none(), "turned off here");
        match from_viewer(ask(), "id-1", &[], "w", true) {
            Some(IncomingFileSession { client_id, source_id: None, requester, .. }) => assert_eq!((client_id.as_str(), requester.as_deref()), ("id-1-files", Some("w"))),
            other => panic!("{other:?}"),
        }
        let end = |target: &str| EndSession { target_id: target.into() };
        assert!(matches!(from_viewer(end("files"), "id-1", &[], "w", true), Some(EndSession { target_id }) if target_id == "id-1-files"));
        assert!(matches!(from_viewer(end("anything"), "id-1", &[], "w", true), Some(EndSession { target_id }) if target_id == "id-1"));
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
            assert!(g.may_try("aaaaaaaaaaaaaaaa", ip("10.0.0.1"), false, t0), "try {i}");
            g.fail("aaaaaaaaaaaaaaaa", ip(&format!("10.0.0.{}", i + 1)), true, t0);
        }
        assert!(!g.may_try("aaaaaaaaaaaaaaaa", ip("10.9.9.9"), false, t0));
        assert!(g.may_try("bbbbbbbbbbbbbbbb", ip("10.9.9.9"), false, t0), "others go on");
        let t1 = t0 + LOCK_FIRST + Duration::from_secs(1);
        assert!(g.may_try("aaaaaaaaaaaaaaaa", ip("10.9.9.9"), false, t1));
        for _ in 0..3 {
            g.fail("aaaaaaaaaaaaaaaa", ip("10.9.9.8"), true, t1);
        }
        assert!(!g.may_try("aaaaaaaaaaaaaaaa", ip("10.9.9.7"), false, t1 + LOCK_FIRST + Duration::from_secs(1)), "doubled");
    }

    #[test]
    fn an_address_is_locked_after_five_and_ipv6_counts_by_its_64() {
        let mut g = Guard::default();
        let t0 = Instant::now();
        for i in 0..5 {
            g.fail(&format!("acct{i:012}"), ip(&format!("2001:db8::{}", i + 1)), true, t0);
        }
        assert!(!g.may_try("zzzzzzzzzzzzzzzz", ip("2001:db8::ffff"), false, t0));
        assert!(g.may_try("zzzzzzzzzzzzzzzz", ip("2001:db9::1"), false, t0));
    }

    #[test]
    fn a_right_password_takes_its_failure_back() {
        let mut g = Guard::default();
        let t0 = Instant::now();
        for _ in 0..10 {
            g.fail("aaaaaaaaaaaaaaaa", ip("10.0.0.1"), true, t0);
            g.refund("aaaaaaaaaaaaaaaa", ip("10.0.0.1"), true);
        }
        assert!(g.may_try("aaaaaaaaaaaaaaaa", ip("10.0.0.1"), false, t0));
        assert!(!g.paused(t0));
    }

    #[test]
    fn many_failures_pause_a_chosen_password_for_those_never_in() {
        let mut g = Guard::default();
        let t0 = Instant::now();
        for i in 0..HOUR_FAILS {
            g.fail(&format!("a{i:015}"), ip(&format!("10.1.{i}.1")), true, t0);
        }
        assert!(!g.may_try("bbbbbbbbbbbbbbbb", ip("10.2.0.1"), false, t0));
        assert!(g.may_try("bbbbbbbbbbbbbbbb", ip("10.2.0.1"), true, t0), "someone who was in before still may");
        let later = t0 + PAUSE + Duration::from_secs(1);
        assert!(!g.paused(later));
        for i in HOUR_FAILS..DAY_FAILS {
            g.fail(&format!("a{i:015}"), ip(&format!("10.3.{i}.1")), true, later);
        }
        assert!(g.paused(later + PAUSE * 2), "for a day now");
        assert!(!g.paused(later + DAY + Duration::from_secs(1)));
    }

    #[test]
    fn strangers_cannot_pause_a_computer_with_a_generated_password() {
        let mut g = Guard::default();
        let t0 = Instant::now();
        for i in 0..DAY_FAILS * 2 {
            g.fail(&format!("{i:012}"), ip(&format!("10.{}.{}.1", i / 200, i % 200)), false, t0);
        }
        assert!(g.may_try("999999999999", ip("172.16.0.1"), false, t0));
        assert!(!g.paused(t0));
    }

    #[test]
    fn who_may_ask() {
        let call = |account: Option<&str>, viewer: Option<&str>| Caller { account: account.map(Into::into), viewer: viewer.map(Into::into) };
        let (guest, signed_in) = (call(None, Some("123456789012")), call(Some("abcdefghijklmnop"), None));
        let mut c = crate::pairing::new_config();
        assert!(!allowed(&c, &guest) && !allowed(&c, &signed_in), "nobody by default");
        c.id_access_any_account = true;
        assert!(allowed(&c, &signed_in));
        assert!(!allowed(&c, &guest), "any account is not anyone");
        apply(&mut c, &IdCommand::On { guests: true, start: false }, |_| unreachable!()).unwrap();
        assert!(allowed(&c, &guest));
        apply(&mut c, &IdCommand::Block { id: "123 456 789 012".into() }, |_| unreachable!()).unwrap();
        assert!(!allowed(&c, &guest));
        assert!(!allowed(&c, &call(Some("abcdefghijklmnop"), Some("123456789012"))), "blocked, signed in or not");
        apply(&mut c, &IdCommand::Unblock { id: "123456789012".into() }, |_| unreachable!()).unwrap();
        assert!(allowed(&c, &guest));
        // Turned off and on again without the word: as it was set.
        apply(&mut c, &IdCommand::Guests { value: "off".into() }, |_| unreachable!()).unwrap();
        apply(&mut c, &IdCommand::On { guests: false, start: false }, |_| unreachable!()).unwrap();
        assert!(!allowed(&c, &guest));
        assert_eq!(Caller::read(&json!({"account": "nonsense", "viewer": "12"})), None);
    }

    #[test]
    fn one_session_and_a_few_password_checks_at_once() {
        let room = Arc::new(Room::default());
        let a = Checking::take(&room).unwrap();
        let b = Checking::take(&room).unwrap();
        let c = Checking::take(&room).unwrap();
        assert!(Checking::take(&room).is_none());
        drop(c);
        let open = a.open().unwrap();
        assert!(b.open().is_none(), "one session");
        assert!(Checking::take(&room).is_none(), "none is checked during a session");
        drop((a, b, open));
        assert!(Checking::take(&room).is_some());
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
    fn a_session_reads_the_clipboard_setting_from_the_file_as_it_is_now() {
        let dir = std::env::temp_dir().join(format!("lunaris-id-clipboard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent_config.json").to_string_lossy().into_owned();
        assert!(!clipboard_in(&path), "no file: no clipboard");
        cli(&path, &IdCommand::On { guests: false, start: false }).unwrap();
        assert!(clipboard_in(&path), "on by default");
        // What the CLI changes in the file holds for the next session of the
        // agent already running.
        cli(&path, &IdCommand::Clipboard { value: "off".into() }).unwrap();
        assert!(!clipboard_in(&path));
        cli(&path, &IdCommand::Clipboard { value: "on".into() }).unwrap();
        assert!(clipboard_in(&path));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_tray_reads_the_state_and_sets_a_password_from_a_file() {
        let dir = std::env::temp_dir().join(format!("lunaris-id-tray-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent_config.json").to_string_lossy().into_owned();
        assert_eq!(helper_state(&path, true), None);
        cli(&path, &IdCommand::On { guests: false, start: false }).unwrap();
        let state = helper_state(&path, false).unwrap();
        assert!(state.enabled && state.password_set && !state.chosen && state.clipboard);
        assert_eq!(state.ask_new, Some(true), "a first visit is asked about unless turned off");
        cli(&path, &IdCommand::AskNew { value: "off".into() }).unwrap();
        assert_eq!(helper_state(&path, false).unwrap().ask_new, Some(false));
        assert_eq!((state.id.len(), state.password.as_deref()), (12, None), "no password unless asked");
        let config = crate::pairing::load_config(&path).unwrap();
        assert_eq!(helper_state(&path, true).unwrap().password, Some(password::display(&config.id_access_password)));
        // The tray on Windows hands the chosen password over in a file.
        let file = dir.join("p.txt");
        std::fs::write(&file, "violet quartz lamp ninety\r\nignored\n").unwrap();
        cli(&path, &IdCommand::Password { value: format!("@{}", file.display()) }).unwrap();
        let state = helper_state(&path, true).unwrap();
        assert!(state.chosen);
        assert_eq!(state.password.as_deref(), Some("violetquartzlampninety"), "a chosen one is not grouped");
        assert_eq!(crate::pairing::load_config(&path).unwrap().id_access_password, password::normalize("violet quartz lamp ninety").to_string());
        std::fs::write(&file, "short\n").unwrap();
        assert!(cli(&path, &IdCommand::Password { value: format!("@{}", file.display()) }).is_err(), "weak in a file is refused too");
        assert!(cli(&path, &IdCommand::Password { value: "hunter2hunter2".into() }).is_err(), "never on the command line");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_server_is_told_the_id_with_a_proof_for_this_computer() {
        let mut config = crate::pairing::new_config();
        config.client_unique_id = "H-1".into();
        assert_eq!(proof_for_the_server(&config), None, "no ID yet");
        apply(&mut config, &IdCommand::On { guests: false, start: false }, |_| unreachable!()).unwrap();
        let (own, proof) = proof_for_the_server(&config).unwrap();
        assert_eq!(Some(&own), computer_id(&config).as_ref());
        let (key, sig) = proof.split_once('.').unwrap();
        let (key, sig) = (hex::decode::<32>(key).unwrap(), hex::decode::<64>(sig).unwrap());
        assert_eq!(id::verify_host(&own, &key, "H-1", &sig), Ok(()));
        assert!(id::verify_host(&own, &key, "H-2", &sig).is_err());
    }

    #[test]
    fn the_cli_turns_on_with_a_generated_password_and_nobody_allowed() {
        let mut config = crate::pairing::new_config();
        let out = apply(&mut config, &IdCommand::On { guests: false, start: false }, |_| unreachable!()).unwrap();
        assert!(config.id_access_enabled);
        assert_eq!(computer_id(&config).unwrap().len(), 12);
        assert_eq!(config.id_access_password.len(), 12);
        assert!(config.id_access_accounts.is_empty() && !config.id_access_any_account);
        assert!(config.id_access_clipboard);
        assert!(out.contains("Nobody may connect yet"));
        let first_id = computer_id(&config);
        apply(&mut config, &IdCommand::On { guests: false, start: false }, |_| unreachable!()).unwrap();
        assert_eq!(computer_id(&config), first_id, "the ID stays");
        assert!(apply(&mut config, &IdCommand::Allow { code: "not-a-code".into() }, |_| unreachable!()).is_err());
        apply(&mut config, &IdCommand::Allow { code: "ABCDEFGHIJKLMNOP".into() }, |_| unreachable!()).unwrap();
        let account = |a: &str| Caller { account: Some(a.into()), viewer: None };
        assert!(allowed(&config, &account("abcdefghijklmnop")));
        assert!(!allowed(&config, &account("bbcdefghijklmnop")));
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

/// The agent's side of ID access end to end, against a hub played by the
/// test (`/v1/id/agent` and `/v1/id/answer`), which is also the viewer: the
/// lockouts, what passes the filter, a changed record, the owner link and
/// turning off, through the code that runs, with a config file of its own.
#[cfg(test)]
// tungstenite's handshake callback returns its whole response as the error.
#[allow(clippy::result_large_err)]
mod through_a_hub {
    use super::*;
    use id_handshake::handshake::Viewer;
    use tokio::net::{TcpListener, TcpStream};
    use tokio_tungstenite::WebSocketStream;

    type Ws = WebSocketStream<TcpStream>;
    const ALLOWED: &str = "aaaaaaaaaaaaaaaa";
    const STRANGER: &str = "bbbbbbbbbbbbbbbb";
    const GUESSER: &str = "cccccccccccccccc";
    const OWNER: &str = "dddddddddddddddd";
    const QUIET: Duration = Duration::from_millis(1500);

    /// Accepts the agent's sockets, each with the path it asked for.
    async fn fake_hub() -> (String, mpsc::UnboundedReceiver<(String, Ws)>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("ws://{}", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let tx = tx.clone();
                tokio::spawn(async move {
                    let path = Arc::new(Mutex::new(String::new()));
                    let seen = path.clone();
                    let callback = move |req: &tokio_tungstenite::tungstenite::handshake::server::Request,
                                         res: tokio_tungstenite::tungstenite::handshake::server::Response| {
                        *seen.lock().unwrap() = req.uri().path().to_string();
                        Ok(res)
                    };
                    if let Ok(ws) = tokio_tungstenite::accept_hdr_async(stream, callback).await {
                        let p = path.lock().unwrap().clone();
                        let _ = tx.send((p, ws));
                    }
                });
            }
        });
        (base, rx)
    }

    async fn next_socket(rx: &mut mpsc::UnboundedReceiver<(String, Ws)>, path: &str, wait: Duration) -> Option<Ws> {
        let (p, ws) = tokio::time::timeout(wait, rx.recv()).await.ok()??;
        assert_eq!(p, path);
        Some(ws)
    }

    async fn text(ws: &mut Ws) -> Value {
        loop {
            match tokio::time::timeout(Duration::from_secs(20), ws.next()).await.expect("an answer in time") {
                Some(Ok(WsMessage::Text(t))) => return serde_json::from_str(&t).unwrap(),
                Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
                other => panic!("expected text, got {other:?}"),
            }
        }
    }

    /// The next binary frame, or None when the socket closed.
    async fn binary(ws: &mut Ws) -> Option<Vec<u8>> {
        loop {
            match tokio::time::timeout(Duration::from_secs(20), ws.next()).await.expect("a frame in time") {
                Some(Ok(WsMessage::Binary(b))) => return Some(b.to_vec()),
                Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
                _ => return None,
            }
        }
    }

    async fn send_text(ws: &mut Ws, v: Value) {
        ws.send(WsMessage::Text(v.to_string().into())).await.unwrap();
    }

    async fn send_bin(ws: &mut Ws, b: Vec<u8>) {
        ws.send(WsMessage::Binary(b.into())).await.unwrap();
    }

    fn incoming(account: &str, ip: &str) -> ([u8; 16], Value) {
        let session: [u8; 16] = random();
        (session, json!({"t": "incoming", "session": hex::encode(&session), "account": account, "ip": ip}))
    }

    struct Viewing {
        answer: Ws,
        channel: Option<Channel>,
        refused: Option<String>,
    }

    /// The hub offers a viewer; the agent answers (or None in QUIET); the
    /// test, as the viewer, tries `password`.
    async fn offer(
        agent: &mut Ws,
        sockets: &mut mpsc::UnboundedReceiver<(String, Ws)>,
        id: &str,
        account: &str,
        ip: &str,
        password: &str,
    ) -> Option<Viewing> {
        let (session, msg) = incoming(account, ip);
        send_text(agent, msg).await;
        let mut answer = next_socket(sockets, "/v1/id/answer", QUIET).await?;
        let hello = text(&mut answer).await;
        assert_eq!(field(&hello, "t"), "answer");
        assert_eq!(field(&hello, "session"), hex::encode(&session));
        send_text(&mut answer, json!({"t": "ready", "session": hex::encode(&session), "ice": ["stun:stun.example.org:3478", "turn:relay.example.org:3478"]})).await;

        let mut rng = SeededRng::new(&random::<32>());
        let (mut viewer, hello) = Viewer::start(id, password, session, rng.bytes()).unwrap();
        send_bin(&mut answer, hello.to_json().into_bytes()).await;
        let challenge = Hs::from_json(&binary(&mut answer).await.unwrap()).unwrap();
        let pake = viewer.on_challenge(&challenge, &mut rng).unwrap();
        send_bin(&mut answer, pake.to_json().into_bytes()).await;
        let reply = Hs::from_json(&binary(&mut answer).await.unwrap()).unwrap();
        let (confirm, channel) = match viewer.on_pake_reply(&reply) {
            Ok(done) => done,
            Err(_) => {
                send_bin(&mut answer, Hs::Abort.to_json().into_bytes()).await;
                let verdict = Hs::from_json(&binary(&mut answer).await.unwrap()).unwrap();
                let Hs::Refused { code } = verdict else { panic!("{verdict:?}") };
                return Some(Viewing { answer, channel: None, refused: Some(code) });
            }
        };
        send_bin(&mut answer, confirm.to_json().into_bytes()).await;
        let verdict = Hs::from_json(&binary(&mut answer).await.unwrap()).unwrap();
        assert!(matches!(verdict, Hs::Ok), "{verdict:?}");
        Some(Viewing { answer, channel: Some(channel), refused: None })
    }

    async fn next_inbound(rx: &mut mpsc::UnboundedReceiver<SignalingMessage>) -> SignalingMessage {
        tokio::time::timeout(Duration::from_secs(10), rx.recv()).await.expect("a message for the session logic").unwrap()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_agent_through_a_hub() {
        let dir = std::env::temp_dir().join(format!("lunaris-id-access-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path: &'static str = Box::leak(dir.join("agent_config.json").to_string_lossy().into_owned().into_boxed_str());

        let (base, mut sockets) = fake_hub().await;
        let mut config = crate::pairing::new_config();
        apply(&mut config, &IdCommand::On { guests: false, start: false }, |_| unreachable!()).unwrap();
        apply(&mut config, &IdCommand::Hub { url: base.clone() }, |_| unreachable!()).unwrap();
        apply(&mut config, &IdCommand::Allow { code: ALLOWED.into() }, |_| unreachable!()).unwrap();
        apply(&mut config, &IdCommand::Allow { code: GUESSER.into() }, |_| unreachable!()).unwrap();
        let link = apply(&mut config, &IdCommand::Claim, |_| unreachable!()).unwrap();
        let claim_code = link.split('#').nth(1).unwrap().lines().next().unwrap().split('.').nth(1).unwrap().to_string();
        crate::pairing::save_config(&config, path).unwrap();
        let id = computer_id(&config).unwrap();
        let password = config.id_access_password.clone();

        let hub = Hub::new("test-agent".into());
        let (inbound_tx, mut inbound) = mpsc::unbounded_channel();
        let running = tokio::spawn(run_with(path, hub.clone(), inbound_tx));

        // Registration: the key signs the hub's nonce and gives the ID.
        let mut agent = next_socket(&mut sockets, "/v1/id/agent", Duration::from_secs(10)).await.unwrap();
        let nonce: [u8; 32] = random();
        send_text(&mut agent, json!({"t": "challenge", "nonce": hex::encode(&nonce)})).await;
        let register = text(&mut agent).await;
        assert_eq!(field(&register, "id"), id);
        let key = hex::decode::<32>(field(&register, "key")).unwrap();
        let sig = hex::decode::<64>(field(&register, "sig")).unwrap();
        id::verify_register(&id, &key, &nonce, &sig).expect("a valid registration");
        send_text(&mut agent, json!({"t": "registered"})).await;

        // An account not on the list: no answer at all.
        assert!(offer(&mut agent, &mut sockets, &id, STRANGER, "192.0.2.1", &password).await.is_none());

        // The right password: a session; only what ID access allows passes.
        let mut v = offer(&mut agent, &mut sockets, &id, ALLOWED, "192.0.2.2", &password).await.unwrap();
        let mut ch = v.channel.take().unwrap();
        let mut say = |v: Value| ch.sealer.seal(json!({"event": "Signaling", "data": v}).to_string().as_bytes()).unwrap();
        let files = say(json!({"type": "RequestFileSession", "payload": {"host_id": "x"}}));
        let apps = say(json!({"type": "GetAppList", "payload": {"target_id": "x"}}));
        let caps = say(json!({"type": "GetCapabilities", "payload": {"target_id": "x"}}));
        let app = say(json!({"type": "RequestSession", "payload": {"host_id": "x", "app_id": 3}}));
        let screen = say(json!({"type": "RequestSession", "payload": {"host_id": "x", "microphone": true}}));
        for record in [files, apps, caps, app, screen] {
            send_bin(&mut v.answer, record).await;
        }
        // This computer's own files, as a session beside the stream.
        let files_id = match next_inbound(&mut inbound).await {
            SignalingMessage::IncomingFileSession { client_id, source_id: None, .. } => client_id,
            other => panic!("{other:?}"),
        };
        let conn_id = match next_inbound(&mut inbound).await {
            SignalingMessage::GetCapabilities { target_id } => target_id,
            other => panic!("the app requests must not pass: {other:?}"),
        };
        assert!(is_id_client(&conn_id), "{conn_id}");
        assert_eq!(files_id, files_client(&conn_id));
        match next_inbound(&mut inbound).await {
            SignalingMessage::IncomingSession { client_id, app_id, microphone, ice_servers, requester, .. } => {
                assert_eq!(client_id, conn_id);
                assert_eq!(app_id, None, "the app session must not pass");
                assert_eq!(microphone, None, "no microphone for an ID viewer");
                let urls: Vec<String> = ice_servers.unwrap().into_iter().flat_map(|s| s.urls).collect();
                assert_eq!(urls, vec!["stun:stun.example.org:3478".to_string()], "STUN only, no relay");
                assert!(requester.unwrap().contains("Lunadesk ID: account aaaa"));
            }
            other => panic!("{other:?}"),
        }
        // The agent's answers reach the viewer sealed: first what the
        // session may do, the file session's under a name of their own.
        let record = binary(&mut v.answer).await.unwrap();
        let said = String::from_utf8(ch.opener.open(&record).unwrap()).unwrap();
        assert!(said.contains(r#""type":"SessionFeatures""#) && said.contains(r#""files":true"#) && said.contains(r#""chat":true"#), "{said}");
        hub.route(common::AgentMessage::Signaling(SignalingMessage::EndSession { target_id: files_id.clone() }));
        let record = binary(&mut v.answer).await.unwrap();
        let said = String::from_utf8(ch.opener.open(&record).unwrap()).unwrap();
        assert!(said.contains(r#""target_id":"files""#), "the stream goes on: {said}");
        hub.route(common::AgentMessage::Signaling(SignalingMessage::Error { message: "hello viewer".into() }));
        let record = binary(&mut v.answer).await.unwrap();
        let plain = ch.opener.open(&record).unwrap();
        assert!(String::from_utf8(plain).unwrap().contains("hello viewer"));
        // A record changed on the way (a hub editing the SDP): the session ends.
        let mut changed = ch.sealer.seal(br#"{"event":"Signaling","data":{"type":"GetCapabilities","payload":{"target_id":"x"}}}"#).unwrap();
        changed[20] ^= 1;
        send_bin(&mut v.answer, changed).await;
        let record = binary(&mut v.answer).await.expect("told that it ends");
        let said = String::from_utf8(ch.opener.open(&record).unwrap()).unwrap();
        assert!(said.contains(r#""type":"EndSession""#), "{said}");
        assert!(binary(&mut v.answer).await.is_none(), "closed after a changed record");
        match next_inbound(&mut inbound).await {
            SignalingMessage::EndSession { target_id } => assert_eq!(target_id, files_id),
            other => panic!("{other:?}"),
        }
        match next_inbound(&mut inbound).await {
            SignalingMessage::EndSession { target_id } => assert_eq!(target_id, conn_id),
            other => panic!("{other:?}"),
        }
        assert!(idle_for(&conn_id).is_zero(), "nothing kept of the ended session");

        // Wrong passwords: three, then the account is not answered, not even
        // with the right one.
        for i in 0..ACCOUNT_FAILS {
            let v = offer(&mut agent, &mut sockets, &id, GUESSER, "198.51.100.7", &format!("wrong-{i}")).await.expect("answered while not locked");
            assert_eq!(v.refused.as_deref(), Some(refusal::PASSWORD));
            drop(v);
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        assert!(offer(&mut agent, &mut sockets, &id, GUESSER, "198.51.100.8", &password).await.is_none(), "locked");
        // Another account from a fresh address still gets in.
        let mut v = offer(&mut agent, &mut sockets, &id, ALLOWED, "203.0.113.9", &password).await.unwrap();
        let mut ch = v.channel.take().unwrap();
        let ask = ch.sealer.seal(br#"{"event":"Signaling","data":{"type":"GetCapabilities","payload":{"target_id":"x"}}}"#).unwrap();
        send_bin(&mut v.answer, ask).await;
        let conn_id = match next_inbound(&mut inbound).await {
            SignalingMessage::GetCapabilities { target_id } => target_id,
            other => panic!("{other:?}"),
        };
        // The computer ends the stream (the person here pressed Disconnect):
        // the viewer is told, and the ID session ends with it.
        hub.route(common::AgentMessage::Signaling(SignalingMessage::EndSession { target_id: conn_id.clone() }));
        let record = binary(&mut v.answer).await.expect("what the session may do");
        assert!(String::from_utf8(ch.opener.open(&record).unwrap()).unwrap().contains("SessionFeatures"));
        let record = binary(&mut v.answer).await.expect("the end is told");
        assert!(String::from_utf8(ch.opener.open(&record).unwrap()).unwrap().contains("EndSession"));
        // (Once more as the session closes: the viewer is at the first already.)
        while binary(&mut v.answer).await.is_some() {}
        match next_inbound(&mut inbound).await {
            SignalingMessage::EndSession { target_id } => assert_eq!(target_id, conn_id),
            other => panic!("{other:?}"),
        }
        drop(v);
        tokio::time::sleep(Duration::from_millis(200)).await;

        // The owner link: once.
        send_text(&mut agent, json!({"t": "claim", "account": OWNER, "code": claim_code})).await;
        let claimed = text(&mut agent).await;
        assert_eq!((field(&claimed, "t"), claimed["ok"].as_bool()), ("claimed", Some(true)));
        assert!(crate::pairing::load_config(path).unwrap().id_access_accounts.contains(&OWNER.to_string()));
        send_text(&mut agent, json!({"t": "claim", "account": "eeeeeeeeeeeeeeee", "code": claim_code})).await;
        assert_eq!(text(&mut agent).await["ok"].as_bool(), Some(false));
        assert!(!crate::pairing::load_config(path).unwrap().id_access_accounts.contains(&"eeeeeeeeeeeeeeee".to_string()));

        // Turned off in the file: the agent leaves the hub at the next message.
        let now = crate::pairing::load_config(path).unwrap();
        crate::pairing::update_config_file(path, &now, |c| c.id_access_enabled = false).unwrap();
        let (_, msg) = incoming(ALLOWED, "192.0.2.2");
        send_text(&mut agent, msg).await;
        let left = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match agent.next().await {
                    None | Some(Err(_)) | Some(Ok(WsMessage::Close(_))) => break,
                    Some(Ok(_)) => {}
                }
            }
        });
        left.await.expect("left the hub");
        assert!(next_socket(&mut sockets, "/v1/id/answer", QUIET).await.is_none());
        // ... and comes back, without a restart, once it is on again.
        let now = crate::pairing::load_config(path).unwrap();
        crate::pairing::update_config_file(path, &now, |c| c.id_access_enabled = true).unwrap();
        assert!(next_socket(&mut sockets, "/v1/id/agent", OFF_LOOK * 3).await.is_some(), "registers again");
        assert!(!running.is_finished());
        running.abort();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Copies frames between the viewer's socket and the agent's, as the hub
    /// does after `ready`.
    async fn splice(a: Ws, b: Ws) {
        let ((mut at, mut ar), (mut bt, mut br)) = (a.split(), b.split());
        loop {
            tokio::select! {
                f = ar.next() => match f { Some(Ok(m @ WsMessage::Binary(_))) => { let _ = bt.send(m).await; } _ => break },
                f = br.next() => match f { Some(Ok(m @ WsMessage::Binary(_))) => { let _ = at.send(m).await; } _ => break },
            }
        }
        let _ = (at.close().await, bt.close().await);
    }

    /// The app (id_viewer.rs) and the agent, with no account anywhere.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_app_reaches_the_agent_without_an_account() {
        use crate::id_viewer::{connect, Me};
        let dir = std::env::temp_dir().join(format!("lunaris-id-guest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path: &'static str = Box::leak(dir.join("agent_config.json").to_string_lossy().into_owned().into_boxed_str());
        let (base, mut sockets) = fake_hub().await;
        let mut config = crate::pairing::new_config();
        apply(&mut config, &IdCommand::On { guests: true, start: false }, |_| unreachable!()).unwrap();
        apply(&mut config, &IdCommand::Hub { url: base.clone() }, |_| unreachable!()).unwrap();
        crate::pairing::save_config(&config, path).unwrap();
        let (id, password) = (computer_id(&config).unwrap(), config.id_access_password.clone());
        let key = signing_key(&config).unwrap().public;
        let hub = Hub::new("test-agent".into());
        let (inbound_tx, mut inbound) = mpsc::unbounded_channel();
        let running = tokio::spawn(run_with(path, hub.clone(), inbound_tx));
        let mut agent = next_socket(&mut sockets, "/v1/id/agent", Duration::from_secs(10)).await.unwrap();
        send_text(&mut agent, json!({"t": "challenge", "nonce": hex::encode(&random::<32>())})).await;
        let register = text(&mut agent).await;
        assert_eq!((register["v"].as_u64(), register["guests"].as_bool()), (Some(2), Some(true)));
        send_text(&mut agent, json!({"t": "registered", "v": 2})).await;

        // One try of the app; `lie` is the viewer ID the hub tells the agent.
        let me = || Me { secret: [9; 32], name: "PC\u{202e} of Huy".into() };
        let my_id = id::id_of(&id::public_key(&id::signing_key(&[9; 32])));
        let mut connect_once = async |password: String, known: Option<[u8; 32]>, lie: Option<&str>, answered: bool| {
            let (b, i) = (base.clone(), id.clone());
            let app = tokio::spawn(async move { connect(&b, &i, &password, &me(), known).await });
            let mut viewer = next_socket(&mut sockets, "/v1/id/connect", QUIET).await.unwrap();
            assert_eq!(field(&text(&mut viewer).await, "t"), "hello");
            let nonce: [u8; 32] = random();
            send_text(&mut viewer, json!({"t": "challenge", "nonce": hex::encode(&nonce)})).await;
            let asked = text(&mut viewer).await;
            let viewer_key = hex::decode::<32>(field(&asked, "key")).unwrap();
            id::verify_connect(&viewer_key, &nonce, &id, &hex::decode::<64>(field(&asked, "sig")).unwrap()).unwrap();
            assert_eq!(id::id_of(&viewer_key), my_id);
            let session: [u8; 16] = random();
            send_text(&mut agent, json!({"t": "incoming", "session": hex::encode(&session), "viewer": lie.unwrap_or(&my_id), "ip": "192.0.2.77"})).await;
            if !answered {
                let said = text(&mut agent).await;
                assert_eq!((field(&said, "t"), field(&said, "session")), ("busy", hex::encode(&session).as_str()));
                send_text(&mut viewer, json!({"t": "error", "code": "busy"})).await;
                return app.await.unwrap();
            }
            let mut answer = next_socket(&mut sockets, "/v1/id/answer", QUIET).await.expect("the agent answers");
            text(&mut answer).await;
            let ready = json!({"t": "ready", "session": hex::encode(&session), "ice": ["stun:stun.example.org:3478"]});
            send_text(&mut answer, ready.clone()).await;
            send_text(&mut viewer, ready).await;
            tokio::spawn(splice(viewer, answer));
            app.await.unwrap()
        };

        assert_eq!(connect_once("wrong".into(), None, None, true).await.err().unwrap().0, "password");
        assert_eq!(connect_once(password.clone(), Some([1; 32]), None, true).await.err().unwrap().0, "key_changed");
        // The hub names another viewer than the one whose key signs: no session.
        let link = connect_once(password.clone(), Some(key), Some("111111111111"), true).await.unwrap();
        let (_tx, mut rx) = { let (tx, rx) = link.halves(); (Box::pin(tx), Box::pin(rx)) };
        assert!(tokio::time::timeout(Duration::from_secs(10), rx.next()).await.unwrap().is_none(), "closed");
        assert!(inbound.try_recv().is_err());
        assert!(load(path).unwrap().id_access_known.is_empty());

        let link = connect_once(password.clone(), Some(key), None, true).await.unwrap();
        assert_eq!((link.agent_key, link.ice.clone()), (key, vec!["stun:stun.example.org:3478".to_string()]));
        let (mut tx, mut rx) = { let (tx, rx) = link.halves(); (Box::pin(tx), Box::pin(rx)) };
        tx.send(WsMessage::Text(json!({"event": "Signaling", "data": {"type": "RequestSession", "payload": {"host_id": "x"}}}).to_string().into())).await.unwrap();
        let conn_id = match next_inbound(&mut inbound).await {
            SignalingMessage::IncomingSession { client_id, requester, .. } => {
                assert_eq!(requester.unwrap(), format!("PC of Huy (ID {})", id::display(&my_id)));
                client_id
            }
            other => panic!("{other:?}"),
        };
        assert_eq!(load(path).unwrap().id_access_known, vec![my_id.clone()]);
        // During a session the agent says it is busy.
        assert_eq!(connect_once(password.clone(), None, None, false).await.err().unwrap().0, "busy");
        hub.route(common::AgentMessage::Signaling(SignalingMessage::Error { message: "hello app".into() }));
        let WsMessage::Text(said) = rx.next().await.unwrap().unwrap() else { panic!() };
        assert!(said.contains("SessionFeatures"));
        let WsMessage::Text(said) = rx.next().await.unwrap().unwrap() else { panic!() };
        assert!(said.contains("hello app"));
        // The app goes: the session ends at the computer.
        drop(tx);
        match next_inbound(&mut inbound).await {
            SignalingMessage::EndSession { target_id } => assert_eq!(target_id, conn_id),
            other => panic!("{other:?}"),
        }
        running.abort();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_id_session_sends_the_pointer_keys_and_text_only() {
        use crate::input::{InboundPacket as P, KeyAction, KeyFlags, KeyModifiers};
        assert!(input_allowed(&P::MouseMove { delta_x: 1, delta_y: 1, timestamp: 0 }));
        assert!(input_allowed(&P::Text { text: "a".into() }));
        assert!(input_allowed(&P::Key { action: KeyAction::Down, modifiers: KeyModifiers::empty(), key: 65, flags: KeyFlags::NONE }));
        assert!(!input_allowed(&P::GameMouse { on: true }), "the game mouse plugs in a USB mouse on Windows");
        assert!(!input_allowed(&P::ControllerDisconnected { id: 0 }));
        assert!(!input_allowed(&P::CloseWindow { id: None }));
        assert!(!input_allowed(&P::PointerWindow { id: "window:1".into() }));
    }
}

//! Computers reached by their Lunadesk ID, without a server or an account
//! (docs/id-app-plan.md): this app's own key, the computers used before,
//! and this computer's own ID and password for someone else to use.
//!
//! The home window shows it as `state()["id"]` (home_bridge.rs):
//!   { "welcome": bool,
//!     "here": { "agent": "asking|none|here", "busy": bool, "error": "",
//!               "enabled": bool, "online": bool, "id": "482 913 067 251",
//!               "password": "k7m4 …", "chosen": bool, "guests": bool,
//!               "accounts": number, "anyAccount": bool,
//!               "accountList": [""], "clipboard": bool,
//!               "files": bool|null (an agent without), "allOff": bool,
//!               "askNew": bool|null (an agent that always asks),
//!               "blocked": [ { "id": "", "shown": "" } ] },
//!     "recent": [ { "id": "730158492616", "shown": "730 158 492 616",
//!                   "name": "", "lastUsed": seconds, "remembered": bool } ],
//!     "askAgain": "<ID whose password was wrong>" | "" }
//!
//! Kept in `id_app.json` beside `client_config.json`, readable by this
//! person only (it holds the app's key); remembered passwords are in the
//! system's store of secrets (id_passwords.rs).

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use agent::id_viewer::{ConnectError, Link, Me};
use agent::own_command;
use approval_channel::IdState;
use id_handshake::{hex, id};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use common::{ClientMessage, ServerToClientMessage, SignalingMessage};
use tokio::sync::mpsc::UnboundedSender;
use tokio_tungstenite::tungstenite::{Error as WsError, Message as WsMessage};

use crate::bridge::AppArgs;

/// The `server_url` of a session by ID; `host_id` is then the ID and
/// `token` its password. Never a server's address: links and the server
/// code take `ws://`, `wss://`, `http(s)://` only.
pub const SERVER: &str = "lunadesk-id:";

/// The most computers kept in the list (the longest unused go first).
const MAX_COMPUTERS: usize = 100;
/// How often this computer's own ID state is asked for while it is shown.
const ASK_EVERY: Duration = Duration::from_secs(3);

pub const MSG_BAD_ID: &str = "An ID has 12 digits.";
pub const MSG_NO_PASSWORD: &str = "Enter the password shown on that computer.";
pub const MSG_WRONG_PASSWORD: &str = "Wrong password.";
pub const MSG_NOT_KEPT: &str = "The password could not be remembered: this computer's store of passwords is not available.";
pub const MSG_NOT_STARTED: &str = "Sharing was turned on, but the part of Lunaris that does it did not start. Restart this computer and look again.";

pub fn is_session(args: &AppArgs) -> bool {
    args.server_url == SERVER
}

// ---------------------------------------------- the files of a session by ID

/// The way of the session shown, while it runs: its file session goes over
/// it (`common::FILES_TARGET`), there is no server to open another at.
#[derive(Default)]
struct Shown {
    out: Option<UnboundedSender<ClientMessage>>,
    /// To the file session (files.rs), while there is one.
    files: Option<UnboundedSender<Result<WsMessage, WsError>>>,
    serial: u64,
    /// What the computer said the session may do.
    offers: (bool, bool),
}

static SHOWN: crate::per_session::PerSession<Mutex<Shown>> = crate::per_session::PerSession::new(|| Mutex::new(Shown::default()));

fn shown() -> std::sync::MutexGuard<'static, Shown> {
    SHOWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The session's end takes its file session with it.
pub struct Attached;

impl Drop for Attached {
    fn drop(&mut self) {
        *shown() = Shown::default();
    }
}

static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Changes with each session by ID: the file session is of one of them.
pub fn serial() -> u64 {
    shown().serial
}

pub fn attach(out: UnboundedSender<ClientMessage>) -> Attached {
    let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    *shown() = Shown { out: Some(out), serial, ..Default::default() };
    Attached
}

pub fn set_offers(files: bool, chat: bool) {
    shown().offers = (files, chat);
}

/// What the session by ID may do: 1 files, 2 chat (3 both).
pub fn offers() -> i32 {
    let (files, chat) = shown().offers;
    i32::from(files) | i32::from(chat) << 1
}

/// Whether `sig` is the file session's, which is given it. An error that
/// names nobody is given to both.
pub fn for_files(sig: &SignalingMessage) -> bool {
    use SignalingMessage::*;
    let of_files = match sig {
        Sdp { target_id, .. } | IceCandidate { target_id, .. } | EndSession { target_id } | AccessRequest { target_id, .. } => target_id == common::FILES_TARGET,
        Error { .. } => false,
        _ => return false,
    };
    if of_files || matches!(sig, Error { .. }) {
        if let (Some(files), Ok(text)) = (shown().files.as_ref(), serde_json::to_string(&ServerToClientMessage::Signaling(sig.clone()))) {
            let _ = files.send(Ok(WsMessage::Text(text.into())));
        }
    }
    of_files
}

/// The file session's own WebSocket, as far as files.rs can tell.
pub fn files_socket() -> Result<(crate::server_cert::WsTx, crate::server_cert::WsRx), String> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let mut shown = shown();
    let out = shown.out.clone().ok_or("The connection to the other computer was lost.")?;
    if !shown.offers.0 {
        return Err("That computer does not take files from someone who connects by its ID.".into());
    }
    shown.files = Some(tx);
    let sink = futures_util::sink::unfold(out, |out, message: WsMessage| async move {
        if let WsMessage::Text(text) = &message {
            if let Ok(message) = serde_json::from_str::<ClientMessage>(text) {
                out.send(message).map_err(|_| WsError::ConnectionClosed)?;
            }
        }
        Ok(out)
    });
    let stream = futures_util::stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|m| (m, rx)) });
    Ok((Box::pin(sink), Box::pin(stream)))
}

/// The file session was closed here: the computer is told, the stream goes on.
pub fn files_closed() {
    let mut shown = shown();
    if shown.files.take().is_some() {
        if let Some(out) = &shown.out {
            let _ = out.send(ClientMessage::Signaling(SignalingMessage::EndSession { target_id: common::FILES_TARGET.into() }));
        }
    }
}

/// What the person reads for a computer that was not reached.
pub fn sentence(e: &ConnectError) -> &'static str {
    match e.0.as_str() {
        "id" => MSG_BAD_ID,
        "offline" => "That computer cannot be reached: it is off, or it does not accept connections now.",
        "password" => MSG_WRONG_PASSWORD,
        "locked" => "Too many wrong passwords. Try again later.",
        "limit" | "full" => "Too many tries. Wait a minute and try again.",
        "busy" => "Someone else is connecting to that computer now. Try again in a moment.",
        "account" => "That computer lets in Lunadesk accounts only, or its Lunaris is too old. Update Lunaris there.",
        "not_allowed" => "That computer does not let you in.",
        "key_changed" => "This ID shows another computer than before. If you know why (Lunaris was reinstalled there), remove it from the list and connect again.",
        "version" => "Lunaris is too old on one of the two computers. Update both.",
        "timeout" => "That computer did not answer.",
        "network" => "Lunadesk cannot be reached. Check the internet connection.",
        _ => "The connection could not be made. Try again.",
    }
}

// -------------------------------------------------------------- the state

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Computer {
    id: String,
    /// The name the person gave it ("" = its ID is shown).
    #[serde(default)]
    name: String,
    /// Its key, as it showed it the first time.
    #[serde(default)]
    key: String,
    #[serde(default)]
    last_used: u64,
    /// Its password is in the system's store of secrets.
    #[serde(default)]
    remembered: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Saved {
    /// The secret of this app's own key: its ID to the computers it reaches.
    #[serde(default)]
    secret: String,
    /// The first screen's question was answered.
    #[serde(default)]
    welcomed: bool,
    #[serde(default)]
    computers: Vec<Computer>,
}

/// A password that was typed, until the computer took it.
struct Typed {
    id: String,
    password: String,
    remember: bool,
}

#[derive(Default)]
struct State {
    saved: Saved,
    here: Option<IdState>,
    /// The agent was asked at least once.
    asked: bool,
    busy: bool,
    error: String,
    ask_again: String,
    typed: Option<Typed>,
    /// When the file was written, as last read.
    read_at: Option<std::time::SystemTime>,
    version: u64,
}

impl State {
    fn json(&self, signed_in: bool) -> Value {
        let mut recent: Vec<&Computer> = self.saved.computers.iter().collect();
        recent.sort_by(|a, b| b.last_used.cmp(&a.last_used));
        let here = self.here.clone().unwrap_or_default();
        json!({
            // Nothing says yet what the person wants of the app.
            "welcome": self.asked && !self.saved.welcomed && !signed_in && self.saved.computers.is_empty() && !here.enabled,
            "here": {
                "agent": if self.here.is_some() { "here" } else if self.asked { "none" } else { "asking" },
                "busy": self.busy,
                "error": self.error,
                "enabled": here.enabled,
                "online": here.online,
                "id": id::display(&here.id),
                "password": here.password.unwrap_or_default(),
                "chosen": here.chosen,
                "guests": here.guests,
                "accounts": if here.any_account { 1 } else { here.accounts.len() },
                "anyAccount": here.any_account,
                "accountList": here.accounts,
                "blocked": here.blocked.iter().map(|b| json!({ "id": b, "shown": id::display(b) })).collect::<Vec<_>>(),
                "clipboard": here.clipboard,
                "files": here.files,
                "askNew": here.ask_new,
                "allOff": here.all_off,
            },
            "recent": recent.iter().map(|c| json!({
                "id": c.id,
                "shown": id::display(&c.id),
                "name": c.name,
                "lastUsed": c.last_used,
                "remembered": c.remembered,
            })).collect::<Vec<_>>(),
            "askAgain": self.ask_again,
        })
    }

    fn computer(&self, id: &str) -> Option<&Computer> {
        self.saved.computers.iter().find(|c| c.id == id)
    }

    /// The computer `id` let this app in: kept, with the key it showed.
    fn used(&mut self, id: &str, key: &[u8; 32], now: u64) {
        match self.saved.computers.iter_mut().find(|c| c.id == id) {
            Some(c) => {
                c.key = hex::encode(key);
                c.last_used = now;
            }
            None => self.saved.computers.push(Computer { id: id.into(), key: hex::encode(key), last_used: now, ..Default::default() }),
        }
        while self.saved.computers.len() > MAX_COMPUTERS {
            // One whose password is remembered is let go last.
            let Some(oldest) = (0..self.saved.computers.len()).min_by_key(|i| {
                let c = &self.saved.computers[*i];
                (c.remembered, c.last_used)
            }) else { break };
            self.saved.computers.remove(oldest);
        }
    }

    fn touch(&mut self) {
        self.version += 1;
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static ASKED_AT: Mutex<Option<Instant>> = Mutex::new(None);

fn path() -> PathBuf {
    crate::bridge::config_path().with_file_name("id_app.json")
}

fn load() -> Saved {
    let path = path();
    let Ok(data) = std::fs::read(&path) else { return Saved::default() };
    serde_json::from_slice(&data).unwrap_or_else(|e| {
        // Not written over: set aside for whoever wants to look.
        eprintln!("{} could not be read ({e}); starting a new one", path.display());
        let _ = std::fs::rename(&path, path.with_extension("json.bad"));
        Saved::default()
    })
}

fn save(saved: &Saved) {
    if let Ok(text) = serde_json::to_vec_pretty(saved) {
        if let Err(e) = crate::secure_fs::write_private(&path(), &text) {
            eprintln!("The computers used by ID could not be kept: {e}");
        }
    }
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut lock = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(lock.get_or_insert_with(|| State { saved: load(), version: 1, ..Default::default() }))
}

/// A change of what is kept: written, and shown.
fn change<R>(f: impl FnOnce(&mut State) -> R) -> R {
    with(|s| {
        // The windows of the sessions write it too.
        if path().is_file() {
            s.saved = load();
        }
        let result = f(s);
        save(&s.saved);
        s.touch();
        result
    })
}

pub fn version() -> u64 {
    with(|s| s.version)
}

/// The key the computer `id` showed when it let this app in, None before.
pub fn known_key(id: &str) -> Option<[u8; 32]> {
    with(|s| s.computer(id).and_then(|c| hex::decode::<32>(&c.key)))
}

pub fn state(signed_in: bool) -> Value {
    with(|s| s.json(signed_in))
}

// ---------------------------------------------------------- this computer

/// The periodic part of the home window: asks the agent of this computer.
pub fn tick() {
    {
        let mut at = ASKED_AT.lock().unwrap_or_else(|e| e.into_inner());
        if at.is_some_and(|at| at.elapsed() < ASK_EVERY) {
            return;
        }
        *at = Some(Instant::now());
    }
    // What a session's window wrote meanwhile (used now, password kept).
    let written = std::fs::metadata(path()).and_then(|m| m.modified()).ok();
    with(|s| {
        if s.read_at != written {
            s.read_at = written;
            if written.is_some() {
                s.saved = load();
            }
            s.touch();
        }
    });
    crate::home_bridge::spawn(async { ask_here().await });
}

/// The agent's settings were changed elsewhere in the app: asked at once.
pub fn look_again() {
    *ASKED_AT.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

async fn ask_here() {
    let answer = approval_channel::ask_id(true).await.ok();
    with(|s| {
        if s.here != answer || !s.asked {
            s.here = answer;
            s.asked = true;
            s.touch();
        }
    });
}

/// Runs the agent's own commands, one after the other, then waits until
/// `done` is what the agent says.
fn change_here(commands: Vec<Vec<&'static str>>, done: fn(&IdState) -> bool, late: &'static str) {
    if with(|s| std::mem::replace(&mut s.busy, true)) {
        return;
    }
    with(|s| {
        s.error.clear();
        s.touch();
    });
    crate::home_bridge::spawn(async move {
        let ran = tokio::task::spawn_blocking(move || commands.iter().try_for_each(|c| own_command::run(c)))
            .await
            .unwrap_or_else(|_| Err(own_command::MSG_FAILED.into()));
        let mut error = ran.as_ref().err().cloned().unwrap_or_default();
        if ran.is_ok() {
            let until = Instant::now() + Duration::from_secs(12);
            loop {
                ask_here().await;
                if with(|s| s.here.as_ref().is_some_and(done)) {
                    break;
                }
                if Instant::now() >= until {
                    error = late.into();
                    break;
                }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        }
        with(|s| {
            s.busy = false;
            s.error = error;
            s.touch();
        });
    });
}

/// "Let someone control this computer": on or off.
pub fn share(on: bool) {
    if !on {
        return change_here(vec![vec!["id", "off"]], |s| !s.enabled, own_command::MSG_FAILED);
    }
    // Someone who chose the accounts that may connect keeps that choice.
    let only_accounts = with(|s| s.here.as_ref().is_some_and(|h| !h.guests && (h.any_account || !h.accounts.is_empty())));
    let mut commands = vec![if only_accounts { vec!["id", "on", "--start"] } else { vec!["id", "on", "--guests", "--start"] }];
    if with(|s| s.here.as_ref().is_some_and(|h| h.all_off)) {
        commands.insert(0, vec!["set", "remote-control", "on"]);
    }
    change_here(commands, |s| s.enabled, MSG_NOT_STARTED);
}

/// Anyone with the ID and the password, not only accounts.
pub fn let_anyone() {
    change_here(vec![vec!["id", "guests", "on"]], |s| s.guests, own_command::MSG_FAILED);
}

pub fn new_password() {
    change_here(vec![vec!["id", "password", "random"]], |s| s.password_set && !s.chosen, own_command::MSG_FAILED);
}

// -------------------------------------------------------- other computers

/// The first screen's question was answered: `help` turns sharing on.
pub fn welcomed(help: bool) {
    change(|s| s.saved.welcomed = true);
    if help {
        share(true);
    }
}

pub fn rename(id: &str, name: &str) {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(64).collect();
    change(|s| {
        if let Some(c) = s.saved.computers.iter_mut().find(|c| c.id == id) {
            c.name = name;
        }
    });
}

/// Takes a computer off the list, with its password and its known key.
pub fn forget(id: &str) {
    crate::last_picture::forget(id);
    let remembered = change(|s| {
        let had = s.computer(id).is_some_and(|c| c.remembered);
        s.saved.computers.retain(|c| c.id != id);
        had
    });
    if remembered {
        let id = id.to_string();
        std::thread::spawn(move || crate::id_passwords::forget(&id));
    }
}

/// The window opened the password's dialog again.
pub fn asked_again() {
    with(|s| {
        if !s.ask_again.is_empty() {
            s.ask_again.clear();
            s.touch();
        }
    });
}

pub(crate) fn session_args(id: &str, name: &str, password: &str) -> AppArgs {
    let mut args = AppArgs {
        host_id: id.to_string(),
        server_url: SERVER.to_string(),
        token: password.to_string(),
        width: 1920,
        height: 1080,
        // This screen's own rate, and what the network carries.
        fps: 0,
        bitrate: 0,
        codec: "h264".to_string(),
        app_id: None,
        mouse_queue_limit: 256,
        host_name: if name.is_empty() { id::display(id) } else { name.to_string() },
        disable_cuda: false,
        render_backend: crate::bridge::render_backend_from_disable_cuda(false),
        input_protocol: "webrtc".to_string(),
        encoder: None,
        display_id: None,
        source_id: None,
        source_no_files: false,
        untrusted: false,
        link_stream: None,
        connection_path: Default::default(),
    };
    crate::stream_memory::apply_defaults(&mut args);
    args
}

/// Opens the computer `typed_id` in a window of its own. `password` "" uses the one
/// remembered; when that is gone too, the window asks for it. The error is
/// a sentence for the person.
pub fn connect(typed_id: &str, password: &str, remember: bool) -> Result<(), &'static str> {
    let id = id::parse(typed_id).ok_or(MSG_BAD_ID)?;
    let (name, remembered) = with(|s| s.computer(&id).map(|c| (c.name.clone(), c.remembered)).unwrap_or_default());
    let password = password.trim().to_string();
    if password.is_empty() && !remembered {
        return Err(MSG_NO_PASSWORD);
    }
    with(|s| {
        s.ask_again.clear();
        s.typed = (!password.is_empty()).then(|| Typed { id: id.clone(), password: password.clone(), remember });
        s.touch();
    });
    crate::home_bridge::opening(&id);
    crate::home_bridge::spawn(async move {
        let password = if password.is_empty() {
            let of = id.clone();
            tokio::task::spawn_blocking(move || crate::id_passwords::get(&of)).await.ok().flatten()
        } else {
            Some(password)
        };
        match password {
            Some(password) => {
                crate::session_windows::start(session_args(&id, &name, &password));
                crate::home_bridge::opening("");
            }
            None => {
                crate::home_bridge::opening("");
                password_is_wrong(&id);
            }
        }
    });
    Ok(())
}

/// The password typed for `id` is to be kept once it proves right.
pub fn typed_to_remember(id: &str) -> bool {
    with(|s| s.typed.as_ref().is_some_and(|t| t.id == id && t.remember))
}

/// The same, told to the session's window.
pub fn remember_typed(id: &str, password: &str) {
    with(|s| s.typed = Some(Typed { id: id.into(), password: password.into(), remember: true }));
}

/// The ID whose password this session found wrong, "" for none.
pub fn asks_again() -> String {
    with(|s| s.ask_again.clone())
}

/// The home asks for the password of `id` again; false for no ID.
pub fn ask_again(id: &str) -> bool {
    let Some(id) = id::parse(id) else { return false };
    with(|s| {
        s.typed = None;
        s.ask_again = id;
        s.touch();
    });
    true
}

/// The password kept for `id`, if any, is no longer good: asked for again.
fn password_is_wrong(id: &str) {
    let remembered = change(|s| {
        s.ask_again = id.to_string();
        s.typed = None;
        s.saved.computers.iter_mut().find(|c| c.id == id).is_some_and(|c| std::mem::take(&mut c.remembered))
    });
    if remembered {
        let id = id.to_string();
        std::thread::spawn(move || crate::id_passwords::forget(&id));
    }
}

/// Another hub than Lunadesk's, for tests on one computer.
fn hub() -> String {
    std::env::var("LUNARIS_ID_HUB")
        .ok()
        .filter(|h| h.starts_with("wss://") || h.starts_with("ws://127.0.0.1:") || h.starts_with("ws://localhost:"))
        .unwrap_or_default()
}

/// The stream's way to the computer `id` (bridge.rs).
pub async fn dial(id: &str, password: &str) -> Result<Link, ConnectError> {
    let (secret, known) = change(|s| {
        let secret = hex::decode::<32>(&s.saved.secret).unwrap_or_else(|| {
            let new = agent::id_viewer::new_secret();
            s.saved.secret = hex::encode(&new);
            new
        });
        (secret, s.computer(id).and_then(|c| hex::decode::<32>(&c.key)))
    });
    let me = Me { secret, name: crate::session_info::hostname() };
    let hub = hub();
    let mut tries = 0;
    let link = loop {
        match agent::id_viewer::connect(&hub, id, password, &me, known).await {
            // The stream starts again (another screen, other settings) and
            // the computer has not seen the end of the one before yet.
            Err(e) if e.0 == "busy" && tries < 4 => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(700)).await;
            }
            Err(e) => {
                if e.0 == "password" {
                    password_is_wrong(id);
                }
                return Err(e);
            }
            Ok(link) => break link,
        }
    };
    let typed = change(|s| {
        s.used(id, &link.agent_key, crate::hosts::now_secs());
        s.typed.take().filter(|t| t.id == id && t.remember)
    });
    if let Some(typed) = typed {
        // Not waited for: the store may ask the person to unlock it.
        std::thread::spawn(move || {
            if crate::id_passwords::set(&typed.id, &typed.password) {
                change(|s| {
                    if let Some(c) = s.saved.computers.iter_mut().find(|c| c.id == typed.id) {
                        c.remembered = true;
                    }
                });
            } else {
                crate::share::set_status(MSG_NOT_KEPT);
            }
        });
    }
    Ok(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here(enabled: bool) -> IdState {
        IdState { enabled, id: "482913067251".into(), password: Some("k7m4 x9qp 2rdz".into()), online: enabled, guests: true, ..Default::default() }
    }

    #[test]
    fn the_first_screen_is_for_who_has_nothing_yet() {
        let mut s = State::default();
        // The agent has not answered yet: no question flashes by.
        assert_eq!(s.json(false)["welcome"], json!(false));
        assert_eq!(s.json(false)["here"]["agent"], json!("asking"));
        s.asked = true;
        assert_eq!(s.json(false)["welcome"], json!(true));
        assert_eq!(s.json(false)["here"]["agent"], json!("none"));
        // Someone who uses a server, or shares this computer already.
        assert_eq!(s.json(true)["welcome"], json!(false));
        s.here = Some(here(true));
        assert_eq!(s.json(false)["welcome"], json!(false));
        s.here = Some(here(false));
        assert_eq!(s.json(false)["welcome"], json!(true));
        s.saved.welcomed = true;
        assert_eq!(s.json(false)["welcome"], json!(false));
    }

    #[test]
    fn this_computers_id_is_shown_in_groups() {
        let s = State { here: Some(here(true)), asked: true, ..Default::default() };
        let shown = s.json(false)["here"].clone();
        assert_eq!((shown["id"].as_str(), shown["password"].as_str()), (Some("482 913 067 251"), Some("k7m4 x9qp 2rdz")));
        assert_eq!((&shown["enabled"], &shown["online"]), (&json!(true), &json!(true)));
    }

    #[test]
    fn computers_used_are_kept_newest_first() {
        let mut s = State::default();
        s.used("730158492616", &[7; 32], 100);
        s.used("111222333444", &[8; 32], 200);
        s.saved.computers[0].name = "Mum's PC".into();
        s.used("730158492616", &[7; 32], 300);
        let recent = s.json(false)["recent"].clone();
        assert_eq!(recent.as_array().unwrap().len(), 2);
        assert_eq!((recent[0]["name"].as_str(), recent[0]["shown"].as_str()), (Some("Mum's PC"), Some("730 158 492 616")));
        // The list says nothing of keys, and never of this app's own.
        s.saved.secret = "aa".repeat(32);
        assert!(!s.json(false).to_string().contains(&"aa".repeat(32)));
        assert!(!s.json(false).to_string().contains(&hex::encode(&[7u8; 32])));
    }

    #[test]
    fn a_full_list_lets_the_longest_unused_go() {
        let mut s = State::default();
        for i in 0..MAX_COMPUTERS as u64 {
            s.used(&format!("{i:012}"), &[1; 32], i + 1);
        }
        s.saved.computers[0].remembered = true;
        s.used("999999999999", &[1; 32], 5000);
        assert_eq!(s.saved.computers.len(), MAX_COMPUTERS);
        assert!(s.computer("000000000000").is_some(), "its password is remembered");
        assert!(s.computer("000000000001").is_none());
        assert!(s.computer("999999999999").is_some());
    }

    #[test]
    fn a_session_by_id_is_never_a_servers() {
        let args = session_args("730158492616", "", "secret");
        assert!(is_session(&args));
        assert_eq!(args.host_name, "730 158 492 616");
        // No link and no saved sign-in can name one.
        assert!(crate::hosts::session_args(SERVER, "t", "730158492616", "x").is_none());
    }

    #[test]
    fn every_reason_has_its_sentence() {
        for code in ["id", "offline", "password", "locked", "limit", "busy", "account", "not_allowed", "key_changed", "version", "timeout", "network"] {
            assert_ne!(sentence(&ConnectError(code.into())), sentence(&ConnectError("other".into())), "{code}");
        }
    }
}

//! This computer's own agent, as the home window's "This computer" page
//! shows it (qml/ThisComputer.qml): whether it runs, its server (joining,
//! leaving), who is connected, its start with the computer, its updates,
//! and who may reach it by its ID. The page is `state()["machine"]`:
//!
//!   { "known": bool, "running": bool, "connected": bool, "leaving": bool,
//!     "joined": bool|null, "autostart": bool|null, "name": "", "server": "",
//!     "version": "", "waiting": "<a version that is installed, while the
//!       agent that runs is still another one>" | "", "throughLunadesk": bool,
//!     "missing": [ "screen_recording" | "accessibility" ] (macOS: what it
//!       does not allow the agent yet),
//!     "people": null | [ { "id", "name", "since", "viewerId" } ],
//!     "busy": "<what is being done>" | "",
//!     "said": "", "bad": bool, "about": "<what it is about>",
//!     "codeNeeded": bool,
//!     "update": { "latest", "newer", "how", "page" } | null,
//!     "checking": bool,
//!     "link": "<to open in the browser>" | "",
//!     "lunadesk": null (its server has no address there, or only an
//!       administrator signed in to it may know) | { "address": "https://…",
//!       "name": "", "phase": "connected"|"connecting"|"reconnecting"|…,
//!       "error": "", "twoStep": bool, "qr": "<picture of the address>" },
//!     "ownServer": null (not looked yet) | { "installed": bool,
//!       "canSetUp": bool (none is, and this package brought one along),
//!       "is": "on"|"starting"|"off"|"failed"|"", "page": "", "answers": bool,
//!       "setup": bool (it has no administrator yet) } }
//!
//! What it changes is done by the agent's own commands (own_command.rs),
//! what it reads comes from them or from the running agent
//! (approval_channel's app side).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use agent::own_command::{self, CODE_NEEDED, MSG_FAILED};
use agent::own_server;
use approval_channel::Viewer;
use serde_json::{json, Value};

const PEOPLE_EVERY: Duration = Duration::from_secs(2);
const STATUS_EVERY: Duration = Duration::from_secs(5);
/// While the page is not looked at: only the bar's line needs it.
const STATUS_EVERY_UNSEEN: Duration = Duration::from_secs(20);
const UPDATE_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

pub const MSG_NOT_A_CODE: &str = "This is not a join code: they start with LJ1.";
pub const MSG_MISSING: &str = "Enter the server's address, your user name and your password.";
pub const MSG_NEEDS_CODE: &str = "This account has two-step sign-in: enter its code.";
pub const MSG_NOT_RUNNING: &str = "The agent is not running.";

#[derive(Default)]
struct State {
    /// `lunaris-agent status --json`, None until it answered.
    status: Option<Value>,
    people: Option<Vec<Viewer>>,
    busy: &'static str,
    said: String,
    bad: bool,
    about: &'static str,
    code_needed: bool,
    update: Option<Value>,
    checking: bool,
    /// A link the window opens in the browser.
    link: String,
    /// The address its server has at Lunadesk (`ask_lunadesk`).
    lunadesk: Option<Value>,
    lunadesk_at: Option<Instant>,
    /// The server on this computer (`ask_own_server`).
    own_server: Option<Value>,
    seen: bool,
    version: u64,
    people_at: Option<Instant>,
    status_at: Option<Instant>,
    own_server_at: Option<Instant>,
    update_at: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut lock = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(lock.get_or_insert_with(|| State { version: 1, ..Default::default() }))
}

pub fn version() -> u64 {
    with(|s| s.version)
}

/// What macOS does not allow the running agent (`permissions` of `status
/// --json`; null on other systems and while not known).
fn missing(status: &Value) -> Vec<&'static str> {
    if status["running"] != json!(true) {
        return Vec::new();
    }
    ["screen_recording", "accessibility"].into_iter().filter(|p| status["permissions"][*p] == json!(false)).collect()
}

impl State {
    fn json(&self) -> Value {
        let status = self.status.clone().unwrap_or_else(|| json!({}));
        let text = |key: &str| status[key].as_str().unwrap_or("").to_string();
        let on = |key: &str| status[key].as_bool().unwrap_or(false);
        json!({
            "known": self.status.is_some(),
            "running": on("running"),
            "connected": on("connected"),
            "leaving": on("leaving"),
            "joined": status["joined"].as_bool(),
            "direct": on("direct"),
            "autostart": status["autostart"].as_bool(),
            "name": text("name"),
            "server": text("server"),
            "version": status["running_version"].as_str().or(status["version"].as_str()).unwrap_or(""),
            // Another one than runs: installed, and not started yet.
            "waiting": match (status["running_version"].as_str(), status["version"].as_str()) {
                (Some(runs), Some(installed)) if runs != installed => installed,
                _ => "",
            },
            "throughLunadesk": on("through_lunadesk"),
            "missing": missing(&status),
            "people": self.people.as_ref().map(|all| all.iter().map(|p| json!({
                "id": p.id, "name": p.name, "since": p.since,
                "viewerId": id_handshake::id::display(&p.viewer_id),
            })).collect::<Vec<_>>()),
            "busy": self.busy,
            "said": self.said,
            "bad": self.bad,
            "about": self.about,
            "codeNeeded": self.code_needed,
            "update": self.update.as_ref().map(|u| json!({
                "latest": u["latest"], "newer": u["newer"], "how": u["how"],
                "page": u["page"].as_str().unwrap_or(""),
            })),
            "checking": self.checking,
            "link": self.link,
            "lunadesk": self.lunadesk,
            "ownServer": self.own_server,
        })
    }

    fn say(&mut self, about: &'static str, said: &str, bad: bool) {
        self.about = about;
        self.said = said.into();
        self.bad = bad;
        self.version += 1;
    }
}

pub fn state() -> Value {
    with(|s| s.json())
}

/// The window opened the link.
pub fn link_opened() {
    with(|s| s.link.clear());
}

/// The page is looked at (or no more): what was said there goes with it.
pub fn seen(on: bool) {
    with(|s| {
        if s.seen != on {
            s.seen = on;
            s.status_at = None;
            s.own_server_at = None;
            s.lunadesk_at = None;
            s.code_needed = false;
            s.say("", "", false);
        }
    });
}

/// The periodic part of the home window.
pub fn tick() {
    let now = Instant::now();
    let due = |at: &mut Option<Instant>, every: Duration| {
        let due = at.is_none_or(|at| now.duration_since(at) >= every);
        if due {
            *at = Some(now);
        }
        due
    };
    let (people, status, update) = with(|s| {
        let status_every = if s.seen { STATUS_EVERY } else { STATUS_EVERY_UNSEEN };
        (due(&mut s.people_at, PEOPLE_EVERY), due(&mut s.status_at, status_every), s.seen && due(&mut s.update_at, UPDATE_EVERY))
    });
    if people {
        crate::home_bridge::spawn(ask_people());
    }
    if status {
        crate::home_bridge::spawn(ask_status());
    }
    if update {
        check_update();
    }
    // Only the page shows it.
    if with(|s| s.seen && due(&mut s.own_server_at, STATUS_EVERY)) {
        crate::home_bridge::spawn(ask_own_server());
    }
    // (Its state is known a moment after the page opened.)
    if with(|s| s.seen && s.status.is_some() && due(&mut s.lunadesk_at, STATUS_EVERY)) {
        crate::home_bridge::spawn(ask_lunadesk());
    }
}

/// Whether the server the person is signed in to (`base_url`, with the
/// computers `listed`) is the one this computer's agent is joined to. Its
/// two addresses may differ: 127.0.0.1 here, the one at Lunadesk there.
fn same_server(status: &Value, base_url: &str, listed: &[String]) -> bool {
    if status["joined"] != json!(true) {
        return false;
    }
    let origin = |u: &str| url::Url::parse(u).ok().map(|u| u.origin()).filter(|o| o.is_tuple());
    let own = status["host_id"].as_str().unwrap_or("");
    (!own.is_empty() && listed.iter().any(|id| id == own))
        || origin(status["server"].as_str().unwrap_or("")).is_some_and(|o| Some(o) == origin(base_url))
}

/// What the server says of its link to Lunadesk (server/src/lunadesk.rs
/// `status_json`), as the page shows it; None when there is none.
fn lunadesk_shown(said: &Value) -> Option<Value> {
    let address = said["url"].as_str().filter(|u| u.starts_with("https://"))?;
    if said["linked"] != json!(true) {
        return None;
    }
    let text = |key: &str| said[key].as_str().unwrap_or("");
    Some(json!({
        "address": address, "name": text("name"), "phase": text("phase"), "error": text("error"),
        "twoStep": said["require_mfa"] != json!(false), "qr": crate::account::qr_png_data_url(address).unwrap_or_default(),
    }))
}

async fn ask_lunadesk() {
    let status = with(|s| s.status.clone()).unwrap_or_default();
    let shown = match crate::home_bridge::signed_in_as() {
        // Only an administrator is told.
        Some(account) if account.role == "admin" && same_server(&status, &account.base_url, &crate::home_bridge::listed_ids()) => {
            match account.request(reqwest::Method::GET, "/api/admin/server/lunadesk", None).await {
                Ok((200, said)) => lunadesk_shown(&said),
                // An older server.
                Ok(_) => None,
                // Not reached just now: what was known stays.
                Err(_) => return,
            }
        }
        _ => None,
    };
    with(|s| {
        if s.lunadesk != shown {
            s.lunadesk = shown;
            s.version += 1;
        }
    });
}

/// Whether the server's page answers on this computer, and whether it waits
/// for its first administrator (`GET /api/setup`).
async fn server_page(port: u16) -> Option<bool> {
    // Never through a proxy: it is this computer.
    let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(3)).build().ok()?;
    let said: Value = client.get(format!("http://127.0.0.1:{port}/api/setup")).send().await.ok()?.json().await.ok()?;
    said["needed"].as_bool()
}

async fn ask_own_server() {
    let found = tokio::task::spawn_blocking(own_server::look).await.ok().flatten();
    let shown = match found {
        None => json!({ "installed": false, "canSetUp": own_server::bundled().is_some(), "is": "", "page": "", "answers": false, "setup": false }),
        Some(server) => {
            let is = match server.is {
                own_server::Is::On => "on",
                own_server::Is::Starting => "starting",
                own_server::Is::Off => "off",
                own_server::Is::Failed => "failed",
            };
            let page = if server.is == own_server::Is::On { server_page(server.port).await } else { None };
            json!({ "installed": true, "canSetUp": false, "is": is, "page": format!("http://localhost:{}/", server.port), "answers": page.is_some(), "setup": page == Some(true) })
        }
    };
    with(|s| {
        if s.own_server.as_ref() != Some(&shown) {
            s.own_server = Some(shown);
            s.version += 1;
        }
    });
}

/// The server on this computer on or off.
pub fn own_server(on: bool) {
    change("ownServer", if on { "serverOn" } else { "serverOff" }, "", move || {
        let done = own_server::switch(on);
        with(|s| s.own_server_at = None);
        done
    });
}

/// The server this package brought along becomes this computer's; its page
/// opens to make its administrator.
pub fn own_server_set_up() {
    change("ownServer", "serverSetUp", "", || {
        let page = own_server::set_up();
        with(|s| s.own_server_at = None);
        let page = page?;
        with(|s| {
            s.link = page;
            s.version += 1;
        });
        Ok(())
    });
}

async fn ask_people() {
    let people = approval_channel::ask_viewers().await.ok().and_then(|v| v.people);
    with(|s| {
        if s.people != people {
            s.people = people;
            s.version += 1;
        }
    });
}

/// What `status` does not say on Windows, where the service's config is not
/// this person's to read, from what the running agent says of itself.
fn filled(mut status: Value, info: Option<&approval_channel::AgentInfo>) -> Value {
    let Some(info) = info else { return status };
    status["running"] = json!(true);
    if status["joined"].is_null() {
        status["joined"] = json!(info.joined);
    }
    if status["server"].as_str().unwrap_or("").is_empty() && status["joined"] == json!(true) {
        status["server"] = json!(info.web_url);
    }
    if status["host_id"].is_null() {
        if let Some(id) = &info.host_id {
            status["host_id"] = json!(id);
        }
    }
    status
}

async fn ask_status() {
    let info = approval_channel::ask_info().await.ok();
    let read = tokio::task::spawn_blocking(|| {
        let args: &[&str] = if cfg!(windows) { &["--system", "status", "--json"] } else { &["status", "--json"] };
        own_command::read(args, Duration::from_secs(8))
    })
    .await
    .ok()
    .and_then(Result::ok)
    .and_then(|out| out.lines().rev().find_map(|l| serde_json::from_str::<Value>(l).ok()))
    .filter(Value::is_object);
    let status = filled(read.unwrap_or_else(|| json!({})), info.as_ref());
    with(|s| {
        if s.status.as_ref() != Some(&status) {
            s.status = Some(status);
            s.version += 1;
        }
    });
}

/// Does `work` in the background, one thing at a time; `done` is said when
/// it went well.
fn change(about: &'static str, busy: &'static str, done: &'static str, work: impl FnOnce() -> Result<(), String> + Send + 'static) {
    let started = with(|s| {
        if !s.busy.is_empty() {
            return false;
        }
        s.busy = busy;
        s.say(about, "", false);
        true
    });
    if !started {
        return;
    }
    crate::home_bridge::spawn(async move {
        let result = tokio::task::spawn_blocking(work).await.unwrap_or_else(|_| Err(MSG_FAILED.into()));
        crate::id_app::look_again();
        with(|s| {
            s.busy = "";
            match result {
                Ok(()) => {
                    s.code_needed = false;
                    s.say(about, done, false);
                }
                Err(why) if why == CODE_NEEDED => {
                    // Said in red only when a code was given and refused.
                    let again = std::mem::replace(&mut s.code_needed, true);
                    s.say(about, MSG_NEEDS_CODE, again);
                }
                Err(why) => s.say(about, &why, true),
            }
            s.status_at = None;
        });
        // The agent takes a moment to start again.
        for _ in 0..4 {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            ask_status().await;
        }
    });
}

const MINUTE: Duration = Duration::from_secs(60);

pub fn join(code: &str) {
    let code: String = code.split_whitespace().collect();
    if !code.starts_with("LJ1.") {
        return with(|s| s.say("server", MSG_NOT_A_CODE, true));
    }
    change("server", "join", "Saved. The agent is connecting to the server…", move || {
        own_command::run_with(&["--join", "-"], Some(&code), true, 2 * MINUTE).map(|_| ())
    });
}

pub fn sign_in(url: &str, user: &str, password: &str, code: &str) {
    let (url, user, code) = (url.trim().to_string(), user.trim().to_string(), code.trim().to_string());
    if url.is_empty() || user.is_empty() || password.is_empty() || url.starts_with('-') || user.starts_with('-') {
        return with(|s| s.say("server", MSG_MISSING, true));
    }
    let secret = if code.is_empty() { password.to_string() } else { format!("{password}\n{code}") };
    change("server", "join", "Saved. The agent is connecting to the server…", move || {
        own_command::run_with(&["--connect", &url, "--user", &user, "--secrets", "-"], Some(&secret), true, 2 * MINUTE).map(|_| ())
    });
}

pub fn leave() {
    change("server", "leave", "This computer is leaving the server.", || {
        own_command::run_with(&["leave"], None, true, MINUTE)?;
        // On Windows the service was started again with the command.
        if !cfg!(windows) {
            restart_now()?;
        }
        Ok(())
    });
}

fn restart_now() -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| MSG_FAILED)?;
    rt.block_on(approval_channel::ask_restart()).map_err(|_| MSG_NOT_RUNNING.to_string())
}

pub fn restart() {
    change("agent", "restart", "The agent is starting again.", restart_now);
}

pub fn autostart(on: bool) {
    change("agent", "autostart", "", move || {
        own_command::run_with(&["set", "autostart", if on { "on" } else { "off" }], None, false, MINUTE).map(|_| ())
    });
}

pub fn disconnect(id: &str) {
    let id = id.to_string();
    crate::home_bridge::spawn(async move {
        if approval_channel::ask_disconnect(&id).await.is_err() {
            with(|s| s.say("people", MSG_FAILED, true));
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        ask_people().await;
    });
}

pub fn check_update() {
    if with(|s| std::mem::replace(&mut s.checking, true)) {
        return;
    }
    with(|s| s.version += 1);
    crate::home_bridge::spawn(async {
        let found = tokio::task::spawn_blocking(|| own_command::read(&["update", "--check", "--json"], MINUTE)).await;
        let found = found.ok().and_then(Result::ok).and_then(|out| serde_json::from_str::<Value>(out.trim()).ok());
        with(|s| {
            s.checking = false;
            if found.is_some() {
                s.update = found;
            }
            s.version += 1;
        });
    });
}

pub fn update() {
    change("agent", "update", "The new version is installed. Close Lunaris and open it again.", || {
        own_command::run_with(&["update"], None, false, 20 * MINUTE).map(|_| ())?;
        with(|s| s.update = None);
        Ok(())
    });
}

/// The agent's `id …` arguments for one of the page's changes; None for a
/// value that is not what the change takes.
fn id_args(action: &str, value: &str) -> Option<Vec<String>> {
    let digits = |v: &str| v.len() == 12 && v.bytes().all(|b| b.is_ascii_digit());
    let account = |v: &str| v.len() == 16 && v.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    let args: Vec<&str> = match action {
        "guests-on" => vec!["id", "guests", "on"],
        "guests-off" => vec!["id", "guests", "off"],
        "clipboard-on" => vec!["id", "clipboard", "on"],
        "clipboard-off" => vec!["id", "clipboard", "off"],
        "files-on" => vec!["id", "files", "on"],
        "files-off" => vec!["id", "files", "off"],
        "ask-new-on" => vec!["id", "ask-new", "on"],
        "ask-new-off" => vec!["id", "ask-new", "off"],
        // Not only by ID: every way to this computer.
        "remote-on" => vec!["set", "remote-control", "on"],
        "remote-off" => vec!["set", "remote-control", "off"],
        "unblock" if digits(value) => vec!["id", "unblock", value],
        "forget" if account(value) => vec!["id", "forget", value],
        "password" if !value.trim().is_empty() && !value.contains(['\n', '\r']) => vec!["id", "password", "-"],
        "claim" => vec!["id", "claim"],
        _ => return None,
    };
    Some(args.into_iter().map(String::from).collect())
}

/// The owner link the agent printed: opened in the browser, so only
/// Lunadesk's own page is taken.
fn claim_link(printed: &str) -> Option<String> {
    printed.lines().map(str::trim).find(|l| l.starts_with("https://") && l.contains("/id/claim#") && !l.contains(char::is_whitespace)).map(String::from)
}

pub fn change_id(action: &str, value: &str) {
    let Some(args) = id_args(action, value) else {
        return with(|s| s.say("id", MSG_FAILED, true));
    };
    let secret = (action == "password").then(|| value.trim().to_string());
    let claim = action == "claim";
    let done = match action {
        "password" => "The new password is in effect.",
        "unblock" => "The ID is not blocked any more.",
        "forget" => "The account was removed. Its open session, if any, ends within seconds.",
        "claim" => "The link opened in your browser. Confirm there within 10 minutes, signed in to the Lunadesk account that may connect.",
        _ => "",
    };
    change("id", "id", done, move || {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let printed = own_command::run_with(&args, secret.as_deref(), false, MINUTE)?;
        if claim {
            let link = claim_link(&printed).ok_or(MSG_FAILED)?;
            with(|s| {
                s.link = link;
                s.version += 1;
            });
        }
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_what_the_agent_says() {
        let mut s = State::default();
        assert_eq!((&s.json()["known"], &s.json()["running"]), (&json!(false), &json!(false)));
        s.status = Some(json!({ "running": true, "connected": true, "joined": true, "autostart": null, "name": "pc", "server": "https://a/", "version": "1", "running_version": "2" }));
        s.people = Some(vec![Viewer { id: "x".into(), name: "alice".into(), since: 5, viewer_id: "482913067251".into(), first_time: false }]);
        let shown = s.json();
        assert_eq!((&shown["version"], &shown["autostart"], &shown["joined"]), (&json!("2"), &json!(null), &json!(true)));
        assert_eq!(shown["people"], json!([{ "id": "x", "name": "alice", "since": 5, "viewerId": "482 913 067 251" }]));
    }

    #[test]
    fn what_macos_does_not_allow_yet_is_said() {
        let of = |running: bool, permissions: Value| missing(&json!({ "running": running, "permissions": permissions }));
        assert_eq!(of(true, json!({ "screen_recording": false, "accessibility": false })), ["screen_recording", "accessibility"]);
        assert_eq!(of(true, json!({ "screen_recording": true, "accessibility": false })), ["accessibility"]);
        assert!(of(true, json!({ "screen_recording": true, "accessibility": true })).is_empty());
        // Another system, or not known: nothing is asked for.
        assert!(of(true, json!(null)).is_empty());
        assert!(of(false, json!({ "screen_recording": false, "accessibility": false })).is_empty());
        assert!(missing(&json!({})).is_empty());
    }

    #[test]
    fn what_a_person_may_not_read_comes_from_the_running_agent() {
        let info = approval_channel::AgentInfo { web_url: Some("https://a/".into()), joined: Some(true), ..Default::default() };
        let status = filled(json!({ "running": false, "joined": null, "server": null }), Some(&info));
        assert_eq!((&status["running"], &status["joined"], &status["server"]), (&json!(true), &json!(true), &json!("https://a/")));
        // Without an agent, or when the config could be read: as it was.
        let read = json!({ "running": true, "joined": false, "server": null });
        assert_eq!(filled(read.clone(), Some(&info)), read);
        assert_eq!(filled(read.clone(), None), read);
    }

    #[test]
    fn a_change_of_the_id_takes_only_its_own_kind_of_value() {
        assert_eq!(id_args("unblock", "482913067251").unwrap(), ["id", "unblock", "482913067251"]);
        assert_eq!(id_args("forget", "abcdefgh12345678").unwrap()[2], "abcdefgh12345678");
        assert_eq!(id_args("files-off", "").unwrap(), ["id", "files", "off"]);
        assert_eq!(id_args("ask-new-off", "").unwrap(), ["id", "ask-new", "off"]);
        assert_eq!(id_args("remote-off", "").unwrap(), ["set", "remote-control", "off"]);
        // A password is never an argument.
        assert_eq!(id_args("password", "secret words here").unwrap(), ["id", "password", "-"]);
        for (action, value) in [("unblock", "--help"), ("unblock", "48291306725"), ("forget", "ABC"), ("password", " "), ("password", "a\nb"), ("off", ""), ("", "")] {
            assert!(id_args(action, value).is_none(), "{action} {value:?}");
        }
    }

    #[test]
    fn the_servers_address_at_lunadesk() {
        let said = json!({ "linked": true, "url": "https://a-b-1.lunadesk.link", "name": "a-b-1", "phase": "connected", "error": null, "require_mfa": true });
        let shown = lunadesk_shown(&said).unwrap();
        assert_eq!((&shown["address"], &shown["phase"], &shown["twoStep"], &shown["error"]), (&said["url"], &json!("connected"), &json!(true), &json!("")));
        assert!(shown["qr"].as_str().unwrap().starts_with("data:image/png"));
        assert_eq!(lunadesk_shown(&json!({ "linked": false, "url": null, "phase": "unlinked" })), None);
        assert_eq!(lunadesk_shown(&json!({ "linked": true, "url": "javascript:1", "phase": "connected" })), None);

        let here = json!({ "joined": true, "server": "http://127.0.0.1:8090/", "host_id": "H1" });
        let listed = |id: &str| vec![id.to_string()];
        assert!(same_server(&here, "https://a-b-1.lunadesk.link", &listed("H1")));
        assert!(same_server(&here, "http://127.0.0.1:8090", &[]));
        assert!(!same_server(&here, "https://a-b-1.lunadesk.link", &listed("H2")), "another server's address is not this one's");
        assert!(!same_server(&json!({ "joined": false, "server": null, "host_id": "H1" }), "https://x", &listed("H1")));
        assert!(!same_server(&json!({ "joined": true, "host_id": "" }), "", &listed("")));
    }

    #[test]
    fn only_the_owner_link_is_opened() {
        assert_eq!(claim_link("Open this:\n  https://lunadesk.net/id/claim#abc\n").as_deref(), Some("https://lunadesk.net/id/claim#abc"));
        assert!(claim_link("file:///etc/passwd#/id/claim#x\nhttps://lunadesk.net/other").is_none());
    }
}

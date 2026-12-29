//! Adding a computer to the server, and changing one of another type
//! (RustDesk, Sunshine, VNC, RDP…), from the home window
//! (qml/ComputerForm.qml), as on the web page. It is `state()["form"]`:
//!
//!   { "id": "<the computer being changed>" or "", "open": bool,
//!     "loading": bool, "loadError": "",
//!     "through": [ <the server's /api/connectors> ],
//!     "source": <the one being changed, as /api/sources says it> or null,
//!     "busy": bool, "done": bool, "error": "",
//!     "setup": { "message": "", "code": "", "failed": "" } or null,
//!     "link": { "page": "<the server's web page>",
//!               "choices": [ { "host": "", "url": "", "warns": bool,
//!                 "reach": "anywhere" | "network" | "none" } ],
//!               "until": <seconds since 1970, 0 not known>,
//!               "added": [ <names> ], "error": "" } }
//!
//! `link` adds a Lunaris computer: opened there it gives the installer, and
//! the computer joins this server (server/src/install/add_link.rs).
//!
//! A password goes one way, to the server: it is never in the state.

use std::sync::Mutex;
use std::time::Duration;

use reqwest::Method;
use serde_json::{json, Value};

use crate::account::{says_signed_out, SignedIn};
use crate::home_bridge;
use crate::hosts::{self, encode_segment};

const MSG_NO_SERVER: &str = "Could not reach the server";
const MSG_NOT_ADDED: &str = "Could not add the computer";
const MSG_NOT_SAVED: &str = "Could not save the computer";
const MSG_NOT_THERE: &str = "This computer is not on the server's list any more.";
const MSG_SETUP_GONE: &str = "That set-up is not there any more. Add the computer again.";
/// The computer it is added through looks at the new one first.
const ANSWER_WITHIN: Duration = Duration::from_secs(60);
const SETUP_EVERY: Duration = Duration::from_secs(1);
/// So many times in a row a set-up is not answered about before it failed.
const SETUP_MISSES: u32 = 5;

#[derive(Clone, Debug, PartialEq)]
struct Setup {
    host: String,
    id: String,
    message: String,
    code: String,
    failed: String,
}

impl Setup {
    fn path(&self) -> String {
        format!("/api/hosts/{}/sources/setup/{}", encode_segment(&self.host), encode_segment(&self.id))
    }
}

/// The link the person sends to the computer to add.
#[derive(Clone, Debug, Default, PartialEq)]
struct Link {
    /// Its install token's id on the server.
    token: String,
    /// The server's web page, and what the addresses are made from: remote
    /// access may be turned on there while the form is open.
    page: String,
    install: Value,
    code: String,
    choices: Vec<Choice>,
    until: i64,
    added: Vec<String>,
    error: String,
}

#[derive(Default)]
struct State {
    link: Link,
    open: bool,
    id: String,
    loading: bool,
    load_error: String,
    through: Value,
    source: Value,
    busy: bool,
    done: bool,
    error: String,
    setup: Option<Setup>,
    epoch: u64,
    version: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut lock = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(lock.get_or_insert_with(State::default))
}

/// Changes the state of the form opened as `epoch`; false when that one was
/// closed meanwhile.
fn of(epoch: u64, f: impl FnOnce(&mut State)) -> bool {
    with(|s| {
        if s.epoch != epoch {
            return false;
        }
        f(s);
        s.version += 1;
        true
    })
}

pub fn version() -> u64 {
    with(|s| s.version)
}

pub fn state() -> Value {
    with(|s| {
        json!({
            "open": s.open, "id": s.id, "loading": s.loading, "loadError": s.load_error,
            "through": if s.through.is_array() { s.through.clone() } else { json!([]) }, "source": s.source,
            "busy": s.busy, "done": s.done, "error": s.error,
            "setup": s.setup.as_ref().map(|p| json!({ "message": p.message, "code": p.code, "failed": p.failed })),
            "link": {
                "page": s.link.page,
                "choices": s.link.choices.iter().map(|c| json!({ "host": c.host, "url": c.url, "reach": c.reach, "warns": c.warns })).collect::<Vec<_>>(),
                "until": s.link.until, "added": s.link.added, "error": s.link.error,
            },
        })
    })
}

/// Begins anew; what the form before was waiting for is stopped.
fn begin(id: &str, open: bool) -> u64 {
    let (epoch, waiting) = with(|s| {
        let waiting = s.setup.take().filter(|p| p.failed.is_empty());
        *s = State { open, id: id.to_string(), loading: open, epoch: s.epoch + 1, version: s.version + 1, ..State::default() };
        (s.epoch, waiting)
    });
    if let (Some(setup), Some(account)) = (waiting, home_bridge::signed_in_as()) {
        home_bridge::spawn(async move { stop(&account, &setup).await });
    }
    epoch
}

async fn stop(account: &SignedIn, setup: &Setup) {
    let _ = account.request_text(Method::DELETE, &setup.path(), None).await;
}

/// The form is shown: "" to add a computer, else the one of another type to
/// change.
pub fn open(id: &str) {
    let Some(account) = home_bridge::signed_in_as() else { return };
    let epoch = begin(id, true);
    let id = id.to_string();
    if id.is_empty() {
        home_bridge::spawn(offer_link(account.clone(), epoch));
    }
    home_bridge::spawn(async move {
        // (An older server has no other types: only its own are added then.)
        let through = match account.request_text(Method::GET, "/api/connectors", None).await {
            Ok((status, body)) if (200..300).contains(&status) => Ok(serde_json::from_str(&body).unwrap_or(json!([]))),
            Ok((status, body)) if says_signed_out(status, &body) => return home_bridge::ended_by_server(&account),
            Ok(_) => Ok(json!([])),
            Err(_) => Err(MSG_NO_SERVER),
        };
        let source = if id.is_empty() {
            Ok(Value::Null)
        } else {
            match account.request_text(Method::GET, "/api/sources", None).await {
                Ok((status, body)) if (200..300).contains(&status) => source_in(&body, &id).ok_or(MSG_NOT_THERE),
                Ok(_) => Err(MSG_NOT_THERE),
                Err(_) => Err(MSG_NO_SERVER),
            }
        };
        of(epoch, |s| {
            s.loading = false;
            match (through, source) {
                (Ok(through), Ok(source)) => (s.through, s.source) = (through, source),
                (Err(why), _) | (_, Err(why)) => s.load_error = why.to_string(),
            }
        });
    });
}

fn source_in(body: &str, id: &str) -> Option<Value> {
    let (host, source) = hosts::split_key(id);
    let list: Vec<Value> = serde_json::from_str(body).ok()?;
    list.into_iter().find(|s| s["host_id"] == json!(host) && Some(s["id"].as_str().unwrap_or("")) == source)
}

/// The form is closed: a set-up that waits is stopped there.
pub fn close() {
    begin("", false);
}

/// What is asked of the server: the path, its body, and the computer it is
/// added through. `id` is the one being changed.
fn request(id: &str, given: &Value) -> Option<(Method, String, Value, String)> {
    let text = |key: &str| given[key].as_str().unwrap_or("").trim().to_string();
    let values = || if given["values"].is_object() { given["values"].clone() } else { json!({}) };
    if !id.is_empty() {
        let (host, source) = hosts::split_key(id);
        let path = format!("/api/hosts/{}/sources/{}", encode_segment(host), encode_segment(source?));
        // No "group": it stays one computer with those it is one with.
        return Some((Method::PUT, path, json!({ "name": text("name"), "values": values() }), String::new()));
    }
    if text("type").is_empty() {
        let password = Some(text("password")).filter(|p| !p.is_empty());
        let name = Some(text("name")).filter(|n| !n.is_empty());
        return Some((Method::POST, "/api/hosts/address".into(), json!({ "address": text("address"), "password": password, "name": name }), String::new()));
    }
    let host = Some(text("through")).filter(|h| !h.is_empty())?;
    let path = format!("/api/hosts/{}/sources", encode_segment(&host));
    Some((Method::POST, path, json!({ "name": text("name"), "connector": text("type"), "values": values() }), host))
}

#[derive(Debug, PartialEq)]
enum Came {
    Done,
    Setup(Setup),
    Refused(String),
    SignedOut,
}

fn came(status: u16, body: &str, host: &str, failed: &str) -> Came {
    let said: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let text = |key: &str| said[key].as_str().unwrap_or("").to_string();
    match status {
        202 if !host.is_empty() => match text("setup") {
            id if id.is_empty() => Came::Refused(failed.into()),
            id => Came::Setup(Setup { host: host.into(), id, message: text("message"), code: text("code"), failed: String::new() }),
        },
        200..=299 => Came::Done,
        _ if says_signed_out(status, body) => Came::SignedOut,
        _ => Came::Refused(hosts::refusal_text(body).unwrap_or_else(|| failed.to_string())),
    }
}

/// Adds or changes it; `given` (JSON) is what was filled in.
pub fn save(given: &str) {
    let given: Value = serde_json::from_str(given).unwrap_or(Value::Null);
    let Some(account) = home_bridge::signed_in_as() else { return };
    let begun = with(|s| {
        if !s.open || s.busy || s.done || s.loading || s.setup.is_some() {
            return None;
        }
        let request = request(&s.id, &given)?;
        s.busy = true;
        s.error.clear();
        s.version += 1;
        Some((request, if s.id.is_empty() { MSG_NOT_ADDED } else { MSG_NOT_SAVED }, s.epoch))
    });
    let Some(((method, path, body, host), failed, epoch)) = begun else { return };
    home_bridge::spawn(async move {
        let came = match account.request_text_within(method, &path, Some(&body), ANSWER_WITHIN).await {
            Ok((status, body)) => came(status, &body, &host, failed),
            Err(e) => {
                tracing::warn!("A computer could not be added or changed: {}", e.message);
                Came::Refused(MSG_NO_SERVER.to_string())
            }
        };
        match came {
            Came::SignedOut => {
                of(epoch, |s| s.busy = false);
                home_bridge::ended_by_server(&account);
            }
            Came::Refused(why) => {
                let shown = of(epoch, |s| (s.busy, s.error) = (false, why.clone()));
                if !shown {
                    home_bridge::say_error(&why);
                }
            }
            Came::Done => {
                of(epoch, |s| (s.busy, s.done) = (false, true));
                home_bridge::list_again();
                if path == "/api/hosts/address" {
                    // The server's connection to it takes a moment.
                    tokio::time::sleep(Duration::from_millis(2500)).await;
                    home_bridge::list_again();
                }
            }
            Came::Setup(setup) => {
                if of(epoch, |s| (s.busy, s.setup) = (false, Some(setup.clone()))) {
                    follow(account, setup, epoch).await;
                } else {
                    // Closed before the answer came.
                    stop(&account, &setup).await;
                }
            }
        }
    });
}

#[derive(Debug, PartialEq)]
enum Step {
    Pending(String, String),
    Done,
    Failed(String),
    /// Not known now: asked again, unless that goes on.
    Missed(String),
    SignedOut,
}

fn step(status: u16, body: &str) -> Step {
    let said: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let text = |key: &str| said[key].as_str().unwrap_or("").to_string();
    match (status, said["state"].as_str().unwrap_or("")) {
        (200..=299, "done") => Step::Done,
        (200..=299, "failed") => Step::Failed(Some(text("error")).filter(|e| !e.is_empty()).unwrap_or_else(|| MSG_NOT_ADDED.into())),
        (200..=299, "pending") => Step::Pending(text("message"), text("code")),
        (404, _) => Step::Failed(MSG_SETUP_GONE.into()),
        _ if says_signed_out(status, body) => Step::SignedOut,
        _ => Step::Missed(hosts::refusal_text(body).filter(|_| status >= 400).unwrap_or_else(|| MSG_NOT_ADDED.into())),
    }
}

/// Asks about a set-up (a PIN to be entered at the other computer) until it
/// is over or the form is closed.
async fn follow(account: SignedIn, setup: Setup, epoch: u64) {
    let mut misses = 0;
    loop {
        tokio::time::sleep(SETUP_EVERY).await;
        if with(|s| s.epoch != epoch) {
            return;
        }
        let mut step = match account.request_text(Method::GET, &setup.path(), None).await {
            Ok((status, body)) => step(status, &body),
            Err(_) => Step::Missed(MSG_NO_SERVER.into()),
        };
        if let Step::Missed(why) = &step {
            misses += 1;
            if misses < SETUP_MISSES {
                continue;
            }
            step = Step::Failed(why.clone());
        }
        match step {
            Step::Pending(message, code) => {
                misses = 0;
                let changed = with(|s| s.epoch == epoch && s.setup.as_ref().is_some_and(|p| p.message != message || p.code != code));
                if changed {
                    of(epoch, |s| s.setup = Some(Setup { message, code, ..setup.clone() }));
                }
            }
            Step::Done => {
                of(epoch, |s| (s.setup, s.done) = (None, true));
                return home_bridge::list_again();
            }
            Step::Failed(why) => {
                of(epoch, |s| s.setup = Some(Setup { failed: why, message: String::new(), code: String::new(), ..setup.clone() }));
                return;
            }
            Step::SignedOut => return home_bridge::ended_by_server(&account),
            Step::Missed(_) => {}
        }
    }
}

// ------------------------------------------- the link for a Lunaris computer

/// What the web page calls the tokens it makes by itself: one nobody used
/// yet is taken again, by either (AdminInstallAgents.tsx).
const LINK_LABEL: &str = "Add computer";
const LINK_HOURS: i64 = 24;
/// One with less time left than this is not offered again.
const LINK_LEFT: i64 = 6 * 3600;
const LINK_EVERY: Duration = Duration::from_secs(3);
const TOKENS: &str = "/api/admin/install-tokens";
const LUNADESK: &str = "/api/admin/server/lunadesk";
const MSG_NO_LINK: &str = "Could not make the link";
const MSG_OLD_SERVER: &str = "This server is too old to make a link: update it, or add the computer by its address.";

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The server's "2026-12-30 11:48:41" (UTC) in seconds since 1970.
fn seconds(at: &str) -> Option<i64> {
    let n: Vec<i64> = at.trim_end_matches('Z').split(['-', ' ', 'T', ':', '.']).take(6).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [year, month, day, hour, minute, second] = n[..] else { return None };
    // Days from civil, with March as the first month.
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// The token of a link made before that nobody used yet.
fn unused(list: &Value, now: i64) -> Option<String> {
    list["tokens"].as_array()?.iter().find_map(|t| {
        let left = seconds(t["expires_at"].as_str()?)? - now;
        let ours = t["label"] == json!(LINK_LABEL) && t["uses"] == json!(0) && t["max_uses"] == json!(1) && t["has_command"] == json!(true);
        (ours && t["revoked"] == json!(false) && left >= LINK_LEFT).then(|| t["id"].as_str().map(str::to_string))?
    })
}

fn host_of(origin: &str) -> String {
    url::Url::parse(origin).ok().and_then(|u| u.host_str().map(|h| h.trim_matches(['[', ']']).to_ascii_lowercase())).unwrap_or_default()
}

/// Who opens an address: "none" but the server itself, those on its
/// "network", or "anywhere".
fn reach(origin: &str) -> &'static str {
    let host = host_of(origin);
    match host.parse::<std::net::IpAddr>() {
        Ok(ip) if ip.is_loopback() => "none",
        Ok(std::net::IpAddr::V4(ip)) => {
            // (100.64.0.0/10: a VPN's own, or a provider's.)
            let shared = ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]);
            if ip.is_private() || ip.is_link_local() || shared { "network" } else { "anywhere" }
        }
        Ok(std::net::IpAddr::V6(ip)) => if ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80 { "network" } else { "anywhere" },
        Err(_) if host == "localhost" => "none",
        Err(_) if !host.contains('.') || host.ends_with(".local") => "network",
        Err(_) => "anywhere",
    }
}

/// One way to the server for the link: which of its addresses the computer
/// to add reaches, only the person knows.
#[derive(Clone, Debug, Default, PartialEq)]
struct Choice {
    host: String,
    url: String,
    reach: &'static str,
    /// The browser there warns: the certificate is the server's own.
    warns: bool,
}

/// The addresses the link can be made with. The person picks between those
/// for the server's own networks ("network", "none") and the public ones
/// ("anywhere"): only they know where the computer to add is.
fn choices(base: &str, lunadesk: &Value, install: &Value, code: &str) -> Vec<Choice> {
    let own_certificate = install["cert_sha256"].is_string() || install["others"]["cert_sha256"].is_string();
    let choice = |origin: &str| {
        let (origin, reach) = (origin.trim_end_matches('/'), reach(origin));
        Choice { host: host_of(origin), url: format!("{origin}/a/{code}"), reach, warns: own_certificate && reach != "anywhere" && origin.starts_with("https:") }
    };
    let public = lunadesk["url"].as_str().filter(|u| !u.is_empty() && lunadesk["linked"] == json!(true) && lunadesk["phase"] == json!("connected"));
    let others = install["others"]["origins"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let mut out: Vec<Choice> = Vec::new();
    for origin in public.into_iter().chain(std::iter::once(base)).chain(others).filter(|o| reach(o) != "none") {
        let one = choice(origin);
        if !out.iter().any(|c| c.host == one.host) {
            out.push(one);
        }
    }
    if out.is_empty() { vec![choice(base)] } else { out }
}

/// Makes the link (or takes the one from before) and watches who joins.
async fn offer_link(account: SignedIn, epoch: u64) {
    let link = match make_link(&account).await {
        Ok(link) => link,
        Err(None) => return home_bridge::ended_by_server(&account),
        Err(Some(why)) => Link { error: why, ..Link::default() },
    };
    let token = link.token.clone();
    if !of(epoch, |s| s.link = link) || token.is_empty() {
        return;
    }
    loop {
        tokio::time::sleep(LINK_EVERY).await;
        if with(|s| s.epoch != epoch || s.link.token != token) {
            return;
        }
        // (Not reached for a moment: looked at again.)
        let Ok((200, body)) = account.request_text(Method::GET, TOKENS, None).await else { continue };
        let added = joined(&serde_json::from_str(&body).unwrap_or(Value::Null), &token);
        if !added.is_empty() {
            of(epoch, |s| if s.link.token == token { s.link.added = added });
            return home_bridge::list_again();
        }
        // Remote access turned on meanwhile: its link comes by itself.
        let private = with(|s| s.link.choices.iter().all(|c| c.reach != "anywhere").then(|| s.link.clone()));
        if let Some(link) = private {
            let Ok((200, body)) = account.request_text(Method::GET, LUNADESK, None).await else { continue };
            let now = choices(&link.page, &serde_json::from_str(&body).unwrap_or(Value::Null), &link.install, &link.code);
            if now != link.choices {
                of(epoch, |s| if s.link.token == token { s.link.choices = now });
            }
        }
    }
}

fn joined(list: &Value, token: &str) -> Vec<String> {
    let tokens = list["tokens"].as_array().map(Vec::as_slice).unwrap_or_default();
    let computers = tokens.iter().find(|t| t["id"] == json!(token)).and_then(|t| t["computers"].as_array());
    computers.into_iter().flatten().filter_map(|c| c["name"].as_str().or(c["id"].as_str())).map(str::to_string).collect()
}

/// Err(None): no longer signed in.
async fn make_link(account: &SignedIn) -> Result<Link, Option<String>> {
    let ask = |method: Method, path: String, body: Option<Value>| async move {
        match account.request_text(method, &path, body.as_ref()).await {
            Ok((status, text)) if says_signed_out(status, &text) => Err(None),
            Ok((status, text)) if (200..300).contains(&status) => Ok(serde_json::from_str::<Value>(&text).unwrap_or(Value::Null)),
            Ok((_, text)) => Err(Some(hosts::refusal_text(&text).unwrap_or_else(|| MSG_NO_LINK.to_string()))),
            Err(_) => Err(Some(MSG_NO_SERVER.to_string())),
        }
    };
    let list = ask(Method::GET, TOKENS.into(), None).await?;
    let before = match unused(&list, now()) {
        Some(id) => ask(Method::GET, format!("/api/admin/install-tokens/{}/command", encode_segment(&id)), None).await.ok(),
        None => None,
    };
    let token = match before {
        Some(token) => token,
        None => ask(Method::POST, TOKENS.into(), Some(json!({ "label": LINK_LABEL, "valid_hours": LINK_HOURS, "max_uses": 1 }))).await?,
    };
    let code = token["add_code"].as_str().filter(|c| !c.is_empty()).ok_or_else(|| Some(MSG_OLD_SERVER.to_string()))?;
    // (An older server has no remote access to tell of.)
    let lunadesk = ask(Method::GET, LUNADESK.into(), None).await.unwrap_or(Value::Null);
    let page = hosts::http_base(&account.base_url).unwrap_or_default();
    Ok(Link {
        token: token["id"].as_str().unwrap_or("").to_string(),
        choices: choices(&page, &lunadesk, &token["install"], code),
        page,
        install: token["install"].clone(),
        code: code.to_string(),
        until: token["expires_at"].as_str().and_then(seconds).unwrap_or(0),
        ..Link::default()
    })
}

/// Another link, once a computer came with this one or it was not made.
pub fn another_link() {
    let Some(account) = home_bridge::signed_in_as() else { return };
    let epoch = with(|s| {
        if !s.open || !s.id.is_empty() || (s.link.added.is_empty() && s.link.error.is_empty()) {
            return None;
        }
        s.link = Link::default();
        s.version += 1;
        Some(s.epoch)
    });
    if let Some(epoch) = epoch {
        home_bridge::spawn(offer_link(account, epoch));
    }
}

/// After a set-up that failed: the form again, as it was filled in.
pub fn again() {
    with(|s| {
        if s.setup.as_ref().is_some_and(|p| !p.failed.is_empty()) {
            s.setup = None;
            s.version += 1;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_of_the_server() {
        let (method, path, body, _) = request("", &json!({ "type": "", "address": " 10.0.0.9 ", "password": "", "name": " " })).unwrap();
        assert_eq!((method, path.as_str()), (Method::POST, "/api/hosts/address"));
        assert_eq!(body, json!({ "address": "10.0.0.9", "password": null, "name": null }));

        let given = json!({ "type": "vnc", "through": "address:10.0.0.7:8091", "name": " NAS ", "values": { "host": "10.0.0.5", "password": " with spaces " } });
        let (method, path, body, host) = request("", &given).unwrap();
        assert_eq!((method, path.as_str(), host.as_str()), (Method::POST, "/api/hosts/address%3A10.0.0.7%3A8091/sources", "address:10.0.0.7:8091"));
        assert_eq!(body, json!({ "name": "NAS", "connector": "vnc", "values": { "host": "10.0.0.5", "password": " with spaces " } }));
        assert!(request("", &json!({ "type": "vnc", "name": "NAS" })).is_none(), "through none");

        let (method, path, body, _) = request("h1/nas 1", &json!({ "name": "NAS 2", "values": { "port": "" } })).unwrap();
        assert_eq!((method, path.as_str()), (Method::PUT, "/api/hosts/h1/sources/nas%201"));
        assert_eq!(body, json!({ "name": "NAS 2", "values": { "port": "" } }), "nothing about its group");
        assert!(request("h1", &json!({ "name": "x" })).is_none(), "a Lunaris computer is not changed here");
    }

    #[test]
    fn what_the_answer_means() {
        assert_eq!(came(200, r#"{"id":"a"}"#, "h", "x"), Came::Done);
        let Came::Setup(setup) = came(202, r#"{"setup":"su-1","message":"Enter this PIN","code":"4711"}"#, "h", "x") else { panic!() };
        assert_eq!((setup.path().as_str(), setup.code.as_str()), ("/api/hosts/h/sources/setup/su-1", "4711"));
        assert_eq!(came(202, "{}", "h", "x"), Came::Refused("x".into()));
        assert_eq!(came(422, r#"{"error":"Address is required"}"#, "h", "x"), Came::Refused("Address is required".into()));
        assert_eq!(came(502, "<html>", "h", "x"), Came::Refused("x".into()));
    }

    #[test]
    fn the_steps_of_a_set_up() {
        assert_eq!(step(200, r#"{"state":"pending","message":"m","code":null}"#), Step::Pending("m".into(), String::new()));
        assert_eq!(step(200, r#"{"state":"done","id":"a"}"#), Step::Done);
        assert_eq!(step(200, r#"{"state":"failed","error":"Wrong PIN"}"#), Step::Failed("Wrong PIN".into()));
        assert_eq!(step(404, "{}"), Step::Failed(MSG_SETUP_GONE.into()));
        assert!(matches!(step(409, r#"{"error":"That computer is offline"}"#), Step::Missed(why) if why == "That computer is offline"));
    }

    #[test]
    fn the_time_a_link_ends() {
        assert_eq!(seconds("1970-01-01 00:00:00"), Some(0));
        assert_eq!(seconds("2024-02-29 12:00:01"), Some(1_709_208_001));
        assert_eq!(seconds("2026-12-30T11:48:41Z"), Some(1_798_631_321));
        assert_eq!(seconds("soon"), None);
    }

    #[test]
    fn an_unused_link_is_taken_again() {
        let now = seconds("2026-12-29 12:00:00").unwrap();
        let token = |id: &str, change: Value| {
            let mut t = json!({ "id": id, "label": "Add computer", "uses": 0, "max_uses": 1, "has_command": true, "revoked": false, "expires_at": "2026-12-30 12:00:00", "computers": [] });
            change.as_object().unwrap().iter().for_each(|(k, v)| t[k] = v.clone());
            t
        };
        let not = [json!({ "label": "Office" }), json!({ "uses": 1 }), json!({ "max_uses": 5 }), json!({ "revoked": true }), json!({ "has_command": false }), json!({ "expires_at": "2026-12-29 13:00:00" })];
        for change in not {
            assert_eq!(unused(&json!({ "tokens": [token("a", change.clone())] }), now), None, "{change}");
        }
        assert_eq!(unused(&json!({ "tokens": [token("a", json!({ "uses": 1 })), token("b", json!({}))] }), now).as_deref(), Some("b"));
        let list = json!({ "tokens": [token("a", json!({ "computers": [{ "id": "h", "name": "Den" }] })), token("b", json!({}))] });
        assert_eq!(joined(&list, "a"), ["Den"]);
        assert!(joined(&list, "b").is_empty() && joined(&list, "c").is_empty());
    }

    #[test]
    fn the_address_a_link_is_made_with() {
        let hosts = |c: Vec<Choice>| c.into_iter().map(|c| c.url).collect::<Vec<_>>();
        let on = json!({ "linked": true, "phase": "connected", "url": "https://noble-orchid.lunadesk.link/" });
        let both = choices("https://10.10.0.14:8443", &on, &Value::Null, "C");
        assert_eq!(both.iter().map(|c| c.reach).collect::<Vec<_>>(), ["anywhere", "network"]);
        assert_eq!(hosts(both), ["https://noble-orchid.lunadesk.link/a/C", "https://10.10.0.14:8443/a/C"]);
        // Only on the network: the person says which address.
        let away = json!({ "linked": true, "phase": "connecting", "url": "https://noble-orchid.lunadesk.link" });
        let token = json!({ "cert_sha256": "ab", "others": { "origins": ["https://10.10.0.14:8443", "https://192.168.10.27:8443", "https://127.0.0.1:8443"] } });
        let two = choices("https://10.10.0.14:8443", &away, &token, "C");
        assert!(two.iter().all(|c| c.warns && c.reach == "network"));
        assert_eq!(hosts(two), ["https://10.10.0.14:8443/a/C", "https://192.168.10.27:8443/a/C"]);
        assert_eq!(hosts(choices("http://localhost:8090", &Value::Null, &token, "C"))[0], "https://10.10.0.14:8443/a/C");
        let only = choices("http://localhost:8090", &Value::Null, &Value::Null, "C");
        assert_eq!((only[0].reach, only[0].warns, only.len()), ("none", false, 1));
        for (origin, who) in [("http://localhost:8090", "none"), ("http://[::1]:8090", "none"), ("https://10.0.0.1", "network"), ("http://nas:8090", "network"), ("http://nas.local", "network"), ("http://100.100.1.2", "network"), ("http://[fd00::1]:1", "network"), ("https://a.lunadesk.link", "anywhere"), ("https://203.0.113.9", "anywhere")] {
            assert_eq!(reach(origin), who, "{origin}");
        }
    }

    #[test]
    fn the_one_being_changed() {
        let body = r#"[{"host_id":"h1","id":"a","name":"One"},{"host_id":"h2","id":"a","name":"Two","values":{"host":"10.0.0.5"}}]"#;
        assert_eq!(source_in(body, "h2/a").unwrap()["values"]["host"], json!("10.0.0.5"));
        assert!(source_in(body, "h3/a").is_none() && source_in(body, "h1").is_none());
    }
}

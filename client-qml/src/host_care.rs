//! What an administrator does with one of the server's computers from the
//! home window (qml/HostCare.qml), as on the web page: restart it or its
//! agent, update its agent, install its game mouse's driver, change the
//! address it was added by, reset its key, remove it. It is
//! `state()["care"]`:
//!
//!   { "id": "", "what": "", "busy": bool, "done": bool, "error": "",
//!     "others": <people a restart would cut off, to be asked about>,
//!     "server": "<the server's version, what an update installs>",
//!     "older": [ <the ids of the computers with an older agent> ] }

use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::Method;
use serde_json::{json, Value};

use crate::account::SignedIn;
use crate::home_bridge;
use crate::hosts::{self, Host};

const MSG_NO_SERVER: &str = "Could not reach the server";
const MSG_OFFLINE: &str = "That computer is offline.";
/// The server's version is asked again after this (it may be updated).
const SERVER_EVERY: Duration = Duration::from_secs(600);

#[derive(Default)]
struct State {
    id: String,
    what: String,
    busy: bool,
    done: bool,
    error: String,
    others: u64,
    /// The server's version and the server it is of.
    server: String,
    server_of: String,
    server_at: Option<Instant>,
    epoch: u64,
    version: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut lock = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(lock.get_or_insert_with(State::default))
}

pub fn version() -> u64 {
    with(|s| s.version)
}

/// Whether the agent of `host` is older than the server.
fn is_older(host: &Host, server: &str) -> bool {
    !server.is_empty() && !host.version.is_empty() && updater::version::is_newer(&host.version, server)
}

pub fn state(hosts: &[Host]) -> Value {
    with(|s| {
        json!({
            "id": s.id, "what": s.what, "busy": s.busy, "done": s.done, "error": s.error, "others": s.others, "server": s.server,
            "older": hosts.iter().filter(|h| is_older(h, &s.server)).map(|h| &h.id).collect::<Vec<_>>(),
        })
    })
}

/// Reads the server's version, now and then.
pub fn look() {
    let Some(account) = home_bridge::signed_in_as().filter(|a| a.role == "admin") else { return };
    let due = with(|s| {
        if s.server_of != account.base_url {
            s.server.clear();
            s.server_of = account.base_url.clone();
            s.server_at = None;
        }
        let due = s.server_at.is_none_or(|at| at.elapsed() >= SERVER_EVERY);
        if due {
            s.server_at = Some(Instant::now());
        }
        due
    });
    if !due {
        return;
    }
    home_bridge::spawn(async move {
        let Ok((200, said)) = account.request(Method::GET, "/api/server/info", None).await else {
            return with(|s| s.server_at = None);
        };
        with(|s| {
            let server = said["version"].as_str().unwrap_or("");
            if s.server_of == account.base_url && s.server != server {
                s.server = server.to_string();
                s.version += 1;
            }
        });
    });
}

/// `what` is going to be asked about the computer `id`; "" no more. What is
/// being done goes on.
pub fn open(id: &str, what: &str) {
    with(|s| {
        (s.id, s.what) = (id.to_string(), what.to_string());
        (s.busy, s.done, s.others) = (false, false, 0);
        s.error.clear();
        s.epoch += 1;
        s.version += 1;
    });
    look();
}

struct Request {
    method: Method,
    path: String,
    body: Option<Value>,
    /// The server answers when the computer has done it.
    within: Duration,
    failed: &'static str,
}

fn request(id: &str, what: &str, given: &Value) -> Option<Request> {
    let host = hosts::encode_segment(id);
    let ask = |method, path: String, body, seconds, failed| Some(Request { method, path, body, within: Duration::from_secs(seconds), failed });
    match what {
        "restart" => {
            let which = given["what"].as_str().filter(|w| matches!(*w, "computer" | "agent"))?;
            let body = json!({ "what": which, "confirm": given["confirm"] == json!(true) });
            ask(Method::POST, format!("/api/hosts/{host}/restart"), Some(body), 25, "Could not restart it")
        }
        // The computer downloads the release first.
        "update" => ask(Method::POST, format!("/api/admin/hosts/{host}/update"), None, 16 * 60, "The update could not be started."),
        "mouse" => ask(Method::POST, format!("/api/admin/hosts/{host}/game-mouse"), None, 5 * 60, "The game mouse driver could not be installed."),
        "address" => {
            let text = |key: &str| given[key].as_str().unwrap_or("").trim().to_string();
            // Without one the saved password stays.
            let password = Some(text("password")).filter(|p| !p.is_empty());
            let body = json!({ "address": text("address"), "password": password, "name": text("name") });
            ask(Method::PUT, format!("/api/admin/hosts/{host}/address"), Some(body), 15, "Could not save the computer")
        }
        "key" => ask(Method::POST, format!("/api/admin/hosts/{host}/reset-key"), None, 15, "Could not reset the key"),
        "remove" => {
            // One of another type goes from the computer it is reached through.
            let path = match hosts::split_key(id) {
                (host, Some(source)) => format!("/api/hosts/{}/sources/{}", hosts::encode_segment(host), hosts::encode_segment(source)),
                _ => format!("/api/hosts/{host}"),
            };
            ask(Method::DELETE, path, None, 30, "Could not remove the computer")
        }
        _ => None,
    }
}

/// Why it was not done: by the answer's code where the words here say more
/// than the server's (web/src/agentUpdate.ts `updateRefusalText`).
fn refusal(what: &str, body: &str, failed: &str) -> String {
    let said: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let code = said["code"].as_str().unwrap_or("");
    let ours = match (what, code) {
        ("update", "agent_too_old") => "That computer's agent is from before updates from here: update it once on that computer, and from then on this works.",
        ("update", "current") => "That computer's agent already is this server's version.",
        ("update", "timeout") => "That computer did not answer in time. The update may still be running there: look again in a few minutes.",
        ("update", "not_supported") => "That computer's agent cannot update itself (how it was installed), or the computer does not allow it.",
        ("update", "busy") => "An update is already being installed on that computer.",
        (_, "offline") => MSG_OFFLINE,
        _ => "",
    };
    if ours.is_empty() { hosts::refusal_text(body).unwrap_or_else(|| failed.to_string()) } else { ours.to_string() }
}

#[derive(Debug, PartialEq)]
enum Came {
    Done,
    /// So many other people are connected: asked first.
    Others(u64),
    Refused(String),
    SignedOut,
}

fn came(what: &str, status: u16, body: &str, failed: &str) -> Came {
    if (200..300).contains(&status) {
        return Came::Done;
    }
    if crate::account::says_signed_out(status, body) {
        return Came::SignedOut;
    }
    let said: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    match said["others"].as_u64().filter(|_| said["code"] == json!("others")) {
        Some(others) => Came::Others(others.max(1)),
        None => Came::Refused(refusal(what, body, failed)),
    }
}

async fn ask(account: &SignedIn, what: &str, request: Request) -> Came {
    match account.request_text_within(request.method, &request.path, request.body.as_ref(), request.within).await {
        Ok((status, body)) => came(what, status, &body, request.failed),
        Err(e) => {
            tracing::warn!("A computer's {what}: {}", e.message);
            Came::Refused(MSG_NO_SERVER.to_string())
        }
    }
}

/// Does what `open` was called for; `given` (JSON) is what it needs.
pub fn act(given: &str) {
    let given: Value = serde_json::from_str(given).unwrap_or(Value::Null);
    let Some(account) = home_bridge::signed_in_as() else { return };
    let begun = with(|s| {
        if s.busy || s.done || s.id.is_empty() {
            return None;
        }
        let request = request(&s.id, &s.what, &given)?;
        (s.busy, s.others) = (true, 0);
        s.error.clear();
        s.version += 1;
        Some((request, s.what.clone(), s.epoch))
    });
    let Some((request, what, epoch)) = begun else { return };
    home_bridge::spawn(async move {
        let came = ask(&account, &what, request).await;
        if came == Came::SignedOut {
            home_bridge::ended_by_server(&account);
        }
        let done = came == Came::Done;
        let unseen = with(|s| {
            if s.epoch != epoch {
                // The window was closed meanwhile.
                return if let Came::Refused(why) = came { Some(why) } else { None };
            }
            s.busy = false;
            s.done = done;
            match came {
                Came::Others(others) => s.others = others,
                Came::Refused(why) => s.error = why,
                Came::Done | Came::SignedOut => {}
            }
            s.version += 1;
            None
        });
        if let Some(why) = unseen {
            home_bridge::say_error(&why);
        }
        if done {
            home_bridge::list_again();
            if what == "address" {
                // The new connection takes a moment.
                tokio::time::sleep(Duration::from_millis(2500)).await;
                home_bridge::list_again();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_of_the_server() {
        let r = request("address:10.0.0.7:8091", "restart", &json!({ "what": "agent" })).unwrap();
        assert_eq!((r.method, r.path.as_str(), r.body), (Method::POST, "/api/hosts/address%3A10.0.0.7%3A8091/restart", Some(json!({ "what": "agent", "confirm": false }))));
        assert!(request("a", "restart", &json!({ "what": "everything" })).is_none());
        assert!(request("a", "", &Value::Null).is_none());
        let r = request("a", "remove", &Value::Null).unwrap();
        assert_eq!((r.method, r.path.as_str()), (Method::DELETE, "/api/hosts/a"));
        assert_eq!(request("a/nas-1", "remove", &Value::Null).unwrap().path, "/api/hosts/a/sources/nas-1");
        let r = request("a", "address", &json!({ "address": " 10.0.0.9 ", "password": " ", "name": "" })).unwrap();
        assert_eq!(r.body, Some(json!({ "address": "10.0.0.9", "password": null, "name": "" })), "the saved password stays");
        assert!(request("a", "update", &Value::Null).unwrap().within > Duration::from_secs(15 * 60), "longer than the server waits");
    }

    #[test]
    fn what_the_answer_means() {
        assert_eq!(came("restart", 200, "{}", "x"), Came::Done);
        assert_eq!(came("restart", 409, r#"{"error":"Other people are connected to this computer.","code":"others","others":2}"#, "x"), Came::Others(2));
        assert_eq!(came("restart", 409, r#"{"error":"That computer is offline.","code":"offline"}"#, "x"), Came::Refused(MSG_OFFLINE.into()));
        assert!(matches!(came("update", 409, r#"{"error":"Too old","code":"agent_too_old"}"#, "x"), Came::Refused(why) if why.contains("update it once")));
        assert_eq!(came("mouse", 502, "<html>", "failed"), Came::Refused("failed".into()));
    }

    #[test]
    fn an_older_agent_is_known() {
        let host = |version: &str| Host { version: version.into(), ..Host::of_source(&serde_json::from_value(json!({ "host_id": "a", "id": "b" })).unwrap()) };
        assert!(is_older(&host("0.12.1"), "0.12.2"));
        assert!(!is_older(&host("0.12.2"), "0.12.2") && !is_older(&host("0.13.0"), "0.12.2"));
        assert!(!is_older(&host(""), "0.12.2") && !is_older(&host("0.12.1"), ""));
    }
}

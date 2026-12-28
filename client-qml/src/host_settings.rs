//! A computer's own settings (its agent's: how connections are accepted,
//! direct access, clipboard and files, RustDesk, capture), and its name, as
//! an administrator of the server changes them from the home window
//! (qml/HostSettings.qml), the same as on the web page
//! (web/src/components/ComputerSettingsDialog.tsx).
//!
//! The server asks the computer's agent each time
//! (server/src/host_settings.rs); nothing is kept here but what the dialog
//! shows, and that only while it is open. It is `state()["computer"]`:
//!
//!   { "id": "", "busy": bool, "loadError": "", "error": "", "notice": "",
//!     "values": {…} | null, "password": "" | null }

use std::sync::Mutex;

use reqwest::Method;
use serde_json::{json, Value};

use crate::account::SignedIn;
use crate::home_bridge;
use crate::hosts;

const MSG_LOAD_FAILED: &str = "Could not load the settings of this computer";
const MSG_SAVE_FAILED: &str = "Could not save the settings";
const MSG_PASSWORD_FAILED: &str = "Could not change the password";
const MSG_RENAME_FAILED: &str = "Could not rename the computer";
const MSG_NO_SERVER: &str = "Could not reach the server";
const MSG_SAVED: &str = "Saved. The computer applied them; sessions on it were ended.";
const MSG_NEW_RANDOM: &str = "A new random password is set. Show it to see it.";
const MSG_NEW_PASSWORD: &str = "The new password is set.";

#[derive(Default)]
struct State {
    /// The computer whose settings are open, "" for none.
    id: String,
    busy: bool,
    load_error: String,
    error: String,
    notice: String,
    values: Option<Value>,
    /// The access password, only while it is shown.
    password: Option<String>,
    /// Another one each time the dialog is opened or closed: an answer that
    /// belongs to an earlier one is dropped.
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

pub fn state() -> Value {
    with(|s| {
        json!({
            "id": s.id, "busy": s.busy, "loadError": s.load_error, "error": s.error, "notice": s.notice,
            "values": s.values, "password": s.password,
        })
    })
}

/// What a request came to: the answer's JSON, or why not. `Err(None)`: the
/// server ended the sign-in (the home shows that).
type Answer = Result<Value, Option<String>>;

fn answer_of(status: u16, body: &str, fallback: &str) -> Answer {
    if (200..300).contains(&status) {
        return Ok(serde_json::from_str(body).unwrap_or(Value::Null));
    }
    if crate::account::says_signed_out(status, body) {
        return Err(None);
    }
    Err(Some(hosts::refusal_text(body).unwrap_or_else(|| fallback.to_string())))
}

pub(crate) fn path(id: &str, rest: &str) -> String {
    format!("/api/admin/hosts/{}/{rest}", hosts::encode_segment(id))
}

pub(crate) async fn ask(account: &SignedIn, method: Method, path: &str, body: Option<Value>, fallback: &str) -> Answer {
    match account.request_text(method, path, body.as_ref()).await {
        Ok((status, text)) => {
            let answer = answer_of(status, &text, fallback);
            if matches!(answer, Err(None)) {
                home_bridge::ended_by_server(account);
            }
            answer
        }
        Err(e) => {
            tracing::warn!("A computer's settings: {}", e.message);
            Err(Some(MSG_NO_SERVER.to_string()))
        }
    }
}

/// Begins a request for the dialog that is open: its computer and epoch.
fn begin() -> Option<(String, u64)> {
    with(|s| {
        if s.id.is_empty() || s.busy {
            return None;
        }
        s.busy = true;
        s.error.clear();
        s.notice.clear();
        s.version += 1;
        Some((s.id.clone(), s.epoch))
    })
}

/// Its answer is put in, unless the dialog is another one by now.
fn finish(epoch: u64, f: impl FnOnce(&mut State)) {
    with(|s| {
        if s.epoch != epoch {
            return;
        }
        s.busy = false;
        f(s);
        s.version += 1;
    });
}

/// The settings of the computer `id` are looked at.
pub fn open(id: &str) {
    with(|s| *s = State { id: id.to_string(), epoch: s.epoch + 1, version: s.version + 1, ..Default::default() });
    load();
}

pub fn close() {
    with(|s| *s = State { epoch: s.epoch + 1, version: s.version + 1, ..Default::default() });
}

pub fn load() {
    let Some(account) = home_bridge::signed_in_as() else { return };
    let Some((id, epoch)) = begin() else { return };
    home_bridge::spawn(async move {
        let answer = ask(&account, Method::GET, &path(&id, "settings"), None, MSG_LOAD_FAILED).await;
        finish(epoch, |s| match answer {
            Ok(values) => {
                s.load_error.clear();
                s.values = Some(values);
            }
            Err(why) => s.load_error = why.unwrap_or_default(),
        });
    });
}

/// Only what changed is sent (`AgentSettingsChange`), as JSON.
pub fn save(changes: &str) {
    let Ok(changes @ Value::Object(_)) = serde_json::from_str::<Value>(changes) else { return };
    let Some(account) = home_bridge::signed_in_as() else { return };
    let Some((id, epoch)) = begin() else { return };
    home_bridge::spawn(async move {
        let answer = ask(&account, Method::PUT, &path(&id, "settings"), Some(changes), MSG_SAVE_FAILED).await;
        finish(epoch, |s| match answer {
            Ok(values) => {
                s.values = Some(values);
                s.notice = MSG_SAVED.to_string();
            }
            Err(why) => s.error = why.unwrap_or_default(),
        });
    });
}

/// The access password: `action` "show", "hide", "random", or "set" with
/// the new one.
pub fn password(action: &str, value: &str) {
    if action == "hide" {
        with(|s| {
            s.password = None;
            s.version += 1;
        });
        return;
    }
    let body = match action {
        "show" | "random" => json!({ "action": action }),
        "set" => json!({ "action": action, "password": value }),
        _ => return,
    };
    let action = action.to_string();
    let Some(account) = home_bridge::signed_in_as() else { return };
    let Some((id, epoch)) = begin() else { return };
    home_bridge::spawn(async move {
        let answer = ask(&account, Method::POST, &path(&id, "settings/password"), Some(body), MSG_PASSWORD_FAILED).await;
        finish(epoch, |s| match answer {
            Ok(said) if action == "show" => s.password = Some(said["password"].as_str().unwrap_or("").to_string()),
            Ok(said) => {
                // The new one is not sent back: it is shown when asked for.
                s.password = None;
                if let (Some(values), Some(has)) = (s.values.as_mut(), said["has_password"].as_bool()) {
                    values["has_password"] = json!(has);
                }
                s.notice = if action == "random" { MSG_NEW_RANDOM } else { MSG_NEW_PASSWORD }.to_string();
            }
            Err(why) => s.error = why.unwrap_or_default(),
        });
    });
}

/// Another name on the server; "" shows the computer's own again.
pub fn rename(id: &str, name: &str) {
    let Some(account) = home_bridge::signed_in_as() else { return };
    let (path, body) = (path(id, "name"), json!({ "name": name.trim() }));
    home_bridge::spawn(async move {
        match ask(&account, Method::PUT, &path, Some(body), MSG_RENAME_FAILED).await {
            Ok(_) => home_bridge::list_again(),
            Err(Some(why)) => home_bridge::say_error(&why),
            Err(None) => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_servers_words_are_shown_whatever_the_status() {
        let too_old = r#"{"error":"That computer is offline. Its settings can be changed while it is connected.","code":"offline"}"#;
        assert_eq!(answer_of(409, too_old, "x"), Err(Some("That computer is offline. Its settings can be changed while it is connected.".into())));
        assert_eq!(answer_of(504, r#"{"error":"Too old","code":"agent_too_old"}"#, "x"), Err(Some("Too old".into())));
        // A proxy's page is not the server's words.
        assert_eq!(answer_of(502, "<html>Bad gateway</html>", MSG_LOAD_FAILED), Err(Some(MSG_LOAD_FAILED.into())));
        assert_eq!(answer_of(200, r#"{"direct_port":8091}"#, "x").unwrap()["direct_port"], 8091);
    }

    // One test: the state is the process's.
    #[test]
    fn an_answer_for_a_dialog_closed_meanwhile_is_dropped() {
        with(|s| *s = State { id: "h1".into(), epoch: s.epoch + 1, version: s.version, ..Default::default() });
        let (id, epoch) = begin().unwrap();
        assert_eq!(id, "h1");
        assert!(begin().is_none(), "one request at a time");
        finish(epoch, |s| s.password = Some("secret".into()));
        assert_eq!(state()["password"], "secret");
        password("hide", "");
        assert_eq!(state()["password"], Value::Null);

        let (_, epoch) = begin().unwrap();
        let before = version();
        close();
        assert!(version() > before);
        finish(epoch, |s| s.password = Some("secret".into()));
        assert_eq!((state()["password"].clone(), state()["id"].clone()), (Value::Null, json!("")));
        assert!(begin().is_none(), "nothing is open");
    }

    #[test]
    fn an_id_stays_one_part_of_the_path() {
        assert_eq!(path("a/../b", "settings"), "/api/admin/hosts/a%2F..%2Fb/settings");
    }
}

//! The applications of a server's computer, each opened on its own from the
//! home window (qml/HostApps.qml): those set up there, and the windows open
//! there now, as on the web page (web/src/components/HostAppsDialog.tsx).
//! Administrators add, change and remove them.
//!
//! The server asks the computer's agent each time
//! (server/src/host_settings.rs `list_apps`, `get_apps`, `put_apps`). The
//! icons make it long, so the window reads it apart from `state()`, whose
//! `["apps"]` only says that it changed:
//!
//!   { "id": "", "busy": bool, "error": "", "loaded": bool, "supported": bool,
//!     "apps": [ { "id": 1, "name", "icon" } ],
//!     "windows": [ { "id": "window:1", "title", "name", "icon" } ],
//!     "setup": null (not asked) | { "apps": [AppConfigEntry], "suggestions": [AppSuggestion] },
//!     "saved": <counts the changes the computer took> }

use std::sync::Mutex;

use common::{AppConfigEntry, AppSuggestion};
use reqwest::Method;
use serde_json::{json, Value};

use crate::home_bridge;
use crate::host_settings::{ask, path};

const MSG_LIST_FAILED: &str = "Could not list the applications";
const MSG_LOAD_FAILED: &str = "Could not load the applications of this computer";
const MSG_SAVE_FAILED: &str = "Could not save the applications";

#[derive(Default)]
struct State {
    id: String,
    busy: bool,
    error: String,
    loaded: bool,
    supported: bool,
    apps: Vec<Value>,
    windows: Vec<Value>,
    setup: Option<Value>,
    saved: u64,
    /// As in host_settings.rs.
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

pub fn mark() -> Value {
    with(|s| json!({ "id": s.id, "version": s.version }))
}

pub fn state() -> Value {
    with(|s| {
        json!({
            "id": s.id, "busy": s.busy, "error": s.error, "loaded": s.loaded, "supported": s.supported,
            "apps": s.apps, "windows": s.windows, "setup": s.setup, "saved": s.saved,
        })
    })
}

/// A picture is an icon only as a PNG data URL (what the computer sends).
fn icon(of: &Value) -> &str {
    of.as_str().filter(|i| i.starts_with("data:image/png;base64,")).unwrap_or("")
}

pub fn is_window(id: &str) -> bool {
    id.strip_prefix("window:").is_some_and(|n| n.parse::<i64>().is_ok())
}

fn apps_of(list: &Value) -> Vec<Value> {
    let known = |a: &Value| Some(json!({ "id": a["id"].as_u64().filter(|id| *id > 0)?, "name": a["name"].as_str()?, "icon": icon(&a["icon"]) }));
    list.as_array().into_iter().flatten().filter_map(known).collect()
}

fn windows_of(list: &Value) -> Vec<Value> {
    let known = |w: &Value| {
        let id = w["id"].as_str().filter(|id| is_window(id))?;
        Some(json!({ "id": id, "title": w["title"].as_str()?, "name": w["name"].as_str().unwrap_or(""), "icon": icon(&w["icon"]) }))
    };
    list.as_array().into_iter().flatten().filter_map(known).collect()
}

/// What an administrator's list says (`GET`/`PUT /api/admin/hosts/{id}/apps`):
/// the applications as they are set up. The programs to add come with the
/// first one only.
fn setup_of(said: &Value, before: Option<&Value>) -> Value {
    let apps: Vec<AppConfigEntry> = serde_json::from_value(said["apps"].clone()).unwrap_or_default();
    let mut suggestions: Vec<AppSuggestion> = serde_json::from_value(said["suggestions"].clone()).unwrap_or_default();
    for one in &mut suggestions {
        one.icon = one.icon.take().filter(|i| i.starts_with("data:image/png;base64,"));
    }
    let suggestions = match before {
        Some(before) if suggestions.is_empty() => before["suggestions"].clone(),
        _ => json!(suggestions),
    };
    json!({ "apps": apps, "suggestions": suggestions })
}

/// The list as a person who opens one sees it, from the administrator's.
fn shown_of(said: &Value) -> Vec<Value> {
    let with_icon = |a: &Value| {
        let mut a = a.clone();
        a["icon"] = said["icons"][a["id"].to_string()].clone();
        a
    };
    apps_of(&Value::Array(said["apps"].as_array().into_iter().flatten().map(with_icon).collect()))
}

fn begin() -> Option<(String, u64)> {
    with(|s| {
        if s.id.is_empty() || s.busy {
            return None;
        }
        s.busy = true;
        s.error.clear();
        s.version += 1;
        Some((s.id.clone(), s.epoch))
    })
}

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

/// The applications of the computer `id` are looked at; "" no more.
pub fn open(id: &str) {
    with(|s| *s = State { id: id.to_string(), epoch: s.epoch + 1, version: s.version + 1, ..Default::default() });
    if !id.is_empty() {
        load();
    }
}

pub fn load() {
    let Some(account) = home_bridge::signed_in_as() else { return };
    let Some((id, epoch)) = begin() else { return };
    home_bridge::spawn(async move {
        let url = format!("/api/hosts/{}/apps", crate::hosts::encode_segment(&id));
        let answer = ask(&account, Method::GET, &url, None, MSG_LIST_FAILED).await;
        finish(epoch, |s| match answer {
            Ok(said) => {
                s.loaded = true;
                s.supported = said["supported"] == json!(true);
                s.apps = apps_of(&said["apps"]);
                s.windows = windows_of(&said["windows"]);
            }
            Err(why) => s.error = why.unwrap_or_default(),
        });
    });
}

/// For an administrator: the applications as they are set up, and the
/// programs there to add. `changed` (JSON, the whole list) saves it instead.
pub fn setup(changed: Option<&str>) {
    let body = match changed.map(serde_json::from_str::<Vec<AppConfigEntry>>) {
        None => None,
        Some(Ok(apps)) => Some(json!({ "apps": apps })),
        Some(Err(_)) => return,
    };
    let Some(account) = home_bridge::signed_in_as() else { return };
    let Some((id, epoch)) = begin() else { return };
    home_bridge::spawn(async move {
        let (method, fallback) = if body.is_some() { (Method::PUT, MSG_SAVE_FAILED) } else { (Method::GET, MSG_LOAD_FAILED) };
        let saving = body.is_some();
        let answer = ask(&account, method, &path(&id, "apps"), body, fallback).await;
        finish(epoch, |s| match answer {
            Ok(said) => {
                s.setup = Some(setup_of(&said, s.setup.as_ref()));
                if saving {
                    s.apps = shown_of(&said);
                    s.saved += 1;
                }
            }
            Err(why) => s.error = why.unwrap_or_default(),
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_can_be_opened_is_listed() {
        let apps = apps_of(&json!([{ "id": 3, "name": "Paint", "icon": "data:image/png;base64,AA" }, { "id": 0, "name": "x" }, { "id": 4, "name": "Y", "icon": "https://x/y.png" }, 5]));
        assert_eq!(apps, [json!({ "id": 3, "name": "Paint", "icon": "data:image/png;base64,AA" }), json!({ "id": 4, "name": "Y", "icon": "" })]);
        let windows = windows_of(&json!([{ "id": "window:12", "title": "a.txt", "name": "Notepad" }, { "id": "0", "title": "a screen" }, { "id": "window:x", "title": "b" }]));
        assert_eq!(windows, [json!({ "id": "window:12", "title": "a.txt", "name": "Notepad", "icon": "" })]);
        assert!(apps_of(&Value::Null).is_empty());
    }

    #[test]
    fn a_saved_list_keeps_the_programs_to_add() {
        let first = setup_of(&json!({ "apps": [], "suggestions": [{ "name": "Paint", "path": "p.exe", "icon": "javascript:x" }] }), None);
        assert_eq!((first["suggestions"][0]["name"].as_str(), first["suggestions"][0].get("icon")), (Some("Paint"), None));
        let said = json!({ "apps": [{ "id": 1, "name": "Paint", "path": "p.exe", "args": ["-a"], "process_names": [] }], "suggestions": [], "icons": { "1": "data:image/png;base64,AA" } });
        let next = setup_of(&said, Some(&first));
        assert_eq!((&next["suggestions"], &next["apps"][0]["args"]), (&first["suggestions"], &json!(["-a"])));
        assert_eq!(shown_of(&said), [json!({ "id": 1, "name": "Paint", "icon": "data:image/png;base64,AA" })]);
    }
}

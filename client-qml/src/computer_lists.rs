//! What a computer has to choose from in "Stream settings" of the home
//! window (qml/HostStream.qml): its screens and its encoders, and its GPU
//! and system to read.
//!
//! A computer of the server is asked when the settings are opened, as the
//! web page does (App.tsx, GetCapabilities). One called by its ID would need
//! its password for that, so what every computer said in its last session is
//! kept too (`computer_lists.json` beside `client_config.json`), and shown
//! until (or unless) it answers. It is `state()["lists"]`:
//!
//!   { "id": "", "asking": bool, "displays": [], "encoders": [], "gpu": "", "os": "" }

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use common::{ClientMessage, DisplayInfoMsg, ServerToClientMessage, SignalingMessage};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio_tungstenite::tungstenite::protocol::Message;

/// The most computers kept.
const MOST: usize = 300;
const ANSWER_WITHIN: Duration = Duration::from_secs(6);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lists {
    displays: Vec<DisplayInfoMsg>,
    encoders: Vec<String>,
    gpu: String,
    os: String,
}

impl Lists {
    pub fn of(displays: &[DisplayInfoMsg], encoders: &[String], gpu: Option<&str>, os: Option<&str>) -> Self {
        Lists {
            // An application's window is no screen to start with.
            displays: displays.iter().filter(|d| !d.id.starts_with("window:")).take(32).cloned().collect(),
            encoders: encoders.iter().take(32).cloned().collect(),
            gpu: gpu.unwrap_or_default().to_string(),
            os: os.unwrap_or_default().to_ascii_lowercase(),
        }
    }
}

#[derive(Default)]
struct State {
    /// The computer whose settings are open, "" for none.
    id: String,
    asking: bool,
    lists: Lists,
    epoch: u64,
    version: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static FILE: Mutex<()> = Mutex::new(());

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut lock = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(lock.get_or_insert_with(State::default))
}

pub fn version() -> u64 {
    with(|s| s.version)
}

pub fn state() -> serde_json::Value {
    with(|s| {
        let mut json = serde_json::to_value(&s.lists).unwrap_or_default();
        json["id"] = s.id.clone().into();
        json["asking"] = s.asking.into();
        json
    })
}

type Kept = BTreeMap<String, Lists>;

fn path() -> PathBuf {
    crate::bridge::config_path().with_file_name("computer_lists.json")
}

fn load() -> Kept {
    std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// How many screens of its own each computer said it has.
pub fn screens() -> Vec<(String, usize)> {
    let own = |l: &Lists| l.displays.iter().filter(|d| d.id != "virtual").count();
    load().iter().map(|(id, lists)| (id.clone(), own(lists))).filter(|(_, n)| *n > 0).collect()
}

/// The computer `id` said what it has: kept, and shown when its settings
/// are open.
pub fn seen(id: &str, lists: Lists) {
    {
        let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
        let mut kept = load();
        kept.insert(id.to_string(), lists.clone());
        while kept.len() > MOST {
            let Some(other) = kept.keys().find(|k| *k != id).cloned() else { break };
            kept.remove(&other);
        }
        if let Ok(text) = serde_json::to_vec(&kept) {
            if let Err(e) = crate::secure_fs::write_private(&path(), &text) {
                eprintln!("The computer's screens could not be kept: {e}");
            }
        }
    }
    with(|s| {
        if s.id == id {
            s.lists = lists;
            s.version += 1;
        }
    });
}

/// The stream settings of the computer `id` are opened ("" = closed); it is
/// `online` when it can be asked.
pub fn open(id: &str, online: bool) {
    let lists = if id.is_empty() { Lists::default() } else { load().remove(id).unwrap_or_default() };
    // A computer of another kind, or one called by its ID, is not asked.
    let (_, source) = crate::hosts::split_key(id);
    let account = (online && !id.is_empty() && source.is_none() && lunadesk_id(id).is_none()).then(crate::home_bridge::signed_in_as).flatten();
    let epoch = with(|s| {
        *s = State { id: id.to_string(), asking: account.is_some(), lists, epoch: s.epoch + 1, version: s.version + 1 };
        s.epoch
    });
    let Some(account) = account else { return };
    let id = id.to_string();
    crate::home_bridge::spawn(async move {
        match tokio::time::timeout(ANSWER_WITHIN, ask(&account, &id)).await {
            Ok(Ok(lists)) => {
                let of = id.clone();
                let _ = tokio::task::spawn_blocking(move || seen(&of, lists)).await;
            }
            Ok(Err(e)) => tracing::warn!("A computer's screens: {e}"),
            Err(_) => tracing::info!("A computer did not say its screens in time"),
        }
        with(|s| {
            if s.epoch == epoch {
                s.asking = false;
                s.version += 1;
            }
        });
    });
}

/// A 12-digit Lunadesk ID.
fn lunadesk_id(id: &str) -> Option<&str> {
    (id.len() == 12 && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

async fn ask(account: &crate::account::SignedIn, id: &str) -> anyhow::Result<Lists> {
    let args = crate::hosts::session_args(&account.base_url, &account.token, id, "").ok_or_else(|| anyhow::anyhow!("not a computer of the server"))?;
    let token: String = url::form_urlencoded::byte_serialize(args.token.as_bytes()).collect();
    let url = format!("{}/ws/client?token={}{}", args.server_url, token, crate::session_info::client_name_query());
    let (mut tx, mut rx) = crate::server_cert::connect_ws_as(&url, crate::account::user_agent_for(&args.token).as_deref()).await?;
    let request = ClientMessage::Signaling(SignalingMessage::GetCapabilities { target_id: id.to_string() });
    tx.send(Message::Text(serde_json::to_string(&request)?.into())).await?;
    let mut answer = Err(anyhow::anyhow!("the connection ended"));
    while let Some(message) = rx.next().await {
        let Message::Text(text) = message? else { continue };
        if let Ok(ServerToClientMessage::Signaling(SignalingMessage::CapabilitiesResponse { displays, encoders, gpu_info, host_os, .. })) = serde_json::from_str(&text) {
            answer = Ok(Lists::of(&displays, &encoders, gpu_info.as_deref(), host_os.as_deref()));
            break;
        }
    }
    let _ = tx.close().await;
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_are_no_screens() {
        let d = |id: &str| DisplayInfoMsg { id: id.into(), name: id.into(), width: 1920, height: 1080, refresh_rate: 60.0, is_primary: false };
        let lists = Lists::of(&[d("0"), d("window:12"), d("virtual")], &["nvenc".into()], None, Some("Windows"));
        assert_eq!(lists.displays.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["0", "virtual"]);
        assert_eq!((lists.os.as_str(), lists.gpu.as_str()), ("windows", ""));
        assert!(lunadesk_id("482913067251").is_some() && lunadesk_id("4829-1306").is_none());
    }
}

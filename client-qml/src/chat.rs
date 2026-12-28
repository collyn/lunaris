//! The chat of the computer being shown (`SignalingMessage::ChatMessage`,
//! common/src/lib.rs): the people watching it and the person at it write to
//! each other and name the files they sent. Lines go through the server on
//! the stream's own connection; the server says who wrote them and passes
//! each one back to its writer too. Files go over the file connection
//! (files.rs). The web client's chat.ts is the same thing: keep them in step.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use common::{chat_clean, ChatFile, ClientMessage, SignalingMessage};
use serde_json::{json, Value};
use tokio::sync::mpsc::UnboundedSender;

/// Lines kept; older ones go (chat.ts CHAT_KEEP).
const KEEP: usize = 500;

struct Line {
    id: String,
    text: String,
    file: Option<ChatFile>,
    from: String,
    from_host: bool,
    mine: bool,
    sent_at: i64,
}

#[derive(Default)]
struct State {
    /// The computer shown and the way to the server, while a session runs.
    link: Option<(String, UnboundedSender<ClientMessage>)>,
    lines: Vec<Line>,
    /// Ids of the lines written here.
    sent: HashSet<String>,
}

static STATE: crate::per_session::PerSession<Mutex<Option<State>>> =
    crate::per_session::PerSession::new(|| Mutex::new(None));
static VERSION: crate::per_session::PerSession<AtomicU64> =
    crate::per_session::PerSession::new(|| AtomicU64::new(1));
static SEQ: AtomicU64 = AtomicU64::new(0);
/// The computer the lines kept are of.
static LAST_HOST: crate::per_session::PerSession<Mutex<Option<String>>> =
    crate::per_session::PerSession::new(|| Mutex::new(None));

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap();
    f(guard.get_or_insert_with(State::default))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// An id for a line written here: the writer tells its own lines by it.
fn new_id() -> String {
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("q{:x}-{:x}-{:x}", nanos / 1_000_000, seq, (nanos % 1_000_000) as u32 ^ std::process::id())
}

/// Ends the chat's way to the server when the session's connection goes.
pub struct Attached;

impl Drop for Attached {
    fn drop(&mut self) {
        with_state(|s| s.link = None);
        VERSION.fetch_add(1, Ordering::Relaxed);
    }
}

/// The session to `host_id` is connected: lines go out on `outbox`. The
/// lines of another computer are forgotten.
pub fn attach(host_id: String, outbox: UnboundedSender<ClientMessage>) -> Attached {
    with_state(|s| {
        let mut last = LAST_HOST.lock().unwrap();
        if last.as_deref() != Some(host_id.as_str()) {
            s.lines.clear();
            s.sent.clear();
        }
        *last = Some(host_id.clone());
        s.link = Some((host_id, outbox));
    });
    VERSION.fetch_add(1, Ordering::Relaxed);
    Attached
}

/// Sends a line. False when there is nothing to say, it is over a limit
/// (the server would drop it) or no session is connected.
pub fn send(text: &str, file: Option<ChatFile>) -> bool {
    let id = new_id();
    let Some((text, file)) = chat_clean(&id, text, file.as_ref()) else {
        return false;
    };
    with_state(|s| {
        let Some((host_id, outbox)) = s.link.as_ref() else {
            return false;
        };
        let message = ClientMessage::Signaling(SignalingMessage::ChatMessage {
            host_id: host_id.clone(),
            id: id.clone(),
            text,
            file,
            from: None,
            from_host: false,
            sender: None,
            sent_at: None,
        });
        if outbox.send(message).is_err() {
            return false;
        }
        s.sent.insert(id);
        true
    })
}

/// Sends another message about the connected computer (`make` gets its
/// id) on the session's way to the server. False when no session is
/// connected.
pub fn send_about_host(make: impl FnOnce(String) -> SignalingMessage) -> bool {
    with_state(|s| match s.link.as_ref() {
        Some((host_id, outbox)) => outbox.send(ClientMessage::Signaling(make(host_id.clone()))).is_ok(),
        None => false,
    })
}

/// A line as the server passed it on.
pub fn received(id: String, text: String, file: Option<ChatFile>, from: Option<String>, from_host: bool, sent_at: Option<i64>) {
    if id.is_empty() || (text.is_empty() && file.is_none()) {
        return;
    }
    let from = from.unwrap_or_default();
    with_state(|s| {
        // The same line twice is kept once.
        if s.lines.iter().any(|l| l.id == id && l.from_host == from_host && l.from == from) {
            return;
        }
        let mine = !from_host && s.sent.contains(&id);
        s.lines.push(Line { id, text, file, from, from_host, mine, sent_at: sent_at.unwrap_or_else(now_ms) });
        if s.lines.len() > KEEP {
            let extra = s.lines.len() - KEEP;
            s.lines.drain(..extra);
        }
    });
    VERSION.fetch_add(1, Ordering::Relaxed);
}

/// Changes when `state_json` does.
pub fn version() -> u64 {
    VERSION.load(Ordering::Relaxed)
}

/// `{ connected, lines: [{ id, text, file: { name, size, path }, from,
/// fromHost, mine, sentAt }] }` (the names of chat.ts ChatLine).
pub fn state_json() -> String {
    with_state(|s| {
        let lines: Vec<Value> = s
            .lines
            .iter()
            .map(|l| {
                json!({
                    "id": l.id, "text": l.text,
                    "file": l.file.as_ref().map(|f| json!({ "name": f.name, "size": f.size, "path": f.path })),
                    "from": l.from, "fromHost": l.from_host, "mine": l.mine, "sentAt": l.sent_at,
                })
            })
            .collect();
        json!({ "connected": s.link.is_some(), "lines": lines }).to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test: the state is the process's.
    #[test]
    fn lines_go_out_come_back_and_are_told_apart() {
        assert!(!send("hello", None), "no session: nothing is sent");

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let attached = attach("host-1".into(), tx);
        assert!(!send("   ", None), "nothing to say");
        assert!(!send(&"x".repeat(common::CHAT_MAX_TEXT + 1), None), "over the limit");
        assert!(send(" hello ", None));
        let ClientMessage::Signaling(SignalingMessage::ChatMessage { host_id, id, text, from, sender, sent_at, .. }) = rx.try_recv().unwrap() else {
            panic!("a chat message was expected");
        };
        assert_eq!((host_id.as_str(), text.as_str()), ("host-1", "hello"));
        // Who wrote it and when is the server's to say.
        assert!(from.is_none() && sender.is_none() && sent_at.is_none());

        // The server passes it back, and one from the person at the computer.
        received(id.clone(), "hello".into(), None, Some("huy".into()), false, Some(1000));
        received(id.clone(), "hello".into(), None, Some("huy".into()), false, Some(1000));
        received("h1".into(), String::new(), Some(ChatFile { name: "a.txt".into(), size: 5, path: Some("/tmp/a.txt".into()) }), None, true, Some(2000));
        received("empty".into(), String::new(), None, None, false, None);
        let state: Value = serde_json::from_str(&state_json()).unwrap();
        let lines = state["lines"].as_array().unwrap();
        assert_eq!(lines.len(), 2, "the same line twice is kept once, an empty one is dropped");
        assert_eq!(lines[0]["mine"], true);
        assert_eq!(lines[1]["mine"], false);
        assert_eq!(lines[1]["fromHost"], true);
        assert_eq!(lines[1]["file"]["path"], "/tmp/a.txt");
        assert_eq!(state["connected"], true);

        // The same computer again keeps its lines; another one starts empty.
        drop(attached);
        assert_eq!(serde_json::from_str::<Value>(&state_json()).unwrap()["connected"], false);
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let again = attach("host-1".into(), tx);
        assert_eq!(serde_json::from_str::<Value>(&state_json()).unwrap()["lines"].as_array().unwrap().len(), 2);
        drop(again);
        let (tx, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let _other = attach("host-2".into(), tx);
        assert_eq!(serde_json::from_str::<Value>(&state_json()).unwrap()["lines"].as_array().unwrap().len(), 0);
    }
}

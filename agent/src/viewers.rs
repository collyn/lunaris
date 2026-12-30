//! Who is connected to this computer right now (the stream sessions of
//! `run_session_logic`), for the approval helper's tray: its icon is marked
//! and the person here is told while anyone watches. The helper asks for it
//! (`approval_channel::VIEWERS_READY_LINE`) and gets who is there now, then
//! every change. The person here can disconnect one of them from the
//! helper's window ([`disconnect`]): the session logic ends that session.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use approval_channel::{Viewer, Viewers};
use tokio::sync::mpsc;

type Sink = Arc<dyn Fn(Viewers) + Send + Sync>;

/// Who watches, in the order they came: connection id, name, since.
static VIEWERS: Mutex<Vec<Viewer>> = Mutex::new(Vec::new());
static SINK: Mutex<Option<(u64, Sink)>> = Mutex::new(None);
static TOKEN: AtomicU64 = AtomicU64::new(0);
/// Where disconnections go: the session logic running now.
static DISCONNECT: Mutex<Option<mpsc::UnboundedSender<String>>> = Mutex::new(None);

/// ID sessions (id_access.rs): connection id, the viewer's own ID, whether
/// it is here for the first time. Noted before the session is listed.
static CALLERS: Mutex<Vec<(String, String, bool)>> = Mutex::new(Vec::new());

pub(crate) fn note_caller(client: &str, viewer_id: &str, first_time: bool) {
    lock(&CALLERS).push((client.to_string(), viewer_id.to_string(), first_time));
}

pub(crate) fn forget_caller(client: &str) {
    lock(&CALLERS).retain(|c| c.0 != client);
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn snapshot(viewers: &[Viewer]) -> Viewers {
    Viewers { names: viewers.iter().map(|v| v.name.clone()).collect(), people: Some(viewers.to_vec()) }
}

fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Tells the helper, if one listens. Outside the list's lock: a sink only
/// queues, but nothing here should depend on that.
fn publish(viewers: Viewers) {
    let sink = lock(&SINK).as_ref().map(|(_, sink)| sink.clone());
    if let Some(sink) = sink {
        sink(viewers);
    }
}

/// Client `client` watches from now on. `name`: who it is, as the server
/// says (cleaned here: it comes from the other side); None when not known
/// (a direct connection).
pub fn joined(client: &str, name: Option<&str>) {
    let name = name.map(crate::direct::clean_name).unwrap_or_default();
    let now = {
        let mut viewers = lock(&VIEWERS);
        viewers.retain(|v| v.id != client);
        let (viewer_id, first_time) = lock(&CALLERS).iter().find(|c| c.0 == client).map(|c| (c.1.clone(), c.2)).unwrap_or_default();
        viewers.push(Viewer { id: client.to_string(), name, since: now_s(), viewer_id, first_time });
        snapshot(&viewers)
    };
    publish(now);
}

/// Client `client` no longer watches (nothing when it was not listed).
pub fn left(client: &str) {
    let now = {
        let mut viewers = lock(&VIEWERS);
        let before = viewers.len();
        viewers.retain(|v| v.id != client);
        if viewers.len() == before {
            return;
        }
        snapshot(&viewers)
    };
    let nobody = now.names.is_empty();
    publish(now);
    if nobody {
        trim_when_idle();
    }
}

/// Linux (glibc): the memory a stream freed goes back to the system once
/// nobody watches. glibc keeps what was freed in its arenas (one for each
/// thread of a stream's pipeline) for the next allocation: an agent that
/// had streamed for a while kept 400-500 MB while idle (2026-12-15:
/// 497 MB, 158 MB after a trim). 10 s after the last viewer left (the
/// pipeline is let go by then), and only while still nobody watches (a
/// trim locks the arenas: not in the middle of a stream).
fn trim_when_idle() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        use std::sync::atomic::AtomicBool;
        static PENDING: AtomicBool = AtomicBool::new(false);
        if PENDING.swap(true, Ordering::SeqCst) {
            return;
        }
        let spawned = std::thread::Builder::new().name("heap-trim".into()).spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(10));
            PENDING.store(false, Ordering::SeqCst);
            if !lock(&VIEWERS).is_empty() {
                return;
            }
            let rss = || {
                std::fs::read_to_string("/proc/self/statm")
                    .ok()
                    .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
                    .map(|pages| pages * 4096 / (1024 * 1024))
            };
            let before = rss();
            // SAFETY: malloc_trim only gives free heap pages back.
            unsafe { libc::malloc_trim(0) };
            tracing::info!("Nobody watches: memory given back ({:?} MB -> {:?} MB)", before, rss());
        });
        if spawned.is_err() {
            PENDING.store(false, Ordering::SeqCst);
        }
    }
}

/// How many watch now.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn count() -> usize {
    lock(&VIEWERS).len()
}

/// Who is connected now.
pub fn now() -> Viewers {
    snapshot(&lock(&VIEWERS))
}

/// A helper shows who is connected from now on; it gets who is there now.
pub fn attach(sink: Box<dyn Fn(Viewers) + Send + Sync>) -> u64 {
    let sink: Sink = Arc::from(sink);
    let token = TOKEN.fetch_add(1, Ordering::SeqCst) + 1;
    *lock(&SINK) = Some((token, sink.clone()));
    let now = snapshot(&lock(&VIEWERS));
    sink(now);
    token
}

/// The session logic takes disconnections from now on: what the person
/// here asks ([`disconnect`]) arrives on the receiver.
pub fn disconnections() -> mpsc::UnboundedReceiver<String> {
    let (tx, rx) = mpsc::unbounded_channel();
    *lock(&DISCONNECT) = Some(tx);
    rx
}

/// The person here disconnects client `client` (one of those listed); a
/// client not listed is not touched.
pub fn disconnect(client: &str) {
    if !lock(&VIEWERS).iter().any(|v| v.id == client) {
        tracing::warn!("Disconnect asked for {}, which is not connected", client);
        return;
    }
    if let Some(tx) = lock(&DISCONNECT).as_ref() {
        let _ = tx.send(client.to_string());
    }
}

/// When a viewer last pressed a mouse button or touched here (ms since the
/// agent started, plus one; 0: never).
static PRESSED: AtomicU64 = AtomicU64::new(0);
/// A click counts as a viewer's for this long after the viewer's own.
const PRESS_FRESH: std::time::Duration = std::time::Duration::from_millis(1500);

fn up_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1
}

/// A viewer pressed (or let go) a button of the mouse, or touched.
pub fn note_press() {
    PRESSED.store(up_ms(), Ordering::Relaxed);
}

fn viewer_pressed_just_now() -> bool {
    let at = PRESSED.load(Ordering::Relaxed);
    at != 0 && up_ms().saturating_sub(at) < PRESS_FRESH.as_millis() as u64
}

/// The person here knows `client`, who is here for the first time: no more
/// warning about it. Not when a viewer clicked just now: it is the one
/// warned about that pressed the button, from the other side.
pub fn known(client: &str) {
    if viewer_pressed_just_now() {
        tracing::warn!("\"I know them\" was pressed from the other side ({}): the warning stays", client);
        return;
    }
    let now = {
        let mut viewers = lock(&VIEWERS);
        let Some(v) = viewers.iter_mut().find(|v| v.id == client && v.first_time) else { return };
        v.first_time = false;
        snapshot(&viewers)
    };
    publish(now);
}

/// The helper of `token` went away (unless another one attached since).
pub fn detach(token: u64) {
    let mut sink = lock(&SINK);
    if sink.as_ref().map(|(t, _)| *t) == Some(token) {
        *sink = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list is one for the agent: its tests take turns.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    #[test]
    fn the_helper_is_told_who_is_there_and_each_change() {
        let _turn = lock(&ONE_AT_A_TIME);
        let seen = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
        joined("t-c1", Some("alice\u{202e}"));
        let s = seen.clone();
        let token = attach(Box::new(move |v| {
            // The people are the names with their connections.
            let people = v.people.clone().unwrap();
            assert_eq!(people.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), v.names);
            assert!(people.iter().all(|p| p.id.starts_with("t-") && p.since > 1_700_000_000));
            s.lock().unwrap().push(v.names)
        }));
        joined("t-c2", None);
        // The same client again (a new session of it) is still one viewer.
        joined("t-c1", Some("alice"));
        left("t-c2");
        left("t-unknown");
        left("t-c1");
        let seen_now = seen.lock().unwrap().clone();
        assert_eq!(
            seen_now,
            vec![
                vec!["alice".to_string()],
                vec!["alice".to_string(), String::new()],
                vec![String::new(), "alice".to_string()],
                vec!["alice".to_string()],
                Vec::<String>::new(),
            ]
        );
        // A helper that went away hears nothing more; an older token does
        // not detach a newer helper.
        let s2 = seen.clone();
        let newer = attach(Box::new(move |v| s2.lock().unwrap().push(v.names)));
        detach(token);
        joined("t-c3", Some("bob"));
        assert_eq!(seen.lock().unwrap().last().unwrap(), &vec!["bob".to_string()]);
        detach(newer);
        left("t-c3");
        assert_eq!(seen.lock().unwrap().last().unwrap(), &vec!["bob".to_string()]);
    }

    #[test]
    fn a_viewer_does_not_say_that_it_is_known() {
        let _turn = lock(&ONE_AT_A_TIME);
        note_caller("k-c1", "730158492616", true);
        joined("k-c1", Some("stranger"));
        let warned = || now().people.unwrap().iter().any(|v| v.id == "k-c1" && v.first_time);
        note_press();
        known("k-c1");
        assert!(warned(), "the click was the viewer's");
        PRESSED.store(0, Ordering::Relaxed);
        known("k-other");
        assert!(warned());
        known("k-c1");
        assert!(!warned());
        left("k-c1");
        forget_caller("k-c1");
    }

    #[test]
    fn only_a_listed_viewer_is_disconnected() {
        let _turn = lock(&ONE_AT_A_TIME);
        let mut asked = disconnections();
        joined("d-c1", Some("carol"));
        disconnect("d-unknown");
        disconnect("d-c1");
        assert_eq!(asked.try_recv().ok().as_deref(), Some("d-c1"));
        assert!(asked.try_recv().is_err());
        left("d-c1");
    }
}

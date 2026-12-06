//! Who is connected to this computer right now (the stream sessions of
//! `run_session_logic`), for the approval helper's tray: its icon is marked
//! and the person here is told while anyone watches. The helper asks for it
//! (`approval_channel::VIEWERS_READY_LINE`) and gets who is there now, then
//! every change.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use approval_channel::Viewers;

type Sink = Arc<dyn Fn(Viewers) + Send + Sync>;

/// (the client's connection id, its name as shown), in the order they came.
static VIEWERS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static SINK: Mutex<Option<(u64, Sink)>> = Mutex::new(None);
static TOKEN: AtomicU64 = AtomicU64::new(0);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn snapshot(viewers: &[(String, String)]) -> Viewers {
    Viewers { names: viewers.iter().map(|(_, name)| name.clone()).collect() }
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
        viewers.retain(|(id, _)| id != client);
        viewers.push((client.to_string(), name));
        snapshot(&viewers)
    };
    publish(now);
}

/// Client `client` no longer watches (nothing when it was not listed).
pub fn left(client: &str) {
    let now = {
        let mut viewers = lock(&VIEWERS);
        let before = viewers.len();
        viewers.retain(|(id, _)| id != client);
        if viewers.len() == before {
            return;
        }
        snapshot(&viewers)
    };
    publish(now);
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

    #[test]
    fn the_helper_is_told_who_is_there_and_each_change() {
        let seen = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
        joined("t-c1", Some("alice\u{202e}"));
        let s = seen.clone();
        let token = attach(Box::new(move |v| s.lock().unwrap().push(v.names)));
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
}

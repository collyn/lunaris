//! The agent's "accept this connection?" questions waiting here, for the
//! dialog to show (it polls [`pending_json`] and answers with [`answer`]);
//! the answers go back over the channel ([`set_remote`]).

use std::sync::Mutex;

use approval_channel::{AgentInfo, ChatEntry, Cover, ChatSend, Event, HelperRequest, IdState, Question, Viewer, Viewers};
use tokio::sync::mpsc::UnboundedSender;

/// The questions waiting for an answer, oldest first.
static PENDING: Mutex<Vec<Question>> = Mutex::new(Vec::new());

/// Where the answers go: the agent's channel while connected.
static REMOTE: Mutex<Option<UnboundedSender<HelperRequest>>> = Mutex::new(None);

/// What the connected agent said of itself (the tray's web page).
static INFO: Mutex<Option<AgentInfo>> = Mutex::new(None);

/// The chat's lines the window has not taken yet, oldest first.
static CHAT: Mutex<Vec<ChatEntry>> = Mutex::new(Vec::new());
/// Lines kept while the window does not take them.
const CHAT_KEEP: usize = 500;

/// Who is connected to this computer, as the agent last said (None: it did
/// not say, or nobody is).
static VIEWERS: Mutex<Option<Vec<String>>> = Mutex::new(None);
/// The same with connection ids, from an agent that takes disconnections
/// (None: no agent, or an older one; empty: nobody is connected).
static PEOPLE: Mutex<Option<Vec<Viewer>>> = Mutex::new(None);

/// The agent's ID access state, as it last said (None: not asked yet, no
/// agent, or one that does not say). A password in it is handed out once
/// ([`id_json`]) and not kept.
static ID: Mutex<Option<IdState>> = Mutex::new(None);

/// The covers of this computer's screens the agent asked for (none: down),
/// and how many times that changed (the tray redraws on a change).
static COVER: Mutex<(u64, Option<Cover>)> = Mutex::new((0, None));

/// Whether this helper's covers can be kept out of the screen captures:
/// `WDA_EXCLUDEFROMCAPTURE`, Windows 10 2004 (build 19041) and later.
pub fn covers_can_hide() -> bool {
    #[cfg(windows)]
    {
        windows_build() >= 19041
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Windows' build number, as the system says it (not as the program's
/// manifest lets GetVersionEx say).
#[cfg(windows)]
fn windows_build() -> u32 {
    #[repr(C)]
    struct OsVersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        csd: [u16; 128],
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
    }
    let mut info = OsVersionInfo { size: std::mem::size_of::<OsVersionInfo>() as u32, major: 0, minor: 0, build: 0, platform: 0, csd: [0; 128] };
    // SAFETY: a zeroed OSVERSIONINFOW with its size set, as RtlGetVersion asks.
    if unsafe { RtlGetVersion(&mut info) } == 0 {
        info.build
    } else {
        0
    }
}

/// The agent asks for the screens to be covered, or not any more.
pub fn on_cover(cover: Cover) {
    let mut c = COVER.lock().unwrap_or_else(|e| e.into_inner());
    c.0 += 1;
    c.1 = Some(cover).filter(|c| c.on);
}

/// The covers as JSON (`approval_channel::Cover`) with the count of
/// changes; no JSON while they are down.
pub fn cover_json() -> (u64, Option<String>) {
    let c = COVER.lock().unwrap_or_else(|e| e.into_inner());
    (c.0, c.1.as_ref().and_then(|cover| serde_json::to_string(cover).ok()))
}

/// The agent said what the tray offers. One that passes on the chat, or
/// says who is connected, is told that this helper shows it.
pub fn on_info(info: AgentInfo) {
    if let Some(remote) = REMOTE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if info.chat {
            let _ = remote.send(HelperRequest::ChatReady);
        }
        if info.viewers {
            let _ = remote.send(HelperRequest::ViewersReady);
        }
        if info.cover {
            let _ = remote.send(HelperRequest::CoverReady { hidden: covers_can_hide() });
        }
    }
    *INFO.lock().unwrap_or_else(|e| e.into_inner()) = Some(info);
}

/// Whether the chat can be written in now: an agent that passes it on is
/// connected.
pub fn chat_available() -> bool {
    INFO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|i| i.chat)
}

/// The agent said who is connected now.
pub fn on_viewers(viewers: Viewers) {
    *PEOPLE.lock().unwrap_or_else(|e| e.into_inner()) = viewers.people;
    *VIEWERS.lock().unwrap_or_else(|e| e.into_inner()) = Some(viewers.names).filter(|names| !names.is_empty());
}

/// Who is connected, for the management window, as JSON:
/// `[{"id":"…","name":"…","since":1765000000}]`; None while the agent does
/// not say it (none connected, or one before 0.9.8: nobody can be
/// disconnected from here).
pub fn people_json() -> Option<String> {
    PEOPLE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|p| serde_json::to_string(p).ok())
}

/// Someone is connected through ID access (Lunadesk): their connection ids
/// begin with `id-` (agent/src/id_access.rs). The bar at the top of the
/// screen (qt_app.cpp, `IdBar`) is shown while one is.
pub fn id_session_open() -> bool {
    PEOPLE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|p| p.iter().any(|v| v.id.starts_with("id-")))
}

/// Asks the connected agent for its ID state (with the password only when
/// `password`); nothing to an agent that does not take the question.
pub fn id_ask(password: bool) {
    let takes = INFO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|i| i.id_access);
    if !takes {
        return;
    }
    if let Some(remote) = REMOTE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = remote.send(HelperRequest::IdAsk { password });
    }
}

/// The agent said its ID state.
pub fn on_id(state: IdState) {
    *ID.lock().unwrap_or_else(|e| e.into_inner()) = Some(state);
}

/// The ID state for the management window, as JSON (None: not known).
/// A password in it is given this once and dropped here.
pub fn id_json() -> Option<String> {
    let mut id = ID.lock().unwrap_or_else(|e| e.into_inner());
    let json = id.as_ref().and_then(|s| serde_json::to_string(s).ok());
    if let Some(state) = id.as_mut() {
        state.password = None;
    }
    json
}

/// The ID others reach this computer by, digits only, for the tray's menu:
/// None while connecting by ID is off or not known. (The password that may
/// be in the state stays for [`id_json`].)
pub fn id_here() -> Option<String> {
    let id = ID.lock().unwrap_or_else(|e| e.into_inner());
    id.as_ref().filter(|s| s.enabled && !s.id.is_empty() && s.id.bytes().all(|b| b.is_ascii_digit())).map(|s| s.id.clone())
}

/// The person here disconnects everyone the agent listed.
pub fn disconnect_all() {
    let ids: Vec<String> = PEOPLE.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten().map(|v| v.id.clone()).collect();
    for id in ids {
        disconnect(&id);
    }
}

/// The person here disconnects the session of connection `id` (only one
/// the agent listed, of an agent that takes it).
pub fn disconnect(id: &str) {
    let listed = PEOPLE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|p| p.iter().any(|v| v.id == id));
    if !listed {
        return;
    }
    if let Some(remote) = REMOTE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = remote.send(HelperRequest::Disconnect(id.to_string()));
    }
}

/// The person here knows the one of connection `id`. False for an agent
/// that is not told: only the helper's own warning goes then.
pub fn known(id: &str) -> bool {
    if !INFO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|i| i.known) {
        return false;
    }
    REMOTE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|remote| remote.send(HelperRequest::Known(id.to_string())).is_ok())
}

/// The names of who is connected now, one per session (an empty name: not
/// known); None while nobody is.
pub fn viewers() -> Option<Vec<String>> {
    VIEWERS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A line of the chat from the agent.
pub fn on_chat(entry: ChatEntry) {
    let mut chat = CHAT.lock().unwrap_or_else(|e| e.into_inner());
    if chat.len() >= CHAT_KEEP {
        chat.remove(0);
    }
    chat.push(entry);
}

/// The lines that came since the last call, as JSON (None: none), for the
/// chat window.
pub fn take_chat_json() -> Option<String> {
    let mut chat = CHAT.lock().unwrap_or_else(|e| e.into_inner());
    if chat.is_empty() {
        return None;
    }
    let lines = std::mem::take(&mut *chat);
    serde_json::to_string(&lines).ok()
}

/// The person here wrote in the chat (nothing without an agent that
/// passes it on).
pub fn send_chat(text: String, file_path: Option<String>) {
    if !chat_available() {
        return;
    }
    if let Some(remote) = REMOTE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = remote.send(HelperRequest::Chat(ChatSend { text, file_path }));
    }
}

/// The web page of the agent's server, while an agent that has one is
/// connected.
pub fn web_url() -> Option<String> {
    INFO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|i| i.web_url.clone())
}

/// Whether the connected agent has joined a server (None: no agent, or one
/// that does not say).
pub fn joined() -> Option<bool> {
    INFO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|i| i.joined)
}

/// The tray's Restart: asks the connected agent to start again (nothing
/// without one).
pub fn restart_agent() {
    if let Some(remote) = REMOTE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = remote.send(HelperRequest::Restart);
    }
}

/// A question or withdrawal from the agent.
pub fn on_event(event: Event) {
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    match event {
        Event::Ask(q) => {
            pending.retain(|p| p.id != q.id);
            pending.push(q);
        }
        Event::Cancel(id) => pending.retain(|p| p.id != id),
    }
}

/// The questions waiting, as JSON: `[{"id":1,"requester":"…","kind":"control","timeout_s":30}]`.
pub fn pending_json() -> String {
    let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    serde_json::to_string(&*pending).unwrap_or_else(|_| "[]".into())
}

/// The person here answered question `id` (dropped when no agent is
/// connected: it declined the question when the helper went away).
pub fn answer(id: u64, accept: bool) {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).retain(|q| q.id != id);
    if let Some(remote) = REMOTE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = remote.send(HelperRequest::Answer { id, accept });
    }
}

/// The answers go to `remote` from now on (None: the agent went away).
/// The questions shown are dropped either way.
pub fn set_remote(remote: Option<UnboundedSender<HelperRequest>>) {
    if remote.is_none() {
        *INFO.lock().unwrap_or_else(|e| e.into_inner()) = None;
        // Without an agent nobody is known to be connected.
        *VIEWERS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *PEOPLE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *ID.lock().unwrap_or_else(|e| e.into_inner()) = None;
        // The agent that asked for the covers is gone: they come down.
        on_cover(Cover::default());
    }
    *REMOTE.lock().unwrap_or_else(|e| e.into_inner()) = remote;
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed() -> Vec<serde_json::Value> {
        serde_json::from_str(&pending_json()).unwrap()
    }

    fn q(id: u64, kind: &'static str) -> Question {
        Question { id, requester: "huy".into(), kind, timeout_s: 30 }
    }

    #[tokio::test]
    async fn questions_listed_and_answers_sent() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        set_remote(Some(tx));
        on_event(Event::Ask(q(5, "control")));
        on_event(Event::Ask(q(6, "files")));
        on_event(Event::Cancel(6));
        let list = listed();
        assert_eq!(list.len(), 1);
        assert_eq!((list[0]["id"].as_u64(), list[0]["kind"].as_str()), (Some(5), Some("control")));
        answer(5, true);
        assert_eq!(rx.recv().await, Some(HelperRequest::Answer { id: 5, accept: true }));
        assert!(listed().is_empty());
        // The tray: the agent's web page, and its Restart.
        on_info(AgentInfo { web_url: Some("https://srv:8090/".into()), chat: false, viewers: false, joined: None, id_access: false, cover: false, host_id: None, known: false });
        assert_eq!(web_url().as_deref(), Some("https://srv:8090/"));
        // An agent from before the chat: nothing is said of it, nothing sent.
        assert!(!chat_available());
        send_chat("lost".into(), None);
        restart_agent();
        assert_eq!(rx.recv().await, Some(HelperRequest::Restart));
        // An agent with the chat is told this helper shows it; its lines
        // wait for the window, and what the person writes goes back.
        on_info(AgentInfo { web_url: None, chat: true, viewers: true, joined: None, id_access: false, cover: false, host_id: None, known: false });
        assert_eq!(rx.recv().await, Some(HelperRequest::ChatReady));
        // ... and that it shows who is connected.
        assert_eq!(rx.recv().await, Some(HelperRequest::ViewersReady));
        assert_eq!(viewers(), None);
        on_viewers(Viewers { names: vec!["alice".into(), String::new()], people: None });
        assert_eq!(viewers(), Some(vec!["alice".to_string(), String::new()]));
        // An older agent: nobody can be disconnected from here.
        assert_eq!(people_json(), None);
        disconnect("c1");
        on_viewers(Viewers::default());
        assert_eq!(viewers(), None);
        // A new agent lists its sessions; only a listed one is disconnected.
        let bob = Viewer { id: "c2".into(), name: "bob".into(), since: 1_765_000_000, ..Default::default() };
        on_viewers(Viewers { names: vec!["bob".into()], people: Some(vec![bob]) });
        assert_eq!(people_json().as_deref(), Some(r#"[{"id":"c2","name":"bob","since":1765000000}]"#));
        assert!(!id_session_open());
        disconnect("c9");
        disconnect("c2");
        assert_eq!(rx.recv().await, Some(HelperRequest::Disconnect("c2".into())));
        // Someone through ID access: the bar at the top of the screen.
        let by_id = Viewer { id: "id-0f3c".into(), name: "Lunadesk ID: account abcd… at 192.0.2.1".into(), since: 1_765_000_001, ..Default::default() };
        on_viewers(Viewers { names: vec![by_id.name.clone()], people: Some(vec![by_id]) });
        assert!(id_session_open());
        on_viewers(Viewers::default());
        assert!(!id_session_open());
        // The ID state: not asked of an agent that does not take it; asked
        // of one that does, and a password in it is handed out once.
        id_ask(true);
        on_info(AgentInfo { chat: true, viewers: true, id_access: true, ..Default::default() });
        assert_eq!(rx.recv().await, Some(HelperRequest::ChatReady));
        assert_eq!(rx.recv().await, Some(HelperRequest::ViewersReady));
        id_ask(true);
        assert_eq!(rx.recv().await, Some(HelperRequest::IdAsk { password: true }));
        assert_eq!(id_json(), None);
        on_id(IdState { enabled: true, id: "847649366082".into(), password_set: true, password: Some("p".into()), ..Default::default() });
        assert!(id_json().unwrap().contains(r#""password":"p""#));
        let again = id_json().unwrap();
        assert!(again.contains("847649366082") && !again.contains("password\":"), "{again}");
        assert!(!again.contains(r#""password":"#));
        assert!(chat_available());
        assert_eq!(take_chat_json(), None);
        on_chat(ChatEntry { id: "m1".into(), text: "hi".into(), from: "alice".into(), sent_at: 3, ..Default::default() });
        let lines: Vec<serde_json::Value> = serde_json::from_str(&take_chat_json().unwrap()).unwrap();
        assert_eq!((lines.len(), lines[0]["id"].as_str(), lines[0]["from"].as_str()), (1, Some("m1"), Some("alice")));
        assert_eq!(take_chat_json(), None);
        send_chat("hello".into(), Some("/tmp/a".into()));
        assert_eq!(rx.recv().await, Some(HelperRequest::Chat(ChatSend { text: "hello".into(), file_path: Some("/tmp/a".into()) })));
        // The agent went away: what was shown goes, late answers go nowhere.
        on_event(Event::Ask(q(7, "files")));
        set_remote(None);
        assert!(listed().is_empty());
        assert_eq!(web_url(), None);
        assert!(!chat_available());
        assert_eq!(viewers(), None, "nobody is known to be connected without an agent");
        assert_eq!(people_json(), None);
        assert_eq!(id_json(), None);
        answer(7, true);
        assert!(rx.recv().await.is_none());
    }
}

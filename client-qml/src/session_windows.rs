//! A window of its own for each computer opened: another process of this
//! app (`--session`), since a process holds one stream. The home window
//! stays what it is, the list of computers, and knows which are open:
//! "Connect" on one of those brings its window forward.
//!
//! What the window is to show (with the sign-in or the password) goes to
//! it on its standard input, never on the command line or in the
//! environment: one line of JSON, [`Handover`]; later lines are
//! [`SHOW_LINE`]. A session that ends with something to say tells the home
//! through the app's single-instance channel ([`ENDED`]).
//!
//! Or, when the person chose so (Settings), a tab of the home's window:
//! another session of this process (per_session.rs), which the window
//! takes from [`take_tabs`] and gives back with [`tab_ended`].

use std::io::{BufRead, Read, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::bridge::{AppArgs, PendingDashboardEvent};

/// The command line of a session's window.
pub const SESSION_ARG: &str = "--session";
const SHOW_LINE: &str = "show";
/// The single-instance message of a session that ended.
pub const ENDED: &str = "ENDED ";
/// Between a computer's name and the sentence about it, for the window.
const NAME_ENDS: char = '\u{1f}';
const MSG_CRASHED: &str = "The window of the remote computer closed unexpectedly.";

/// A stream was started in this process.
pub static STARTED_HERE: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize)]
struct Handover {
    args: AppArgs,
    /// The certificate the session accepts for its server, when it is not
    /// the one of the app's own sign-in (that one the window reads itself).
    pin: Option<String>,
    /// The password (an ID's session) is kept once the computer takes it.
    remember: bool,
}

/// How a session ended, for the home.
#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
struct Ended {
    message: String,
    /// The computer it was of.
    #[serde(default)]
    name: String,
    /// The ID whose password is to be asked for again.
    #[serde(default)]
    ask_again: String,
}

struct Open {
    number: u64,
    key: String,
    place: Place,
}

/// Where a computer is shown.
enum Place {
    Window(ChildStdin),
    /// By its session's number.
    Tab(usize),
}

/// A tab the window is asked for: one to make, or one to bring forward.
#[derive(Serialize, Clone, Debug, PartialEq)]
struct TabAsked {
    session: usize,
    name: String,
}

/// Computers are opened as tabs.
static TABS: AtomicBool = AtomicBool::new(false);
static TABS_ASKED: Mutex<Vec<TabAsked>> = Mutex::new(Vec::new());

static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());
static VERSION: AtomicU64 = AtomicU64::new(1);
static NUMBER: AtomicU64 = AtomicU64::new(1);

fn open_ones() -> std::sync::MutexGuard<'static, Vec<Open>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn version() -> u64 {
    VERSION.load(Ordering::SeqCst)
}

/// The computers with a window now, as the lists name them ([`key_of`]).
pub fn keys() -> Vec<String> {
    open_ones().iter().map(|o| o.key.clone()).collect()
}

/// A computer as the home's lists name it (`hosts::Host::id`), and, for
/// one of its screens, windows or applications, that too.
fn key_of(args: &AppArgs) -> String {
    let mut key = args.host_id.clone();
    if let Some(source) = args.source_id.as_deref().filter(|s| !s.is_empty()) {
        key += &format!("/{source}");
    }
    if let Some(display) = args.display_id.as_deref().filter(|d| !d.is_empty() && *d != "default") {
        key += &format!("#{display}");
    }
    if let Some(app) = args.app_id.filter(|id| *id > 0) {
        key += &format!("#app:{app}");
    }
    key
}

/// Brings the window of `key` forward; false when it has none.
pub fn show(key: &str) -> bool {
    let mut open = open_ones();
    open.iter_mut().any(|o| {
        o.key == key
            && match &mut o.place {
                Place::Window(stdin) => writeln!(stdin, "{SHOW_LINE}").and_then(|_| stdin.flush()).is_ok(),
                Place::Tab(session) => {
                    ask_for_tab(TabAsked { session: *session, name: String::new() });
                    true
                }
            }
    })
}

/// The program of this app; on Linux also after an update replaced it.
fn program() -> std::io::Result<std::path::PathBuf> {
    let exe = std::env::current_exe()?;
    let replaced = exe.to_str().and_then(|p| p.strip_suffix(" (deleted)")).map(std::path::PathBuf::from);
    Ok(replaced.filter(|p| p.is_file()).unwrap_or(exe))
}

/// Whether the session belongs in this window: the app was started by the
/// link it is for (macOS gives the link a moment after the start).
fn in_this_window() -> bool {
    if cfg!(test) {
        return true;
    }
    !STARTED_HERE.load(Ordering::SeqCst)
        && (crate::started() == crate::Started::Link || (cfg!(target_os = "macos") && crate::home_bridge::link_first()))
}

/// Starts the session `args`: in a window of its own, or in this one
/// ([`in_this_window`]).
pub fn start(args: AppArgs) {
    if !in_this_window() {
        if show(&key_of(&args)) {
            return;
        }
        if TABS.load(Ordering::SeqCst) && open_tab(&args) {
            return;
        }
        match open(&args) {
            Ok(()) => return,
            Err(e) => tracing::warn!("No window of its own for the session: {e}"),
        }
    }
    *crate::bridge::ACTIVE_CONFIG.lock().unwrap_or_else(|e| e.into_inner()) = Some(args);
    push(PendingDashboardEvent::DeepLinkReceived { url: "lunaris://connect".to_string() });
}

fn push(event: PendingDashboardEvent) {
    crate::bridge::PENDING_EVENTS.lock().unwrap_or_else(|e| e.into_inner()).push(event);
}

// ------------------------------------------------------ tabs of the home

/// Settings: computers are opened as tabs (from the next one on).
pub fn use_tabs(on: bool) {
    TABS.store(on, Ordering::SeqCst);
}

fn ask_for_tab(asked: TabAsked) {
    TABS_ASKED.lock().unwrap_or_else(|e| e.into_inner()).push(asked);
}

/// Gives `args` a session of this process and asks the window for its tab;
/// false when it is to have a window: an application's (it stands for that
/// application's own window), or no session is free.
fn open_tab(args: &AppArgs) -> bool {
    if crate::bridge::app_window_args(args) {
        return false;
    }
    let mut open = open_ones();
    let taken = |n: usize| open.iter().any(|o| matches!(o.place, Place::Tab(t) if t == n));
    let Some(session) = (1..crate::per_session::MOST).find(|n| !taken(*n)) else { return false };
    {
        let _session = crate::per_session::enter(session);
        *crate::bridge::ACTIVE_CONFIG.lock().unwrap_or_else(|e| e.into_inner()) = Some(args.clone());
    }
    let key = key_of(args);
    tracing::info!("Opened a tab for {key} (session {session})");
    open.push(Open { number: NUMBER.fetch_add(1, Ordering::SeqCst), key, place: Place::Tab(session) });
    drop(open);
    VERSION.fetch_add(1, Ordering::SeqCst);
    let name = args.host_name.trim();
    ask_for_tab(TabAsked { session, name: if name.is_empty() { args.host_id.clone() } else { name.to_string() } });
    true
}

/// The session of the tab `key` has, for the test driver.
#[cfg(feature = "test-home")]
pub fn tab_of(key: &str) -> Option<usize> {
    open_ones().iter().find(|o| o.key == key).and_then(|o| match o.place {
        Place::Tab(session) => Some(session),
        Place::Window(_) => None,
    })
}

/// The tabs asked for since the last call, as JSON; "" for none.
pub fn take_tabs() -> String {
    let asked = std::mem::take(&mut *TABS_ASKED.lock().unwrap_or_else(|e| e.into_inner()));
    if asked.is_empty() { String::new() } else { serde_json::to_string(&asked).unwrap_or_default() }
}

/// The tab of `session` is gone (its stream has stopped): the number is
/// free again, and `message` is told as for a window ([`ended`]).
pub fn tab_ended(session: usize, message: &str) {
    let _session = crate::per_session::enter(session);
    let name = name();
    let id = {
        let mut active = crate::bridge::ACTIVE_CONFIG.lock().unwrap_or_else(|e| e.into_inner());
        active.take().filter(crate::id_app::is_session).map(|a| a.host_id).unwrap_or_default()
    };
    open_ones().retain(|o| !matches!(o.place, Place::Tab(t) if t == session));
    VERSION.fetch_add(1, Ordering::SeqCst);
    if message.is_empty() {
        return;
    }
    // A wrong password is asked for again instead (id_app.rs noted it).
    if !id.is_empty() && crate::id_app::asks_again() == id {
        return crate::want_page("connect");
    }
    let message = if name.is_empty() { message.to_string() } else { format!("{name}{NAME_ENDS}{message}") };
    push(PendingDashboardEvent::LinkFailed { message });
}

fn open(args: &AppArgs) -> std::io::Result<()> {
    let by_id = crate::id_app::is_session(args);
    let own_sign_in = crate::account::user_agent_for(&args.token).is_some();
    let handover = Handover {
        pin: if by_id { None } else { crate::server_cert::pin_of(&args.server_url, own_sign_in) },
        remember: by_id && crate::id_app::typed_to_remember(&args.host_id),
        args: args.clone(),
    };
    let mut child = Command::new(program()?)
        .arg(SESSION_ARG)
        .env_remove("LUNARIS_START_FULL_SCREEN")
        .env_remove("LUNARIS_TEST_HOME")
        .stdin(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
    writeln!(stdin, "{}", serde_json::to_string(&handover)?)?;
    stdin.flush()?;
    let number = NUMBER.fetch_add(1, Ordering::SeqCst);
    let key = key_of(args);
    tracing::info!("Opened a window for {} (pid {})", key, child.id());
    open_ones().push(Open { number, key, place: Place::Window(stdin) });
    VERSION.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let status = child.wait();
        open_ones().retain(|o| o.number != number);
        VERSION.fetch_add(1, Ordering::SeqCst);
        if !status.as_ref().is_ok_and(|s| s.success()) {
            tracing::warn!("A session's window ended with {:?}", status);
            push(PendingDashboardEvent::LinkFailed { message: MSG_CRASHED.to_string() });
        }
    });
    Ok(())
}

// ------------------------------------------------- in the session's window

/// Reads what this window is to show, then listens for [`SHOW_LINE`].
pub fn take_over() -> Option<AppArgs> {
    // The lock is not kept: the thread below reads on.
    let mut line = String::new();
    std::io::stdin().lock().take(1 << 20).read_line(&mut line).ok()?;
    let Handover { args, pin, remember } = serde_json::from_str(&line).ok()?;
    if let Some(pin) = pin {
        crate::server_cert::remember(&args.server_url, &pin);
    }
    if remember {
        crate::id_app::remember_typed(&args.host_id, &args.token);
    }
    std::thread::spawn(|| {
        // Ends when the home does; the session goes on.
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if line == SHOW_LINE {
                push(PendingDashboardEvent::DeepLinkReceived { url: String::new() });
            }
        }
    });
    Some(args)
}

/// The name of the computer this window shows, "" for none.
pub fn name() -> String {
    let active = crate::bridge::ACTIVE_CONFIG.lock().unwrap_or_else(|e| e.into_inner()).clone();
    active.or_else(|| crate::bridge::APP_ARGS.get().cloned()).map(|a| a.host_name.trim().to_string()).unwrap_or_default()
}

/// The session of this window is over: `message` (an English sentence, ""
/// for none) is told by the home, when there is one.
pub fn ended(message: &str) {
    if message.is_empty() || std::env::args().nth(1).as_deref() != Some(SESSION_ARG) {
        return;
    }
    let ended = Ended { message: message.chars().take(1000).collect(), name: name(), ask_again: crate::id_app::asks_again() };
    let Ok(text) = serde_json::to_string(&ended) else { return };
    if let Err(e) = crate::single_instance::send_to_running(&crate::app_settings_dir(), &format!("{ENDED}{text}")) {
        tracing::warn!("The home was not told how the session ended: {e}");
    }
}

/// The home hears how a session ended.
pub fn heard(text: &str) {
    let Ok(Ended { message, name, ask_again }) = serde_json::from_str::<Ended>(text) else { return };
    if !ask_again.is_empty() && crate::id_app::ask_again(&ask_again) {
        crate::want_page("connect");
        return push(PendingDashboardEvent::DeepLinkReceived { url: String::new() });
    }
    // With several windows, whose end it was is said too (main.qml).
    let message = if name.is_empty() { message } else { format!("{name}{NAME_ENDS}{message}") };
    push(PendingDashboardEvent::LinkFailed { message });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_is_known_by_what_the_lists_call_it() {
        let mut args = crate::hosts::session_args("http://127.0.0.1:1", "t", "h1", "pc").unwrap();
        assert_eq!(key_of(&args), "h1");
        args.source_id = Some("nas-1".into());
        assert_eq!(key_of(&args), "h1/nas-1");
        args.display_id = Some("default".into());
        assert_eq!(key_of(&args), "h1/nas-1");
        args.display_id = Some("2".into());
        assert_eq!(key_of(&args), "h1/nas-1#2");
    }

    #[test]
    fn a_tab_has_a_session_of_its_own_until_it_ends() {
        let first = crate::hosts::session_args("http://127.0.0.1:1", "t", "tab-1", "One").unwrap();
        let mut second = crate::hosts::session_args("http://127.0.0.1:1", "t", "tab-2", "").unwrap();
        second.host_name.clear();
        assert!(open_tab(&first) && open_tab(&second));
        assert_eq!(take_tabs(), r#"[{"session":1,"name":"One"},{"session":2,"name":"tab-2"}]"#);
        assert_eq!(take_tabs(), "");
        let of = |session| {
            let _session = crate::per_session::enter(session);
            name()
        };
        assert_eq!((of(1), of(2)), ("One".to_string(), String::new()));
        // Asked for again: brought forward.
        assert!(show("tab-1") && keys().contains(&"tab-1".to_string()));
        assert_eq!(take_tabs(), r#"[{"session":1,"name":""}]"#);
        // Closed: its number goes to the next one.
        tab_ended(1, "");
        assert!(!show("tab-1"));
        let third = crate::hosts::session_args("http://127.0.0.1:1", "t", "tab-3", "Three").unwrap();
        assert!(open_tab(&third));
        assert_eq!(of(1), "Three");
        tab_ended(1, "");
        tab_ended(2, "");
        // An application's window is no tab.
        let mut app = first;
        app.app_id = Some(3);
        assert!(!open_tab(&app));
        take_tabs();
    }

    #[test]
    fn a_session_is_handed_over_whole_in_one_line() {
        let mut args = crate::hosts::session_args("http://127.0.0.1:1", "a\nb", "h1", "Máy \"x\"").unwrap();
        args.untrusted = true;
        let line = serde_json::to_string(&Handover { args, pin: Some("ab".into()), remember: true }).unwrap();
        assert!(!line.contains('\n'));
        let back: Handover = serde_json::from_str(&line).unwrap();
        assert_eq!((back.args.token.as_str(), back.args.host_name.as_str(), back.args.untrusted), ("a\nb", "Máy \"x\"", true));
        assert!(back.remember && back.pin.as_deref() == Some("ab"));
    }
}

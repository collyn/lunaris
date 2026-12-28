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
    stdin: ChildStdin,
}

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
/// one of its screens or windows, that too.
fn key_of(args: &AppArgs) -> String {
    let mut key = args.host_id.clone();
    if let Some(source) = args.source_id.as_deref().filter(|s| !s.is_empty()) {
        key += &format!("/{source}");
    }
    if let Some(display) = args.display_id.as_deref().filter(|d| !d.is_empty() && *d != "default") {
        key += &format!("#{display}");
    }
    key
}

/// Brings the window of `key` forward; false when it has none.
pub fn show(key: &str) -> bool {
    let mut open = open_ones();
    open.iter_mut().any(|o| o.key == key && writeln!(o.stdin, "{SHOW_LINE}").and_then(|_| o.stdin.flush()).is_ok())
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
    open_ones().push(Open { number, key, stdin });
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

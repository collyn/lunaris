//! The app's home window, for QML: `HomeBridge` (module com.lunaris.client,
//! like `StreamBridge`). Signing in to a Lunaris server (account.rs), the
//! account's computers (hosts.rs), and opening one: its stream or its files.
//!
//! What the window shows is one piece of state, `Home`, a plain struct with
//! no Qt and no network in it: every call and every answer of the server is
//! a change of it. The network work runs on this file's own tokio runtime
//! and never on the Qt thread; the window asks `poll()` ten times a second
//! (as it asks `StreamBridge.poll_events()`), which says `changed()` when
//! the state is another one, and QML then reads `state()` again.
//!
//! `state()` is JSON:
//!   { "server": "https://host:port" | "", "signedIn": bool, "username": "",
//!     "role": "", "busy": bool, "error": "", "notice": "",
//!     "signIn": { "step": "idle|mfa|device|certificate|unencrypted", "code": "",
//!                 "qr": "", "link": "", "expiresIn": seconds, "error": "",
//!                 "fingerprint": "" },
//!     "hosts": [ hosts.rs `Host` ], "hostsLoading": bool, "hostsError": "",
//!     "connecting": "<id of the computer being opened>" | "",
//!     "id": { computers reached by ID, and this computer's own: id_app.rs } }
//! `signIn.qr` is a `data:image/png;base64,…` picture. In the steps
//! `certificate` and `unencrypted` nothing was sent yet: `server` is the
//! server the question is about, and the person's yes is `trustCertificate()`
//! or `acceptUnencrypted()`.
//! The sign-in token is never part of it.

use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::account::{self, AccountError, DeviceCode, DevicePoll, PasswordStep, Saved, SignedIn, TwoStep};
use crate::hosts::{self, Host, HostsError, Lists};

/// How often the computers are asked for again while the home window shows
/// them (the server looks for the ones that are off each time: not faster).
const REFRESH_EVERY: Duration = Duration::from_secs(10);

pub const MSG_NO_SERVER: &str = "Enter the server's address.";
pub const MSG_SETUP_NEEDED: &str = "This server has no account yet. Open its web page in a browser and set it up first.";
pub const MSG_OFFLINE: &str = "This computer is offline.";
pub const MSG_NOT_LISTED: &str = "This computer is no longer in the list.";
pub const MSG_CANNOT_OPEN: &str = "This computer cannot be opened from here.";
pub const MSG_CERTIFICATE_CHANGED: &str = "The server shows another certificate now. Nothing was sent to it.";

// ------------------------------------------------------------- the state

/// What was being done when the server showed a certificate that is not
/// trusted: done again once the person agreed to it. Kept in memory only.
#[derive(Clone, PartialEq, Eq)]
pub enum Pending {
    Password { username: String, password: String },
    Device,
}

/// The password stays out of logs.
impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Pending::Password { username, .. } => f.debug_struct("Password").field("username", username).finish_non_exhaustive(),
            Pending::Device => f.write_str("Device"),
        }
    }
}

/// Where a sign-in is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The server, the user name and the password are asked.
    Idle,
    /// The account's second step: the code of the authenticator app.
    Mfa { base_url: String, step: TwoStep },
    /// A code to approve on another device; None while it is asked for.
    Device { code: Option<DeviceCode>, until: Option<Instant> },
    /// The server uses a certificate of its own: the person is asked.
    Certificate { base_url: String, fingerprint: String, pending: Pending },
    /// The server was found over plain HTTP only, at an address typed
    /// without `http://`: the person is told before anything is sent.
    Unencrypted { base_url: String, pending: Pending },
}

/// Everything the home window shows.
#[derive(Clone, Debug)]
pub struct Home {
    /// The server's address as typed (`set_server`), "" = the saved one.
    address: String,
    /// The server last used, as a base URL.
    server: String,
    account: Option<SignedIn>,
    busy: bool,
    error: String,
    notice: String,
    step: Step,
    /// The server the person agreed to sign in to without encryption, for
    /// the sign-in being made.
    unencrypted_ok: Option<String>,
    sign_in_error: String,
    hosts: Vec<Host>,
    hosts_loading: bool,
    hosts_error: String,
    connecting: String,
    /// Another one with every sign-in, sign-out and cancel: an answer that
    /// belongs to an earlier one is dropped.
    epoch: u64,
    /// Another one with every change the window has to show.
    version: u64,
}

impl Default for Home {
    fn default() -> Self {
        Home::from_saved(&Saved::default())
    }
}

impl Home {
    /// The state at start: a saved sign-in shows the computers at once.
    pub fn from_saved(saved: &Saved) -> Home {
        let account = saved.signed_in();
        Home {
            address: String::new(),
            server: saved.server.clone(),
            hosts_loading: account.is_some(),
            account,
            busy: false,
            error: String::new(),
            notice: String::new(),
            step: Step::Idle,
            unencrypted_ok: None,
            sign_in_error: String::new(),
            hosts: Vec::new(),
            hosts_error: String::new(),
            connecting: String::new(),
            epoch: 0,
            version: 1,
        }
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn account(&self) -> Option<&SignedIn> {
        self.account.as_ref()
    }

    pub fn step(&self) -> &Step {
        &self.step
    }

    fn touch(&mut self) {
        self.version += 1;
    }

    /// The state as QML reads it (see the top of this file).
    pub fn state_json(&self, now: Instant) -> Value {
        let mut sign_in = json!({ "step": "idle", "code": "", "qr": "", "link": "", "expiresIn": 0, "error": self.sign_in_error, "fingerprint": "" });
        match &self.step {
            Step::Idle => {}
            Step::Mfa { .. } => sign_in["step"] = json!("mfa"),
            Step::Device { code, until } => {
                sign_in["step"] = json!("device");
                if let Some(code) = code {
                    sign_in["code"] = json!(code.code);
                    sign_in["qr"] = json!(code.qr);
                    sign_in["link"] = json!(code.link);
                    sign_in["expiresIn"] = json!(until.map_or(0, |u| u.saturating_duration_since(now).as_secs()));
                }
            }
            Step::Certificate { fingerprint, .. } => {
                sign_in["step"] = json!("certificate");
                sign_in["fingerprint"] = json!(fingerprint);
            }
            Step::Unencrypted { .. } => sign_in["step"] = json!("unencrypted"),
        }
        // During a step the server it is with; otherwise the one last used.
        let server = match &self.step {
            Step::Mfa { base_url, .. } | Step::Certificate { base_url, .. } | Step::Unencrypted { base_url, .. } => base_url.clone(),
            _ => self.account.as_ref().map_or_else(|| self.server.clone(), |a| a.base_url.clone()),
        };
        json!({
            "server": server,
            "signedIn": self.account.is_some(),
            "username": self.account.as_ref().map_or("", |a| a.username.as_str()),
            "role": self.account.as_ref().map_or("", |a| a.role.as_str()),
            "busy": self.busy,
            "error": self.error,
            "notice": self.notice,
            "signIn": sign_in,
            "hosts": hosts::hosts_json(&self.hosts),
            "hostsLoading": self.hosts_loading,
            "hostsError": self.hosts_error,
            "connecting": self.connecting,
        })
    }

    /// The address a sign-in goes to: what was typed, else the server last
    /// used. None when there is neither.
    pub fn address(&self) -> Option<String> {
        let typed = self.address.trim();
        let address = if typed.is_empty() { self.server.trim() } else { typed };
        (!address.is_empty()).then(|| address.to_string())
    }

    pub fn set_server(&mut self, address: &str) {
        if self.address != address.trim() {
            // A yes to one server is not a yes to another.
            self.unencrypted_ok = None;
        }
        self.address = address.trim().to_string();
    }

    /// The server the person agreed to sign in to without encryption.
    pub fn unencrypted_ok(&self) -> Option<String> {
        self.unencrypted_ok.clone()
    }

    /// A request of a sign-in starts: its epoch, for the answer.
    pub fn begin(&mut self) -> u64 {
        self.epoch += 1;
        self.busy = true;
        self.error.clear();
        self.notice.clear();
        self.sign_in_error.clear();
        self.touch();
        self.epoch
    }

    /// True when an answer for `epoch` is still wanted.
    pub fn current(&self, epoch: u64) -> bool {
        self.epoch == epoch
    }

    /// Signed in: the computers are shown, and asked for.
    pub fn signed_in(&mut self, account: SignedIn) {
        self.epoch += 1;
        self.server = account.base_url.clone();
        self.address.clear();
        self.account = Some(account);
        self.busy = false;
        self.step = Step::Idle;
        self.unencrypted_ok = None;
        self.error.clear();
        self.notice.clear();
        self.sign_in_error.clear();
        self.hosts.clear();
        self.hosts_error.clear();
        self.hosts_loading = true;
        self.connecting.clear();
        self.touch();
    }

    /// The server's own view of the sign-in (its name or role changed).
    pub fn account_checked(&mut self, account: &SignedIn) {
        if let Some(mine) = self.account.as_mut().filter(|a| a.token == account.token) {
            if mine.username != account.username || mine.role != account.role {
                mine.username = account.username.clone();
                mine.role = account.role.clone();
                self.touch();
            }
        }
    }

    /// Signed out (by the person: `why` empty; or the server no longer
    /// takes the sign-in: `why` is the sentence the sign-in screen shows).
    pub fn signed_out(&mut self, why: &str) {
        self.epoch += 1;
        self.account = None;
        self.busy = false;
        self.step = Step::Idle;
        self.unencrypted_ok = None;
        self.error = why.to_string();
        self.notice.clear();
        self.sign_in_error.clear();
        self.hosts.clear();
        self.hosts_loading = false;
        self.hosts_error.clear();
        self.connecting.clear();
        self.touch();
    }

    /// The password was right and the account has a second step.
    pub fn two_step(&mut self, base_url: &str, step: TwoStep) {
        self.busy = false;
        self.step = Step::Mfa { base_url: base_url.to_string(), step };
        self.touch();
    }

    /// The second step's `(server, proof of the password step)`.
    pub fn two_step_now(&self) -> Option<(String, TwoStep)> {
        match &self.step {
            Step::Mfa { base_url, step } => Some((base_url.clone(), step.clone())),
            _ => None,
        }
    }

    /// A code is asked for: shown as soon as the server gave it.
    pub fn device_asked(&mut self) -> u64 {
        let epoch = self.begin();
        self.step = Step::Device { code: None, until: None };
        epoch
    }

    /// The server's code, good until its time runs out.
    pub fn device_code(&mut self, code: DeviceCode, now: Instant) {
        self.busy = false;
        let until = now + Duration::from_secs(code.expires_in);
        self.step = Step::Device { code: Some(code), until: Some(until) };
        self.touch();
    }

    /// The code shown can no longer be approved (the server said so, or its
    /// time ran out): the window offers a new one.
    pub fn device_expired(&mut self, now: Instant) {
        if let Step::Device { code: Some(_), until } = &mut self.step {
            *until = Some(now);
            self.touch();
        }
    }

    /// True while the code shown may still be approved.
    pub fn device_waiting(&self, now: Instant) -> bool {
        matches!(&self.step, Step::Device { code: Some(_), until: Some(until) } if *until > now)
    }

    /// A step of the sign-in failed. A certificate that is not trusted, or
    /// a server found over plain HTTP only, becomes the question about it
    /// (`pending` is done again after a yes; nothing was sent);
    /// a second step that took too long goes back to the password; anything
    /// else is said where the person is.
    pub fn sign_in_failed(&mut self, error: &AccountError, pending: Option<Pending>) {
        self.busy = false;
        match (error.kind, &error.cert_sha256, &error.server, pending) {
            (account::ErrorKind::CertificateNotTrusted, Some(fingerprint), Some(server), Some(pending)) => {
                self.step = Step::Certificate { base_url: server.clone(), fingerprint: fingerprint.clone(), pending };
            }
            (account::ErrorKind::NotEncrypted, _, Some(server), Some(pending)) => {
                self.step = Step::Unencrypted { base_url: server.clone(), pending };
            }
            (account::ErrorKind::WrongCode | account::ErrorKind::Unreachable | account::ErrorKind::TooManyAttempts | account::ErrorKind::Server, _, _, _)
                if matches!(self.step, Step::Mfa { .. }) =>
            {
                // The code can be typed again.
                self.sign_in_error = error.message.clone();
            }
            _ => {
                self.step = Step::Idle;
                self.sign_in_error = error.message.clone();
            }
        }
        self.touch();
    }

    /// The refusal of a code on the other device, in the server's words.
    pub fn device_denied(&mut self, reason: &str) {
        self.busy = false;
        self.step = Step::Idle;
        self.sign_in_error = reason.to_string();
        self.touch();
    }

    /// Cancel (the code, the question about the certificate or the plain
    /// connection) and Back (second step).
    pub fn cancel(&mut self) {
        self.epoch += 1;
        self.busy = false;
        self.step = Step::Idle;
        self.unencrypted_ok = None;
        self.sign_in_error.clear();
        self.error.clear();
        self.touch();
    }

    /// The person agreed to the certificate: `(server, fingerprint, what to
    /// do again)`. The sign-in goes on from the address as typed: the
    /// server is looked for again, and when the one agreed to turns out not
    /// to be a Lunaris server (another device's page at that name), the
    /// other addresses the typed one stands for still get their turn.
    pub fn certificate_agreed(&mut self) -> Option<(String, String, Pending)> {
        let Step::Certificate { base_url, fingerprint, pending } = self.step.clone() else { return None };
        self.step = Step::Idle;
        self.touch();
        Some((base_url, fingerprint, pending))
    }

    /// The person agreed to sign in to the server found over plain HTTP:
    /// what to do again, now allowed for that server.
    pub fn unencrypted_agreed(&mut self) -> Option<Pending> {
        let Step::Unencrypted { base_url, pending } = self.step.clone() else { return None };
        self.unencrypted_ok = Some(base_url);
        self.step = Step::Idle;
        self.touch();
        Some(pending)
    }

    /// The computers are being asked for; `shown` when the window says so
    /// (the first time and on Refresh, not on the quiet ones in between).
    pub fn hosts_asked(&mut self, shown: bool) {
        if shown && !self.hosts_loading {
            self.hosts_loading = true;
            self.touch();
        }
    }

    /// The server's list arrived.
    pub fn hosts_loaded(&mut self, hosts: Vec<Host>) {
        if self.hosts != hosts || self.hosts_loading || !self.hosts_error.is_empty() {
            self.hosts = hosts;
            self.hosts_loading = false;
            self.hosts_error.clear();
            self.touch();
        }
    }

    /// The list could not be had: the one shown stays, with the reason. A
    /// sign-in the server no longer takes signs the app out.
    pub fn hosts_failed(&mut self, error: &HostsError) {
        if error.signed_out() {
            self.signed_out(&error.message);
        } else if self.hosts_loading || self.hosts_error != error.message {
            self.hosts_loading = false;
            self.hosts_error = error.message.clone();
            self.touch();
        }
    }

    /// The favourites and last uses changed: the list shows them.
    pub fn lists_changed(&mut self, lists: &Lists) {
        for host in &mut self.hosts {
            host.favourite = lists.favourites.iter().any(|f| *f == host.id);
            host.last_used = lists.recent.get(&host.id).copied().unwrap_or(0);
        }
        hosts::sort_hosts(&mut self.hosts);
        self.touch();
    }

    /// The computer `id` of the list, if it can be opened now.
    pub fn host_to_open(&self, id: &str) -> Result<&Host, &'static str> {
        match self.hosts.iter().find(|h| h.id == id) {
            None => Err(MSG_NOT_LISTED),
            Some(host) if host.status == "Offline" => Err(MSG_OFFLINE),
            Some(host) => Ok(host),
        }
    }

    /// The computer `id` is being opened (its card says so), or "" no more.
    pub fn set_connecting(&mut self, id: &str) {
        if self.connecting != id {
            self.connecting = id.to_string();
            self.touch();
        }
    }

    /// A sentence for the person: something failed (`error`), or was done
    /// (`notice`). The one replaces the other.
    pub fn say(&mut self, error: &str, notice: &str) {
        if self.error != error || self.notice != notice {
            self.error = error.to_string();
            self.notice = notice.to_string();
            self.touch();
        }
    }
}

// ----------------------------------------------------- the app's one home

/// When the computers were last asked for, and for which sign-in they are
/// being asked for now (one request at a time for a sign-in). Tied to the
/// sign-in: the answer to a request of the account before does not stand
/// for the list of the one signed in now.
struct Refresh {
    last: Option<Instant>,
    /// The token of the sign-in whose list is on its way.
    asking: Option<String>,
}

impl Refresh {
    /// The list of the sign-in `token` is to be asked for: false when it
    /// already is.
    fn begin(&mut self, token: &str, now: Instant) -> bool {
        if self.asking.as_deref() == Some(token) {
            return false;
        }
        self.last = Some(now);
        self.asking = Some(token.to_string());
        true
    }

    /// The answer for the sign-in `token` came (an earlier sign-in's says
    /// nothing about the request that is on its way now).
    fn done(&mut self, token: &str) {
        if self.asking.as_deref() == Some(token) {
            self.asking = None;
        }
    }

    /// Time to ask again, by itself.
    fn due(&self, now: Instant) -> bool {
        self.asking.is_none() && self.last.is_none_or(|at| now.saturating_duration_since(at) >= REFRESH_EVERY)
    }
}

static HOME: Mutex<Option<Home>> = Mutex::new(None);
static REFRESH: Mutex<Refresh> = Mutex::new(Refresh { last: None, asking: None });
/// Whether the saved sign-in was checked with its server in this run.
static CHECKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Whether the window shows the home (no stream, no file manager).
static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Requests on their way (the test driver waits for none).
static WORKING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// When the app started (`init`).
static STARTED_AT: OnceLock<Instant> = OnceLock::new();
/// Whether this run of the app is a link's: its first session came from a
/// `lunaris://` link, not from the home (decided once, by what comes first).
static LINK_FIRST: OnceLock<bool> = OnceLock::new();
/// A link handed over this soon after the start is what started the app
/// (macOS never puts the link on the command line: the click that starts
/// the app delivers it once the application runs, a moment after the
/// window opened).
const LINK_START_WINDOW: Duration = Duration::from_secs(3);

fn with<R>(f: impl FnOnce(&mut Home) -> R) -> R {
    let mut lock = HOME.lock().unwrap_or_else(|e| e.into_inner());
    f(lock.get_or_insert_with(|| Home::from_saved(&account::load())))
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("lunaris-home")
            .enable_all()
            .build()
            .expect("home runtime")
    })
}

/// Runs `work` off the Qt thread.
pub(crate) fn spawn(work: impl std::future::Future<Output = ()> + Send + 'static) {
    WORKING.fetch_add(1, Ordering::SeqCst);
    runtime().spawn(async move {
        work.await;
        WORKING.fetch_sub(1, Ordering::SeqCst);
    });
}

/// For host_settings.rs: the sign-in now,
pub(crate) fn signed_in_as() -> Option<SignedIn> {
    with(|h| h.account().cloned())
}

/// The ids of the server's computers the person sees.
pub(crate) fn listed_ids() -> Vec<String> {
    with(|h| h.hosts.iter().map(|host| host.id.clone()).collect())
}

/// the server no longer takes `account`,
pub(crate) fn ended_by_server(account: &SignedIn) {
    let mine = with(|h| {
        let mine = h.account().is_some_and(|a| a.token == account.token);
        if mine {
            h.signed_out(hosts::MSG_SIGNED_OUT);
        }
        mine
    });
    if mine {
        forget_locally();
    }
}

/// a sentence for the home,
pub(crate) fn say_error(message: &str) {
    with(|h| h.say(message, ""));
}

/// and the computers read again.
pub(crate) fn list_again() {
    refresh_hosts(true);
}

/// Reads the saved sign-in (once, at start, before anything connects): the
/// connections opened with its token then say who they are
/// (`account::user_agent_for`), in a window of one session too.
pub fn init() {
    let _ = STARTED_AT.set(Instant::now());
    let account = with(|h| h.account().cloned());
    account::use_sign_in(account.as_ref());
    #[cfg(feature = "test-home")]
    if let Some(script) = std::env::var_os("LUNARIS_TEST_HOME").and_then(|s| s.into_string().ok()) {
        // Never left for a program started later.
        std::env::remove_var("LUNARIS_TEST_HOME");
        test_driver::start(script);
    }
}

/// A `lunaris://` link was handed to the running app (by a second copy, or
/// by the system on macOS). When nothing was done in the home yet and the
/// app only just started, the link is what the app was started for.
pub fn link_arrived() {
    let since_start = STARTED_AT.get().map_or(Duration::MAX, |at| at.elapsed());
    LINK_FIRST.get_or_init(|| since_start <= LINK_START_WINDOW);
}

/// The app was started by a link (macOS).
pub fn link_first() -> bool {
    LINK_FIRST.get().copied().unwrap_or(false)
}

/// The person used the home (signed in, opened a computer): this run of
/// the app is theirs, whatever link comes later.
fn home_used() {
    LINK_FIRST.get_or_init(|| false);
}

/// Whether the app goes back to its home window when a stream ends, or
/// quits as before there was a home:
///  * a window opened for one session (command line, an application's
///    window) quits;
///  * someone is signed in: the home has their computers to show;
///  * nobody is, and the app was started by a link (`started`: on its
///    command line; `link_first`: handed over right after the start, as
///    macOS does): it quits when that link's session ends, as it always did;
///  * nobody is, and the person started the app themselves: the sign-in
///    window they opened is still theirs.
pub(crate) fn stays_open_for(started: crate::Started, link_first: bool, signed_in: bool) -> bool {
    match started {
        // Its window is that session's; the home is another one.
        crate::Started::OneSession | crate::Started::Link => false,
        _ if signed_in => true,
        crate::Started::Home => !link_first,
    }
}

pub fn stays_open() -> bool {
    stays_open_for(crate::started(), LINK_FIRST.get().copied().unwrap_or(false), with(|h| h.account().is_some()))
}

/// The server no longer takes the sign-in (or the person signed out):
/// forgotten on this computer.
fn forget_locally() {
    account::use_sign_in(None);
    crate::last_picture::forget_the_servers();
    if let Err(e) = account::forget_sign_in() {
        tracing::warn!("The saved sign-in could not be removed: {}", e);
    }
}

/// A sign-in the server gave for the request of `epoch`: kept and shown,
/// or, when the person cancelled meanwhile, ended at the server.
async fn complete_sign_in(epoch: u64, signed_in: SignedIn) {
    if !with(|h| h.current(epoch)) {
        let _ = account::sign_out(&signed_in).await;
        return;
    }
    let saved = account::save(&Saved::of(&signed_in));
    account::use_sign_in(Some(&signed_in));
    CHECKED.store(true, Ordering::SeqCst);
    with(|h| {
        h.signed_in(signed_in);
        if let Err(e) = saved {
            // Signed in for this run; the next start asks again.
            h.say(&e.message, "");
        }
    });
    refresh_hosts(true);
}

/// The server at the address of the sign-in being made. One found over
/// plain HTTP only, at an address typed without `http://`, is used once the
/// person agreed to that (`unencrypted_ok`); before, it is `NotEncrypted`
/// and nothing was sent to it.
async fn server_for(address: Option<String>, unencrypted_ok: Option<String>) -> Result<String, AccountError> {
    let Some(address) = address else {
        return Err(AccountError { kind: account::ErrorKind::BadAddress, message: MSG_NO_SERVER.into(), cert_sha256: None, server: None });
    };
    let found = account::find_server(&address).await?;
    if found.setup_needed {
        return Err(AccountError { kind: account::ErrorKind::Server, message: MSG_SETUP_NEEDED.into(), cert_sha256: None, server: None });
    }
    if found.unencrypted_fallback && unencrypted_ok.as_deref() != Some(found.base_url.as_str()) {
        return Err(AccountError::not_encrypted(&found.base_url));
    }
    Ok(found.base_url)
}

fn sign_in_password(username: String, password: String) {
    home_used();
    let (epoch, address, unencrypted_ok) = with(|h| (h.begin(), h.address(), h.unencrypted_ok()));
    spawn(async move {
        let pending = Pending::Password { username: username.clone(), password: password.clone() };
        let step = match server_for(address, unencrypted_ok).await {
            Ok(base) => account::sign_in_password(&base, &username, &password).await.map(|step| (base, step)),
            Err(e) => Err(e),
        };
        match step {
            Ok((_, PasswordStep::SignedIn(signed_in))) => complete_sign_in(epoch, signed_in).await,
            Ok((base, PasswordStep::TwoStep(two_step))) => with(|h| {
                if h.current(epoch) {
                    h.two_step(&base, two_step);
                }
            }),
            Err(e) => with(|h| {
                if h.current(epoch) {
                    h.sign_in_failed(&e, Some(pending));
                }
            }),
        }
    });
}

fn sign_in_mfa(code: String) {
    let Some((base, step)) = with(|h| h.two_step_now()) else { return };
    let epoch = with(|h| h.begin());
    spawn(async move {
        match account::sign_in_two_step(&base, &step, &code).await {
            Ok(signed_in) => complete_sign_in(epoch, signed_in).await,
            Err(e) => with(|h| {
                if h.current(epoch) {
                    h.sign_in_failed(&e, None);
                }
            }),
        }
    });
}

fn sign_in_device() {
    home_used();
    let (epoch, address, unencrypted_ok) = with(|h| (h.device_asked(), h.address(), h.unencrypted_ok()));
    spawn(async move {
        let started = match server_for(address, unencrypted_ok).await {
            Ok(base) => account::device_start(&base).await.map(|code| (base, code)),
            Err(e) => Err(e),
        };
        let (base, code) = match started {
            Ok(started) => started,
            Err(e) => {
                with(|h| {
                    if h.current(epoch) {
                        h.sign_in_failed(&e, Some(Pending::Device));
                    }
                });
                return;
            }
        };
        let (poll_token, interval) = (code.poll_token.clone(), Duration::from_secs(code.interval.max(1)));
        if !with(|h| {
            let current = h.current(epoch);
            if current {
                h.device_code(code, Instant::now());
            }
            current
        }) {
            return;
        }
        // Asked at the server's pace until approved, refused, cancelled
        // (another epoch) or out of time.
        loop {
            tokio::time::sleep(interval).await;
            if !with(|h| h.current(epoch) && h.device_waiting(Instant::now())) {
                with(|h| {
                    if h.current(epoch) {
                        h.device_expired(Instant::now());
                    }
                });
                return;
            }
            match account::device_poll(&base, &poll_token).await {
                Ok(DevicePoll::Waiting) => {}
                Ok(DevicePoll::Approved(signed_in)) => return complete_sign_in(epoch, signed_in).await,
                Ok(DevicePoll::Denied { reason }) => {
                    return with(|h| {
                        if h.current(epoch) {
                            h.device_denied(&reason);
                        }
                    })
                }
                Ok(DevicePoll::Expired) => {
                    return with(|h| {
                        if h.current(epoch) {
                            h.device_expired(Instant::now());
                        }
                    })
                }
                // The network may come back before the code runs out.
                Err(_) => {}
            }
        }
    });
}

fn trust_certificate() {
    let Some((base, fingerprint, pending)) = with(|h| h.certificate_agreed()) else { return };
    if !account::trust_certificate(&base, &fingerprint) {
        with(|h| h.say(MSG_CERTIFICATE_CHANGED, ""));
        return;
    }
    // Kept with the sign-in once it is made (`Saved::of`): what was agreed
    // to may still turn out not to be the Lunaris server.
    again(pending);
}

/// Yes to signing in over a connection that is not encrypted.
fn accept_unencrypted() {
    let Some(pending) = with(|h| h.unencrypted_agreed()) else { return };
    again(pending);
}

/// The sign-in a question interrupted, once more.
fn again(pending: Pending) {
    match pending {
        Pending::Password { username, password } => sign_in_password(username, password),
        Pending::Device => sign_in_device(),
    }
}

fn sign_out() {
    let Some(account) = with(|h| {
        let account = h.account().cloned();
        if account.is_some() {
            h.signed_out("");
        }
        account
    }) else {
        return;
    };
    forget_locally();
    // Ended at the server too; forgotten here whatever it answers.
    spawn(async move {
        if let Err(e) = account::sign_out(&account).await {
            tracing::warn!("The sign-in could not be ended at the server: {}", e);
        }
    });
}

/// The saved sign-in, asked of its server once in a run: only "no longer
/// good" signs the app out; a server that cannot be reached says nothing.
fn check_saved_sign_in() {
    if CHECKED.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(account) = with(|h| h.account().cloned()) else { return };
    spawn(async move {
        match account::check(&account).await {
            Ok(now) => {
                if now.username != account.username || now.role != account.role {
                    let _ = account::save(&Saved::of(&now));
                }
                with(|h| h.account_checked(&now));
            }
            Err(e) if e.kind == account::ErrorKind::NotSignedIn => {
                if with(|h| {
                    let mine = h.account().is_some_and(|a| a.token == account.token);
                    if mine {
                        h.signed_out(&e.message);
                    }
                    mine
                }) {
                    forget_locally();
                }
            }
            Err(_) => {}
        }
    });
}

/// Asks the server for the computers (one request at a time).
fn refresh_hosts(shown: bool) {
    let Some(account) = with(|h| {
        let account = h.account().cloned();
        if account.is_some() {
            h.hosts_asked(shown);
        }
        account
    }) else {
        return;
    };
    // One request at a time for this sign-in; a request still on its way
    // for the account before does not stand in for this one's.
    if !REFRESH.lock().unwrap_or_else(|e| e.into_inner()).begin(&account.token, Instant::now()) {
        return;
    }
    spawn(async move {
        let lists = hosts::load_lists(&hosts::lists_path(), &hosts::account_key(&account.username, &account.base_url));
        let mut answer = hosts::fetch_hosts(&account, &lists).await;
        for host in answer.iter_mut().flatten() {
            host.keep_known_id(crate::id_app::known_key);
        }
        REFRESH.lock().unwrap_or_else(|e| e.into_inner()).done(&account.token);
        let signed_out = with(|h| {
            // Of the account that is signed in now only.
            if !h.account().is_some_and(|a| a.token == account.token) {
                return false;
            }
            match answer {
                Ok(list) => {
                    h.hosts_loaded(list);
                    false
                }
                Err(e) => {
                    h.hosts_failed(&e);
                    e.signed_out()
                }
            }
        });
        if signed_out {
            forget_locally();
        }
    });
}

/// The account's favourites and last uses, as a file and a key in it.
fn lists_of(account: &SignedIn) -> (std::path::PathBuf, String) {
    (hosts::lists_path(), hosts::account_key(&account.username, &account.base_url))
}

fn set_favourite(id: &str, on: bool) {
    let Some(account) = with(|h| h.account().cloned()) else { return };
    let (path, key) = lists_of(&account);
    let lists = hosts::set_favourite(&path, &key, id, on);
    with(|h| h.lists_changed(&lists));
}

fn wake(id: String) {
    let Some(account) = with(|h| h.account().cloned()) else { return };
    spawn(async move {
        let answer = hosts::wake(&account, &id).await;
        let signed_out = with(|h| {
            if !h.account().is_some_and(|a| a.token == account.token) {
                return false;
            }
            match answer {
                Ok(sent) => {
                    h.say("", &sent);
                    false
                }
                Err(e) if e.signed_out() => {
                    h.signed_out(&e.message);
                    true
                }
                Err(e) => {
                    h.say(&e.message, "");
                    false
                }
            }
        });
        if signed_out {
            forget_locally();
        }
    });
}

/// The session that opens the computer `id` of the list with the sign-in,
/// noted as used now. None, with the reason shown, when it cannot be opened.
fn session_for(id: &str) -> Option<crate::bridge::AppArgs> {
    let found = with(|h| {
        let account = h.account().cloned();
        let host = h.host_to_open(id).map(|host| (host.name.clone(), host.can_files));
        match (account, host) {
            (Some(account), Ok((name, can_files))) => Some((account, name, can_files)),
            (_, Err(why)) => {
                h.say(why, "");
                None
            }
            (None, _) => None,
        }
    });
    let (account, name, can_files) = found?;
    let (host_id, source_id) = hosts::split_key(id);
    let Some(mut args) = hosts::session_args(&account.base_url, &account.token, host_id, &name) else {
        with(|h| h.say(MSG_CANNOT_OPEN, ""));
        return None;
    };
    args.source_id = source_id.map(str::to_string);
    args.source_no_files = source_id.is_some() && !can_files;
    crate::stream_memory::apply_defaults(&mut args);
    let (path, key) = lists_of(&account);
    let lists = hosts::record_used(&path, &key, id, hosts::now_secs());
    with(|h| {
        h.lists_changed(&lists);
        h.say("", "");
    });
    Some(args)
}

/// A computer is being opened by its ID (id_app.rs), or no more ("").
pub(crate) fn opening(id: &str) {
    if !id.is_empty() {
        home_used();
        crate::deeplink::cancel_pending();
    }
    with(|h| {
        h.set_connecting(id);
        h.say("", "");
    });
}

/// Opens the computer `id` in a window of its own, or brings the one it has
/// forward.
fn connect_to(id: &str) -> bool {
    home_used();
    if crate::session_windows::show(id) {
        return true;
    }
    let Some(args) = session_for(id) else { return false };
    // A link still waiting for its answer would be asked about instead.
    crate::deeplink::cancel_pending();
    crate::session_windows::start(args);
    true
}

/// Opens an application of the computer `id`, or a window open there, in a
/// window of its own (never a tab: it stands for that application's window).
fn open_app(id: &str, what: &str) -> bool {
    home_used();
    let window = crate::host_apps::is_window(what).then_some(what);
    let app = what.parse::<u32>().ok().filter(|n| *n > 0);
    if window.is_none() && app.is_none() {
        return false;
    }
    let Some(mut args) = session_for(id) else { return false };
    crate::stream_memory::for_window(&mut args, app, window);
    crate::deeplink::cancel_pending();
    crate::session_windows::start(args);
    true
}

/// Makes the computer `id` the one the file manager opens
/// (`StreamBridge.files_open_current()`), without a stream.
fn open_files(id: &str) -> bool {
    home_used();
    let Some(args) = session_for(id) else { return false };
    *crate::bridge::ACTIVE_CONFIG.lock().unwrap_or_else(|e| e.into_inner()) = Some(args);
    true
}

/// The window shows the home (or no longer does): the computers are kept
/// up to date only while it does.
fn set_active(active: bool) {
    ACTIVE.store(active, Ordering::SeqCst);
    if active {
        with(|h| h.set_connecting(""));
        check_saved_sign_in();
        refresh_hosts(false);
    }
}

/// The periodic part of `poll()`.
fn tick() {
    if !ACTIVE.load(Ordering::SeqCst) {
        return;
    }
    crate::id_app::tick();
    crate::this_computer::tick();
    let due = REFRESH.lock().unwrap_or_else(|e| e.into_inner()).due(Instant::now());
    if due {
        refresh_hosts(false);
    }
}

// ------------------------------------------------------------ the QObject

pub struct HomeBridgeRust {
    /// The version of the state QML was last told about.
    told: u64,
}

impl Default for HomeBridgeRust {
    fn default() -> Self {
        HomeBridgeRust { told: 0 }
    }
}

#[cxx_qt::bridge]
pub mod home_qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type HomeBridge = super::HomeBridgeRust;

        /// The state changed: read `state()` again.
        #[qsignal]
        fn changed(self: Pin<&mut HomeBridge>);

        /// Asked by the window ten times a second: says `changed()` when
        /// the state is another one, and keeps the computers up to date.
        #[qinvokable]
        fn poll(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn state(self: &HomeBridge) -> QString;
        /// The window shows the home: no stream and no file manager.
        #[qinvokable]
        fn set_active(self: Pin<&mut HomeBridge>, active: bool);
        /// Whether the app stays open on its home when a stream ends.
        #[qinvokable]
        fn stays_open(self: &HomeBridge) -> bool;

        #[qinvokable]
        fn set_server(self: Pin<&mut HomeBridge>, address: QString);
        #[qinvokable]
        fn sign_in_password(self: Pin<&mut HomeBridge>, username: QString, password: QString);
        #[qinvokable]
        fn sign_in_mfa(self: Pin<&mut HomeBridge>, code: QString);
        #[qinvokable]
        fn sign_in_device(self: Pin<&mut HomeBridge>);
        /// Yes to the certificate shown (`signIn.fingerprint`).
        #[qinvokable]
        fn trust_certificate(self: Pin<&mut HomeBridge>);
        /// Yes to signing in to the server found over plain HTTP only
        /// (`signIn.step` is `unencrypted`).
        #[qinvokable]
        fn accept_unencrypted(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn cancel_sign_in(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn sign_out(self: Pin<&mut HomeBridge>);

        #[qinvokable]
        fn refresh_hosts(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn set_favourite(self: Pin<&mut HomeBridge>, id: QString, on: bool);
        #[qinvokable]
        fn wake(self: Pin<&mut HomeBridge>, id: QString);
        #[qinvokable]
        fn connect_to(self: Pin<&mut HomeBridge>, id: QString) -> bool;
        #[qinvokable]
        fn open_files(self: Pin<&mut HomeBridge>, id: QString) -> bool;

        /// The picture a session of the computer `id` starts with, as JSON
        /// ("" = every computer's): { width, height, fps, bitrate, codec,
        /// own }; `own`: chosen for this computer.
        #[qinvokable]
        fn stream_of(self: &HomeBridge, id: QString) -> QString;
        /// Another one for it, as `stream_of` gives it; "" = as every computer.
        #[qinvokable]
        fn set_stream(self: Pin<&mut HomeBridge>, id: QString, values: QString);
        /// The settings of `id` are looked at ("" = no more): what it has to
        /// choose from is `state.lists` (computer_lists.rs).
        #[qinvokable]
        fn stream_open(self: Pin<&mut HomeBridge>, id: QString, online: bool);
        /// For those settings: this screen's refresh rate (Hz), how this
        /// window system gives a window the system's shortcuts, and the
        /// controllers, as StreamBridge has them.
        #[qinvokable]
        fn screen_refresh_rate(self: &HomeBridge) -> f64;
        /// What the cards show of the computers, by their ids:
        /// { id: { picture: address of the last one seen, screens: how many } }.
        #[qinvokable]
        fn looks(self: &HomeBridge) -> QString;
        #[qinvokable]
        fn system_keys_support(self: &HomeBridge) -> QString;
        #[qinvokable]
        fn gamepads_json(self: &HomeBridge) -> QString;
        #[qinvokable]
        fn vibrate_gamepad(self: &HomeBridge, slot: i32);
        /// A computer's own settings (host_settings.rs, `state.computer`).
        #[qinvokable]
        fn host_open(self: Pin<&mut HomeBridge>, id: QString);
        #[qinvokable]
        fn host_close(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn host_load(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn host_save(self: Pin<&mut HomeBridge>, changes: QString);
        #[qinvokable]
        fn host_password(self: Pin<&mut HomeBridge>, action: QString, value: QString);
        #[qinvokable]
        fn host_rename(self: Pin<&mut HomeBridge>, id: QString, name: QString);
        /// What an administrator does with a computer (host_care.rs,
        /// `state.care`): `care_open` says about which one and what, `care_act`
        /// does it; `care_look` reads the server's version.
        #[qinvokable]
        fn care_look(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn care_open(self: Pin<&mut HomeBridge>, id: QString, what: QString);
        #[qinvokable]
        fn care_act(self: Pin<&mut HomeBridge>, given: QString);
        /// Adding a computer, and changing one of another type
        /// (computer_form.rs, `state.form`): `form_open("")` is for a new
        /// one, `form_again` after a set-up that failed.
        #[qinvokable]
        fn form_open(self: Pin<&mut HomeBridge>, id: QString);
        #[qinvokable]
        fn form_save(self: Pin<&mut HomeBridge>, given: QString);
        #[qinvokable]
        fn form_again(self: Pin<&mut HomeBridge>);
        /// Another link that adds a Lunaris computer (`state.form.link`).
        #[qinvokable]
        fn form_link(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn form_close(self: Pin<&mut HomeBridge>);
        /// A computer's applications (host_apps.rs, JSON): `apps_open("")`
        /// is no more looked at, `apps_setup("")` asks for what an
        /// administrator sees, with a list it saves that.
        #[qinvokable]
        fn apps_open(self: Pin<&mut HomeBridge>, id: QString);
        #[qinvokable]
        fn apps_load(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn apps_state(self: &HomeBridge) -> QString;
        #[qinvokable]
        fn apps_setup(self: Pin<&mut HomeBridge>, list: QString);
        /// Opens the application `what` ("3") or the open window `what`
        /// ("window:12") of the computer `id` in a window of its own.
        #[qinvokable]
        fn open_app(self: Pin<&mut HomeBridge>, id: QString, what: QString) -> bool;

        /// Computers reached by ID (id_app.rs). `id_connect`: "" when it is
        /// being opened, else why not; `password` "" uses the remembered one.
        #[qinvokable]
        fn id_connect(self: Pin<&mut HomeBridge>, id: QString, password: QString, remember: bool) -> QString;
        /// The window asks for the password of `id.askAgain`.
        #[qinvokable]
        fn id_asked_again(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn id_rename(self: Pin<&mut HomeBridge>, id: QString, name: QString);
        #[qinvokable]
        fn id_forget(self: Pin<&mut HomeBridge>, id: QString);
        /// The first screen's answer: `help` = someone is to help here.
        #[qinvokable]
        fn id_welcomed(self: Pin<&mut HomeBridge>, help: bool);
        /// This computer can be controlled by its ID and password, or not.
        #[qinvokable]
        fn id_share(self: Pin<&mut HomeBridge>, on: bool);
        #[qinvokable]
        fn id_let_anyone(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn id_new_password(self: Pin<&mut HomeBridge>);
        // This computer's agent (this_computer.rs).
        /// The "This computer" page is looked at.
        #[qinvokable]
        fn machine_seen(self: Pin<&mut HomeBridge>, on: bool);
        /// The link of the state was opened.
        #[qinvokable]
        fn machine_link_opened(self: Pin<&mut HomeBridge>);
        /// Joins a server with its join code.
        #[qinvokable]
        fn machine_join(self: Pin<&mut HomeBridge>, code: QString);
        /// Joins a server by signing in to it.
        #[qinvokable]
        fn machine_sign_in(self: Pin<&mut HomeBridge>, url: QString, user: QString, password: QString, code: QString);
        #[qinvokable]
        fn machine_leave(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn machine_restart(self: Pin<&mut HomeBridge>);
        /// The Lunaris server on this computer on or off.
        #[qinvokable]
        fn machine_server(self: Pin<&mut HomeBridge>, on: bool);
        #[qinvokable]
        fn machine_server_set_up(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn machine_autostart(self: Pin<&mut HomeBridge>, on: bool);
        /// Ends one viewer's session.
        #[qinvokable]
        fn machine_disconnect(self: Pin<&mut HomeBridge>, id: QString);
        #[qinvokable]
        fn machine_check_update(self: Pin<&mut HomeBridge>);
        #[qinvokable]
        fn machine_update(self: Pin<&mut HomeBridge>);
        /// One change of who may connect by ID (this_computer.rs `id_args`).
        #[qinvokable]
        fn machine_id(self: Pin<&mut HomeBridge>, action: QString, value: QString);
        /// Brings the window of a computer that is open forward.
        #[qinvokable]
        fn show_window(self: Pin<&mut HomeBridge>, id: QString) -> bool;
        /// The session of this window is over, with `message` ("" for
        /// none): told to the home's window.
        #[qinvokable]
        fn session_ended(self: Pin<&mut HomeBridge>, message: QString);
        /// Computers are opened as tabs of this window (Settings).
        #[qinvokable]
        fn set_tabs(self: Pin<&mut HomeBridge>, on: bool);
        /// The tabs to open or to bring forward, as JSON; "" for none.
        #[qinvokable]
        fn take_tabs(self: Pin<&mut HomeBridge>) -> QString;
        /// The tab of `session` closed, with a sentence or "".
        #[qinvokable]
        fn tab_ended(self: Pin<&mut HomeBridge>, session: i32, message: QString);
        /// The name of the computer this window shows, "" for none.
        #[qinvokable]
        fn session_name(self: &HomeBridge) -> QString;
        /// The page the app was asked to show ("here"), once; "" for none.
        #[qinvokable]
        fn take_page(self: Pin<&mut HomeBridge>) -> QString;

        /// A sentence for the person where the home is shown (a stream
        /// that failed, a link that could not be used); "" takes it away.
        #[qinvokable]
        fn show_error(self: Pin<&mut HomeBridge>, message: QString);
        /// Takes `error` and `notice` away.
        #[qinvokable]
        fn dismiss(self: Pin<&mut HomeBridge>);
    }
}

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use std::pin::Pin;

impl home_qobject::HomeBridge {
    pub fn poll(mut self: Pin<&mut Self>) {
        tick();
        // All only grow.
        let version = with(|h| h.version()) + crate::id_app::version() + crate::this_computer::version() + crate::session_windows::version() + crate::host_settings::version() + crate::computer_lists::version() + crate::host_apps::version() + crate::host_care::version() + crate::computer_form::version();
        if self.as_ref().rust().told != version {
            self.as_mut().rust_mut().told = version;
            self.as_mut().changed();
        }
    }

    pub fn state(&self) -> QString {
        let (mut state, signed_in) = with(|h| (h.state_json(Instant::now()), h.account().is_some()));
        state["id"] = crate::id_app::state(signed_in);
        // The computers with a window of their own now.
        state["open"] = serde_json::json!(crate::session_windows::keys());
        state["machine"] = crate::this_computer::state();
        state["computer"] = crate::host_settings::state();
        state["lists"] = crate::computer_lists::state();
        state["apps"] = crate::host_apps::mark();
        state["care"] = with(|h| crate::host_care::state(&h.hosts));
        state["form"] = crate::computer_form::state();
        QString::from(&state.to_string())
    }

    pub fn stream_of(&self, id: QString) -> QString {
        QString::from(&crate::stream_memory::of_computer(&id.to_string()).to_string())
    }

    pub fn set_stream(self: Pin<&mut Self>, id: QString, values: QString) {
        crate::stream_memory::choose(&id.to_string(), &values.to_string());
    }

    pub fn stream_open(self: Pin<&mut Self>, id: QString, online: bool) {
        crate::computer_lists::open(&id.to_string(), online);
    }

    pub fn looks(&self) -> QString {
        let mut looks = serde_json::Map::new();
        for (id, screens) in crate::computer_lists::screens() {
            looks.insert(id, serde_json::json!({ "screens": screens }));
        }
        for (id, picture) in crate::last_picture::addresses() {
            looks.entry(id).or_insert_with(|| serde_json::json!({}))["picture"] = picture;
        }
        QString::from(&serde_json::Value::Object(looks).to_string())
    }

    pub fn screen_refresh_rate(&self) -> f64 {
        crate::bridge::screen_hz()
    }

    pub fn system_keys_support(&self) -> QString {
        QString::from(crate::bridge::system_keys_kind())
    }

    pub fn gamepads_json(&self) -> QString {
        crate::gamepad::start();
        QString::from(&crate::gamepad::pads_json())
    }

    pub fn vibrate_gamepad(&self, slot: i32) {
        crate::gamepad::vibrate(slot);
    }

    pub fn host_open(self: Pin<&mut Self>, id: QString) {
        crate::host_settings::open(&id.to_string());
    }

    pub fn host_close(self: Pin<&mut Self>) {
        crate::host_settings::close();
    }

    pub fn host_load(self: Pin<&mut Self>) {
        crate::host_settings::load();
    }

    pub fn host_save(self: Pin<&mut Self>, changes: QString) {
        crate::host_settings::save(&changes.to_string());
    }

    pub fn host_password(self: Pin<&mut Self>, action: QString, value: QString) {
        crate::host_settings::password(&action.to_string(), &value.to_string());
    }

    pub fn host_rename(self: Pin<&mut Self>, id: QString, name: QString) {
        crate::host_settings::rename(&id.to_string(), &name.to_string());
    }

    pub fn care_look(self: Pin<&mut Self>) {
        crate::host_care::look();
    }

    pub fn care_open(self: Pin<&mut Self>, id: QString, what: QString) {
        crate::host_care::open(&id.to_string(), &what.to_string());
    }

    pub fn care_act(self: Pin<&mut Self>, given: QString) {
        crate::host_care::act(&given.to_string());
    }

    pub fn form_open(self: Pin<&mut Self>, id: QString) {
        crate::computer_form::open(&id.to_string());
    }

    pub fn form_save(self: Pin<&mut Self>, given: QString) {
        crate::computer_form::save(&given.to_string());
    }

    pub fn form_again(self: Pin<&mut Self>) {
        crate::computer_form::again();
    }

    pub fn form_link(self: Pin<&mut Self>) {
        crate::computer_form::another_link();
    }

    pub fn form_close(self: Pin<&mut Self>) {
        crate::computer_form::close();
    }

    pub fn apps_open(self: Pin<&mut Self>, id: QString) {
        crate::host_apps::open(&id.to_string());
    }

    pub fn apps_load(self: Pin<&mut Self>) {
        crate::host_apps::load();
    }

    pub fn apps_state(&self) -> QString {
        QString::from(&crate::host_apps::state().to_string())
    }

    pub fn apps_setup(self: Pin<&mut Self>, list: QString) {
        let list = list.to_string();
        crate::host_apps::setup(Some(list.as_str()).filter(|l| !l.is_empty()));
    }

    pub fn open_app(self: Pin<&mut Self>, id: QString, what: QString) -> bool {
        open_app(&id.to_string(), &what.to_string())
    }

    pub fn id_connect(self: Pin<&mut Self>, id: QString, password: QString, remember: bool) -> QString {
        QString::from(crate::id_app::connect(&id.to_string(), &password.to_string(), remember).err().unwrap_or(""))
    }

    pub fn id_asked_again(self: Pin<&mut Self>) {
        crate::id_app::asked_again();
    }

    pub fn id_rename(self: Pin<&mut Self>, id: QString, name: QString) {
        crate::id_app::rename(&id.to_string(), &name.to_string());
    }

    pub fn id_forget(self: Pin<&mut Self>, id: QString) {
        crate::id_app::forget(&id.to_string());
    }

    pub fn id_welcomed(self: Pin<&mut Self>, help: bool) {
        crate::id_app::welcomed(help);
    }

    pub fn id_share(self: Pin<&mut Self>, on: bool) {
        crate::id_app::share(on);
    }

    pub fn id_let_anyone(self: Pin<&mut Self>) {
        crate::id_app::let_anyone();
    }

    pub fn id_new_password(self: Pin<&mut Self>) {
        crate::id_app::new_password();
    }

    pub fn machine_seen(self: Pin<&mut Self>, on: bool) {
        crate::this_computer::seen(on);
    }

    pub fn machine_link_opened(self: Pin<&mut Self>) {
        crate::this_computer::link_opened();
    }

    pub fn machine_join(self: Pin<&mut Self>, code: QString) {
        crate::this_computer::join(&code.to_string());
    }

    pub fn machine_sign_in(self: Pin<&mut Self>, url: QString, user: QString, password: QString, code: QString) {
        crate::this_computer::sign_in(&url.to_string(), &user.to_string(), &password.to_string(), &code.to_string());
    }

    pub fn machine_leave(self: Pin<&mut Self>) {
        crate::this_computer::leave();
    }

    pub fn machine_server_set_up(self: Pin<&mut Self>) {
        crate::this_computer::own_server_set_up();
    }

    pub fn machine_server(self: Pin<&mut Self>, on: bool) {
        crate::this_computer::own_server(on);
    }

    pub fn machine_restart(self: Pin<&mut Self>) {
        crate::this_computer::restart();
    }

    pub fn machine_autostart(self: Pin<&mut Self>, on: bool) {
        crate::this_computer::autostart(on);
    }

    pub fn machine_disconnect(self: Pin<&mut Self>, id: QString) {
        crate::this_computer::disconnect(&id.to_string());
    }

    pub fn machine_check_update(self: Pin<&mut Self>) {
        crate::this_computer::check_update();
    }

    pub fn machine_update(self: Pin<&mut Self>) {
        crate::this_computer::update();
    }

    pub fn machine_id(self: Pin<&mut Self>, action: QString, value: QString) {
        crate::this_computer::change_id(&action.to_string(), &value.to_string());
    }

    pub fn show_window(self: Pin<&mut Self>, id: QString) -> bool {
        crate::session_windows::show(&id.to_string())
    }

    pub fn session_name(&self) -> QString {
        QString::from(crate::session_windows::name().as_str())
    }

    pub fn set_tabs(self: Pin<&mut Self>, on: bool) {
        crate::session_windows::use_tabs(on);
    }

    pub fn take_tabs(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::session_windows::take_tabs())
    }

    pub fn tab_ended(self: Pin<&mut Self>, session: i32, message: QString) {
        if let Some(session) = usize::try_from(session).ok().filter(|s| *s > 0) {
            crate::session_windows::tab_ended(session, &message.to_string());
        }
    }

    pub fn session_ended(self: Pin<&mut Self>, message: QString) {
        crate::session_windows::ended(&message.to_string());
    }

    pub fn take_page(self: Pin<&mut Self>) -> QString {
        QString::from(crate::take_page())
    }

    pub fn set_active(self: Pin<&mut Self>, active: bool) {
        set_active(active);
    }

    pub fn stays_open(&self) -> bool {
        stays_open()
    }

    pub fn set_server(self: Pin<&mut Self>, address: QString) {
        with(|h| h.set_server(&address.to_string()));
    }

    pub fn sign_in_password(self: Pin<&mut Self>, username: QString, password: QString) {
        sign_in_password(username.to_string(), password.to_string());
    }

    pub fn sign_in_mfa(self: Pin<&mut Self>, code: QString) {
        sign_in_mfa(code.to_string());
    }

    pub fn sign_in_device(self: Pin<&mut Self>) {
        sign_in_device();
    }

    pub fn trust_certificate(self: Pin<&mut Self>) {
        trust_certificate();
    }

    pub fn accept_unencrypted(self: Pin<&mut Self>) {
        accept_unencrypted();
    }

    pub fn cancel_sign_in(self: Pin<&mut Self>) {
        with(|h| h.cancel());
    }

    pub fn sign_out(self: Pin<&mut Self>) {
        sign_out();
    }

    pub fn refresh_hosts(self: Pin<&mut Self>) {
        refresh_hosts(true);
    }

    pub fn set_favourite(self: Pin<&mut Self>, id: QString, on: bool) {
        set_favourite(&id.to_string(), on);
    }

    pub fn wake(self: Pin<&mut Self>, id: QString) {
        wake(id.to_string());
    }

    pub fn connect_to(self: Pin<&mut Self>, id: QString) -> bool {
        connect_to(&id.to_string())
    }

    pub fn open_files(self: Pin<&mut Self>, id: QString) -> bool {
        open_files(&id.to_string())
    }

    pub fn show_error(self: Pin<&mut Self>, message: QString) {
        with(|h| h.say(&message.to_string(), ""));
    }

    pub fn dismiss(self: Pin<&mut Self>) {
        with(|h| h.say("", ""));
    }
}

// --------------------------------------------------------- the test driver

/// Drives the home without a screen, for the live check of a build (off
/// screen nobody can click). Only in a build made for that, with the cargo
/// feature `test-home` (never in a release that is installed):
///   cargo build --release -p client-desktop --features test-home
/// and there inert unless the app is started with `LUNARIS_TEST_HOME` set
/// to commands separated by `;`:
///   wait                      the start: the saved sign-in checked, the list loaded
///   signin|server|user|password
///   unencrypted               yes to the question about a plain HTTP server, then as signin
///   hosts                     asks for the computers again
///   files|<computer's name>   opens its file connection (no stream), waits for it
///   me                        asks the server whether the sign-in is still good
///   connect|<computer's name>|<seconds>   opens its stream, watches it that long
///   tabs                      computers are opened as tabs from here on
///   tab|<computer's name>|<seconds>   opens its tab or brings it forward, then
///                             says how every tab's stream does
///   apps|<computer's name>    asks for its applications and open windows
///   app|<computer's name>|<3 or window:12>|<seconds>   opens one, then says
///                             which windows this app has
///   care|<computer's name>|<what>|<given>   does what an administrator can
///                             (host_care.rs; `given` is JSON or empty)
///   link|<seconds>            the link that adds a computer, watched that long
///   form|<computer's name or empty>|<given>   adds or changes a computer
///                             (computer_form.rs; `given` is JSON)
///   endstream                 ends the stream as one that failed does, waits for the home
///   sleep|<seconds>           then says where the window is (`homeActive`)
///   device                    asks the server for a sign-in code, waits for it
///   waitsignin|<seconds>      waits until the code was approved (or no longer waits)
///   signout
///   quit
/// After each it prints `HOME-TEST <command> <state JSON>` (never a token
/// or password) to standard output.
#[cfg(feature = "test-home")]
mod test_driver {
    use super::*;

    fn settled() -> bool {
        WORKING.load(Ordering::SeqCst) == 0 && with(|h| !h.busy && !h.hosts_loading)
    }

    fn wait_settled() {
        let until = Instant::now() + Duration::from_secs(40);
        std::thread::sleep(Duration::from_millis(200));
        while !settled() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn report(command: &str, extra: Value) {
        let mut state = with(|h| h.state_json(Instant::now()));
        if !extra.is_null() {
            state["test"] = extra;
        }
        println!("HOME-TEST {command} {state}");
    }

    pub fn start(script: String) {
        std::thread::spawn(move || {
            for command in script.split(';').map(str::trim).filter(|c| !c.is_empty()) {
                let parts: Vec<&str> = command.split('|').collect();
                let mut extra = Value::Null;
                match parts.as_slice() {
                    ["wait"] => {
                        set_active(true);
                        wait_settled();
                    }
                    ["signin", server, user, password] => {
                        with(|h| h.set_server(server));
                        sign_in_password(user.to_string(), password.to_string());
                        wait_settled();
                    }
                    ["unencrypted"] => {
                        accept_unencrypted();
                        wait_settled();
                    }
                    ["hosts"] => {
                        refresh_hosts(true);
                        wait_settled();
                    }
                    ["files", name] => {
                        let id = with(|h| h.hosts.iter().find(|host| host.name == *name || host.id == *name).map(|host| host.id.clone()));
                        let opened = id.as_deref().is_some_and(open_files);
                        let mut files = Value::Null;
                        if opened {
                            let args = crate::bridge::ACTIVE_CONFIG.lock().unwrap_or_else(|e| e.into_inner()).clone();
                            if let Some(args) = args {
                                hosts::open_files(args);
                            }
                            let until = Instant::now() + Duration::from_secs(30);
                            loop {
                                std::thread::sleep(Duration::from_millis(250));
                                files = serde_json::from_str(&crate::files::state_json()).unwrap_or(Value::Null);
                                let done = files["connected"] == json!(true) || files["error"].as_str().is_some_and(|e| !e.is_empty());
                                if done || Instant::now() > until {
                                    break;
                                }
                            }
                            crate::files::close();
                        }
                        extra = json!({ "opened": opened, "connected": files["connected"], "status": files["status"], "error": files["error"] });
                    }
                    ["apps", name] => {
                        let id = with(|h| h.hosts.iter().find(|host| host.name == *name || host.id == *name).map(|host| host.id.clone()));
                        crate::host_apps::open(id.as_deref().unwrap_or(name));
                        let until = Instant::now() + Duration::from_secs(20);
                        while crate::host_apps::state()["busy"] == json!(true) && Instant::now() < until {
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        extra = crate::host_apps::state();
                    }
                    ["care", name, what, given] => {
                        let id = with(|h| h.hosts.iter().find(|host| host.name == *name || host.id == *name).map(|host| host.id.clone()));
                        crate::host_care::open(id.as_deref().unwrap_or(name), what);
                        crate::host_care::act(given);
                        let until = Instant::now() + Duration::from_secs(30);
                        std::thread::sleep(Duration::from_millis(300));
                        while with(|h| crate::host_care::state(&h.hosts))["busy"] == json!(true) && Instant::now() < until {
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        wait_settled();
                        extra = with(|h| crate::host_care::state(&h.hosts));
                    }
                    ["link", seconds] => {
                        crate::computer_form::open("");
                        std::thread::sleep(Duration::from_secs(seconds.parse().unwrap_or(5)));
                        extra = crate::computer_form::state()["link"].clone();
                        crate::computer_form::close();
                    }
                    ["form", name, given] => {
                        let id = with(|h| h.hosts.iter().find(|host| !name.is_empty() && host.name == *name).map(|host| host.id.clone()));
                        let settle = || {
                            let until = Instant::now() + Duration::from_secs(40);
                            std::thread::sleep(Duration::from_millis(300));
                            loop {
                                let s = crate::computer_form::state();
                                if (s["loading"] == json!(false) && s["busy"] == json!(false)) || Instant::now() > until {
                                    return s;
                                }
                                std::thread::sleep(Duration::from_millis(100));
                            }
                        };
                        crate::computer_form::open(id.as_deref().unwrap_or(""));
                        let loaded = settle();
                        crate::computer_form::save(given);
                        let after = settle();
                        crate::computer_form::close();
                        wait_settled();
                        extra = json!({ "source": loaded["source"], "through": loaded["through"], "done": after["done"], "error": after["error"], "setup": after["setup"] });
                    }
                    ["app", name, what, seconds] => {
                        let id = with(|h| h.hosts.iter().find(|host| host.name == *name || host.id == *name).map(|host| host.id.clone()));
                        // "first": the first window open there.
                        let listed = crate::host_apps::state()["windows"][0]["id"].as_str().unwrap_or("").to_string();
                        let opened = open_app(id.as_deref().unwrap_or(name), if *what == "first" { &listed } else { what });
                        std::thread::sleep(Duration::from_secs(seconds.parse().unwrap_or(10)));
                        extra = json!({ "opened": opened, "windows": crate::session_windows::keys() });
                    }
                    ["connect", name, seconds] => {
                        let id = with(|h| h.hosts.iter().find(|host| host.name == *name || host.id == *name).map(|host| host.id.clone()));
                        let opened = connect_to(id.as_deref().unwrap_or(name));
                        let until = Instant::now() + Duration::from_secs(seconds.parse().unwrap_or(20));
                        let (mut first_picture_ms, mut best_fps) = (Value::Null, 0.0f64);
                        let begun = Instant::now();
                        while opened && Instant::now() < until && !ACTIVE.load(Ordering::SeqCst) || (opened && begun.elapsed() < Duration::from_secs(2)) {
                            std::thread::sleep(Duration::from_millis(250));
                            if first_picture_ms.is_null() && crate::bridge::PICTURE_SHOWN.load(Ordering::Relaxed) {
                                first_picture_ms = json!(begun.elapsed().as_millis() as u64);
                            }
                            if let Some(stats) = crate::bridge::STREAM_STATS.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                                best_fps = best_fps.max(stats.fps);
                            }
                        }
                        let stats = crate::bridge::STREAM_STATS.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        extra = json!({
                            "opened": opened,
                            "homeActive": ACTIVE.load(Ordering::SeqCst),
                            "pictureShown": crate::bridge::PICTURE_SHOWN.load(Ordering::Relaxed),
                            "firstPictureMs": first_picture_ms,
                            "bestFps": best_fps,
                            "codec": stats.as_ref().map(|s| s.negotiated_codec.clone()),
                            "decodeBackend": stats.as_ref().map(|s| s.decode_backend.clone()),
                            "connection": stats.as_ref().map(|s| s.connection_type.clone()),
                        });
                    }
                    ["tabs"] => crate::session_windows::use_tabs(true),
                    // A computer's own settings: `open` a computer's, then `save`
                    // the changes, `password` an action and a value, `rename` it.
                    ["settings", action, rest @ ..] => {
                        let id = |name: &str| with(|h| h.hosts.iter().find(|host| host.name == name || host.id == name).map(|host| host.id.clone())).unwrap_or_default();
                        match (*action, rest) {
                            ("open", [name]) => crate::host_settings::open(&id(name)),
                            ("save", [changes]) => crate::host_settings::save(changes),
                            ("password", [action, value]) => crate::host_settings::password(action, value),
                            ("rename", [name, to]) => crate::host_settings::rename(&id(name), to),
                            ("stream", [name, values]) => crate::stream_memory::choose(&id(name), values),
                            ("lists", [name]) => crate::computer_lists::open(&id(name), true),
                            _ => {}
                        }
                        wait_settled();
                        extra = crate::host_settings::state();
                        if *action == "lists" {
                            extra = crate::computer_lists::state();
                        }
                        if let ("stream", [name, _]) = (*action, rest) {
                            extra = crate::stream_memory::of_computer(&id(name));
                        }
                    }
                    ["tab", name, seconds] => {
                        let id = with(|h| h.hosts.iter().find(|host| host.name == *name || host.id == *name).map(|host| host.id.clone()));
                        let opened = connect_to(id.as_deref().unwrap_or(name));
                        std::thread::sleep(Duration::from_secs(seconds.parse().unwrap_or(5)));
                        let sessions: Vec<Value> = with(|h| h.hosts.iter().map(|host| (host.id.clone(), host.name.clone())).collect::<Vec<_>>())
                            .into_iter()
                            .filter_map(|(id, name)| crate::session_windows::tab_of(&id).map(|session| (session, name)))
                            .map(|(session, name)| {
                                let _session = crate::per_session::enter(session);
                                let stats = crate::bridge::STREAM_STATS.lock().unwrap_or_else(|e| e.into_inner()).clone();
                                json!({
                                    "session": session, "name": name, "front": crate::per_session::in_front(),
                                    "picture": crate::bridge::PICTURE_SHOWN.load(Ordering::Relaxed),
                                    "fps": stats.as_ref().map(|s| s.fps),
                                    "connection": stats.as_ref().map(|s| s.connection_type.clone()),
                                    "codec": stats.as_ref().map(|s| s.negotiated_codec.clone()),
                                    "decode": stats.as_ref().map(|s| s.decode_backend.clone()),
                                    "present": stats.as_ref().map(|s| s.present_backend.clone()),
                                })
                            })
                            .collect();
                        extra = json!({ "opened": opened, "tabs": sessions });
                    }
                    ["endstream"] => {
                        *crate::bridge::STREAM_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = Some("Ended by the test".to_string());
                        let until = Instant::now() + Duration::from_secs(10);
                        while !ACTIVE.load(Ordering::SeqCst) && Instant::now() < until {
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        wait_settled();
                        extra = json!({ "homeActive": ACTIVE.load(Ordering::SeqCst) });
                    }
                    ["sleep", seconds] => {
                        std::thread::sleep(Duration::from_secs(seconds.parse().unwrap_or(1)));
                        extra = json!({ "homeActive": ACTIVE.load(Ordering::SeqCst) });
                    }
                    ["device"] => {
                        sign_in_device();
                        let until = Instant::now() + Duration::from_secs(20);
                        loop {
                            std::thread::sleep(Duration::from_millis(100));
                            let state = with(|h| h.state_json(Instant::now()));
                            let shown = state["signIn"]["code"].as_str().is_some_and(|c| !c.is_empty()) || state["signIn"]["step"] != json!("device");
                            if shown || Instant::now() > until {
                                break;
                            }
                        }
                    }
                    ["waitsignin", seconds] => {
                        let until = Instant::now() + Duration::from_secs(seconds.parse().unwrap_or(30));
                        while with(|h| h.account().is_none() && matches!(h.step(), Step::Device { .. })) && Instant::now() < until {
                            std::thread::sleep(Duration::from_millis(200));
                        }
                        wait_settled();
                    }
                    ["me"] => {
                        let account = with(|h| h.account().cloned());
                        let good = match account {
                            Some(account) => runtime().block_on(account::check(&account)).map(|a| a.username).map_err(|e| e.message),
                            None => Err("not signed in".to_string()),
                        };
                        extra = json!({ "signInGood": good.is_ok(), "answer": good.unwrap_or_else(|e| e) });
                    }
                    ["signout"] => {
                        sign_out();
                        wait_settled();
                    }
                    ["quit"] => {
                        report(command, Value::Null);
                        use std::io::Write;
                        let _ = std::io::stdout().flush();
                        // At once: the Qt thread is still running, and an
                        // ordinary exit would tear its objects down under it.
                        #[cfg(unix)]
                        // SAFETY: ends the process; nothing runs after it.
                        unsafe {
                            libc::_exit(0)
                        }
                        #[cfg(not(unix))]
                        std::process::exit(0);
                    }
                    _ => extra = json!({ "unknown": true }),
                }
                // Never the password of `signin`.
                report(parts[0], extra);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anna() -> SignedIn {
        SignedIn { base_url: "https://srv.example:8443".into(), token: "secret-token".into(), username: "anna".into(), role: "admin".into() }
    }

    fn host(id: &str, status: &str) -> Host {
        Host {
            id: id.to_string(),
            name: id.to_uppercase(),
            status: status.to_string(),
            os: "linux".into(),
            version: "0.11.2".into(),
            addresses: vec!["10.0.0.2".into()],
            favourite: false,
            last_used: 0,
            can_wake: false,
            needs_approval: false, kind: String::new(), connector: String::new(), via: String::new(), can_files: true,
            can_restart: false, can_update: false, can_game_mouse: false, address: String::new(), agent_name: String::new(),
            lunadesk_id: String::new(), lunadesk_key: None,
        }
    }

    fn error(kind: account::ErrorKind, message: &str) -> AccountError {
        AccountError { kind, message: message.into(), cert_sha256: None, server: None }
    }

    fn code(expires_in: u64) -> DeviceCode {
        DeviceCode {
            code: "BCDF-GHJK".into(),
            qr: "data:image/png;base64,AAAA".into(),
            link: "https://srv.example:8443/?login_code=BCDFGHJK".into(),
            expires_in,
            poll_token: "poll-secret".into(),
            interval: 2,
        }
    }

    #[test]
    fn a_first_start_asks_to_sign_in() {
        let home = Home::from_saved(&Saved::default());
        let state = home.state_json(Instant::now());
        assert_eq!(
            state,
            json!({
                "server": "", "signedIn": false, "username": "", "role": "", "busy": false, "error": "", "notice": "",
                "signIn": { "step": "idle", "code": "", "qr": "", "link": "", "expiresIn": 0, "error": "", "fingerprint": "" },
                "hosts": [], "hostsLoading": false, "hostsError": "", "connecting": ""
            })
        );
        assert_eq!(home.address(), None);
    }

    #[test]
    fn a_saved_sign_in_shows_the_computers_at_once_and_never_its_token() {
        let home = Home::from_saved(&Saved::of(&anna()));
        let state = home.state_json(Instant::now());
        assert_eq!(state["signedIn"], json!(true));
        assert_eq!((state["server"].as_str(), state["username"].as_str(), state["role"].as_str()), (Some("https://srv.example:8443"), Some("anna"), Some("admin")));
        // The list is on its way.
        assert_eq!(state["hostsLoading"], json!(true));
        assert!(!state.to_string().contains("secret-token"));
        assert!(!format!("{home:?}").contains("secret-token"));
        // Signed out, the server stays for the next sign-in.
        let home = Home::from_saved(&Saved::server_only("https://srv.example:8443"));
        assert_eq!(home.state_json(Instant::now())["server"], json!("https://srv.example:8443"));
        assert_eq!(home.address().as_deref(), Some("https://srv.example:8443"));
    }

    #[test]
    fn a_password_sign_in_with_its_second_step() {
        let mut home = Home::default();
        home.set_server(" 192.168.1.10:8090 ");
        assert_eq!(home.address().as_deref(), Some("192.168.1.10:8090"));
        let epoch = home.begin();
        assert_eq!(home.state_json(Instant::now())["busy"], json!(true));

        // A wrong password is said on the form.
        home.sign_in_failed(&error(account::ErrorKind::WrongPassword, "Wrong username or password."), None);
        let state = home.state_json(Instant::now());
        assert_eq!((state["busy"].as_bool(), state["signIn"]["step"].as_str(), state["signIn"]["error"].as_str()), (Some(false), Some("idle"), Some("Wrong username or password.")));
        assert!(home.current(epoch));

        // The right one, for an account with a second step.
        home.begin();
        home.two_step("http://192.168.1.10:8090", TwoStep { mfa_token: "mfa-secret".into(), username: "anna".into(), expires_in: 300 });
        let state = home.state_json(Instant::now());
        assert_eq!((state["signIn"]["step"].as_str(), state["server"].as_str(), state["signIn"]["error"].as_str()), (Some("mfa"), Some("http://192.168.1.10:8090"), Some("")));
        assert!(!state.to_string().contains("mfa-secret"));

        // A wrong code is typed again; one that took too long starts over.
        home.begin();
        home.sign_in_failed(&error(account::ErrorKind::WrongCode, "Wrong code."), None);
        let state = home.state_json(Instant::now());
        assert_eq!((state["signIn"]["step"].as_str(), state["signIn"]["error"].as_str()), (Some("mfa"), Some("Wrong code.")));
        assert!(home.two_step_now().is_some());
        home.begin();
        home.sign_in_failed(&error(account::ErrorKind::SignInExpired, "This sign-in took too long. Sign in again."), None);
        assert_eq!(home.state_json(Instant::now())["signIn"]["step"], json!("idle"));
        assert!(home.two_step_now().is_none());
    }

    #[test]
    fn signing_in_shows_the_account_and_asks_for_its_computers() {
        let mut home = Home::default();
        let epoch = home.begin();
        home.signed_in(anna());
        let state = home.state_json(Instant::now());
        assert_eq!((state["signedIn"].as_bool(), state["busy"].as_bool(), state["hostsLoading"].as_bool()), (Some(true), Some(false), Some(true)));
        assert_eq!(state["server"], json!("https://srv.example:8443"));
        // An answer of the sign-in that led here is no longer waited for.
        assert!(!home.current(epoch));

        home.hosts_loaded(vec![host("pc", "Online")]);
        let state = home.state_json(Instant::now());
        assert_eq!(state["hostsLoading"], json!(false));
        assert_eq!(state["hosts"][0]["id"], json!("pc"));
        assert_eq!(state["hosts"][0]["needsApproval"], json!(false));

        // The same list again changes nothing the window has to draw.
        let version = home.version();
        home.hosts_asked(false);
        home.hosts_loaded(vec![host("pc", "Online")]);
        assert_eq!(home.version(), version);
        home.hosts_loaded(vec![host("pc", "Busy")]);
        assert_ne!(home.version(), version);
    }

    #[test]
    fn a_cancelled_sign_in_drops_its_answer() {
        let mut home = Home::default();
        let epoch = home.begin();
        home.cancel();
        assert!(!home.current(epoch));
        let state = home.state_json(Instant::now());
        assert_eq!((state["busy"].as_bool(), state["signIn"]["step"].as_str()), (Some(false), Some("idle")));
    }

    #[test]
    fn a_code_counts_down_and_expires() {
        let mut home = Home::default();
        let start = Instant::now();
        let epoch = home.device_asked();
        let state = home.state_json(start);
        assert_eq!((state["signIn"]["step"].as_str(), state["busy"].as_bool(), state["signIn"]["code"].as_str()), (Some("device"), Some(true), Some("")));
        assert!(!home.device_waiting(start));

        home.device_code(code(300), start);
        let state = home.state_json(start + Duration::from_secs(100));
        assert_eq!(state["signIn"]["code"], json!("BCDF-GHJK"));
        assert_eq!(state["signIn"]["qr"], json!("data:image/png;base64,AAAA"));
        assert_eq!(state["signIn"]["link"], json!("https://srv.example:8443/?login_code=BCDFGHJK"));
        assert_eq!(state["signIn"]["expiresIn"], json!(200));
        assert_eq!(state["busy"], json!(false));
        assert!(!state.to_string().contains("poll-secret"));
        assert!(home.device_waiting(start + Duration::from_secs(299)));
        // Out of time: nothing is asked any more, the window offers a new code.
        assert!(!home.device_waiting(start + Duration::from_secs(300)));
        assert_eq!(home.state_json(start + Duration::from_secs(400))["signIn"]["expiresIn"], json!(0));
        home.device_expired(start + Duration::from_secs(10));
        assert_eq!(home.state_json(start + Duration::from_secs(10))["signIn"]["expiresIn"], json!(0));
        assert_eq!(home.state_json(start)["signIn"]["step"], json!("device"));
        assert!(home.current(epoch));

        // A new code is another request; refused on the other device.
        let next = home.device_asked();
        assert!(!home.current(epoch));
        home.device_code(code(300), start);
        home.device_denied("The sign-in was refused on the other device.");
        let state = home.state_json(start);
        assert_eq!((state["signIn"]["step"].as_str(), state["signIn"]["error"].as_str()), (Some("idle"), Some("The sign-in was refused on the other device.")));
        assert!(home.current(next));
    }

    #[test]
    fn a_certificate_of_its_own_is_asked_about_and_the_sign_in_goes_on() {
        let mut home = Home::default();
        home.set_server("srv.example");
        home.begin();
        let fingerprint = "ab".repeat(32);
        let untrusted = AccountError {
            kind: account::ErrorKind::CertificateNotTrusted,
            message: "The server's certificate is not trusted.".into(),
            cert_sha256: Some(fingerprint.clone()),
            server: Some("https://srv.example:8443".into()),
        };
        let pending = Pending::Password { username: "anna".into(), password: "pw-secret".into() };
        home.sign_in_failed(&untrusted, Some(pending.clone()));
        let state = home.state_json(Instant::now());
        assert_eq!(state["signIn"]["step"], json!("certificate"));
        assert_eq!(state["signIn"]["fingerprint"], json!(fingerprint));
        assert_eq!(state["signIn"]["error"], json!(""));
        assert_eq!(state["server"], json!("https://srv.example:8443"));
        assert_eq!(state["busy"], json!(false));
        assert!(!state.to_string().contains("pw-secret"));
        assert!(!format!("{home:?}").contains("pw-secret"));

        // Yes: the same sign-in again, from the address as typed (what was
        // agreed to may not be the Lunaris server among those it stands for).
        assert_eq!(home.certificate_agreed(), Some(("https://srv.example:8443".to_string(), fingerprint.clone(), pending.clone())));
        assert_eq!(home.address().as_deref(), Some("srv.example"));
        assert_eq!(home.state_json(Instant::now())["signIn"]["step"], json!("idle"));
        assert_eq!(home.certificate_agreed(), None);

        // Cancel goes back, and nothing is done again.
        home.begin();
        home.sign_in_failed(&untrusted, Some(pending));
        home.cancel();
        assert_eq!(home.state_json(Instant::now())["signIn"]["step"], json!("idle"));
        assert_eq!(home.certificate_agreed(), None);

        // A fingerprint that could not be read is only an error.
        home.begin();
        home.sign_in_failed(&AccountError { cert_sha256: None, ..untrusted.clone() }, Some(Pending::Device));
        let state = home.state_json(Instant::now());
        assert_eq!((state["signIn"]["step"].as_str(), state["signIn"]["error"].as_str()), (Some("idle"), Some("The server's certificate is not trusted.")));
    }

    #[test]
    fn a_server_without_encryption_is_asked_about_before_the_password_goes() {
        let mut home = Home::default();
        home.set_server("192.168.1.10:8090");
        home.begin();
        assert_eq!(home.unencrypted_ok(), None);
        let pending = Pending::Password { username: "anna".into(), password: "pw-secret".into() };
        home.sign_in_failed(&AccountError::not_encrypted("http://192.168.1.10:8090"), Some(pending.clone()));
        let state = home.state_json(Instant::now());
        assert_eq!((state["signIn"]["step"].as_str(), state["server"].as_str(), state["busy"].as_bool()), (Some("unencrypted"), Some("http://192.168.1.10:8090"), Some(false)));
        assert_eq!(state["signIn"]["error"], json!(""));
        assert!(!state.to_string().contains("pw-secret"));
        assert!(!format!("{home:?}").contains("pw-secret"));
        assert_eq!(home.unencrypted_ok(), None, "not before the yes");

        // Yes: the sign-in again, allowed for that server only.
        assert_eq!(home.unencrypted_agreed(), Some(pending.clone()));
        assert_eq!(home.unencrypted_ok().as_deref(), Some("http://192.168.1.10:8090"));
        assert_eq!(home.state_json(Instant::now())["signIn"]["step"], json!("idle"));
        assert_eq!(home.unencrypted_agreed(), None);
        // The same address typed again keeps the yes; another one does not.
        home.set_server("192.168.1.10:8090");
        assert!(home.unencrypted_ok().is_some());
        home.set_server("192.168.1.11:8090");
        assert_eq!(home.unencrypted_ok(), None);

        // Cancel: nothing is done again, and nothing stays allowed.
        home.begin();
        home.sign_in_failed(&AccountError::not_encrypted("http://192.168.1.11:8090"), Some(pending.clone()));
        home.cancel();
        assert_eq!(home.state_json(Instant::now())["signIn"]["step"], json!("idle"));
        assert_eq!((home.unencrypted_agreed(), home.unencrypted_ok()), (None, None));

        // Signed in (and out again): the next sign-in is asked anew.
        home.begin();
        home.sign_in_failed(&AccountError::not_encrypted("http://192.168.1.11:8090"), Some(pending));
        home.unencrypted_agreed();
        home.signed_in(SignedIn { base_url: "http://192.168.1.11:8090".into(), ..anna() });
        assert_eq!(home.unencrypted_ok(), None);
        // The saved address has its scheme: `http://` there is the person's choice.
        assert_eq!(home.address().as_deref(), Some("http://192.168.1.11:8090"));
    }

    #[test]
    fn a_window_a_link_started_ends_with_its_session() {
        use crate::Started::{Home as ByHand, Link, OneSession};
        // (started, a link came right after the start, signed in) -> stays
        for (started, link_first, signed_in, stays) in [
            // The person opened the app: its window is theirs.
            (ByHand, false, false, true),
            (ByHand, false, true, true),
            // macOS: the link that started the app came once it ran.
            (ByHand, true, false, false),
            (ByHand, true, true, true),
            // A link on the command line, started at once or asked about first.
            (Link, false, false, false),
            (Link, true, false, false),
            (Link, false, true, false),
            // A window for one session never has a home.
            (OneSession, false, false, false),
            (OneSession, false, true, false),
            (OneSession, true, true, false),
        ] {
            assert_eq!(stays_open_for(started, link_first, signed_in), stays, "{started:?} link_first={link_first} signed_in={signed_in}");
        }
    }

    #[test]
    fn the_list_is_asked_for_once_at_a_time_for_each_sign_in() {
        let start = Instant::now();
        let mut refresh = Refresh { last: None, asking: None };
        assert!(refresh.due(start));
        assert!(refresh.begin("anna-token", start));
        assert!(!refresh.begin("anna-token", start), "already on its way");
        assert!(!refresh.due(start + REFRESH_EVERY));

        // Anna signs out and Ben signs in while Anna's list is on its way:
        // Ben's is asked for at once, not at the next turn.
        assert!(refresh.begin("ben-token", start + Duration::from_secs(1)));
        // Anna's answer arrives (and is dropped): Ben's is still on its way.
        refresh.done("anna-token");
        assert!(!refresh.begin("ben-token", start + Duration::from_secs(2)));
        assert!(!refresh.due(start + Duration::from_secs(60)));
        refresh.done("ben-token");
        // Then again by itself, not faster than every ten seconds.
        assert!(!refresh.due(start + Duration::from_secs(1) + REFRESH_EVERY - Duration::from_millis(1)));
        assert!(refresh.due(start + Duration::from_secs(1) + REFRESH_EVERY));
    }

    #[test]
    fn a_sign_in_the_server_no_longer_takes_signs_the_app_out() {
        let mut home = Home::from_saved(&Saved::of(&anna()));
        home.hosts_loaded(vec![host("pc", "Online")]);
        // The server cannot be reached: the list stays, with the reason.
        home.hosts_asked(true);
        home.hosts_failed(&HostsError { kind: hosts::ErrorKind::Unreachable, message: hosts::MSG_UNREACHABLE.into() });
        let state = home.state_json(Instant::now());
        assert_eq!((state["signedIn"].as_bool(), state["hostsError"].as_str(), state["hosts"].as_array().map(Vec::len)), (Some(true), Some(hosts::MSG_UNREACHABLE), Some(1)));
        assert_eq!(state["hostsLoading"], json!(false));
        // It answers again.
        home.hosts_loaded(vec![host("pc", "Online")]);
        assert_eq!(home.state_json(Instant::now())["hostsError"], json!(""));

        // 401: signed out, with the sentence for the sign-in screen.
        let epoch = home.epoch();
        home.hosts_failed(&HostsError { kind: hosts::ErrorKind::SignedOut, message: hosts::MSG_SIGNED_OUT.into() });
        let state = home.state_json(Instant::now());
        assert_eq!((state["signedIn"].as_bool(), state["error"].as_str(), state["hosts"].as_array().map(Vec::len)), (Some(false), Some(hosts::MSG_SIGNED_OUT), Some(0)));
        assert_eq!(state["server"], json!("https://srv.example:8443"));
        assert!(!home.current(epoch));
        assert!(home.account().is_none());
    }

    #[test]
    fn signing_out_keeps_the_server_and_says_nothing() {
        let mut home = Home::from_saved(&Saved::of(&anna()));
        home.hosts_loaded(vec![host("pc", "Online")]);
        home.signed_out("");
        let state = home.state_json(Instant::now());
        assert_eq!((state["signedIn"].as_bool(), state["error"].as_str(), state["server"].as_str()), (Some(false), Some(""), Some("https://srv.example:8443")));
        assert_eq!(state["hosts"], json!([]));
        assert_eq!(home.address().as_deref(), Some("https://srv.example:8443"));
    }

    #[test]
    fn only_a_computer_that_is_on_and_listed_is_opened() {
        let mut home = Home::from_saved(&Saved::of(&anna()));
        home.hosts_loaded(vec![host("on", "Online"), host("busy", "Busy"), host("off", "Offline")]);
        assert_eq!(home.host_to_open("on").map(|h| h.name.as_str()), Ok("ON"));
        assert!(home.host_to_open("busy").is_ok());
        assert_eq!(home.host_to_open("off").err(), Some(MSG_OFFLINE));
        assert_eq!(home.host_to_open("gone").err(), Some(MSG_NOT_LISTED));

        home.set_connecting("on");
        assert_eq!(home.state_json(Instant::now())["connecting"], json!("on"));
        home.set_connecting("");
        assert_eq!(home.state_json(Instant::now())["connecting"], json!(""));
    }

    #[test]
    fn favourites_and_sentences_show_in_the_state() {
        let mut home = Home::from_saved(&Saved::of(&anna()));
        home.hosts_loaded(vec![host("a", "Online"), host("b", "Online")]);
        let mut lists = Lists::default();
        lists.favourites.push("b".into());
        lists.recent.insert("a".into(), 1_800_000_000);
        home.lists_changed(&lists);
        let state = home.state_json(Instant::now());
        // The favourite comes first.
        assert_eq!((state["hosts"][0]["id"].as_str(), state["hosts"][0]["favourite"].as_bool()), (Some("b"), Some(true)));
        assert_eq!(state["hosts"][1]["lastUsed"], json!(1_800_000_000u64));

        home.say("", hosts::MSG_WAKE_SENT);
        assert_eq!(home.state_json(Instant::now())["notice"], json!(hosts::MSG_WAKE_SENT));
        home.say("This computer is already on.", "");
        let state = home.state_json(Instant::now());
        assert_eq!((state["error"].as_str(), state["notice"].as_str()), (Some("This computer is already on."), Some("")));
        let version = home.version();
        home.say("", "");
        assert_ne!(home.version(), version);
        home.say("", "");
        assert_eq!(home.version(), version + 1);
    }

    #[test]
    fn only_the_apps_own_sign_in_names_the_app_on_its_connections() {
        // (The one test that touches the sign-in in use.)
        account::use_sign_in(Some(&anna()));
        assert_eq!(account::user_agent_for("secret-token"), Some(account::user_agent()));
        // A link's token, a computer's password, nothing.
        assert_eq!(account::user_agent_for("a-links-token"), None);
        assert_eq!(account::user_agent_for(""), None);
        account::use_sign_in(None);
        assert_eq!(account::user_agent_for("secret-token"), None);
    }

    #[test]
    fn the_servers_view_of_the_account_is_shown() {
        let mut home = Home::from_saved(&Saved::of(&anna()));
        let version = home.version();
        home.account_checked(&anna());
        assert_eq!(home.version(), version);
        home.account_checked(&SignedIn { role: "user".into(), ..anna() });
        assert_eq!(home.state_json(Instant::now())["role"], json!("user"));
        // Not another account's answer.
        home.account_checked(&SignedIn { token: "other".into(), username: "bob".into(), ..anna() });
        assert_eq!(home.state_json(Instant::now())["username"], json!("anna"));
    }
}

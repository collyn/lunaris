//! The approval helper's channel: lets the person at a computer answer the
//! "accept this connection?" questions of the Lunaris agent running there
//! as a daemon (the Windows service as SYSTEM; on Linux `--cli`, e.g. a
//! systemd user service, in the user's session), which shows nothing
//! itself. Without Qt or anything else of a desktop: the agent uses the
//! listening side ([`spawn_listener`], with its question state behind
//! [`Answerer`]), the optional tray program `lunaris-approval-helper`
//! (approval-helper/) the connecting side ([`connect`], [`run_answerer`]).
//!
//! The lines are those of the agent's stdio protocol (agent approval.rs),
//! after a first line saying the helper may answer:
//!
//! ```text
//! agent -> helper   @lunaris-approval-ready
//! agent -> helper   @lunaris-approval {"id":1,"requester":"huy (server x)","kind":"control","timeout_s":30}
//! agent -> helper   @lunaris-approval-cancel {"id":1}
//! helper -> agent   {"id":1,"accept":true}
//! ```
//!
//! On this channel (not on stdio) the agent also says, right after the
//! first line, what the tray offers, and the tray may ask for a restart:
//!
//! ```text
//! agent -> helper   @lunaris-agent-info {"web_url":"https://server:8090/"}
//! helper -> agent   @lunaris-agent-restart
//! ```
//!
//! An older agent drops a helper that asks for a restart (not an answer),
//! and the helper connects again; an older helper drops an agent that says
//! its info and connects again: both go together in one package.
//!
//! One helper answers at a time (others are disconnected at once); when it
//! goes away, the questions waiting count as declined and the agent is
//! unattended again (only the password lets anyone in) until a helper
//! connects again. With no helper at all (a server, a VPS) nothing changes.
//!
//! The channels and who may use them:
//!
//! - Windows: the named pipe [`PIPE_NAME`], created by the agent with
//!   `FILE_FLAG_FIRST_PIPE_INSTANCE` (it fails when someone else holds the
//!   name) and remote clients rejected. Owner SYSTEM; SYSTEM has full access
//!   and the user logged on in the agent's session (the console) only read
//!   and write: not `FILE_CREATE_PIPE_INSTANCE`, so nobody else can serve
//!   on the name while the agent holds it. The DACL follows that user (no
//!   one at the logon screen; then whoever logs on). A client is let in
//!   when it runs in the agent's session, as that user, from an executable
//!   in the agent's own folder (the install folder). The helper in turn
//!   only talks to a pipe owned by SYSTEM, Administrators or its own user,
//!   served from its session, and opens it at identification level (the
//!   server cannot act as the helper's user).
//! - Linux: the Unix socket `$XDG_RUNTIME_DIR/lunaris/approval.sock`
//!   (folder 0700, socket 0600), for the agent running as the user (a
//!   systemd user service or the login autostart, `--cli`). Both ends check
//!   that the other runs as the same user (`SO_PEERCRED`). An agent running
//!   as root or without `XDG_RUNTIME_DIR` (a system service) offers no
//!   channel: nobody is asked there.

use std::io;
use std::time::Duration;

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;
use tracing::{info, warn};

use serde::{Deserialize, Serialize};

/// A question put to the person here (also the JSON of the protocol).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Question {
    pub id: u64,
    /// Who asks, as the other side says of itself.
    pub requester: String,
    /// "control" or "files".
    pub kind: &'static str,
    /// Seconds until it counts as declined.
    pub timeout_s: u64,
}

/// What the one showing the questions is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Show this question.
    Ask(Question),
    /// Take question `id` down: answered, timed out, or withdrawn.
    Cancel(u64),
}

#[derive(Deserialize)]
struct Answer {
    id: u64,
    accept: bool,
}

/// The line of the protocol for `event` (without the newline).
pub fn event_line(event: &Event) -> String {
    match event {
        Event::Ask(q) => format!("@lunaris-approval {}", serde_json::to_string(q).unwrap_or_default()),
        Event::Cancel(id) => format!("@lunaris-approval-cancel {{\"id\":{}}}", id),
    }
}

/// The event of a line written by [`event_line`]; None for anything else.
pub fn parse_event_line(line: &str) -> Option<Event> {
    #[derive(Deserialize)]
    struct Asked {
        id: u64,
        requester: String,
        kind: String,
        timeout_s: u64,
    }
    #[derive(Deserialize)]
    struct Cancelled {
        id: u64,
    }
    let line = line.trim();
    if let Some(json) = line.strip_prefix("@lunaris-approval ") {
        let q: Asked = serde_json::from_str(json).ok()?;
        Some(Event::Ask(Question {
            id: q.id,
            requester: q.requester,
            kind: if q.kind == "files" { "files" } else { "control" },
            timeout_s: q.timeout_s,
        }))
    } else if let Some(json) = line.strip_prefix("@lunaris-approval-cancel ") {
        serde_json::from_str::<Cancelled>(json).ok().map(|c| Event::Cancel(c.id))
    } else {
        None
    }
}

/// The answer line of the protocol (without the newline).
pub fn answer_line(id: u64, accept: bool) -> String {
    format!("{{\"id\":{},\"accept\":{}}}", id, accept)
}

/// The answer in a line read from whoever answers: Ok(None) for an empty
/// line, Err for anything that is not an answer.
pub fn parse_answer_line(line: &str) -> Result<Option<(u64, bool)>, String> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(None);
    }
    serde_json::from_str::<Answer>(line).map(|a| Some((a.id, a.accept))).map_err(|e| e.to_string())
}

/// What the agent tells the tray about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentInfo {
    /// The web page of the agent's Lunaris server (`http(s)://`), when it
    /// has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_url: Option<String>,
    /// The agent passes on the chat of its sessions ([`ChatEntry`]): a
    /// helper that shows it says so with [`CHAT_READY_LINE`]. Agents from
    /// before the chat leave it out and take no chat lines.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chat: bool,
    /// The agent says who is connected to this computer ([`Viewers`]): a
    /// helper that shows it says so with [`VIEWERS_READY_LINE`]. Older
    /// agents leave it out and send no such lines.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub viewers: bool,
    /// Whether the agent has joined a Lunaris server (it has a key or a
    /// token for one): the helper offers its "Join a server" window by
    /// itself while it has not. Older agents leave it out (not known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined: Option<bool>,
    /// The agent says its ID access state when asked ([`IdState`],
    /// [`HelperRequest::IdAsk`]). Older agents leave it out: they take no
    /// such question (and would end the channel on one).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub id_access: bool,
    /// The agent may ask the helper to cover this computer's screens
    /// ([`Cover`]): a helper that can says so with [`COVER_READY_LINE`].
    /// Older agents leave it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cover: bool,
    /// The id the agent's server knows this computer by. Older agents leave
    /// it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_id: Option<String>,
    /// The agent is told who the person here knows
    /// ([`HelperRequest::Known`]). Older agents leave it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub known: bool,
}

/// This computer's screens covered while a viewer works on it (the people
/// here see a picture and a few words, not what is done): a window over
/// every screen but those in `keep`. `on` false takes the covers down.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cover {
    #[serde(default)]
    pub on: bool,
    /// The words shown, as the administrator set them (lines apart with
    /// `\n`); empty: the helper's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// A picture file the helper may read (PNG or JPEG), shown filling the
    /// screen; none: a plain background.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// The screens not covered, by name (Windows: `\\.\DISPLAY3`), or by
    /// place as `@x,y` (their top left corner on the desktop): the one the
    /// viewer sees.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<String>,
    /// Kept out of every capture of the screens (Windows 10 2004 and later:
    /// `WDA_EXCLUDEFROMCAPTURE`), and clicks go through: the viewer still
    /// sees and works on the screens under it. Only to a helper that said
    /// [`COVER_READY_HIDDEN_LINE`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

/// The helper covers screens when asked: the agent says so from now on.
pub const COVER_READY_LINE: &str = "@lunaris-cover-ready";
/// The same, and its covers can be kept out of the screen captures
/// ([`Cover::hidden`]).
pub const COVER_READY_HIDDEN_LINE: &str = "@lunaris-cover-ready hidden";
const COVER_PREFIX: &str = "@lunaris-cover ";

/// The line of the cover, agent to helper (without the newline).
pub fn cover_line(cover: &Cover) -> String {
    format!("{COVER_PREFIX}{}", serde_json::to_string(cover).unwrap_or_default())
}

/// The cover in a line of [`cover_line`]; None for anything else.
pub fn parse_cover_line(line: &str) -> Option<Cover> {
    serde_json::from_str(line.trim().strip_prefix(COVER_PREFIX)?).ok()
}

/// The agent's ID access (remote by ID and password through Lunadesk), as
/// the helper's window shows it to the person at this computer. The
/// password is in it only when asked for ([`HelperRequest::IdAsk`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdState {
    #[serde(default)]
    pub enabled: bool,
    /// The ID (digits only); empty while there is none yet.
    #[serde(default)]
    pub id: String,
    /// Whether there is a password.
    #[serde(default)]
    pub password_set: bool,
    /// The password, only when asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// The password was chosen by someone here (not generated).
    #[serde(default)]
    pub chosen: bool,
    /// The Lunadesk accounts that may connect.
    #[serde(default)]
    pub accounts: Vec<String>,
    /// Any signed-in Lunadesk account that knows the password may connect.
    #[serde(default)]
    pub any_account: bool,
    /// Anyone who has the ID and the password may connect.
    #[serde(default)]
    pub guests: bool,
    /// The hub has this computer registered now: it can be reached.
    #[serde(default)]
    pub online: bool,
    /// Viewer IDs never let in.
    #[serde(default)]
    pub blocked: Vec<String>,
    #[serde(default)]
    pub clipboard: bool,
    /// Files both ways in ID sessions; None from an agent that has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<bool>,
    /// The person here is asked about someone who connects for the first
    /// time; None from an agent that always asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_new: Option<bool>,
    /// The person here turned all remote control off, by ID or not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_off: bool,
}

const ID_ASK_LINE: &str = "@lunaris-id-ask";
const ID_ASK_PASSWORD_LINE: &str = "@lunaris-id-ask password";
const ID_PREFIX: &str = "@lunaris-id ";

/// The helper's question for the ID state, helper to agent.
pub fn id_ask_line(password: bool) -> &'static str {
    if password {
        ID_ASK_PASSWORD_LINE
    } else {
        ID_ASK_LINE
    }
}

/// Whether a line is [`id_ask_line`], and with the password.
pub fn parse_id_ask_line(line: &str) -> Option<bool> {
    match line.trim() {
        ID_ASK_LINE => Some(false),
        ID_ASK_PASSWORD_LINE => Some(true),
        _ => None,
    }
}

/// The line of the ID state, agent to helper (without the newline).
pub fn id_line(state: &IdState) -> String {
    format!("{ID_PREFIX}{}", serde_json::to_string(state).unwrap_or_default())
}

/// The ID state in a line of [`id_line`]; None for anything else.
pub fn parse_id_line(line: &str) -> Option<IdState> {
    serde_json::from_str(line.trim().strip_prefix(ID_PREFIX)?).ok()
}

/// Who is connected to this computer right now (stream sessions), as the
/// tray shows it: a name per session, in the order they came. A session
/// whose name is not known has an empty one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Viewers {
    #[serde(default)]
    pub names: Vec<String>,
    /// The same sessions with their connection ids, which the helper can
    /// disconnect ([`HelperRequest::Disconnect`]). Agents before 0.9.8 leave
    /// it out: they take no disconnect line (and would end the channel on
    /// one), so a helper offers it only when this is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people: Option<Vec<Viewer>>,
}

/// One session watching this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Viewer {
    /// The client's connection id (what [`disconnect_line`] names).
    pub id: String,
    /// Who it is, as the server says; empty when not known.
    #[serde(default)]
    pub name: String,
    /// When it came (Unix seconds).
    #[serde(default)]
    pub since: u64,
    /// A viewer that came by this computer's ID: the ID of its own (12
    /// digits; empty when it has none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub viewer_id: String,
    /// It is here for the first time: the person here is warned.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first_time: bool,
}

const DISCONNECT_PREFIX: &str = "@lunaris-viewer-disconnect ";
/// The longest connection id a disconnect line carries.
const MAX_VIEWER_ID: usize = 200;

/// Disconnect the session of connection `id`, helper to agent.
pub fn disconnect_line(id: &str) -> String {
    format!("{DISCONNECT_PREFIX}{id}")
}

const KNOWN_PREFIX: &str = "@lunaris-viewer-known ";

/// The person here knows the one of connection `id`, who is here for the
/// first time ([`Viewer::first_time`]), helper to agent.
pub fn known_line(id: &str) -> String {
    format!("{KNOWN_PREFIX}{id}")
}

/// The connection id of a line of [`known_line`]; None for anything else.
pub fn parse_known_line(line: &str) -> Option<String> {
    connection_in(line, KNOWN_PREFIX)
}

/// The connection id of a line of [`disconnect_line`]; None for anything
/// else, or an id no connection has (blank, too long, spaces or controls).
pub fn parse_disconnect_line(line: &str) -> Option<String> {
    connection_in(line, DISCONNECT_PREFIX)
}

fn connection_in(line: &str, prefix: &str) -> Option<String> {
    let id = line.trim_end_matches(['\r', '\n']).strip_prefix(prefix)?;
    let fine = !id.is_empty() && id.len() <= MAX_VIEWER_ID && !id.chars().any(|c| c.is_whitespace() || c.is_control());
    fine.then(|| id.to_string())
}

/// The helper shows who is connected: the agent says so from now on.
pub const VIEWERS_READY_LINE: &str = "@lunaris-viewers-ready";
const VIEWERS_PREFIX: &str = "@lunaris-viewers ";

/// The line of who is connected, agent to helper (without the newline).
pub fn viewers_line(viewers: &Viewers) -> String {
    format!("{VIEWERS_PREFIX}{}", serde_json::to_string(viewers).unwrap_or_default())
}

/// Who is connected in a line of [`viewers_line`]; None for anything else.
pub fn parse_viewers_line(line: &str) -> Option<Viewers> {
    serde_json::from_str(line.trim().strip_prefix(VIEWERS_PREFIX)?).ok()
}

/// A file named in a chat line: it is on this computer at `path`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatEntryFile {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// A line of the chat of this computer's sessions, as the helper shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatEntry {
    pub id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<ChatEntryFile>,
    /// The writer's name.
    #[serde(default)]
    pub from: String,
    /// Written here, at this computer.
    #[serde(default)]
    pub from_host: bool,
    /// Milliseconds since 1970.
    #[serde(default)]
    pub sent_at: i64,
    /// Written here, and nobody was there to get it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_sent: bool,
}

/// What the person here writes in the chat: a text, or a file of this
/// computer to offer (its full path).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSend {
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
}

/// The helper shows the chat: the agent sends its lines from now on.
pub const CHAT_READY_LINE: &str = "@lunaris-chat-ready";
const CHAT_PREFIX: &str = "@lunaris-chat ";
const CHAT_SEND_PREFIX: &str = "@lunaris-chat-send ";

/// The line of a chat entry, agent to helper (without the newline).
pub fn chat_line(entry: &ChatEntry) -> String {
    format!("{CHAT_PREFIX}{}", serde_json::to_string(entry).unwrap_or_default())
}

/// The entry in a line of [`chat_line`]; None for anything else.
pub fn parse_chat_line(line: &str) -> Option<ChatEntry> {
    serde_json::from_str(line.trim().strip_prefix(CHAT_PREFIX)?).ok()
}

/// The line of what the person here writes, helper to agent.
pub fn chat_send_line(send: &ChatSend) -> String {
    format!("{CHAT_SEND_PREFIX}{}", serde_json::to_string(send).unwrap_or_default())
}

/// What the person wrote in a line of [`chat_send_line`]; None for anything else.
pub fn parse_chat_send_line(line: &str) -> Option<ChatSend> {
    serde_json::from_str(line.trim().strip_prefix(CHAT_SEND_PREFIX)?).ok()
}

/// The line of the agent's info (without the newline).
pub fn info_line(info: &AgentInfo) -> String {
    format!("{INFO_PREFIX}{}", serde_json::to_string(info).unwrap_or_default())
}

/// The info in a line of [`info_line`]; None for anything else.
pub fn parse_info_line(line: &str) -> Option<AgentInfo> {
    serde_json::from_str(line.trim().strip_prefix(INFO_PREFIX)?).ok()
}

const INFO_PREFIX: &str = "@lunaris-agent-info ";

/// The helper's request that the agent start again.
pub const RESTART_LINE: &str = "@lunaris-agent-restart";

/// What the helper sends to the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelperRequest {
    /// The answer to question `id`.
    Answer { id: u64, accept: bool },
    /// Start the agent again (the tray's "Restart").
    Restart,
    /// This helper shows the chat ([`CHAT_READY_LINE`]); only to an agent
    /// whose [`AgentInfo::chat`] is set.
    ChatReady,
    /// The person here wrote in the chat; only after `ChatReady`.
    Chat(ChatSend),
    /// This helper shows who is connected ([`VIEWERS_READY_LINE`]); only to
    /// an agent whose [`AgentInfo::viewers`] is set.
    ViewersReady,
    /// The person here disconnects the session of this connection id; only
    /// to an agent whose [`Viewers::people`] came.
    Disconnect(String),
    /// The person here knows the one of this connection id; only to an agent
    /// whose [`AgentInfo::known`] is set.
    Known(String),
    /// Asks for the ID state ([`IdState`]), with the password or not; only
    /// to an agent whose [`AgentInfo::id_access`] is set.
    IdAsk { password: bool },
    /// This helper covers screens when asked ([`COVER_READY_LINE`]); only
    /// to an agent whose [`AgentInfo::cover`] is set.
    /// `hidden`: it can also keep them out of the captures.
    CoverReady { hidden: bool },
}

/// The agent's questions, as the listening side sees them.
pub trait Answerer: Send + Sync + 'static {
    /// What the tray is told about the agent when it connects.
    fn info(&self) -> AgentInfo {
        AgentInfo::default()
    }
    /// The person here asked the agent to start again.
    fn restart(&self) {}
    /// A helper shows the chat from now on: each line goes to `sink` (which
    /// must not block). Returns what [`Answerer::chat_detach`] takes.
    fn chat_attach(&self, _sink: Box<dyn Fn(ChatEntry) + Send + Sync>) -> u64 {
        0
    }
    /// The helper of `chat_attach`'s `token` went away.
    fn chat_detach(&self, _token: u64) {}
    /// The person here wrote in the chat.
    fn chat_send(&self, _send: ChatSend) {}
    /// A helper shows who is connected from now on: who is connected now,
    /// then every change, goes to `sink` (which must not block). Returns
    /// what [`Answerer::viewers_detach`] takes.
    fn viewers_attach(&self, _sink: Box<dyn Fn(Viewers) + Send + Sync>) -> u64 {
        0
    }
    /// Who is connected now, asked once (the helper's `viewers_attach`
    /// stays as it is).
    fn viewers_now(&self) -> Viewers {
        Viewers::default()
    }
    /// The helper of `viewers_attach`'s `token` went away.
    fn viewers_detach(&self, _token: u64) {}
    /// A helper covers screens from now on: the cover as it is now, then
    /// every change, goes to `sink` (which must not block). Returns what
    /// [`Answerer::cover_detach`] takes.
    /// `hidden`: the helper keeps its covers out of the captures.
    fn cover_attach(&self, _sink: Box<dyn Fn(Cover) + Send + Sync>, _hidden: bool) -> u64 {
        0
    }
    /// The helper of `cover_attach`'s `token` went away.
    fn cover_detach(&self, _token: u64) {}
    /// The person here disconnects the session of connection `id`.
    fn disconnect(&self, _id: &str) {}
    /// The person here knows the one of connection `id`.
    fn known(&self, _id: &str) {}
    /// The ID access state, with the password when `password`; None when
    /// it cannot be told.
    fn id_state(&self, _password: bool) -> Option<IdState> {
        None
    }
    /// A helper answers from now on: each question and withdrawal goes to
    /// `sink` (which must not block). Returns what [`Answerer::detach`]
    /// takes.
    fn attach(&self, sink: Box<dyn Fn(Event) + Send + Sync>) -> u64;
    /// The helper answered question `id`.
    fn answer(&self, id: u64, accept: bool);
    /// The helper of `attach`'s `token` went away: its questions count as
    /// declined, unless another one attached since.
    fn detach(&self, token: u64);
}

/// The agent's first line to a helper it lets answer (one turned away
/// gets nothing: the channel just closes).
pub const READY_LINE: &str = "@lunaris-approval-ready";

/// The named pipe on Windows.
pub const PIPE_NAME: &str = r"\\.\pipe\lunaris-approval";

/// The pipe this agent and helper use: [`PIPE_NAME`], or for a test agent
/// run beside the installed one (with its own helper) the name in
/// `LUNARIS_APPROVAL_PIPE`, taken only when it is [`PIPE_NAME`] with a
/// suffix (`…\lunaris-approval-test`). The pipe's security is the same.
pub fn pipe_name() -> String {
    pipe_name_from(std::env::var("LUNARIS_APPROVAL_PIPE").ok().as_deref())
}

fn pipe_name_from(asked: Option<&str>) -> String {
    match asked {
        Some(name)
            if name.len() > PIPE_NAME.len() + 1
                && name.starts_with(PIPE_NAME)
                && name.as_bytes()[PIPE_NAME.len()] == b'-'
                && name[PIPE_NAME.len() + 1..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') =>
        {
            name.to_string()
        }
        _ => PIPE_NAME.to_string(),
    }
}

/// The longest line read from the other end (questions carry what the
/// other side says of itself; answers are short).
const MAX_LINE: usize = 64 * 1024;

/// How often the helper tries again to reach the agent.
pub const RETRY: Duration = Duration::from_secs(3);

/// Reads one line (without its end) of at most `max` bytes; Ok(None) at the
/// end of the stream; Err for a longer line or one that is not UTF-8.
pub async fn read_line_capped<R: AsyncBufRead + Unpin>(reader: &mut R, max: usize) -> io::Result<Option<String>> {
    let mut line = Vec::new();
    loop {
        let buf = reader.fill_buf().await?;
        if buf.is_empty() {
            if line.is_empty() {
                return Ok(None);
            }
            break;
        }
        let (take, done) = match buf.iter().position(|b| *b == b'\n') {
            Some(i) => (i + 1, true),
            None => (buf.len(), false),
        };
        if line.len() + take > max + 1 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
        }
        line.extend_from_slice(&buf[..take]);
        reader.consume(take);
        if done {
            break;
        }
    }
    while matches!(line.last(), Some(b'\n' | b'\r')) {
        line.pop();
    }
    String::from_utf8(line).map(Some).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "not UTF-8"))
}

/// Agent side: the helper on `reader`/`writer` answers from now on, until
/// it goes away (the end of `reader`, an error, or a line that is not an
/// answer); then nobody answers any more ([`Answerer::detach`]).
pub async fn serve_answerer<R, W>(reader: R, mut writer: W, answerer: &dyn Answerer) -> io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let (tx, mut rx) = mpsc::unbounded_channel::<Event>();
    writer.write_all(format!("{READY_LINE}\n{}\n", info_line(&answerer.info())).as_bytes()).await?;
    writer.flush().await?;
    let generation = answerer.attach(Box::new(move |event| {
        let _ = tx.send(event);
    }));
    let (chat_tx, mut chat_rx) = mpsc::unbounded_channel::<ChatEntry>();
    let chat_token = std::sync::Mutex::new(None::<u64>);
    let (viewers_tx, mut viewers_rx) = mpsc::unbounded_channel::<Viewers>();
    let viewers_token = std::sync::Mutex::new(None::<u64>);
    let (id_tx, mut id_rx) = mpsc::unbounded_channel::<IdState>();
    let (cover_tx, mut cover_rx) = mpsc::unbounded_channel::<Cover>();
    let cover_token = std::sync::Mutex::new(None::<u64>);
    let mut reader = BufReader::new(reader);
    let read = async {
        loop {
            let Some(line) = read_line_capped(&mut reader, MAX_LINE).await? else {
                return Ok(());
            };
            if line.trim() == RESTART_LINE {
                info!("Approval helper: the person here asked for a restart");
                answerer.restart();
                continue;
            }
            if line.trim() == CHAT_READY_LINE {
                let mut token = chat_token.lock().unwrap_or_else(|e| e.into_inner());
                if token.is_none() {
                    let tx = chat_tx.clone();
                    *token = Some(answerer.chat_attach(Box::new(move |entry| {
                        let _ = tx.send(entry);
                    })));
                }
                continue;
            }
            if let Some(send) = parse_chat_send_line(&line) {
                answerer.chat_send(send);
                continue;
            }
            if let Some(id) = parse_known_line(&line) {
                answerer.known(&id);
                continue;
            }
            if let Some(id) = parse_disconnect_line(&line) {
                info!("Approval helper: the person here disconnects {}", id);
                answerer.disconnect(&id);
                continue;
            }
            if let Some(password) = parse_id_ask_line(&line) {
                if let Some(state) = answerer.id_state(password) {
                    let _ = id_tx.send(state);
                }
                continue;
            }
            if line.trim() == COVER_READY_LINE || line.trim() == COVER_READY_HIDDEN_LINE {
                let hidden = line.trim() == COVER_READY_HIDDEN_LINE;
                let mut token = cover_token.lock().unwrap_or_else(|e| e.into_inner());
                if token.is_none() {
                    let tx = cover_tx.clone();
                    *token = Some(answerer.cover_attach(
                        Box::new(move |cover| {
                            let _ = tx.send(cover);
                        }),
                        hidden,
                    ));
                }
                continue;
            }
            if line.trim() == VIEWERS_READY_LINE {
                let mut token = viewers_token.lock().unwrap_or_else(|e| e.into_inner());
                if token.is_none() {
                    let tx = viewers_tx.clone();
                    *token = Some(answerer.viewers_attach(Box::new(move |viewers| {
                        let _ = tx.send(viewers);
                    })));
                }
                continue;
            }
            match parse_answer_line(&line) {
                Ok(Some((id, accept))) => answerer.answer(id, accept),
                Ok(None) => {}
                Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidData, format!("not an answer: {e}"))),
            }
        }
    };
    let write = async {
        loop {
            let mut line = tokio::select! {
                event = rx.recv() => match event {
                    Some(event) => event_line(&event),
                    None => break,
                },
                Some(entry) = chat_rx.recv() => chat_line(&entry),
                Some(viewers) = viewers_rx.recv() => viewers_line(&viewers),
                Some(state) = id_rx.recv() => id_line(&state),
                Some(cover) = cover_rx.recv() => cover_line(&cover),
            };
            line.push('\n');
            writer.write_all(line.as_bytes()).await?;
            writer.flush().await?;
        }
        Ok::<(), io::Error>(())
    };
    let result = tokio::select! {
        r = read => r,
        w = write => w,
    };
    answerer.detach(generation);
    if let Some(token) = chat_token.lock().unwrap_or_else(|e| e.into_inner()).take() {
        answerer.chat_detach(token);
    }
    if let Some(token) = viewers_token.lock().unwrap_or_else(|e| e.into_inner()).take() {
        answerer.viewers_detach(token);
    }
    if let Some(token) = cover_token.lock().unwrap_or_else(|e| e.into_inner()).take() {
        answerer.cover_detach(token);
    }
    result
}

/// Helper side: once the agent said it lets this helper answer, calls
/// `on_ready`, then shows each question and withdrawal with `on_event`
/// (and what the agent says of itself with `on_info`) and sends the
/// answers and requests given on `requests`, until the agent goes away
/// (Ok) or sends something else (Err). Err(NotConnected) when the agent
/// turned this helper away (another one answers).
#[allow(clippy::too_many_arguments)]
pub async fn run_answerer<R, W>(
    reader: R,
    mut writer: W,
    on_ready: impl FnOnce(),
    on_event: impl Fn(Event),
    on_info: impl Fn(AgentInfo),
    on_chat: impl Fn(ChatEntry),
    on_viewers: impl Fn(Viewers),
    on_id: impl Fn(IdState),
    on_cover: impl Fn(Cover),
    requests: &mut mpsc::UnboundedReceiver<HelperRequest>,
) -> io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut reader = BufReader::new(reader);
    match read_line_capped(&mut reader, MAX_LINE).await? {
        Some(line) if line == READY_LINE => on_ready(),
        Some(_) => return Err(io::Error::new(io::ErrorKind::InvalidData, "not the agent")),
        None => return Err(io::Error::new(io::ErrorKind::NotConnected, "turned away: another helper answers")),
    }
    let read = async {
        loop {
            let Some(line) = read_line_capped(&mut reader, MAX_LINE).await? else {
                return Ok(());
            };
            if line.trim().is_empty() {
                continue;
            }
            if let Some(info) = parse_info_line(&line) {
                on_info(info);
                continue;
            }
            if let Some(entry) = parse_chat_line(&line) {
                on_chat(entry);
                continue;
            }
            if let Some(viewers) = parse_viewers_line(&line) {
                on_viewers(viewers);
                continue;
            }
            if let Some(state) = parse_id_line(&line) {
                on_id(state);
                continue;
            }
            if let Some(cover) = parse_cover_line(&line) {
                on_cover(cover);
                continue;
            }
            match parse_event_line(&line) {
                Some(event) => on_event(event),
                None => return Err(io::Error::new(io::ErrorKind::InvalidData, "not a question")),
            }
        }
    };
    let write = async {
        while let Some(request) = requests.recv().await {
            let mut line = match request {
                HelperRequest::Answer { id, accept } => answer_line(id, accept),
                HelperRequest::Restart => RESTART_LINE.to_string(),
                HelperRequest::ChatReady => CHAT_READY_LINE.to_string(),
                HelperRequest::Chat(send) => chat_send_line(&send),
                HelperRequest::ViewersReady => VIEWERS_READY_LINE.to_string(),
                HelperRequest::Disconnect(id) => disconnect_line(&id),
                HelperRequest::Known(id) => known_line(&id),
                HelperRequest::IdAsk { password } => id_ask_line(password).to_string(),
                HelperRequest::CoverReady { hidden: false } => COVER_READY_LINE.to_string(),
                HelperRequest::CoverReady { hidden: true } => COVER_READY_HIDDEN_LINE.to_string(),
            };
            line.push('\n');
            writer.write_all(line.as_bytes()).await?;
            writer.flush().await?;
        }
        Ok::<(), io::Error>(())
    };
    tokio::select! {
        r = read => r,
        w = write => w,
    }
}

/// The agent's two channels, each with the same security: the helper's (one
/// helper at a time), and the app's, open beside the helper's: this
/// computer's ID state, who is connected (and disconnecting one), starting
/// the agent again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Door {
    Helper,
    App,
}

/// The app's question who is connected now: one [`viewers_line`] comes back.
const VIEWERS_ASK_LINE: &str = "@lunaris-viewers-ask";
/// The app's question what the tray is told of the agent ([`info_line`]).
const INFO_ASK_LINE: &str = "@lunaris-agent-info-ask";

/// Agent side of the app's channel, until the app goes away: answers
/// [`id_ask_line`]s, [`VIEWERS_ASK_LINE`]s and [`INFO_ASK_LINE`]s, and does what
/// [`disconnect_line`] and [`RESTART_LINE`] ask (each answered with the
/// line itself). Anything else ends the channel.
async fn serve_app<R, W>(reader: R, mut writer: W, answerer: &dyn Answerer) -> io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut reader = BufReader::new(reader);
    while let Some(line) = read_line_capped(&mut reader, MAX_LINE).await? {
        let mut restart = false;
        let answer = if let Some(password) = parse_id_ask_line(&line) {
            id_line(&answerer.id_state(password).unwrap_or_default())
        } else if line.trim() == VIEWERS_ASK_LINE {
            viewers_line(&answerer.viewers_now())
        } else if line.trim() == INFO_ASK_LINE {
            info_line(&answerer.info())
        } else if let Some(id) = parse_disconnect_line(&line) {
            info!("The app: the person here disconnects {}", id);
            answerer.disconnect(&id);
            line.trim().to_string()
        } else if line.trim() == RESTART_LINE {
            restart = true;
            RESTART_LINE.to_string()
        } else {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "not a question of the app"));
        };
        writer.write_all(format!("{answer}\n").as_bytes()).await?;
        writer.flush().await?;
        if restart {
            info!("The app: the person here asked for a restart");
            // The answer reaches the app first: this may not return.
            tokio::time::sleep(Duration::from_millis(200)).await;
            answerer.restart();
        }
    }
    Ok(())
}

/// App side: one line to the agent, and its answer.
async fn ask_line(line: &str) -> io::Result<String> {
    let (r, mut w) = connect_door(Door::App).await?;
    w.write_all(format!("{line}\n").as_bytes()).await?;
    w.flush().await?;
    tokio::time::timeout(Duration::from_secs(5), read_line_capped(&mut BufReader::new(r), MAX_LINE))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "the agent did not answer"))??
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "the agent does not answer this"))
}

/// App side: who is connected to this computer; an error when no agent
/// runs, or one from before it answered this.
pub async fn ask_viewers() -> io::Result<Viewers> {
    parse_viewers_line(&ask_line(VIEWERS_ASK_LINE).await?).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not the viewers"))
}

/// App side: what the agent says of itself (its server's web page, whether
/// it joined one): on Windows its config is not this person's to read.
pub async fn ask_info() -> io::Result<AgentInfo> {
    parse_info_line(&ask_line(INFO_ASK_LINE).await?).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not the agent's info"))
}

/// App side: ends the session of connection `id` ([`Viewer::id`]).
pub async fn ask_disconnect(id: &str) -> io::Result<()> {
    ask_line(&disconnect_line(id)).await.map(|_| ())
}

/// App side: the agent starts again.
pub async fn ask_restart() -> io::Result<()> {
    ask_line(RESTART_LINE).await.map(|_| ())
}

/// App side: this computer's ID state from the agent that runs here (the
/// password only when `password`); an error when none runs, or one from
/// before the app could ask.
pub async fn ask_id(password: bool) -> io::Result<IdState> {
    parse_id_line(&ask_line(id_ask_line(password)).await?).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not the ID state"))
}

/// Agent side: offers the channels for the helper and the app in the
/// background (in a tokio runtime); `answerer` holds the agent's questions.
pub fn spawn_listener(answerer: std::sync::Arc<dyn Answerer>) {
    let for_app = answerer.clone();
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    tokio::spawn(async move {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let done = unix::listen(Door::App, for_app).await;
        #[cfg(target_os = "windows")]
        let done = pipe::listen(Door::App, for_app).await;
        if let Err(e) = done {
            warn!("The app cannot ask for this computer's ID: {}", e);
        }
    });
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    tokio::spawn(async move {
        if let Err(e) = unix::listen(Door::Helper, answerer).await {
            warn!("Approval helper: {}; only the password lets anyone in", e);
        }
    });
    #[cfg(target_os = "windows")]
    tokio::spawn(async move {
        if let Err(e) = pipe::listen(Door::Helper, answerer).await {
            warn!("Approval helper: {}; only the password lets anyone in", e);
        }
    });
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    drop((answerer, for_app));
}

/// Helper side: connects to the agent on this computer, checked (see the
/// module); the two ends of the channel.
pub async fn connect() -> io::Result<(Box<dyn AsyncRead + Unpin + Send>, Box<dyn AsyncWrite + Unpin + Send>)> {
    connect_door(Door::Helper).await
}

async fn connect_door(door: Door) -> io::Result<(Box<dyn AsyncRead + Unpin + Send>, Box<dyn AsyncWrite + Unpin + Send>)> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let stream = unix::connect(door).await?;
        let (r, w) = stream.into_split();
        Ok((Box::new(r), Box::new(w)))
    }
    #[cfg(target_os = "windows")]
    {
        let client = pipe::connect(door)?;
        let (r, w) = tokio::io::split(client);
        Ok((Box::new(r), Box::new(w)))
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = door;
        Err(io::Error::new(io::ErrorKind::Unsupported, "no approval helper on this system"))
    }
}

/// Whether there can be an agent here for the helper to answer: on Windows,
/// whether the agent's service is installed; on Linux, whether there is a
/// runtime folder (a desktop session).
pub fn agent_may_listen() -> bool {
    #[cfg(target_os = "windows")]
    {
        pipe::service_installed()
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unix::socket_path().is_some()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        false
    }
}

/// Whether two executables are in the same folder (Windows paths: case does
/// not matter, `\\?\` prefixes are ignored).
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
fn same_folder(a: &std::path::Path, b: &std::path::Path) -> bool {
    let folder = |p: &std::path::Path| {
        let s = p.to_string_lossy().replace('/', "\\");
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
        s.rfind('\\').map(|i| s[..i].trim_end_matches('\\').to_lowercase()).unwrap_or_default()
    };
    let (a, b) = (folder(a), folder(b));
    !a.is_empty() && a == b
}

/// The pipe's security descriptor (SDDL): full access for SYSTEM (and, for
/// an agent not running as SYSTEM, its own user `own_sid`), read and write
/// for `answerer` (`FILE_READ_DATA | FILE_WRITE_DATA | FILE_READ_ATTRIBUTES
/// | READ_CONTROL | SYNCHRONIZE`: no `FILE_CREATE_PIPE_INSTANCE`).
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
fn pipe_sddl(as_system: bool, own_sid: &str, answerer: Option<&str>) -> String {
    let mut sddl = if as_system {
        "O:SYD:P(A;;FA;;;SY)".to_string()
    } else {
        format!("D:P(A;;FA;;;SY)(A;;FA;;;{own_sid})")
    };
    if let Some(user) = answerer.filter(|u| as_system || *u != own_sid) {
        sddl.push_str(&format!("(A;;0x{:x};;;{})", CLIENT_ACCESS, user));
    }
    sddl
}

/// What the helper opens the pipe with, and all the answerer is granted.
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
const CLIENT_ACCESS: u32 = 0x0001 /* FILE_READ_DATA */
    | 0x0002 /* FILE_WRITE_DATA */
    | 0x0080 /* FILE_READ_ATTRIBUTES */
    | 0x0002_0000 /* READ_CONTROL */
    | 0x0010_0000 /* SYNCHRONIZE */;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod unix {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use tokio::net::{UnixListener, UnixStream};

    fn euid() -> u32 {
        unsafe { libc::geteuid() }
    }

    /// `$XDG_RUNTIME_DIR/lunaris/approval.sock`; None without that folder.
    #[cfg(target_os = "linux")]
    pub fn socket_path() -> Option<PathBuf> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_absolute())?;
        Some(dir.join("lunaris").join("approval.sock"))
    }

    /// macOS has no XDG_RUNTIME_DIR: the user's own temporary folder
    /// (`/var/folders/../T`, private to the user, the same for the agent and
    /// the menu bar helper whichever way they were started), then
    /// `lunaris/approval.sock`.
    #[cfg(target_os = "macos")]
    pub fn socket_path() -> Option<PathBuf> {
        let mut buf = vec![0u8; 1024];
        // SAFETY: confstr writes at most buf.len() bytes, NUL-terminated.
        let n = unsafe { libc::confstr(libc::_CS_DARWIN_USER_TEMP_DIR, buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
        if n == 0 || n > buf.len() {
            return None;
        }
        buf.truncate(n - 1);
        let dir = PathBuf::from(String::from_utf8(buf).ok()?);
        dir.is_absolute().then(|| dir.join("lunaris").join("approval.sock"))
    }

    /// The socket's folder: made 0700, or an existing one taken when it is
    /// a real folder of this user (then made 0700).
    pub(super) fn prepare_dir(dir: &Path) -> io::Result<()> {
        match std::fs::DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        let meta = std::fs::symlink_metadata(dir)?;
        if !meta.is_dir() || meta.uid() != euid() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} is not a folder of this user", dir.display()),
            ));
        }
        if meta.mode() & 0o777 != 0o700 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }

    /// Binds the socket at `path` (a stale one is replaced; a live one, of
    /// another agent, is left alone: Err).
    pub(super) async fn bind(path: &Path) -> io::Result<UnixListener> {
        prepare_dir(path.parent().unwrap_or(Path::new("/")))?;
        if std::fs::symlink_metadata(path).is_ok() {
            if UnixStream::connect(path).await.is_ok() {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    format!("another agent already offers {}", path.display()),
                ));
            }
            std::fs::remove_file(path)?;
        }
        let listener = UnixListener::bind(path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        Ok(listener)
    }

    /// The socket of `door`: the app's is `app.sock` beside the helper's.
    pub(super) fn door_path(door: Door) -> Option<PathBuf> {
        let helper = socket_path()?;
        Some(match door {
            Door::Helper => helper,
            Door::App => helper.with_file_name("app.sock"),
        })
    }

    pub async fn listen(door: Door, answerer: Arc<dyn Answerer>) -> io::Result<()> {
        if euid() == 0 {
            info!("Approval helper: the agent runs as root, so nobody here is asked; only the password lets anyone in");
            return Ok(());
        }
        let Some(path) = door_path(door) else {
            info!("Approval helper: no XDG_RUNTIME_DIR, so nobody here is asked; only the password lets anyone in");
            return Ok(());
        };
        let listener = bind(&path).await?;
        info!("Approval helper: waiting on {}", path.display());
        serve(door, listener, euid(), answerer).await
    }

    /// Whether the other end of `stream` runs as `uid`.
    pub(super) fn peer_is(stream: &UnixStream, uid: u32) -> bool {
        stream.peer_cred().map(|c| c.uid() == uid).unwrap_or(false)
    }

    /// Accepts helpers running as `uid`, one at a time (the app's channel:
    /// a few at once).
    pub(super) async fn serve(door: Door, listener: UnixListener, uid: u32, answerer: Arc<dyn Answerer>) -> io::Result<()> {
        let busy = Arc::new(AtomicBool::new(false));
        let apps = Arc::new(tokio::sync::Semaphore::new(8));
        loop {
            let (stream, _) = listener.accept().await?;
            if !peer_is(&stream, uid) {
                warn!("Approval helper: refused a connection from another user");
                continue;
            }
            if door == Door::App {
                let Ok(place) = apps.clone().try_acquire_owned() else { continue };
                let answerer = answerer.clone();
                tokio::spawn(async move {
                    let _place = place;
                    let (r, w) = stream.into_split();
                    if let Err(e) = serve_app(r, w, &*answerer).await {
                        warn!("The app's channel: {}", e);
                    }
                });
                continue;
            }
            if busy.swap(true, Ordering::SeqCst) {
                // Another helper answers already.
                continue;
            }
            let busy = busy.clone();
            let answerer = answerer.clone();
            tokio::spawn(async move {
                info!("Approval helper connected: the person here is asked");
                let (r, w) = stream.into_split();
                if let Err(e) = serve_answerer(r, w, &*answerer).await {
                    warn!("Approval helper: {}", e);
                }
                info!("Approval helper gone: only the password lets anyone in");
                busy.store(false, Ordering::SeqCst);
            });
        }
    }

    pub async fn connect(door: Door) -> io::Result<UnixStream> {
        let path = door_path(door).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no XDG_RUNTIME_DIR"))?;
        connect_to(&path, euid()).await
    }

    /// Connects to `path`, served by a process running as `uid`.
    pub(super) async fn connect_to(path: &Path, uid: u32) -> io::Result<UnixStream> {
        let stream = UnixStream::connect(path).await?;
        if !peer_is(&stream, uid) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the agent's socket is served by another user"));
        }
        Ok(stream)
    }
}

#[cfg(target_os = "windows")]
mod pipe {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::io::{AsRawHandle, RawHandle};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer, ServerOptions};
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, LocalFree, ERROR_SUCCESS, HANDLE, HLOCAL};
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
        SetSecurityInfo, SDDL_REVISION_1, SE_KERNEL_OBJECT,
    };
    use windows::Win32::Security::{
        GetSecurityDescriptorDacl, GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
        OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
        SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, OPEN_EXISTING, SECURITY_IDENTIFICATION,
        SECURITY_SQOS_PRESENT,
    };
    use windows::Win32::System::Pipes::{
        GetNamedPipeClientProcessId, GetNamedPipeClientSessionId, GetNamedPipeServerProcessId,
        GetNamedPipeServerSessionId,
    };
    use windows::Win32::System::RemoteDesktop::{ProcessIdToSessionId, WTSQueryUserToken};
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    fn wide_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn os_err(e: windows::core::Error) -> io::Error {
        io::Error::other(e.to_string())
    }

    /// Closes a handle when dropped.
    struct Owned(HANDLE);
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// Text form of a SID ("S-1-5-21-…").
    unsafe fn sid_string(sid: PSID) -> Option<String> {
        let mut out = PWSTR::null();
        ConvertSidToStringSidW(sid, &mut out).ok()?;
        let s = out.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(out.0 as *mut c_void)));
        s
    }

    /// The user of a token, as a SID string.
    unsafe fn token_user(token: HANDLE) -> Option<String> {
        // TOKEN_USER and the SID after it (at most 68 bytes); u64 for alignment.
        let mut buf = [0u64; 32];
        let mut len = 0u32;
        GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr() as *mut c_void),
            std::mem::size_of_val(&buf) as u32,
            &mut len,
        )
        .ok()?;
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        sid_string(user.User.Sid)
    }

    /// The user a process runs as.
    unsafe fn process_user(process: HANDLE) -> Option<String> {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let token = Owned(token);
        token_user(token.0)
    }

    /// Whether this process runs as LocalSystem (S-1-5-18), as the
    /// service's agent does.
    fn running_as_local_system() -> bool {
        own_user().as_deref() == Some("S-1-5-18")
    }

    /// The agent's Windows service (agent/src/win_service.rs `SERVICE_NAME`).
    const SERVICE_NAME: &str = "LunarisAgentService";

    /// Whether the agent's service is installed (any user may ask).
    pub fn service_installed() -> bool {
        use windows::Win32::System::Services::{
            CloseServiceHandle, OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS,
        };
        let name = wide_z(SERVICE_NAME);
        unsafe {
            let Ok(manager) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) else {
                return false;
            };
            let found = match OpenServiceW(manager, PCWSTR(name.as_ptr()), SERVICE_QUERY_STATUS) {
                Ok(service) => {
                    let _ = CloseServiceHandle(service);
                    true
                }
                Err(_) => false,
            };
            let _ = CloseServiceHandle(manager);
            found
        }
    }

    fn own_session() -> Option<u32> {
        let mut session = 0u32;
        unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) }.ok()?;
        Some(session)
    }

    fn own_user() -> Option<String> {
        unsafe { process_user(GetCurrentProcess()) }
    }

    /// The person who may answer: the user logged on in this session (the
    /// console, for the service's agent); for an agent not running as
    /// SYSTEM (no right to ask), its own user.
    fn answerer() -> Option<String> {
        let session = own_session()?;
        let mut token = HANDLE::default();
        if unsafe { WTSQueryUserToken(session, &mut token) }.is_ok() {
            let token = Owned(token);
            return unsafe { token_user(token.0) };
        }
        if running_as_local_system() {
            None // nobody logged on (the logon screen)
        } else {
            own_user()
        }
    }

    /// The image path of process `pid`, if this process may see it.
    fn image_of(pid: u32) -> Option<PathBuf> {
        unsafe {
            let process = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
            let mut buf = vec![0u16; 32768];
            let mut len = buf.len() as u32;
            QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).ok()?;
            Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
        }
    }

    /// A security descriptor from SDDL (freed with LocalFree).
    struct Descriptor(PSECURITY_DESCRIPTOR);
    impl Descriptor {
        fn new(sddl: &str) -> io::Result<Self> {
            let wide = wide_z(sddl);
            let mut sd = PSECURITY_DESCRIPTOR::default();
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(wide.as_ptr()), SDDL_REVISION_1, &mut sd, None)
            }
            .map_err(os_err)?;
            Ok(Self(sd))
        }
    }
    impl Drop for Descriptor {
        fn drop(&mut self) {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0 .0)));
            }
        }
    }

    fn sddl_for(answerer: Option<&str>) -> io::Result<String> {
        let as_system = running_as_local_system();
        let own = if as_system { String::new() } else { own_user().ok_or_else(|| io::Error::other("no user of this process"))? };
        Ok(pipe_sddl(as_system, &own, answerer))
    }

    /// A new instance of the pipe; `first`: none may exist yet (someone
    /// else holding the name is an error, not a pipe shared with them).
    fn create(door: Door, first: bool, answerer: Option<&str>) -> io::Result<NamedPipeServer> {
        let sd = Descriptor::new(&sddl_for(answerer)?)?;
        let mut sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0 .0,
            bInheritHandle: false.into(),
        };
        unsafe {
            ServerOptions::new()
                .first_pipe_instance(first)
                .reject_remote_clients(true)
                // So `allow` can change who may open it.
                .write_dac(true)
                // The one answering and the next one, told to go away.
                .max_instances(8)
                .create_with_security_attributes_raw(door_name(door), &mut sa as *mut _ as *mut c_void)
        }
    }

    /// Lets `answerer` (only) open the pipe from now on.
    fn allow(server: &NamedPipeServer, answerer: Option<&str>) -> io::Result<()> {
        let sd = Descriptor::new(&sddl_for(answerer)?)?;
        unsafe {
            let mut present = windows::core::BOOL::default();
            let mut defaulted = windows::core::BOOL::default();
            let mut dacl: *mut ACL = std::ptr::null_mut();
            GetSecurityDescriptorDacl(sd.0, &mut present, &mut dacl, &mut defaulted).map_err(os_err)?;
            let r = SetSecurityInfo(
                HANDLE(server.as_raw_handle() as *mut c_void),
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(dacl as *const ACL),
                None,
            );
            if r != ERROR_SUCCESS {
                return Err(io::Error::from_raw_os_error(r.0 as i32));
            }
        }
        Ok(())
    }

    /// Whether the client connected to `server` is the helper of the person
    /// who may answer: in this session, as `answerer`, run from this
    /// program's folder.
    fn client_allowed(server: &NamedPipeServer, answerer: Option<&str>) -> Result<(), String> {
        let handle = HANDLE(server.as_raw_handle() as *mut c_void);
        let answerer = answerer.ok_or("nobody is logged on")?;
        let mut session = 0u32;
        unsafe { GetNamedPipeClientSessionId(handle, &mut session) }.map_err(|e| e.to_string())?;
        if Some(session) != own_session() {
            return Err(format!("client in session {session}, not this one"));
        }
        let mut pid = 0u32;
        unsafe { GetNamedPipeClientProcessId(handle, &mut pid) }.map_err(|e| e.to_string())?;
        let user = unsafe {
            let process = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map_err(|e| e.to_string())?);
            process_user(process.0)
        };
        if user.as_deref() != Some(answerer) {
            return Err("client runs as another user".into());
        }
        let image = image_of(pid).ok_or("cannot see the client's program")?;
        let own = std::env::current_exe().map_err(|e| e.to_string())?;
        if !same_folder(&image, &own) {
            return Err(format!("client program {} is not in this program's folder", image.display()));
        }
        Ok(())
    }

    /// The pipe of `door`: the app's has the suffix `-app`.
    fn door_name(door: Door) -> String {
        match door {
            Door::Helper => pipe_name(),
            Door::App => format!("{}-app", pipe_name()),
        }
    }

    pub async fn listen(door: Door, answerer_state: Arc<dyn Answerer>) -> io::Result<()> {
        // Created at once (also before anyone logs on, then for SYSTEM
        // only) so the name is the agent's; someone else holding it is
        // told, and tried again.
        let mut allowed = answerer();
        let mut server = loop {
            match create(door, true, allowed.as_deref()) {
                Ok(s) => break s,
                Err(e) => {
                    warn!("Approval helper: cannot create {} ({}); trying again", door_name(door), e);
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    allowed = answerer();
                }
            }
        };
        info!("Approval helper: waiting on {}", door_name(door));
        let busy = Arc::new(AtomicBool::new(false));
        loop {
            tokio::select! {
                r = server.connect() => r?,
                _ = tokio::time::sleep(Duration::from_secs(5)) => {
                    // Someone logged on (or another user did).
                    let now = answerer();
                    if now != allowed {
                        match allow(&server, now.as_deref()) {
                            Ok(()) => allowed = now,
                            Err(e) => warn!("Approval helper: cannot change who may answer: {}", e),
                        }
                    }
                    continue;
                }
            }
            // The next instance first: the name stays the agent's.
            // A client (allowed or not) may hold an instance meanwhile: a
            // failure here waits and tries again instead of ending the
            // listener for good.
            let next = loop {
                match create(door, false, allowed.as_deref()) {
                    Ok(next) => break next,
                    Err(e) => {
                        warn!("Approval helper: cannot open the next pipe instance ({}); trying again", e);
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                }
            };
            let connected = std::mem::replace(&mut server, next);
            if let Err(e) = client_allowed(&connected, allowed.as_deref()) {
                warn!("Approval helper: refused a client ({})", e);
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
            if door == Door::App {
                let state = answerer_state.clone();
                tokio::spawn(async move {
                    let (r, w) = tokio::io::split(connected);
                    // The pipe has few instances: one kept open and silent goes.
                    let served = tokio::time::timeout(Duration::from_secs(60), serve_app(r, w, &*state)).await;
                    if let Ok(Err(e)) = served {
                        warn!("The app's channel: {}", e);
                    }
                });
                continue;
            }
            if busy.swap(true, Ordering::SeqCst) {
                // Another helper answers already.
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
            let busy = busy.clone();
            let state = answerer_state.clone();
            tokio::spawn(async move {
                info!("Approval helper connected: the person here is asked");
                let (r, w) = tokio::io::split(connected);
                if let Err(e) = serve_answerer(r, w, &*state).await {
                    warn!("Approval helper: {}", e);
                }
                info!("Approval helper gone: only the password lets anyone in");
                busy.store(false, Ordering::SeqCst);
            });
        }
    }

    /// Whether the server end of `handle` is the agent: served from this
    /// session, the pipe owned by SYSTEM, Administrators or this user, and,
    /// when this process may see it, run from this program's folder.
    fn server_trusted(handle: HANDLE) -> Result<(), String> {
        let mut session = 0u32;
        unsafe { GetNamedPipeServerSessionId(handle, &mut session) }.map_err(|e| e.to_string())?;
        if Some(session) != own_session() {
            return Err(format!("served from session {session}, not this one"));
        }
        let owner = unsafe {
            let mut owner = PSID::default();
            let mut sd = PSECURITY_DESCRIPTOR::default();
            let r = GetSecurityInfo(
                handle,
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION,
                Some(&mut owner),
                None,
                None,
                None,
                Some(&mut sd),
            );
            if r != ERROR_SUCCESS {
                return Err(io::Error::from_raw_os_error(r.0 as i32).to_string());
            }
            let s = sid_string(owner);
            let _ = LocalFree(Some(HLOCAL(sd.0)));
            s.ok_or("no owner")?
        };
        // LocalSystem, BUILTIN\Administrators, or this user.
        if owner != "S-1-5-18" && owner != "S-1-5-32-544" && Some(&owner) != own_user().as_ref() {
            return Err(format!("the pipe belongs to {owner}"));
        }
        let mut pid = 0u32;
        unsafe { GetNamedPipeServerProcessId(handle, &mut pid) }.map_err(|e| e.to_string())?;
        // A SYSTEM process is usually not open to this user: then the owner
        // check is what counts.
        if let (Some(image), Ok(own)) = (image_of(pid), std::env::current_exe()) {
            if !same_folder(&image, &own) {
                return Err(format!("served by {}", image.display()));
            }
        }
        Ok(())
    }

    pub fn connect(door: Door) -> io::Result<NamedPipeClient> {
        let name = wide_z(&door_name(door));
        let handle = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                CLIENT_ACCESS,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        }
        .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xFFFF))?;
        if let Err(e) = server_trusted(handle) {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("not the agent's pipe: {e}")));
        }
        // Takes the handle over (closed on error too).
        unsafe { NamedPipeClient::from_raw_handle(handle.0 as RawHandle) }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_suffix_of_the_pipe_name_is_taken() {
        assert_eq!(pipe_name_from(None), PIPE_NAME);
        assert_eq!(pipe_name_from(Some(r"\\.\pipe\lunaris-approval-test")), r"\\.\pipe\lunaris-approval-test");
        for bad in [r"\\.\pipe\other", r"\\.\pipe\lunaris-approval", r"\\.\pipe\lunaris-approval-", r"\\.\pipe\lunaris-approvalx",
                    r"\\.\pipe\lunaris-approval-a\b", r"\\remote\pipe\lunaris-approval-a"] {
            assert_eq!(pipe_name_from(Some(bad)), PIPE_NAME, "{bad}");
        }
    }
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::io::duplex;

    type Sink = Box<dyn Fn(Event) + Send + Sync>;

    /// The agent's question state, as small as can be: one sink, the
    /// answers given.
    #[derive(Default)]
    struct Questions {
        sink: Mutex<Option<(u64, Sink)>>,
        next: AtomicU64,
        answers: Mutex<Vec<(u64, bool)>>,
        restarts: AtomicU64,
        chat_sink: Mutex<Option<Box<dyn Fn(ChatEntry) + Send + Sync>>>,
        chat_sent: Mutex<Vec<ChatSend>>,
        viewers_sink: Mutex<Option<Box<dyn Fn(Viewers) + Send + Sync>>>,
        disconnected: Mutex<Vec<String>>,
    }

    impl Questions {
        fn attended(&self) -> bool {
            self.sink.lock().unwrap().is_some()
        }
        fn emit(&self, event: Event) {
            if let Some((_, sink)) = self.sink.lock().unwrap().as_ref() {
                sink(event);
            }
        }
        async fn wait_attended(&self, attended: bool) {
            while self.attended() != attended {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
        async fn wait_answer(&self) -> (u64, bool) {
            loop {
                if let Some(a) = self.answers.lock().unwrap().pop() {
                    return a;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
    }

    impl Answerer for Questions {
        fn attach(&self, sink: Sink) -> u64 {
            let token = self.next.fetch_add(1, Ordering::SeqCst) + 1;
            *self.sink.lock().unwrap() = Some((token, sink));
            token
        }
        fn answer(&self, id: u64, accept: bool) {
            self.answers.lock().unwrap().push((id, accept));
        }
        fn detach(&self, token: u64) {
            let mut sink = self.sink.lock().unwrap();
            if sink.as_ref().map(|(t, _)| *t) == Some(token) {
                *sink = None;
            }
        }
        fn info(&self) -> AgentInfo {
            AgentInfo { web_url: Some("https://srv.lan:8090/".into()), chat: true, viewers: true, joined: None, id_access: false, cover: false, host_id: None, known: false }
        }
        fn viewers_attach(&self, sink: Box<dyn Fn(Viewers) + Send + Sync>) -> u64 {
            // Who is connected now, at once.
            sink(Viewers { names: vec!["alice".into()], people: None });
            *self.viewers_sink.lock().unwrap() = Some(sink);
            9
        }
        fn viewers_detach(&self, token: u64) {
            assert_eq!(token, 9);
            *self.viewers_sink.lock().unwrap() = None;
        }
        fn disconnect(&self, id: &str) {
            self.disconnected.lock().unwrap().push(id.to_string());
        }
        fn id_state(&self, password: bool) -> Option<IdState> {
            Some(IdState {
                enabled: true,
                id: "847649366082".into(),
                password_set: true,
                password: password.then(|| "violet-quartz".into()),
                accounts: vec!["abcdefghijklmnop".into()],
                clipboard: true,
                ..IdState::default()
            })
        }
        fn restart(&self) {
            self.restarts.fetch_add(1, Ordering::SeqCst);
        }
        fn chat_attach(&self, sink: Box<dyn Fn(ChatEntry) + Send + Sync>) -> u64 {
            *self.chat_sink.lock().unwrap() = Some(sink);
            7
        }
        fn chat_detach(&self, token: u64) {
            assert_eq!(token, 7);
            *self.chat_sink.lock().unwrap() = None;
        }
        fn chat_send(&self, send: ChatSend) {
            self.chat_sent.lock().unwrap().push(send);
        }
    }

    fn question(id: u64, kind: &'static str) -> Question {
        Question { id, requester: "huy (direct)".into(), kind, timeout_s: 30 }
    }

    #[test]
    fn info_lines_round_trip() {
        let info = AgentInfo { web_url: Some("https://a.b:1/".into()), chat: false, viewers: false, joined: None, id_access: false, cover: false, host_id: None, known: false };
        let line = info_line(&info);
        assert_eq!(line, r#"@lunaris-agent-info {"web_url":"https://a.b:1/"}"#);
        assert_eq!(parse_info_line(&line), Some(info));
        assert_eq!(info_line(&AgentInfo::default()), "@lunaris-agent-info {}");
        assert_eq!(parse_info_line("@lunaris-agent-info {}"), Some(AgentInfo::default()));
        assert_eq!(parse_info_line("@lunaris-approval-ready"), None);
        // Not a question, so the stdio protocol never mistakes it for one.
        assert_eq!(parse_event_line(&line), None);
    }

    #[test]
    fn lines_round_trip() {
        let q = Question { id: 4, requester: "a \"b\"\n".into(), kind: "files", timeout_s: 30 };
        let line = event_line(&Event::Ask(q.clone()));
        assert!(!line.contains('\n'));
        assert_eq!(line, r#"@lunaris-approval {"id":4,"requester":"a \"b\"\n","kind":"files","timeout_s":30}"#);
        assert_eq!(parse_event_line(&line), Some(Event::Ask(q)));
        assert_eq!(event_line(&Event::Cancel(4)), r#"@lunaris-approval-cancel {"id":4}"#);
        assert_eq!(parse_event_line(r#"@lunaris-approval-cancel {"id":4}"#), Some(Event::Cancel(4)));
        assert_eq!(parse_event_line("hello"), None);
        assert_eq!(parse_event_line("@lunaris-approval {}"), None);
        assert_eq!(answer_line(9, false), r#"{"id":9,"accept":false}"#);
        assert_eq!(parse_answer_line(" {\"id\":9,\"accept\":true}\r"), Ok(Some((9, true))));
        assert_eq!(parse_answer_line("  "), Ok(None));
        assert!(parse_answer_line("{\"id\":9}").is_err());
    }

    #[tokio::test]
    async fn capped_lines() {
        let data: &[u8] = b"one\r\ntwo\n\nlast";
        let mut r = BufReader::new(data);
        assert_eq!(read_line_capped(&mut r, 10).await.unwrap().as_deref(), Some("one"));
        assert_eq!(read_line_capped(&mut r, 10).await.unwrap().as_deref(), Some("two"));
        assert_eq!(read_line_capped(&mut r, 10).await.unwrap().as_deref(), Some(""));
        assert_eq!(read_line_capped(&mut r, 10).await.unwrap().as_deref(), Some("last"));
        assert_eq!(read_line_capped(&mut r, 10).await.unwrap(), None);
        let long = vec![b'x'; 100];
        let mut r = BufReader::with_capacity(8, &long[..]);
        assert!(read_line_capped(&mut r, 50).await.is_err());
    }

    /// Both sides over an in-memory pair: the agent's questions reach the
    /// helper, its answers come back, and its leaving detaches it.
    #[tokio::test]
    async fn agent_and_helper_over_a_pair() {
        let questions = Arc::new(Questions::default());
        let (agent_end, helper_end) = duplex(4096);
        let (ar, aw) = tokio::io::split(agent_end);
        let q2 = questions.clone();
        let served = tokio::spawn(async move { serve_answerer(ar, aw, &*q2).await });

        let (hr, hw) = tokio::io::split(helper_end);
        let (atx, mut arx) = mpsc::unbounded_channel();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        let infos = Arc::new(Mutex::new(Vec::new()));
        let i = infos.clone();
        let chats = Arc::new(Mutex::new(Vec::new()));
        let c = chats.clone();
        let viewers = Arc::new(Mutex::new(Vec::new()));
        let v = viewers.clone();
        let ids = Arc::new(Mutex::new(Vec::new()));
        let d = ids.clone();
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let helper = tokio::spawn(async move {
            run_answerer(
                hr,
                hw,
                move || {
                    let _ = ready_tx.send(());
                },
                move |e| s.lock().unwrap().push(e),
                move |info| i.lock().unwrap().push(info),
                move |entry| c.lock().unwrap().push(entry),
                move |who| v.lock().unwrap().push(who),
                move |state| d.lock().unwrap().push(state),
                |_| {},
                &mut arx,
            )
            .await
        });
        ready_rx.await.unwrap();
        questions.wait_attended(true).await;

        questions.emit(Event::Ask(question(1, "control")));
        questions.emit(Event::Ask(question(2, "files")));
        questions.emit(Event::Cancel(2));
        while seen.lock().unwrap().len() < 3 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(
            *seen.lock().unwrap(),
            vec![Event::Ask(question(1, "control")), Event::Ask(question(2, "files")), Event::Cancel(2)]
        );
        // The agent said where its web page is, right after the first line.
        assert_eq!(*infos.lock().unwrap(), vec![AgentInfo { web_url: Some("https://srv.lan:8090/".into()), chat: true, viewers: true, joined: None, id_access: false, cover: false, host_id: None, known: false }]);
        atx.send(HelperRequest::Answer { id: 1, accept: true }).unwrap();
        assert_eq!(questions.wait_answer().await, (1, true));
        // The tray's Restart reaches the agent, and the helper stays.
        atx.send(HelperRequest::Restart).unwrap();
        while questions.restarts.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(questions.attended());

        // The chat: nothing is sent before the helper says it shows it;
        // then the lines reach it, and what the person writes comes back.
        assert!(questions.chat_sink.lock().unwrap().is_none());
        atx.send(HelperRequest::ChatReady).unwrap();
        while questions.chat_sink.lock().unwrap().is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let entry = ChatEntry {
            id: "m1".into(),
            text: "xin chào\nline 2".into(),
            file: Some(ChatEntryFile { name: "a b.txt".into(), size: 3, path: Some("C:\\Users\\me\\a b.txt".into()) }),
            from: "alice".into(),
            from_host: false,
            sent_at: 5,
            not_sent: false,
        };
        (questions.chat_sink.lock().unwrap().as_ref().unwrap())(entry.clone());
        while chats.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(*chats.lock().unwrap(), vec![entry]);
        let send = ChatSend { text: "hi\nthere".into(), file_path: Some("/home/me/x.txt".into()) };
        atx.send(HelperRequest::Chat(send.clone())).unwrap();
        while questions.chat_sent.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(*questions.chat_sent.lock().unwrap(), vec![send]);

        // Who is connected: nothing before the helper says it shows it;
        // then who is there now, and each change.
        assert!(questions.viewers_sink.lock().unwrap().is_none());
        assert!(viewers.lock().unwrap().is_empty());
        atx.send(HelperRequest::ViewersReady).unwrap();
        while viewers.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        (questions.viewers_sink.lock().unwrap().as_ref().unwrap())(Viewers::default());
        while viewers.lock().unwrap().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(*viewers.lock().unwrap(), vec![Viewers { names: vec!["alice".into()], people: None }, Viewers::default()]);
        // The person here disconnects one of them.
        atx.send(HelperRequest::Disconnect("c-7f3a".into())).unwrap();
        while questions.disconnected.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(*questions.disconnected.lock().unwrap(), vec!["c-7f3a".to_string()]);

        // The ID state when asked: the password only when asked for.
        atx.send(HelperRequest::IdAsk { password: false }).unwrap();
        atx.send(HelperRequest::IdAsk { password: true }).unwrap();
        while ids.lock().unwrap().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let got = ids.lock().unwrap().clone();
        assert_eq!((got[0].password.as_deref(), got[0].id.as_str(), got[0].password_set), (None, "847649366082", true));
        assert_eq!(got[1].password.as_deref(), Some("violet-quartz"));

        // The helper goes away (its answers' sender dropped): detached.
        drop(atx);
        helper.await.unwrap().unwrap();
        served.await.unwrap().unwrap();
        assert!(!questions.attended());
        assert!(questions.chat_sink.lock().unwrap().is_none());
        assert!(questions.viewers_sink.lock().unwrap().is_none());
    }

    /// The chat's lines stay one line each, and an agent from before the
    /// chat says nothing of it.
    #[test]
    fn chat_lines_round_trip() {
        let entry = ChatEntry { id: "1".into(), text: "a\nb".into(), file: None, from: "x".into(), from_host: true, sent_at: 9, not_sent: false };
        let line = chat_line(&entry);
        assert!(!line.contains('\n'));
        assert_eq!(parse_chat_line(&line), Some(entry));
        assert_eq!(parse_chat_line("@lunaris-chat nonsense"), None);
        let send = ChatSend { text: "hello".into(), file_path: None };
        assert_eq!(chat_send_line(&send), r#"@lunaris-chat-send {"text":"hello"}"#);
        assert_eq!(parse_chat_send_line(&chat_send_line(&send)), Some(send));
        assert_eq!(parse_chat_send_line(CHAT_READY_LINE), None);
        assert_eq!(parse_info_line(r#"@lunaris-agent-info {"web_url":"http://a/"}"#).map(|i| i.chat), Some(false));
        assert_eq!(info_line(&AgentInfo::default()), "@lunaris-agent-info {}");
        assert_eq!(info_line(&AgentInfo { chat: true, ..Default::default() }), r#"@lunaris-agent-info {"chat":true}"#);
        assert_eq!(
            info_line(&AgentInfo { viewers: true, ..Default::default() }),
            r#"@lunaris-agent-info {"viewers":true}"#
        );
        // Who is connected: its line, and what an older helper would not know.
        let viewers = Viewers { names: vec!["alice".into(), String::new()], people: None };
        assert_eq!(viewers_line(&viewers), r#"@lunaris-viewers {"names":["alice",""]}"#);
        // With the people a new agent sends (an older helper reads the names).
        let people = Viewers {
            names: vec!["alice".into()],
            people: Some(vec![Viewer { id: "c1".into(), name: "alice".into(), since: 1_765_000_000, ..Default::default() }]),
        };
        assert_eq!(
            viewers_line(&people),
            r#"@lunaris-viewers {"names":["alice"],"people":[{"id":"c1","name":"alice","since":1765000000}]}"#
        );
        assert_eq!(parse_viewers_line(&viewers_line(&people)), Some(people));
        // Nobody there, from a new agent: told apart from an old agent.
        let nobody = Viewers { names: vec![], people: Some(vec![]) };
        assert_eq!(parse_viewers_line(&viewers_line(&nobody)).unwrap().people, Some(vec![]));
        // Disconnect lines: only an id a connection can have.
        assert_eq!(parse_disconnect_line(&disconnect_line("c-7f3a")), Some("c-7f3a".to_string()));
        assert_eq!(parse_disconnect_line("@lunaris-viewer-disconnect c1\n"), Some("c1".to_string()));
        assert_eq!(parse_disconnect_line("@lunaris-viewer-disconnect "), None);
        assert_eq!(parse_disconnect_line("@lunaris-viewer-disconnect a b"), None);
        assert_eq!(parse_disconnect_line(&disconnect_line(&"x".repeat(201))), None);
        assert_eq!(parse_disconnect_line(RESTART_LINE), None);
        assert_eq!(parse_known_line(&known_line("c-7f3a")), Some("c-7f3a".to_string()));
        assert_eq!(parse_known_line(&disconnect_line("c-7f3a")), None);
        assert_eq!(parse_viewers_line(&viewers_line(&viewers)), Some(viewers));
        assert_eq!(parse_viewers_line("@lunaris-viewers {}"), Some(Viewers::default()));

        let cover = Cover { on: true, text: "In use\nBack at 5".into(), image: Some(r"C:\c.png".into()), keep: vec![r"\\.\DISPLAY3".into()], hidden: false };
        assert_eq!(parse_cover_line(&cover_line(&cover)), Some(cover));
        // A hidden cover, and one an older agent wrote (no "hidden").
        let hidden = Cover { on: true, hidden: true, ..Cover::default() };
        assert_eq!(cover_line(&hidden), r#"@lunaris-cover {"on":true,"hidden":true}"#);
        assert_eq!(parse_cover_line(&cover_line(&hidden)), Some(hidden));
        assert_eq!(parse_cover_line(r#"@lunaris-cover {"on":true}"#).map(|c| c.hidden), Some(false));
        assert_eq!(cover_line(&Cover::default()), r#"@lunaris-cover {"on":false}"#);
        assert_eq!(parse_cover_line("@lunaris-viewers {}"), None);
        assert_eq!(parse_viewers_line("@lunaris-chat {}"), None);
    }

    #[tokio::test]
    async fn agent_side_drops_a_helper_that_talks_nonsense() {
        let questions = Questions::default();
        let (agent_end, mut helper_end) = duplex(4096);
        let (ar, aw) = tokio::io::split(agent_end);
        helper_end.write_all(b"\n{\"id\":3,\"accept\":false}\nhello\n").await.unwrap();
        assert!(serve_answerer(ar, aw, &questions).await.is_err());
        assert_eq!(*questions.answers.lock().unwrap(), vec![(3, false)]);
        assert!(!questions.attended());
    }

    /// A helper ending leaves a newer one attached.
    #[tokio::test]
    async fn old_helper_does_not_detach_a_newer_one() {
        let questions = Arc::new(Questions::default());
        let (agent_end, helper_end) = duplex(4096);
        let (ar, aw) = tokio::io::split(agent_end);
        let q2 = questions.clone();
        let served = tokio::spawn(async move { serve_answerer(ar, aw, &*q2).await });
        questions.wait_attended(true).await;
        let newer = questions.attach(Box::new(|_| {}));
        drop(helper_end);
        served.await.unwrap().unwrap();
        assert!(questions.attended());
        questions.detach(newer);
        assert!(!questions.attended());
    }

    /// A helper turned away (the channel closes at once) or talking to
    /// something else is told so, and never ready.
    #[tokio::test]
    async fn helper_side_turned_away() {
        for (sent, kind) in [(&b""[..], io::ErrorKind::NotConnected), (&b"hello\n"[..], io::ErrorKind::InvalidData)] {
            let (_atx, mut arx) = mpsc::unbounded_channel();
            let r = run_answerer(sent, tokio::io::sink(), || panic!("ready"), |_| {}, |_| {}, |_| {}, |_| {}, |_| {}, |_| {}, &mut arx).await;
            assert_eq!(r.unwrap_err().kind(), kind);
        }
        // An agent that is ready, then sends something else.
        let (_atx, mut arx) = mpsc::unbounded_channel();
        let sent = format!("{READY_LINE}\nnonsense\n");
        let r = run_answerer(sent.as_bytes(), tokio::io::sink(), || {}, |_| {}, |_| {}, |_| {}, |_| {}, |_| {}, |_| {}, &mut arx).await;
        assert_eq!(r.unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn folders() {
        use std::path::Path;
        assert!(same_folder(
            Path::new(r"C:\Program Files\Lunaris Agent\lunaris-agent.exe"),
            Path::new(r"\\?\c:\program files\lunaris agent\Lunaris-Approval-Helper.exe")
        ));
        assert!(same_folder(Path::new("/opt/lunaris/agent"), Path::new("/opt/lunaris/other")));
        assert!(!same_folder(
            Path::new(r"C:\Users\x\Downloads\lunaris-approval-helper.exe"),
            Path::new(r"C:\Program Files\Lunaris Agent\lunaris-agent.exe")
        ));
        assert!(!same_folder(Path::new("agent"), Path::new("agent")));
    }

    #[test]
    fn pipe_permissions() {
        // The service's agent: SYSTEM owns it, the console user reads and
        // writes, and cannot create instances (0x4).
        assert_eq!(pipe_sddl(true, "", None), "O:SYD:P(A;;FA;;;SY)");
        assert_eq!(pipe_sddl(true, "", Some("S-1-5-21-1-2-3-1001")), "O:SYD:P(A;;FA;;;SY)(A;;0x120083;;;S-1-5-21-1-2-3-1001)");
        assert_eq!(CLIENT_ACCESS & 0x4, 0);
        // An agent run by a user: that user has it all.
        assert_eq!(pipe_sddl(false, "S-1-5-21-9", Some("S-1-5-21-9")), "D:P(A;;FA;;;SY)(A;;FA;;;S-1-5-21-9)");
        assert_eq!(
            pipe_sddl(false, "S-1-5-21-9", Some("S-1-5-21-8")),
            "D:P(A;;FA;;;SY)(A;;FA;;;S-1-5-21-9)(A;;0x120083;;;S-1-5-21-8)"
        );
    }

    #[cfg(target_os = "linux")]
    mod unix_socket {
        use super::super::unix;
        use super::*;
        use std::os::unix::fs::PermissionsExt;
        use tokio::io::{AsyncBufReadExt, AsyncReadExt};

        fn tmp(name: &str) -> std::path::PathBuf {
            let dir = std::env::temp_dir().join(format!("lunaris-approval-test-{}-{}", std::process::id(), name));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        fn uid() -> u32 {
            unsafe { libc::geteuid() }
        }

        #[tokio::test]
        async fn socket_is_private_and_replaces_a_stale_one() {
            let base = tmp("perm");
            let path = base.join("lunaris").join("approval.sock");
            let listener = unix::bind(&path).await.unwrap();
            let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(path.parent().unwrap()), 0o700);
            assert_eq!(mode(&path), 0o600);
            // A second agent leaves the live socket alone.
            assert_eq!(unix::bind(&path).await.unwrap_err().kind(), io::ErrorKind::AddrInUse);
            // A stale one (its agent gone) is replaced.
            drop(listener);
            let _again = unix::bind(&path).await.unwrap();
            // A folder that is a link is refused.
            let link = base.join("link");
            std::os::unix::fs::symlink(&base, &link).unwrap();
            assert!(unix::prepare_dir(&link).is_err());
            std::fs::remove_dir_all(&base).unwrap();
        }

        #[tokio::test]
        async fn the_app_asks_beside_the_helper_and_never_answers_for_the_person() {
            let base = tmp("app");
            let path = base.join("lunaris").join("app.sock");
            let questions = Arc::new(Questions::default());
            let listener = unix::bind(&path).await.unwrap();
            let server = tokio::spawn(unix::serve(Door::App, listener, uid(), questions.clone()));
            let mut open = Vec::new();
            for _ in 0..2 {
                let (r, mut w) = unix::connect_to(&path, uid()).await.unwrap().into_split();
                w.write_all(format!("{}\n", id_ask_line(false)).as_bytes()).await.unwrap();
                let mut lines = BufReader::new(r).lines();
                assert!(parse_id_line(&lines.next_line().await.unwrap().unwrap()).is_some());
                open.push((lines, w));
            }
            assert!(!questions.attended(), "the app is not who answers");
            let (mut lines, mut w) = open.pop().unwrap();
            for (line, wants) in [
                (VIEWERS_ASK_LINE.to_string(), VIEWERS_PREFIX),
                (INFO_ASK_LINE.to_string(), INFO_PREFIX),
                (disconnect_line("abc"), DISCONNECT_PREFIX),
            ] {
                w.write_all(format!("{line}\n").as_bytes()).await.unwrap();
                let answer = lines.next_line().await.unwrap().unwrap();
                assert!(answer.starts_with(wants), "{line}: {answer}");
            }
            assert!(!questions.attended(), "still not");
            // An answer to a question is not the app's to give, nor is the
            // chat.
            open.push((lines, w));
            for line in [answer_line(1, true), CHAT_READY_LINE.to_string()] {
                let (mut lines, mut w) = open.pop().unwrap();
                w.write_all(format!("{line}\n").as_bytes()).await.unwrap();
                assert!(lines.next_line().await.unwrap().is_none(), "closed");
            }
            server.abort();
            std::fs::remove_dir_all(&base).unwrap();
        }

        #[tokio::test]
        async fn peer_checks() {
            let base = tmp("peer");
            let path = base.join("lunaris").join("approval.sock");
            let questions = Arc::new(Questions::default());
            let mut buf = [0u8; 1];

            // Served for another user: this one is dropped at once.
            let listener = unix::bind(&path).await.unwrap();
            let server = tokio::spawn(unix::serve(Door::Helper, listener, uid().wrapping_add(1), questions.clone()));
            let mut stream = unix::connect_to(&path, uid()).await.unwrap();
            assert_eq!(stream.read(&mut buf).await.unwrap(), 0);
            assert!(!questions.attended());
            server.abort();

            let _ = std::fs::remove_file(&path);
            let listener = unix::bind(&path).await.unwrap();
            let server = tokio::spawn(unix::serve(Door::Helper, listener, uid(), questions.clone()));
            // The same user: answers; a second helper meanwhile is dropped.
            let mut first = unix::connect_to(&path, uid()).await.unwrap();
            let mut ready = vec![0u8; READY_LINE.len() + 1];
            first.read_exact(&mut ready).await.unwrap();
            assert_eq!(ready, format!("{READY_LINE}\n").into_bytes());
            questions.wait_attended(true).await;
            let mut second = unix::connect_to(&path, uid()).await.unwrap();
            assert_eq!(second.read(&mut buf).await.unwrap(), 0);
            assert!(questions.attended());
            questions.emit(Event::Ask(question(5, "control")));
            let (fr, mut fw) = first.into_split();
            let mut lines = BufReader::new(fr).lines();
            // The agent's info comes first, then the question.
            assert!(parse_info_line(&lines.next_line().await.unwrap().unwrap()).is_some());
            assert_eq!(parse_event_line(&lines.next_line().await.unwrap().unwrap()), Some(Event::Ask(question(5, "control"))));
            fw.write_all(format!("{}\n", answer_line(5, true)).as_bytes()).await.unwrap();
            assert_eq!(questions.wait_answer().await, (5, true));
            drop(fw);
            drop(lines);
            questions.wait_attended(false).await;
            // A helper expecting the agent to run as another user refuses.
            assert_eq!(
                unix::connect_to(&path, uid().wrapping_add(1)).await.unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
            server.abort();
            std::fs::remove_dir_all(&base).unwrap();
        }
    }
}

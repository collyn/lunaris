//! The v3 handshake (`docs/id-protocol.md` §5), sans I/O: each side is a
//! value that takes the other's message and gives the next one.
//!
//! The context binds everything to this computer's key and this session:
//!
//! ```text
//! context = SHA-256("lunadesk-id-v3" ‖ id ‖ key ‖ agent nonce ‖ viewer nonce ‖ session)
//! ```
//!
//! SPAKE2 over Ed25519, viewer A, agent B, identities carrying the context.
//! The agent proves it knows the password first; a viewer whose check fails
//! sends nothing that depends on the password. Whoever carries the messages
//! (the hub) gets one online guess per session and nothing to test offline.

use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::hex::Hex;
use crate::record::{self, Channel, Side};
use crate::{id, password, sha256, Digest, Error, Nonce, SessionId};

pub const VERSION: u32 = 3;
const CONTEXT_LABEL: &[u8] = b"lunadesk-id-v3";
const CHALLENGE_LABEL: &[u8] = b"lunadesk-id-v3 challenge";
const VIEWER_ID: &[u8] = b"lunadesk-id-v3 viewer";
const AGENT_ID: &[u8] = b"lunadesk-id-v3 agent";
const AGENT_CONFIRM: &[u8] = b"lunadesk-id-v3 agent confirm";
const VIEWER_CONFIRM: &[u8] = b"lunadesk-id-v3 viewer confirm";

/// A SPAKE2 message: the side byte and a compressed Ed25519 point.
pub const PAKE_LEN: usize = 33;

type Pake = spake2::Spake2<spake2::Ed25519Group>;

/// The messages of the handshake, as JSON (`{"t": ...}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Message {
    Hello { v: Vec<u32>, nonce: Hex<32> },
    Challenge { v: u32, nonce: Hex<32>, key: Hex<32>, sig: Hex<64> },
    Pake { x: Hex<PAKE_LEN> },
    PakeReply { y: Hex<PAKE_LEN>, confirm: Hex<32> },
    Confirm { confirm: Hex<32> },
    Abort,
    Ok,
    Refused { code: String },
}

impl Message {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("handshake messages serialize")
    }

    pub fn from_json(text: &[u8]) -> Result<Self, Error> {
        serde_json::from_slice(text).map_err(|_| Error::Protocol)
    }
}

/// Codes of `refused`.
pub mod refusal {
    pub const LOCKED: &str = "locked";
    pub const NOT_ALLOWED: &str = "not_allowed";
    pub const VERSION: &str = "version";
    pub const PASSWORD: &str = "password";
    /// Another session opened while this password was checked.
    pub const BUSY: &str = "busy";
}

pub fn context(id: &str, key: &[u8; 32], agent_nonce: &Nonce, viewer_nonce: &Nonce, session: &SessionId) -> Digest {
    sha256(&[CONTEXT_LABEL, id.as_bytes(), key, agent_nonce, viewer_nonce, session])
}

fn identities(context: &Digest) -> (spake2::Identity, spake2::Identity) {
    (
        spake2::Identity::new(&[VIEWER_ID, &context[..]].concat()),
        spake2::Identity::new(&[AGENT_ID, &context[..]].concat()),
    )
}

fn confirmation(key: &[u8], label: &[u8], context: &Digest, x: &[u8; PAKE_LEN], y: &[u8; PAKE_LEN]) -> Hmac<Sha256> {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC takes any key length");
    mac.update(label);
    mac.update(context);
    mac.update(x);
    mac.update(y);
    mac
}

fn pake_msg(msg: Vec<u8>) -> [u8; PAKE_LEN] {
    msg.try_into().expect("SPAKE2 Ed25519 messages are 33 bytes")
}

// ---- viewer ----

enum ViewerState {
    Hello,
    Challenged { context: Digest, state: Box<Pake>, x: [u8; PAKE_LEN] },
    Done,
}

/// The viewer's side.
pub struct Viewer {
    id: String,
    password: Zeroizing<String>,
    nonce: Nonce,
    session: SessionId,
    agent_key: Option<[u8; 32]>,
    state: ViewerState,
}

impl Viewer {
    /// `id` as typed (it is parsed), the password as typed, the session id
    /// from the hub's `ready`, and a fresh random nonce. Returns `hello`.
    pub fn start(id_input: &str, password_input: &str, session: SessionId, nonce: Nonce) -> Result<(Self, Message), Error> {
        let id = id::parse(id_input).ok_or(Error::Protocol)?;
        let hello = Message::Hello { v: vec![VERSION], nonce: Hex(nonce) };
        let viewer = Self { id, password: password::normalize(password_input), nonce, session, agent_key: None, state: ViewerState::Hello };
        Ok((viewer, hello))
    }

    /// The computer's public key, once its challenge checked out: the
    /// caller remembers it for the ID and warns when it changes.
    pub fn agent_key(&self) -> Option<[u8; 32]> {
        self.agent_key
    }

    /// `challenge` in, `pake` out.
    pub fn on_challenge(&mut self, msg: &Message, rng: impl rand_core::CryptoRng) -> Result<Message, Error> {
        if !matches!(self.state, ViewerState::Hello) {
            return Err(Error::Protocol);
        }
        let (agent_nonce, key, sig) = match msg {
            Message::Challenge { v, nonce, key, sig } if *v == VERSION => (nonce.0, key.0, sig.0),
            Message::Challenge { .. } => return Err(Error::Version),
            Message::Refused { code } => return Err(Error::Refused(code.clone())),
            _ => return Err(Error::Protocol),
        };
        if id::id_of(&key) != self.id {
            return Err(Error::IdMismatch);
        }
        let context = context(&self.id, &key, &agent_nonce, &self.nonce, &self.session);
        id::verify(&key, &[CHALLENGE_LABEL, &context[..]].concat(), &sig)?;
        let (a, b) = identities(&context);
        let (state, x) = Pake::start_a_with_rng(&spake2::Password::new(self.password.as_bytes()), &a, &b, rng);
        let x = pake_msg(x);
        self.agent_key = Some(key);
        self.state = ViewerState::Challenged { context, state: Box::new(state), x };
        Ok(Message::Pake { x: Hex(x) })
    }

    /// `pake_reply` in: when the agent proved it knows the password, the
    /// `confirm` to send and the channel. On any error the caller sends
    /// `abort` and closes.
    pub fn on_pake_reply(&mut self, msg: &Message) -> Result<(Message, Channel), Error> {
        let ViewerState::Challenged { context, state, x } = std::mem::replace(&mut self.state, ViewerState::Done) else {
            return Err(Error::Protocol);
        };
        let (y, agent_confirm) = match msg {
            Message::PakeReply { y, confirm } => (y.0, confirm.0),
            Message::Refused { code } => return Err(Error::Refused(code.clone())),
            _ => return Err(Error::Protocol),
        };
        let key = Zeroizing::new(state.finish(&y).map_err(|_| Error::Password)?);
        confirmation(&key, AGENT_CONFIRM, &context, &x, &y).verify_slice(&agent_confirm).map_err(|_| Error::Password)?;
        let mine: [u8; 32] = confirmation(&key, VIEWER_CONFIRM, &context, &x, &y).finalize().into_bytes().into();
        Ok((Message::Confirm { confirm: Hex(mine) }, record::channel(&key, &context, Side::Viewer)))
    }
}

// ---- agent ----

enum AgentState {
    Challenged,
    Replied { context: Digest, key: Zeroizing<Vec<u8>>, x: [u8; PAKE_LEN], y: [u8; PAKE_LEN] },
    Done,
}

/// The agent's side of one session.
pub struct Agent {
    context: Digest,
    state: AgentState,
}

impl Agent {
    /// `hello` in, `challenge` out. `nonce` fresh and random.
    pub fn on_hello(signing_key: &ed25519_dalek::SigningKey, session: &SessionId, nonce: Nonce, msg: &Message) -> Result<(Self, Message), Error> {
        use ed25519_dalek::Signer;
        let viewer_nonce = match msg {
            Message::Hello { v, nonce } if v.contains(&VERSION) => nonce.0,
            Message::Hello { .. } => return Err(Error::Version),
            _ => return Err(Error::Protocol),
        };
        let key = id::public_key(signing_key);
        let id = id::id_of(&key);
        let context = context(&id, &key, &nonce, &viewer_nonce, session);
        let sig = signing_key.sign(&[CHALLENGE_LABEL, &context[..]].concat()).to_bytes();
        let challenge = Message::Challenge { v: VERSION, nonce: Hex(nonce), key: Hex(key), sig: Hex(sig) };
        Ok((Self { context, state: AgentState::Challenged }, challenge))
    }

    /// `pake` in, `pake_reply` out. The caller counts the attempt as failed
    /// *before* sending it, and takes that back only when [`Agent::on_confirm`]
    /// succeeds.
    pub fn on_pake(&mut self, msg: &Message, password_stored: &str, rng: impl rand_core::CryptoRng) -> Result<Message, Error> {
        if !matches!(self.state, AgentState::Challenged) {
            return Err(Error::Protocol);
        }
        let x = match msg {
            Message::Pake { x } => x.0,
            _ => return Err(Error::Protocol),
        };
        let pw = password::normalize(password_stored);
        let (a, b) = identities(&self.context);
        let (state, y) = Pake::start_b_with_rng(&spake2::Password::new(pw.as_bytes()), &a, &b, rng);
        let y = pake_msg(y);
        let key = Zeroizing::new(state.finish(&x).map_err(|_| Error::Protocol)?);
        let confirm: [u8; 32] = confirmation(&key, AGENT_CONFIRM, &self.context, &x, &y).finalize().into_bytes().into();
        self.state = AgentState::Replied { context: self.context, key, x, y };
        Ok(Message::PakeReply { y: Hex(y), confirm: Hex(confirm) })
    }

    /// `confirm` in: the channel when the viewer knows the password (send
    /// `ok`), else [`Error::Password`] (send `refused` `password`).
    pub fn on_confirm(&mut self, msg: &Message) -> Result<Channel, Error> {
        let AgentState::Replied { context, key, x, y } = std::mem::replace(&mut self.state, AgentState::Done) else {
            return Err(Error::Protocol);
        };
        let theirs = match msg {
            Message::Confirm { confirm } => confirm.0,
            Message::Abort => return Err(Error::Password),
            _ => return Err(Error::Protocol),
        };
        confirmation(&key, VIEWER_CONFIRM, &context, &x, &y).verify_slice(&theirs).map_err(|_| Error::Password)?;
        Ok(record::channel(&key, &context, Side::Agent))
    }
}

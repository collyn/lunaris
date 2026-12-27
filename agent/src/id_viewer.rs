//! The other side of ID access (id_access.rs), for the Lunaris app: reaches a
//! computer by its ID and password through the Lunadesk hub, without a
//! Lunadesk account. The app is known by the ID of its own key; the hub
//! learns neither the password nor anything said after it.
//!
//! What comes back speaks the client protocol of `/ws/client`, as text
//! messages: the app's stream uses it like a server's WebSocket.

use std::time::Duration;

use futures_util::{Sink, SinkExt, Stream, StreamExt};
use id_handshake::handshake::{Message as Hs, Viewer};
use id_handshake::record::Channel;
use id_handshake::rng::SeededRng;
use id_handshake::{hex, id};
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::{Error as WsError, Message as WsMessage};

use crate::id_access::{dial, field, next_json, send_json, HubSocket, DEFAULT_HUB, KEEPALIVE};

/// Each step is answered within this (the hub waits up to 10 s for the
/// computer), or the try ends.
const STEP: Duration = Duration::from_secs(20);

/// Why a computer was not reached: the hub's or the computer's own word
/// (`offline`, `password`, `timeout`, `busy`, `limit`, `account`, `locked`,
/// ...), or `id` (not an ID), `network`, `key_changed`, `protocol`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectError(pub String);

impl ConnectError {
    fn new(code: &str) -> Self {
        // It may come from the hub: a word, never text to show.
        let word = !code.is_empty() && code.len() <= 40 && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
        ConnectError(if word { code } else { "protocol" }.to_string())
    }
}

impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ID access: {}", self.0)
    }
}

impl std::error::Error for ConnectError {}

/// Who connects: the secret of this app's own key, and the name it gives.
pub struct Me {
    pub secret: [u8; 32],
    pub name: String,
}

/// A secret for [`Me`].
pub fn new_secret() -> [u8; 32] {
    crate::pairing::random_bytes(32).try_into().expect("32 bytes")
}

/// An open, sealed session with the computer.
pub struct Link {
    ws: HubSocket,
    channel: Channel,
    /// The STUN servers the hub names for it.
    pub ice: Vec<String>,
    /// The computer's key: kept, and given as `known_key` the next time.
    pub agent_key: [u8; 32],
}

async fn step(ws: &mut HubSocket) -> Result<Hs, ConnectError> {
    let deadline = tokio::time::Instant::now() + STEP;
    let bytes = crate::id_access::next_binary(ws, deadline).await.map_err(|_| ConnectError::new("network"))?;
    match Hs::from_json(&bytes).map_err(|_| ConnectError::new("protocol"))? {
        Hs::Refused { code } => Err(ConnectError::new(&code)),
        message => Ok(message),
    }
}

/// Connects to the computer `computer` (as typed) with `password`. `hub`:
/// empty for Lunadesk's. A computer whose key is not `known_key` (the one it
/// showed before) is refused before anything that depends on the password is
/// sent: an ID is only 40 bits of its key.
pub async fn connect(hub: &str, computer: &str, password: &str, me: &Me, known_key: Option<[u8; 32]>) -> Result<Link, ConnectError> {
    let network = |_| ConnectError::new("network");
    let computer = id::parse(computer).ok_or_else(|| ConnectError::new("id"))?;
    let hub = if hub.is_empty() { DEFAULT_HUB } else { hub.trim_end_matches('/') };
    let key = id::signing_key(&me.secret);

    let mut ws = dial(hub, "/v1/id/connect").await.map_err(network)?;
    send_json(&mut ws, json!({"t": "hello"})).await.map_err(network)?;
    let challenge = next_json(&mut ws, STEP).await.map_err(network)?;
    if field(&challenge, "t") == "error" {
        return Err(ConnectError::new(field(&challenge, "code")));
    }
    let nonce = hex::decode::<32>(field(&challenge, "nonce")).ok_or_else(|| ConnectError::new("protocol"))?;
    let sig = id::sign_connect(&key, &nonce, &computer);
    send_json(&mut ws, json!({"t": "connect", "id": computer, "key": hex::encode(&id::public_key(&key)), "sig": hex::encode(&sig)}))
        .await
        .map_err(network)?;
    let ready = next_json(&mut ws, STEP).await.map_err(network)?;
    if field(&ready, "t") != "ready" {
        return Err(ConnectError::new(field(&ready, "code")));
    }
    let session = hex::decode::<16>(field(&ready, "session")).ok_or_else(|| ConnectError::new("protocol"))?;
    let ice = ready
        .get("ice")
        .and_then(Value::as_array)
        .map(|urls| urls.iter().filter_map(Value::as_str).filter(|u| u.starts_with("stun:")).take(8).map(str::to_string).collect())
        .unwrap_or_default();

    let mut rng = SeededRng::new(&crate::pairing::random_bytes(64));
    let (mut viewer, hello) = Viewer::start(&computer, password, session, rng.bytes()).map_err(|_| ConnectError::new("protocol"))?;
    send(&mut ws, &hello).await?;
    let challenge = step(&mut ws).await?;
    let pake = viewer.on_challenge(&challenge, &mut rng).map_err(|_| ConnectError::new("protocol"))?;
    let agent_key = viewer.agent_key().ok_or_else(|| ConnectError::new("protocol"))?;
    if known_key.is_some_and(|known| known != agent_key) {
        let _ = send(&mut ws, &Hs::Abort).await;
        return Err(ConnectError::new("key_changed"));
    }
    send(&mut ws, &pake).await?;
    let reply = step(&mut ws).await?;
    let (confirm, mut channel) = match viewer.on_pake_reply(&reply) {
        Ok(done) => done,
        Err(e) => {
            let _ = send(&mut ws, &Hs::Abort).await;
            let _ = ws.close(None).await;
            return Err(ConnectError::new(if e == id_handshake::Error::Password { "password" } else { "protocol" }));
        }
    };
    send(&mut ws, &confirm).await?;
    if step(&mut ws).await? != Hs::Ok {
        return Err(ConnectError::new("protocol"));
    }
    let card = id::Card::new(&key, &session, &computer, &me.name).to_json();
    let record = channel.sealer.seal(card.as_bytes()).map_err(|_| ConnectError::new("protocol"))?;
    ws.send(WsMessage::Binary(record.into())).await.map_err(|_| ConnectError::new("network"))?;
    Ok(Link { ws, channel, ice, agent_key })
}

async fn send(ws: &mut HubSocket, message: &Hs) -> Result<(), ConnectError> {
    crate::id_access::send_hs(ws, message).await.map_err(|_| ConnectError::new("network"))
}

impl Link {
    /// The session as the two halves of a WebSocket that carries the client
    /// protocol in text messages; dropping the writing half, or the end of
    /// the session, closes both. Runs in the tokio runtime it is called in.
    pub fn halves(self) -> (impl Sink<WsMessage, Error = WsError> + Send, impl Stream<Item = Result<WsMessage, WsError>> + Send) {
        let (out_tx, mut out_rx) = mpsc::unbounded_channel::<WsMessage>();
        let (in_tx, in_rx) = mpsc::unbounded_channel::<Result<WsMessage, WsError>>();
        let Channel { mut sealer, mut opener } = self.channel;
        let (mut write, mut read) = self.ws.split();
        tokio::spawn(async move {
            let mut keepalive = tokio::time::interval_at(tokio::time::Instant::now() + KEEPALIVE, KEEPALIVE);
            loop {
                let plain = tokio::select! {
                    message = out_rx.recv() => match message {
                        Some(WsMessage::Text(text)) => text.as_bytes().to_vec(),
                        Some(WsMessage::Close(_)) | None => break,
                        Some(_) => continue,
                    },
                    _ = keepalive.tick() => Vec::new(),
                    frame = read.next() => {
                        let record = match frame {
                            Some(Ok(WsMessage::Binary(record))) => record,
                            Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
                            _ => break,
                        };
                        let Ok(plain) = opener.open(&record) else { break };
                        if !plain.is_empty() {
                            let Ok(text) = String::from_utf8(plain) else { break };
                            if in_tx.send(Ok(WsMessage::Text(text.into()))).is_err() {
                                break;
                            }
                        }
                        continue;
                    }
                };
                let Ok(record) = sealer.seal(&plain) else { break };
                if write.send(WsMessage::Binary(record.into())).await.is_err() {
                    break;
                }
            }
            let _ = write.close().await;
        });
        let sink = futures_util::sink::unfold(out_tx, |tx, message| async move {
            tx.send(message).map_err(|_| WsError::ConnectionClosed)?;
            Ok(tx)
        });
        let stream = futures_util::stream::unfold(in_rx, |mut rx| async move { rx.recv().await.map(|m| (m, rx)) });
        (sink, stream)
    }
}

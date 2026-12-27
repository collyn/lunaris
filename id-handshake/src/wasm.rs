//! The browser's side, through wasm-bindgen: the viewer's handshake and its
//! channel. Randomness comes from the page (`crypto.getRandomValues`, 64
//! bytes) as a seed: nothing here reaches for a random source of its own.
//!
//! The password goes in once, is normalized and kept only inside this
//! object (zeroized when it is dropped: call `free()`).

use wasm_bindgen::prelude::*;

use crate::handshake::{Message, Viewer};
use crate::record::Channel;
use crate::rng::SeededRng;
use crate::{hex, id, Error};

fn js(e: Error) -> JsError {
    JsError::new(&e.to_string())
}

fn message(text: &str) -> Result<Message, JsError> {
    Message::from_json(text.as_bytes()).map_err(js)
}

/// An ID as typed, as 12 digits; undefined when it is not one.
#[wasm_bindgen(js_name = parseId)]
pub fn parse_id(input: &str) -> Option<String> {
    id::parse(input)
}

/// `123 456 789 012`.
#[wasm_bindgen(js_name = displayId)]
pub fn display_id(id: &str) -> String {
    id::display(id)
}

/// The key of the viewer's own ID, kept by the page: it says who asks, and
/// opens nothing by itself.
#[wasm_bindgen]
pub struct ViewerKey {
    key: ed25519_dalek::SigningKey,
}

#[wasm_bindgen]
impl ViewerKey {
    /// `secret`: 32 random bytes, the same each time.
    #[wasm_bindgen(constructor)]
    pub fn new(secret: &[u8]) -> Result<ViewerKey, JsError> {
        let secret: &[u8; 32] = secret.try_into().map_err(|_| JsError::new("the key needs 32 bytes"))?;
        Ok(Self { key: id::signing_key(secret) })
    }

    /// The viewer's own ID (12 digits).
    pub fn id(&self) -> String {
        id::id_of(&id::public_key(&self.key))
    }

    /// The public key (hex).
    #[wasm_bindgen(js_name = publicKey)]
    pub fn public_key(&self) -> String {
        hex::encode(&id::public_key(&self.key))
    }

    /// `sig` of `connect` for the hub's nonce (hex).
    #[wasm_bindgen(js_name = signConnect)]
    pub fn sign_connect(&self, nonce: &str, computer: &str) -> Result<String, JsError> {
        let nonce = hex::decode::<32>(nonce).ok_or_else(|| JsError::new("bad nonce"))?;
        Ok(hex::encode(&id::sign_connect(&self.key, &nonce, computer)))
    }

    /// The session's first record: who this viewer is.
    pub fn card(&self, session: &str, computer: &str, name: &str) -> Result<String, JsError> {
        let session = hex::decode::<16>(session).ok_or_else(|| JsError::new("bad session id"))?;
        Ok(id::Card::new(&self.key, &session, computer, name).to_json())
    }
}

#[wasm_bindgen]
pub struct ViewerHandshake {
    viewer: Viewer,
    rng: SeededRng,
    hello: String,
}

#[wasm_bindgen]
impl ViewerHandshake {
    /// `session`: hex from the hub's `ready`; `seed`: 64 random bytes.
    #[wasm_bindgen(constructor)]
    pub fn new(id: &str, password: &str, session: &str, seed: &[u8]) -> Result<ViewerHandshake, JsError> {
        if seed.len() < 64 {
            return Err(JsError::new("the seed needs 64 random bytes"));
        }
        let session = hex::decode::<16>(session).ok_or_else(|| JsError::new("bad session id"))?;
        let mut rng = SeededRng::new(seed);
        let (viewer, hello) = Viewer::start(id, password, session, rng.bytes()).map_err(js)?;
        Ok(Self { viewer, rng, hello: hello.to_json() })
    }

    /// The first message to send.
    pub fn hello(&self) -> String {
        self.hello.clone()
    }

    /// `challenge` (JSON) in, `pake` (JSON) out.
    #[wasm_bindgen(js_name = onChallenge)]
    pub fn on_challenge(&mut self, text: &str) -> Result<String, JsError> {
        let msg = message(text)?;
        let rng = &mut self.rng;
        self.viewer.on_challenge(&msg, rng).map(|m| m.to_json()).map_err(js)
    }

    /// The computer's public key (hex) once its challenge checked out.
    #[wasm_bindgen(js_name = agentKey)]
    pub fn agent_key(&self) -> Option<String> {
        self.viewer.agent_key().map(|k| hex::encode(&k))
    }

    /// `pake_reply` (JSON) in: the `confirm` to send and the channel, or an
    /// error (send `{"t":"abort"}` and close).
    #[wasm_bindgen(js_name = onPakeReply)]
    pub fn on_pake_reply(&mut self, text: &str) -> Result<ConfirmAndChannel, JsError> {
        let msg = message(text)?;
        let (confirm, channel) = self.viewer.on_pake_reply(&msg).map_err(js)?;
        Ok(ConfirmAndChannel { confirm: Some(confirm.to_json()), channel: Some(channel) })
    }
}

#[wasm_bindgen]
pub struct ConfirmAndChannel {
    confirm: Option<String>,
    channel: Option<Channel>,
}

#[wasm_bindgen]
impl ConfirmAndChannel {
    /// The `confirm` message (JSON).
    pub fn confirm(&self) -> String {
        self.confirm.clone().unwrap_or_default()
    }

    /// The channel, once; after the agent's `ok`.
    pub fn channel(&mut self) -> Result<SecureChannel, JsError> {
        self.channel.take().map(|channel| SecureChannel { channel }).ok_or_else(|| JsError::new("the channel was taken"))
    }
}

#[wasm_bindgen]
pub struct SecureChannel {
    channel: Channel,
}

#[wasm_bindgen]
impl SecureChannel {
    /// A message (UTF-8 JSON) to one record.
    pub fn seal(&mut self, text: &str) -> Result<Vec<u8>, JsError> {
        self.channel.sealer.seal(text.as_bytes()).map_err(js)
    }

    /// A record to its message; an error ends the session.
    pub fn open(&mut self, record: &[u8]) -> Result<String, JsError> {
        let plain = self.channel.opener.open(record).map_err(js)?;
        String::from_utf8(plain).map_err(|_| js(Error::Record))
    }
}

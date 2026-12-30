//! A computer's ID (`docs/id-protocol.md` §1) and the signatures its key
//! makes for the hub (§4.1, §4.2).

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

use serde::{Deserialize, Serialize};

use crate::hex::Hex;
use crate::{sha256, Error, Nonce, SessionId};

pub const ID_DIGITS: usize = 12;
const ID_LABEL: &[u8] = b"lunadesk-id-v1";
const REGISTER_LABEL: &[u8] = b"lunadesk-id-register-v1";
const ANSWER_LABEL: &[u8] = b"lunadesk-id-answer-v1";
const CONNECT_LABEL: &[u8] = b"lunadesk-id-connect-v1";
const SERVER_LABEL: &[u8] = b"lunadesk-id-on-server-v1";
const CARD_LABEL: &[u8] = b"lunadesk-id-viewer-card-v1";

/// The 12-digit ID of a public key.
pub fn id_of(public_key: &[u8; 32]) -> String {
    let digest = sha256(&[ID_LABEL, public_key]);
    let n = u64::from_be_bytes(digest[..8].try_into().expect("8 bytes")) % 1_000_000_000_000;
    format!("{n:012}")
}

/// An ID as people type it (spaces and dashes anywhere), or None.
pub fn parse(input: &str) -> Option<String> {
    let digits: String = input.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    (digits.len() == ID_DIGITS && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

/// `123 456 789 012`.
pub fn display(id: &str) -> String {
    let mut out = String::with_capacity(id.len() + id.len() / 3);
    for (i, c) in id.chars().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// The key pair of ID access, from 32 secret random bytes.
pub fn signing_key(secret: &[u8; 32]) -> SigningKey {
    SigningKey::from_bytes(secret)
}

pub fn public_key(key: &SigningKey) -> [u8; 32] {
    key.verifying_key().to_bytes()
}

fn register_message(nonce: &Nonce, id: &str) -> Vec<u8> {
    [REGISTER_LABEL, &nonce[..], id.as_bytes()].concat()
}

fn answer_message(session: &SessionId, id: &str) -> Vec<u8> {
    [ANSWER_LABEL, &session[..], id.as_bytes()].concat()
}

/// The agent's signature in `register`.
pub fn sign_register(key: &SigningKey, nonce: &Nonce) -> [u8; 64] {
    key.sign(&register_message(nonce, &id_of(&public_key(key)))).to_bytes()
}

/// The agent's signature in `answer`.
pub fn sign_answer(key: &SigningKey, session: &SessionId) -> [u8; 64] {
    key.sign(&answer_message(session, &id_of(&public_key(key)))).to_bytes()
}

/// The computer's signature for the Lunaris server it belongs to: it is
/// `host` there, and this ID is its own.
pub fn sign_host(key: &SigningKey, host: &str) -> [u8; 64] {
    key.sign(&[SERVER_LABEL, host.as_bytes()].concat()).to_bytes()
}

/// What the server checks before it believes that `host` has the ID `id`.
pub fn verify_host(id: &str, public_key: &[u8; 32], host: &str, signature: &[u8; 64]) -> Result<(), Error> {
    if id_of(public_key) != id {
        return Err(Error::IdMismatch);
    }
    verify(public_key, &[SERVER_LABEL, host.as_bytes()].concat(), signature)
}

/// The key in `proof` (hex of the public key, a dot, hex of `sign_host`'s
/// signature) when it proves that `host` has the ID `id`. That says that the
/// host has *a* key with this ID; whether it is the key of the computer
/// known by the ID is for the one who knows it to compare.
pub fn proven_key(id: &str, host: &str, proof: &str) -> Option<[u8; 32]> {
    let (key, signature) = proof.split_once('.')?;
    let key = crate::hex::decode::<32>(key)?;
    verify_host(id, &key, host, &crate::hex::decode::<64>(signature)?).ok()?;
    Some(key)
}

/// The viewer's signature in `connect` (§4.3): its key asks for the
/// computer `computer` now (the hub's nonce).
pub fn sign_connect(key: &SigningKey, nonce: &Nonce, computer: &str) -> [u8; 64] {
    key.sign(&[CONNECT_LABEL, &nonce[..], computer.as_bytes()].concat()).to_bytes()
}

/// What the hub checks on `connect`.
pub fn verify_connect(public_key: &[u8; 32], nonce: &Nonce, computer: &str, signature: &[u8; 64]) -> Result<(), Error> {
    verify(public_key, &[CONNECT_LABEL, &nonce[..], computer.as_bytes()].concat(), signature)
}

/// Who the viewer is, said to the computer itself in the first record of a
/// session (§5.4): the hub's word for it is not needed. The name is only
/// what the viewer calls itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub key: Hex<32>,
    pub sig: Hex<64>,
    #[serde(default)]
    pub name: String,
}

#[derive(Serialize, Deserialize)]
struct CardMessage {
    id_viewer: Card,
}

impl Card {
    pub fn new(key: &SigningKey, session: &SessionId, computer: &str, name: &str) -> Card {
        let sig = key.sign(&[CARD_LABEL, &session[..], computer.as_bytes()].concat()).to_bytes();
        Card { key: Hex(public_key(key)), sig: Hex(sig), name: name.to_string() }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&CardMessage { id_viewer: self.clone() }).expect("a card serializes")
    }

    pub fn from_json(text: &[u8]) -> Result<Card, Error> {
        serde_json::from_slice::<CardMessage>(text).map(|m| m.id_viewer).map_err(|_| Error::Protocol)
    }

    /// The viewer's ID, when its key signed this session with `computer`.
    pub fn verify(&self, session: &SessionId, computer: &str) -> Result<String, Error> {
        verify(&self.key.0, &[CARD_LABEL, &session[..], computer.as_bytes()].concat(), &self.sig.0)?;
        Ok(id_of(&self.key.0))
    }
}

pub(crate) fn verify(public_key: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> Result<(), Error> {
    let key = VerifyingKey::from_bytes(public_key).map_err(|_| Error::Signature)?;
    key.verify_strict(message, &Signature::from_bytes(signature)).map_err(|_| Error::Signature)
}

/// What the hub checks on `register`: the key gives `id` and signed this
/// challenge.
pub fn verify_register(id: &str, public_key: &[u8; 32], nonce: &Nonce, signature: &[u8; 64]) -> Result<(), Error> {
    if id_of(public_key) != id {
        return Err(Error::IdMismatch);
    }
    verify(public_key, &register_message(nonce, id), signature)
}

/// What the hub checks on `answer`, with the key registered for `id`.
pub fn verify_answer(id: &str, public_key: &[u8; 32], session: &SessionId, signature: &[u8; 64]) -> Result<(), Error> {
    if id_of(public_key) != id {
        return Err(Error::IdMismatch);
    }
    verify(public_key, &answer_message(session, id), signature)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_twelve_digits_and_parse_back() {
        let key = signing_key(&[1u8; 32]);
        let id = id_of(&public_key(&key));
        assert_eq!(id.len(), 12);
        assert!(id.bytes().all(|b| b.is_ascii_digit()));
        assert_eq!(parse(&display(&id)).as_deref(), Some(id.as_str()));
        assert_eq!(parse("123-456 789 012").as_deref(), Some("123456789012"));
        assert_eq!(parse("12345678901"), None);
        assert_eq!(parse("1234567890123"), None);
        assert_eq!(parse("12345678901a"), None);
        assert_eq!(parse("１２３４５６７８９０１２"), None, "only ASCII digits");
        assert_eq!(display("123456789012"), "123 456 789 012");
    }

    #[test]
    fn a_viewer_is_known_by_its_key_for_one_computer_and_one_session() {
        let key = signing_key(&[6u8; 32]);
        let pk = public_key(&key);
        let sig = sign_connect(&key, &[1; 32], "123456789012");
        assert_eq!(verify_connect(&pk, &[1; 32], "123456789012", &sig), Ok(()));
        assert_eq!(verify_connect(&pk, &[2; 32], "123456789012", &sig), Err(Error::Signature));
        assert_eq!(verify_connect(&pk, &[1; 32], "123456789013", &sig), Err(Error::Signature));

        let card = Card::from_json(Card::new(&key, &[4; 16], "123456789012", "PC \"A\"").to_json().as_bytes()).unwrap();
        assert_eq!(card.name, "PC \"A\"");
        assert_eq!(card.verify(&[4; 16], "123456789012"), Ok(id_of(&pk)));
        assert_eq!(card.verify(&[5; 16], "123456789012"), Err(Error::Signature));
        assert_eq!(card.verify(&[4; 16], "123456789013"), Err(Error::Signature));
        assert_eq!(Card::from_json(br#"{"type":"Signaling"}"#), Err(Error::Protocol));
    }

    #[test]
    fn a_computer_proves_its_id_to_its_server_for_itself_only() {
        let key = signing_key(&[7u8; 32]);
        let pk = public_key(&key);
        let id = id_of(&pk);
        let sig = sign_host(&key, "h1");
        assert_eq!(verify_host(&id, &pk, "h1", &sig), Ok(()));
        assert_eq!(verify_host(&id, &pk, "h2", &sig), Err(Error::Signature), "another computer repeats it");
        assert_eq!(verify_host("123456789012", &pk, "h1", &sig), Err(Error::IdMismatch));
    }

    #[test]
    fn register_and_answer_verify_only_for_their_key_and_data() {
        let key = signing_key(&[2u8; 32]);
        let other = signing_key(&[3u8; 32]);
        let pk = public_key(&key);
        let id = id_of(&pk);
        let nonce = [9u8; 32];
        let sig = sign_register(&key, &nonce);
        assert_eq!(verify_register(&id, &pk, &nonce, &sig), Ok(()));
        assert_eq!(verify_register(&id, &pk, &[8u8; 32], &sig), Err(Error::Signature));
        assert_eq!(verify_register(&id, &public_key(&other), &nonce, &sig), Err(Error::IdMismatch));
        let session = [4u8; 16];
        let sig = sign_answer(&key, &session);
        assert_eq!(verify_answer(&id, &pk, &session, &sig), Ok(()));
        assert_eq!(verify_answer(&id, &pk, &[5u8; 16], &sig), Err(Error::Signature));
        // A register signature is not an answer signature.
        let reg = sign_register(&key, &[4u8; 32]);
        assert_eq!(verify_answer(&id, &pk, &session, &reg), Err(Error::Signature));
    }
}

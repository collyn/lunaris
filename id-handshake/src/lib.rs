//! Lunadesk ID access: what the agent and the viewer both compute.
//!
//! The wire protocol is written down in the Lunadesk repository
//! (`docs/id-protocol.md`); this crate is its one implementation of the
//! parts both ends share, so the browser runs the same code (as WASM, with
//! the `wasm` feature) as the agent:
//!
//! - [`id`]: a computer's ID from its Ed25519 key, and the signatures it
//!   makes for the hub;
//! - [`password`]: normalizing and generating passwords;
//! - [`handshake`]: the v3 handshake (SPAKE2 bound to the session and the
//!   computer's key), sans I/O;
//! - [`record`]: the AES-256-GCM records after it.
//!
//! No I/O, no OS randomness: callers pass a [`rand_core::CryptoRng`] and
//! the random values themselves, so tests and vectors are reproducible.

pub mod handshake;
pub mod hex;
pub mod id;
pub mod password;
pub mod record;
pub mod rng;

#[cfg(feature = "wasm")]
mod wasm;

/// What can go wrong; none of it says more than the protocol does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A message that is not the one expected now, or not well formed.
    Protocol,
    /// The computer's key does not give the ID that was dialled.
    IdMismatch,
    /// A signature that does not verify.
    Signature,
    /// The other side does not know the password (or is not that computer).
    Password,
    /// No version both sides speak.
    Version,
    /// The other side refused, with its code.
    Refused(String),
    /// A record that does not open, or a session past its record limit.
    Record,
    /// A record too large to send.
    TooLarge,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Protocol => write!(f, "unexpected message"),
            Error::IdMismatch => write!(f, "the computer's key does not match its ID"),
            Error::Signature => write!(f, "bad signature"),
            Error::Password => write!(f, "wrong password"),
            Error::Version => write!(f, "no common version"),
            Error::Refused(code) => write!(f, "refused: {code}"),
            Error::Record => write!(f, "bad record"),
            Error::TooLarge => write!(f, "message too large"),
        }
    }
}

impl std::error::Error for Error {}

pub type Digest = [u8; 32];
pub type Nonce = [u8; 32];
pub type SessionId = [u8; 16];

pub(crate) fn sha256(parts: &[&[u8]]) -> Digest {
    use sha2::Digest as _;
    let mut h = sha2::Sha256::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}

//! Records after the handshake (`docs/id-protocol.md` §5.3): AES-256-GCM, one
//! key per direction, the nonce a counter both sides keep (the WebSocket
//! keeps order), so a record dropped, repeated, reordered or changed by
//! whoever carries it does not open, and the session ends.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::{Digest, Error};

const AAD: &[u8] = b"lunadesk-id-v3 record";
const VIEWER_TO_AGENT: &[u8] = b"lunadesk-id-v3 viewer->agent";
const AGENT_TO_VIEWER: &[u8] = b"lunadesk-id-v3 agent->viewer";
/// Records each way before the session must end.
const MAX_RECORDS: u64 = 1 << 32;
/// The largest plaintext (a JSON message of the client protocol).
pub const MAX_PLAINTEXT: usize = 60 * 1024;

fn nonce(counter: u64) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[4..].copy_from_slice(&counter.to_be_bytes());
    n
}

pub struct Sealer {
    cipher: Aes256Gcm,
    counter: u64,
}

impl Sealer {
    pub fn seal(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, Error> {
        if plaintext.len() > MAX_PLAINTEXT {
            return Err(Error::TooLarge);
        }
        if self.counter >= MAX_RECORDS {
            return Err(Error::Record);
        }
        let n = nonce(self.counter);
        let out = self.cipher.encrypt(&Nonce::from(n), Payload { msg: plaintext, aad: AAD }).map_err(|_| Error::Record)?;
        self.counter += 1;
        Ok(out)
    }
}

pub struct Opener {
    cipher: Aes256Gcm,
    counter: u64,
    broken: bool,
}

impl Opener {
    /// After one failure every later record fails too.
    pub fn open(&mut self, record: &[u8]) -> Result<Vec<u8>, Error> {
        if self.broken || self.counter >= MAX_RECORDS {
            self.broken = true;
            return Err(Error::Record);
        }
        let n = nonce(self.counter);
        match self.cipher.decrypt(&Nonce::from(n), Payload { msg: record, aad: AAD }) {
            Ok(plain) if plain.len() <= MAX_PLAINTEXT => {
                self.counter += 1;
                Ok(plain)
            }
            _ => {
                self.broken = true;
                Err(Error::Record)
            }
        }
    }
}

/// The two directions of a session, for one side.
pub struct Channel {
    pub sealer: Sealer,
    pub opener: Opener,
}

pub(crate) enum Side {
    Viewer,
    Agent,
}

/// The direction keys of a session, from the PAKE key and the context.
pub(crate) fn keys(pake_key: &[u8], context: &Digest) -> (Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>) {
    let hk = Hkdf::<Sha256>::new(Some(context), pake_key);
    let mut v2a = Zeroizing::new([0u8; 32]);
    let mut a2v = Zeroizing::new([0u8; 32]);
    hk.expand(VIEWER_TO_AGENT, &mut v2a[..]).expect("32 bytes is a valid HKDF length");
    hk.expand(AGENT_TO_VIEWER, &mut a2v[..]).expect("32 bytes is a valid HKDF length");
    (v2a, a2v)
}

pub(crate) fn channel(pake_key: &[u8], context: &Digest, side: Side) -> Channel {
    let (v2a, a2v) = keys(pake_key, context);
    let cipher = |k: &[u8; 32]| Aes256Gcm::new_from_slice(k).expect("32-byte key");
    let (send, recv) = match side {
        Side::Viewer => (&v2a, &a2v),
        Side::Agent => (&a2v, &v2a),
    };
    Channel {
        sealer: Sealer { cipher: cipher(send), counter: 0 },
        opener: Opener { cipher: cipher(recv), counter: 0, broken: false },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (Channel, Channel) {
        let key = [5u8; 32];
        let ctx = [6u8; 32];
        (channel(&key, &ctx, Side::Viewer), channel(&key, &ctx, Side::Agent))
    }

    #[test]
    fn records_flow_both_ways_in_order() {
        let (mut v, mut a) = pair();
        for i in 0..3u8 {
            let r = v.sealer.seal(&[i; 10]).unwrap();
            assert_eq!(a.opener.open(&r).unwrap(), vec![i; 10]);
            let r = a.sealer.seal(b"answer").unwrap();
            assert_eq!(v.opener.open(&r).unwrap(), b"answer");
        }
    }

    #[test]
    fn a_record_cannot_be_reflected_back_to_its_sender() {
        let (mut v, _) = pair();
        let r = v.sealer.seal(b"hi").unwrap();
        assert_eq!(v.opener.open(&r), Err(Error::Record));
    }

    #[test]
    fn replayed_reordered_dropped_or_changed_records_end_the_session() {
        let (mut v, mut a) = pair();
        let r0 = v.sealer.seal(b"0").unwrap();
        let r1 = v.sealer.seal(b"1").unwrap();
        // Reordered (r1 first).
        assert_eq!(a.opener.open(&r1), Err(Error::Record));
        // Broken from then on, even for the right one.
        assert_eq!(a.opener.open(&r0), Err(Error::Record));

        let (mut v, mut a) = pair();
        let r0 = v.sealer.seal(b"0").unwrap();
        a.opener.open(&r0).unwrap();
        assert_eq!(a.opener.open(&r0), Err(Error::Record), "replay");

        let (mut v, mut a) = pair();
        let mut r0 = v.sealer.seal(b"0").unwrap();
        r0[0] ^= 1;
        assert_eq!(a.opener.open(&r0), Err(Error::Record), "changed");
    }

    #[test]
    fn oversized_plaintext_is_refused() {
        let (mut v, _) = pair();
        assert_eq!(v.sealer.seal(&vec![0; MAX_PLAINTEXT + 1]), Err(Error::TooLarge));
        assert!(v.sealer.seal(&vec![0; MAX_PLAINTEXT]).is_ok());
    }
}

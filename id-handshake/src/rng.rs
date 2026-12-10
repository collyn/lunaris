//! A deterministic random generator from a seed: for the browser, seeded
//! from `crypto.getRandomValues`, and for test vectors. The agent passes its
//! OS random source instead.
//!
//! Block i is HMAC-SHA256(seed, "lunadesk-id-rng" ‖ u64_be(i)): with a
//! secret, uniformly random seed of 32 bytes or more, the output cannot be
//! told from random (HMAC as a PRF).

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use zeroize::Zeroize;

pub struct SeededRng {
    seed: Vec<u8>,
    counter: u64,
    block: [u8; 32],
    used: usize,
}

impl SeededRng {
    /// Panics with a seed under 32 bytes: that is a programming error.
    pub fn new(seed: &[u8]) -> Self {
        assert!(seed.len() >= 32, "a seed needs at least 32 bytes");
        Self { seed: seed.to_vec(), counter: 0, block: [0; 32], used: 32 }
    }

    pub fn fill(&mut self, dst: &mut [u8]) {
        for byte in dst {
            if self.used == 32 {
                let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.seed).expect("HMAC takes any key length");
                mac.update(b"lunadesk-id-rng");
                mac.update(&self.counter.to_be_bytes());
                self.block = mac.finalize().into_bytes().into();
                self.counter += 1;
                self.used = 0;
            }
            *byte = self.block[self.used];
            self.used += 1;
        }
    }

    pub fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let mut out = [0u8; N];
        self.fill(&mut out);
        out
    }
}

impl Drop for SeededRng {
    fn drop(&mut self) {
        self.seed.zeroize();
        self.block.zeroize();
    }
}

impl rand_core::TryRng for SeededRng {
    type Error = std::convert::Infallible;
    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        Ok(u32::from_le_bytes(self.bytes()))
    }
    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        Ok(u64::from_le_bytes(self.bytes()))
    }
    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        self.fill(dst);
        Ok(())
    }
}

impl rand_core::TryCryptoRng for SeededRng {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_stream_whatever_the_chunking() {
        let seed = [7u8; 32];
        let mut a = SeededRng::new(&seed);
        let mut b = SeededRng::new(&seed);
        let mut whole = [0u8; 100];
        a.fill(&mut whole);
        let mut parts = [0u8; 100];
        let (x, y) = parts.split_at_mut(33);
        b.fill(x);
        b.fill(y);
        assert_eq!(whole, parts);
        assert_ne!(SeededRng::new(&[8u8; 32]).bytes::<32>(), SeededRng::new(&seed).bytes::<32>());
    }
}

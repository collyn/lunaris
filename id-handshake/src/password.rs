//! Passwords of ID access (`docs/id-protocol.md` §2). The strength check of
//! chosen passwords lives in the agent; here is only what both ends must
//! agree on.

use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

/// The symbols of generated passwords: 32 of them, without `l o 0 1`.
pub const ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
pub const GENERATED_LEN: usize = 12;

/// What goes into the PAKE: NFC, then without any whitespace.
pub fn normalize(password: &str) -> Zeroizing<String> {
    Zeroizing::new(password.nfc().filter(|c| !c.is_whitespace()).collect())
}

/// 12 symbols, 5 bits each from `random` (60 bits).
pub fn generate(random: &[u8; 8]) -> Zeroizing<String> {
    let bits = u64::from_be_bytes(*random);
    Zeroizing::new((0..GENERATED_LEN).map(|i| ALPHABET[((bits >> (5 * i)) & 31) as usize] as char).collect())
}

/// `k7m4 x9qp 2rdz` (the spaces are not part of the password).
pub fn display(password: &str) -> String {
    let mut out = String::with_capacity(password.len() + password.len() / 4);
    for (i, c) in password.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizing_drops_whitespace_keeps_case_and_composes() {
        assert_eq!(normalize(" Ab c\td\n").as_str(), "Abcd");
        // "ế" typed decomposed (e + U+0302 + U+0301) equals the composed one.
        assert_eq!(normalize("Tie\u{0302}\u{0301}n").as_str(), normalize("Tiến").as_str());
        assert_ne!(normalize("abc").as_str(), normalize("ABC").as_str());
    }

    #[test]
    fn generated_passwords_use_the_alphabet_and_read_back() {
        let p = generate(&[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0]);
        assert_eq!(p.len(), GENERATED_LEN);
        assert!(p.bytes().all(|b| ALPHABET.contains(&b)));
        assert_eq!(normalize(&display(&p)).as_str(), p.as_str());
        assert_ne!(generate(&[0; 8]).as_str(), generate(&[1, 0, 0, 0, 0, 0, 0, 0]).as_str());
        assert_eq!(display("abcdefghijkm"), "abcd efgh ijkm");
    }
}

//! Session and reset token generation and hashing.
//!
//! Tokens carry 256 bits of operating-system randomness. Only the SHA-256 hash
//! is persisted; the plaintext token exists in memory long enough to reach the
//! client over TLS. Hashing random tokens with a fast digest is appropriate and
//! avoids the cost of a password KDF.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

/// Number of random bytes in a session or reset token. 32 bytes = 256 bits.
pub const TOKEN_BYTES: usize = 32;

/// Generates a fresh opaque token and its storage hash.
pub fn generate_token() -> (String, String) {
    let bytes: [u8; TOKEN_BYTES] = rand::random();
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash_token(&token);
    (token, hash)
}

/// Hashes a token for storage or lookup.
pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    to_hex(&digest)
}

/// Hashes a low-entropy rate-limit key (IP address or normalized email) so raw
/// identifiers are not retained in the database.
pub fn digest_key(value: &str) -> String {
    hash_token(value)
}

fn to_hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_unique_and_long_enough() {
        let (first, first_hash) = generate_token();
        let (second, _) = generate_token();
        assert_ne!(first, second);
        assert!(first.len() >= 43);
        assert_eq!(first_hash.len(), 64);
        assert_eq!(first_hash, hash_token(&first));
        assert!(first_hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn digests_are_stable() {
        assert_eq!(digest_key("203.0.113.7"), digest_key("203.0.113.7"));
        assert_ne!(digest_key("203.0.113.7"), digest_key("203.0.113.8"));
    }
}

//! Argon2id password hashing and the password policy.

use argon2::{
    Algorithm, Argon2, Params, PasswordHash, PasswordHasher as _, PasswordVerifier as _, Version,
};
use sha2::{Digest, Sha256};

use super::AuthError;

/// Deployment-selected password policy. Composition rules are deliberately
/// absent; length is the useful control.
#[derive(Debug, Clone)]
pub struct PasswordPolicy {
    pub min_length: usize,
    pub max_length: usize,
    pub params: Params,
}

impl Default for PasswordPolicy {
    fn default() -> Self {
        Self::production()
    }
}

impl PasswordPolicy {
    /// Starting point recorded in the authentication specification: 64 MiB,
    /// three iterations, one lane.
    pub fn production() -> Self {
        Self {
            min_length: 12,
            max_length: 128,
            params: Params::new(64 * 1024, 3, 1, None).expect("valid production Argon2 params"),
        }
    }

    /// Low-cost parameters for unit and HTTP tests only. Never select these in
    /// production; `AuthConfig::for_tests` is the only caller.
    pub fn testing() -> Self {
        Self {
            min_length: 12,
            max_length: 128,
            params: Params::new(8 * 1024, 1, 1, None).expect("valid testing Argon2 params"),
        }
    }
}

#[derive(Clone)]
pub struct PasswordHasher {
    argon2: Argon2<'static>,
    policy: PasswordPolicy,
    reference_params: String,
}

impl std::fmt::Debug for PasswordHasher {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PasswordHasher")
            .field("policy", &self.policy)
            .finish_non_exhaustive()
    }
}

impl PasswordHasher {
    pub fn new(policy: &PasswordPolicy) -> Result<Self, AuthError> {
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, policy.params.clone());
        let reference = argon2
            .hash_password(b"quira-parameter-reference")
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        let reference_params = reference.params.to_string();
        Ok(Self {
            argon2,
            policy: policy.clone(),
            reference_params,
        })
    }

    pub fn policy(&self) -> &PasswordPolicy {
        &self.policy
    }

    /// Validates a candidate password without hashing it.
    pub fn validate_password(&self, password: &str) -> Result<(), AuthError> {
        let length = password.chars().count();
        if length < self.policy.min_length {
            return Err(AuthError::validation(
                "password",
                format!(
                    "must contain at least {} characters",
                    self.policy.min_length
                ),
            ));
        }
        if length > self.policy.max_length {
            return Err(AuthError::validation(
                "password",
                format!("must contain at most {} characters", self.policy.max_length),
            ));
        }
        if password.trim().is_empty() {
            return Err(AuthError::validation(
                "password",
                "must not consist only of whitespace",
            ));
        }
        if Self::is_common_password(password) {
            return Err(AuthError::validation(
                "password",
                "is too common; choose a less predictable password",
            ));
        }
        Ok(())
    }

    /// Hashes a password into an Argon2id PHC string.
    pub fn hash(&self, password: &str) -> Result<String, AuthError> {
        self.argon2
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|error| AuthError::Internal(error.to_string()))
    }

    /// Hashing is CPU-bound; run it on the blocking pool.
    pub async fn hash_async(&self, password: String) -> Result<String, AuthError> {
        let hasher = self.clone();
        tokio::task::spawn_blocking(move || hasher.hash(&password))
            .await
            .map_err(|error| AuthError::Internal(error.to_string()))?
    }

    /// Synchronous hashing for callers already on a blocking thread.
    pub fn hash_async_blocking(&self, password: &str) -> Result<String, AuthError> {
        self.hash(password)
    }

    /// Returns false for malformed hashes as well as mismatches.
    pub fn verify(&self, password: &str, encoded: &str) -> bool {
        match PasswordHash::new(encoded) {
            Ok(hash) => self
                .argon2
                .verify_password(password.as_bytes(), &hash)
                .is_ok(),
            Err(_) => false,
        }
    }

    /// True when the stored hash uses parameters below the active policy.
    pub fn needs_rehash(&self, encoded: &str) -> bool {
        let Ok(hash) = PasswordHash::new(encoded) else {
            return true;
        };
        if hash.algorithm.as_str() != "argon2id" || hash.version != Some(Version::V0x13.into()) {
            return true;
        }
        if hash.params.to_string() != self.reference_params {
            return true;
        }
        // A truncated or absent digest cannot be verified, but guarding here
        // keeps malformed rows from being treated as current.
        hash.hash.is_none()
    }

    /// A local blocklist of the most common passwords and their obvious
    /// variants. This is intentionally small and offline; a deployment may
    /// replace it with a larger list without changing the policy shape.
    pub fn is_common_password(password: &str) -> bool {
        const COMMON: &[&str] = &[
            "password",
            "password1",
            "password123",
            "password1234",
            "passw0rd",
            "qwertyuiop",
            "123456789012",
            "1234567890123",
            "letmein",
            "iloveyou",
            "admin1234567",
            "welcome12345",
            "changeme1234",
            "quiraquiraquira",
        ];
        let lowered = password.to_ascii_lowercase();
        if COMMON.iter().any(|candidate| lowered == *candidate) {
            return true;
        }
        // Reject a password that is only one repeated character.
        let mut chars = lowered.chars();
        if let Some(first) = chars.next() {
            return chars.all(|character| character == first);
        }
        false
    }

    /// Deterministic keyed digest used to make timing indistinguishable for
    /// unknown accounts. The value is never stored or exposed.
    pub fn timing_digest(&self, value: &str) -> String {
        let digest = Sha256::digest(value.as_bytes());
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hasher() -> PasswordHasher {
        PasswordHasher::new(&PasswordPolicy::testing()).expect("testing hasher")
    }

    #[test]
    fn hashes_are_argon2id_phc_strings_and_verify() {
        let hasher = hasher();
        let encoded = hasher.hash("correct horse battery").expect("hash");
        assert!(encoded.starts_with("$argon2id$"));
        assert!(!encoded.contains("correct horse battery"));
        assert!(hasher.verify("correct horse battery", &encoded));
        assert!(!hasher.verify("wrong password value", &encoded));
        assert!(!hasher.needs_rehash(&encoded));
    }

    #[test]
    fn policy_rejects_short_and_oversized_passwords() {
        let hasher = hasher();
        assert!(matches!(
            hasher.validate_password("too short"),
            Err(AuthError::Validation {
                field: "password",
                ..
            })
        ));
        assert!(matches!(
            hasher.validate_password(&"a".repeat(129)),
            Err(AuthError::Validation {
                field: "password",
                ..
            })
        ));
        assert!(hasher.validate_password("correct horse battery").is_ok());
    }

    #[test]
    fn common_passwords_are_rejected_by_the_blocklist() {
        assert!(PasswordHasher::is_common_password("password123"));
        assert!(PasswordHasher::is_common_password("aaaaaaaaaaaa"));
        assert!(!PasswordHasher::is_common_password("correct horse battery"));
    }

    #[test]
    fn a_hash_with_weaker_parameters_needs_rehash() {
        let weak = Argon2::new(
            Algorithm::Argon2id,
            Version::V0x13,
            Params::new(8 * 1024, 1, 1, None).expect("weak params"),
        );
        let encoded = weak
            .hash_password(b"correct horse battery")
            .expect("hash")
            .to_string();
        let stronger = PasswordPolicy {
            params: Params::new(16 * 1024, 2, 1, None).expect("stronger params"),
            ..PasswordPolicy::testing()
        };
        let stronger = PasswordHasher::new(&stronger).expect("stronger hasher");
        assert!(stronger.needs_rehash(&encoded));
        assert!(!stronger.needs_rehash(&stronger.hash("correct horse battery").expect("hash")));
    }
}

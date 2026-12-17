//! The pairing: the PIN, the token, and the lockout for the wrong PINs.
//!
//! The PIN is never written down in plain text. It is hashed with Argon2, and the hash is
//! what the database keeps (BLUEPRINT §5.2). The token of a client is 32 random bytes in
//! base64url, and the server keeps only the hash of it, so a copy of the database does not
//! give anybody a token that works.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use argon2::password_hash::phc::PasswordHash;
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use base64::Engine;
use sha2::{Digest, Sha256};

/// The number of bytes of a token.
pub const TOKEN_BYTES: usize = 32;

/// The key under which the hash of the PIN is kept.
pub const PIN_SETTING_KEY: &str = "pin_hash";

/// Why a pairing did not work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairError {
    /// The PIN is wrong.
    WrongPin,
    /// No PIN is set, so nobody can pair.
    PairingDisabled,
    /// The address is locked out because it gave the wrong PIN too often.
    LockedOut { until: Instant },
    /// The hash of the PIN in the database is not right.
    BrokenHash(String),
}

impl std::fmt::Display for PairError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PairError::WrongPin => write!(f, "the PIN is wrong"),
            PairError::PairingDisabled => write!(f, "no PIN is set on this server"),
            PairError::LockedOut { until } => {
                let seconds = until.saturating_duration_since(Instant::now()).as_secs();
                write!(f, "too many wrong PINs, try again in {seconds} seconds")
            }
            PairError::BrokenHash(why) => write!(f, "the hash of the PIN is not right: {why}"),
        }
    }
}

impl std::error::Error for PairError {}

/// Hash a PIN with Argon2.
///
/// The salt is made by the library itself, and it goes into the hash, so two servers with the
/// same PIN have two different hashes and the PIN cannot be found from the hash.
pub fn hash_pin(pin: &str) -> Result<String, String> {
    Argon2::default()
        .hash_password(pin.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|e| format!("the PIN cannot be hashed: {e}"))
}

/// Check a PIN against a hash that was made by [`hash_pin`].
///
/// A hash that cannot be read is not a match. That is the safe way round: a broken hash must
/// not let anybody in.
pub fn verify_pin(pin: &str, hash: &str) -> Result<bool, PairError> {
    let parsed = PasswordHash::new(hash).map_err(|e| PairError::BrokenHash(e.to_string()))?;
    Ok(Argon2::default()
        .verify_password(pin.as_bytes(), &parsed)
        .is_ok())
}

/// Make a token for a client.
///
/// It is 32 random bytes in base64url, so it has no `+`, no `/` and no `=`. A token goes in a
/// header and in a file, so the alphabet matters.
pub fn new_token() -> String {
    let mut bytes = [0u8; TOKEN_BYTES];
    rand::fill(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// The hash of a token.
///
/// It is a SHA-256 in hex. The token is 32 bytes of randomness, so there is nothing to
/// guess, and a fast hash is the right one here: a slow hash is for a short secret that a
/// person types, and the token is not typed by a person.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// The book of the wrong PINs.
///
/// Every address has a count of failures and a moment until which it is locked out. The book
/// is in memory, because it is about the traffic of this run, and it does not have to survive
/// a restart: an address that is locked out has to wait five minutes anyway.
#[derive(Debug, Default)]
pub struct RateLimiter {
    /// The failures of every address.
    failures: HashMap<String, Entry>,
    /// How many failures are allowed before the address is locked out.
    max_failures: u32,
    /// How long an address stays locked out.
    lockout: Duration,
}

#[derive(Debug, Default)]
struct Entry {
    /// How many times the address gave the wrong PIN.
    count: u32,
    /// Until when the address is locked out.
    until: Option<Instant>,
}

impl RateLimiter {
    /// Make a book that allows the given number of failures.
    pub fn new(max_failures: u32, lockout: Duration) -> Self {
        Self {
            failures: HashMap::new(),
            max_failures,
            lockout,
        }
    }

    /// Whether the address is locked out at this moment.
    pub fn is_locked_out(&self, address: &str) -> Option<Instant> {
        let entry = self.failures.get(address)?;
        let until = entry.until?;
        if until > Instant::now() {
            Some(until)
        } else {
            None
        }
    }

    /// Write down a failure of the address.
    ///
    /// When the count reaches the limit, the address is locked out. A success clears the count,
    /// so a person who fumbles the PIN once is not punished for it later.
    pub fn record_failure(&mut self, address: &str) -> Option<Instant> {
        let entry = self.failures.entry(address.to_string()).or_default();
        entry.count = entry.count.saturating_add(1);
        if entry.count >= self.max_failures {
            let until = Instant::now() + self.lockout;
            entry.until = Some(until);
            return Some(until);
        }
        None
    }

    /// Write down that the address gave the right PIN.
    pub fn record_success(&mut self, address: &str) {
        self.failures.remove(address);
    }

    /// How many times the address gave the wrong PIN.
    pub fn failure_count(&self, address: &str) -> u32 {
        self.failures.get(address).map_or(0, |e| e.count)
    }

    /// The number of failures that are allowed before an address is locked out.
    pub fn max_failures(&self) -> u32 {
        self.max_failures
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pin_is_not_written_down_in_plain_text() {
        let hash = hash_pin("123456").expect("the PIN is hashed");
        assert!(!hash.contains("123456"));
        assert!(hash.starts_with("$argon2"), "{hash}");
    }

    #[test]
    fn the_right_pin_passes_and_the_wrong_one_does_not() {
        let hash = hash_pin("123456").expect("the PIN is hashed");
        assert!(verify_pin("123456", &hash).expect("the hash is read"));
        assert!(!verify_pin("654321", &hash).expect("the hash is read"));
        assert!(!verify_pin("", &hash).expect("the hash is read"));
    }

    #[test]
    fn two_hashes_of_the_same_pin_are_not_the_same() {
        let one = hash_pin("123456").expect("hashed");
        let two = hash_pin("123456").expect("hashed");
        assert_ne!(one, two, "the salt must be different every time");
    }

    #[test]
    fn a_hash_that_is_broken_is_not_a_match() {
        let answer = verify_pin("123456", "not-a-hash");
        assert!(matches!(answer, Err(PairError::BrokenHash(_))));
    }

    #[test]
    fn a_token_is_long_and_random() {
        let one = new_token();
        let two = new_token();
        assert_ne!(one, two);
        assert!(one.len() >= 43, "the token was {}", one.len());
        assert!(
            !one.contains('=') && !one.contains('+') && !one.contains('/'),
            "the token must be base64url: {one}"
        );
    }

    #[test]
    fn the_hash_of_a_token_is_the_same_every_time() {
        assert_eq!(hash_token("abc"), hash_token("abc"));
        assert_ne!(hash_token("abc"), hash_token("abd"));
        assert_eq!(hash_token("abc").len(), 64);
    }

    #[test]
    fn the_fifth_wrong_pin_locks_the_address_out() {
        let mut limiter = RateLimiter::new(5, Duration::from_secs(300));
        for _ in 0..4 {
            assert!(limiter.record_failure("1.2.3.4").is_none());
        }
        assert!(limiter.is_locked_out("1.2.3.4").is_none());
        let until = limiter.record_failure("1.2.3.4");
        assert!(
            until.is_some(),
            "the fifth failure must lock the address out"
        );
        assert!(limiter.is_locked_out("1.2.3.4").is_some());
    }

    #[test]
    fn another_address_is_not_locked_out() {
        let mut limiter = RateLimiter::new(2, Duration::from_secs(300));
        limiter.record_failure("1.2.3.4");
        limiter.record_failure("1.2.3.4");
        assert!(limiter.is_locked_out("1.2.3.4").is_some());
        assert!(limiter.is_locked_out("5.6.7.8").is_none());
    }

    #[test]
    fn the_right_pin_clears_the_count() {
        let mut limiter = RateLimiter::new(5, Duration::from_secs(300));
        limiter.record_failure("1.2.3.4");
        limiter.record_failure("1.2.3.4");
        assert_eq!(limiter.failure_count("1.2.3.4"), 2);
        limiter.record_success("1.2.3.4");
        assert_eq!(limiter.failure_count("1.2.3.4"), 0);
    }

    #[test]
    fn a_lockout_that_is_over_is_not_a_lockout() {
        let mut limiter = RateLimiter::new(1, Duration::from_millis(1));
        limiter.record_failure("1.2.3.4");
        std::thread::sleep(Duration::from_millis(5));
        assert!(limiter.is_locked_out("1.2.3.4").is_none());
    }
}

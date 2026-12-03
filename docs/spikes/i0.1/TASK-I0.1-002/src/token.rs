//! Short-lived bearer tokens for the IPC handshake.
//!
//! Design under test: the daemon mints a high-entropy token at startup, publishes it only
//! through a `0600` handshake file inside a `0700` runtime directory, and requires every
//! new connection to present it before any command is accepted. Tokens expire after a
//! configurable TTL, so a leaked handshake file stops being useful without a daemon restart.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::util;

/// Result of presenting a token at the handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyOutcome {
    Valid,
    Expired,
    Unknown,
}

/// In-memory token registry. Tokens are never persisted and never logged.
pub struct TokenStore {
    ttl: Duration,
    entries: HashMap<String, Instant>,
}

impl TokenStore {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: HashMap::new(),
        }
    }

    pub fn ttl(&self) -> Duration {
        self.ttl
    }

    pub fn live_count(&self) -> usize {
        let now = Instant::now();
        self.entries.values().filter(|exp| **exp > now).count()
    }

    /// Mint a fresh token and return it with its expiry instant.
    pub fn mint(&mut self) -> (String, Instant) {
        let token = util::random_hex(32);
        let expires_at = Instant::now() + self.ttl;
        self.entries.insert(token.clone(), expires_at);
        self.evict_dead();
        (token, expires_at)
    }

    /// Verify a presented token in constant time relative to registry size.
    pub fn verify(&self, presented: &str) -> VerifyOutcome {
        let now = Instant::now();
        let mut matched = false;
        let mut expired = false;
        for (candidate, expires_at) in &self.entries {
            if util::ct_eq(candidate.as_bytes(), presented.as_bytes()) {
                matched = true;
                if *expires_at <= now {
                    expired = true;
                }
            }
        }
        if !matched {
            VerifyOutcome::Unknown
        } else if expired {
            VerifyOutcome::Expired
        } else {
            VerifyOutcome::Valid
        }
    }

    /// Drop entries that expired more than ten minutes ago to bound memory.
    fn evict_dead(&mut self) {
        let horizon = Instant::now();
        let keep_after = horizon.checked_sub(Duration::from_secs(600));
        if let Some(cutoff) = keep_after {
            self.entries.retain(|_, expires_at| *expires_at > cutoff);
        }
    }
}

/// Render a token for logs/evidence without disclosing it.
pub fn redact(token: &str) -> String {
    let prefix: String = token.chars().take(2).collect();
    format!("{}…[redacted,{}chars]", prefix, token.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_token_verifies() {
        let mut store = TokenStore::new(Duration::from_secs(120));
        let (token, _) = store.mint();
        assert_eq!(store.verify(&token), VerifyOutcome::Valid);
    }

    #[test]
    fn unknown_token_is_rejected() {
        let store = TokenStore::new(Duration::from_secs(120));
        assert_eq!(store.verify("deadbeef"), VerifyOutcome::Unknown);
    }

    #[test]
    fn zero_ttl_token_is_immediately_expired() {
        // Deterministic expired-token path: no sleep, no clock injection needed.
        let mut store = TokenStore::new(Duration::ZERO);
        let (token, _) = store.mint();
        assert_eq!(store.verify(&token), VerifyOutcome::Expired);
        assert_eq!(store.live_count(), 0);
    }

    #[test]
    fn redaction_never_contains_full_token() {
        let token = "0123456789abcdef0123456789abcdef";
        let rendered = redact(token);
        assert!(!rendered.contains(token));
        assert!(rendered.starts_with("01"));
    }
}

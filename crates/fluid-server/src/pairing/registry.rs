//! One-time pairing token and paired-device sessions (ADR-0049). Pure: callers pass the clock and
//! the random bytes source is the only side effect, so expiry and single use are unit-testable.

use aws_lc_rs::rand;

/// How long a QR code stays valid.
pub(crate) const TOKEN_TTL_SECS: u64 = 300;
/// A device session never outlives this, even while pairing stays on.
pub(crate) const SESSION_TTL_SECS: u64 = 24 * 3600;
const MAX_DEVICES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RedeemError {
    /// No offer is open, or the token does not match it.
    Invalid,
    Expired,
    TooManyDevices,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Device {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) paired_at: u64,
    secret: String,
}

#[derive(Debug)]
struct Offer {
    token: String,
    expires_at: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Registry {
    offer: Option<Offer>,
    devices: Vec<Device>,
}

/// 256 random bits, URL-safe hex. Failure of the OS RNG is surfaced, never replaced by a weak source.
pub(crate) fn random_secret() -> Result<String, aws_lc_rs::error::Unspecified> {
    let mut bytes = [0u8; 32];
    rand::fill(&mut bytes)?;
    Ok(hex(&bytes))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Compares without an early exit on the first differing byte.
pub(crate) fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = a.len() ^ b.len();
    for index in 0..a.len().max(b.len()) {
        diff |=
            usize::from(a.get(index).copied().unwrap_or(0) ^ b.get(index).copied().unwrap_or(0));
    }
    diff == 0
}

impl Registry {
    /// Opens a new offer, replacing any earlier one. Returns the token and its expiry.
    pub(crate) fn issue(
        &mut self,
        now: u64,
    ) -> Result<(String, u64), aws_lc_rs::error::Unspecified> {
        let token = random_secret()?;
        let expires_at = now + TOKEN_TTL_SECS;
        self.offer = Some(Offer {
            token: token.clone(),
            expires_at,
        });
        Ok((token, expires_at))
    }

    /// Spends the offer and returns the new device's session secret. A wrong token leaves the offer
    /// open (someone on the Wi-Fi must not be able to kill the user's QR code); a right one burns it.
    pub(crate) fn redeem(
        &mut self,
        token: &str,
        label: &str,
        now: u64,
    ) -> Result<(Device, String), RedeemError> {
        let Some(offer) = &self.offer else {
            return Err(RedeemError::Invalid);
        };
        if !constant_time_eq(&offer.token, token) {
            return Err(RedeemError::Invalid);
        }
        if now >= offer.expires_at {
            self.offer = None;
            return Err(RedeemError::Expired);
        }
        self.prune(now);
        if self.devices.len() >= MAX_DEVICES {
            return Err(RedeemError::TooManyDevices);
        }
        self.offer = None;
        let (Ok(secret), Ok(id)) = (random_secret(), random_secret()) else {
            return Err(RedeemError::Invalid);
        };
        let device = Device {
            id: id[..16].to_string(),
            label: label.to_string(),
            paired_at: now,
            secret: secret.clone(),
        };
        self.devices.push(device.clone());
        Ok((device, secret))
    }

    pub(crate) fn authenticate(&self, secret: &str, now: u64) -> bool {
        self.devices.iter().fold(false, |found, device| {
            let live = now < device.paired_at + SESSION_TTL_SECS;
            constant_time_eq(&device.secret, secret) && live || found
        })
    }

    pub(crate) fn revoke(&mut self, id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|device| device.id != id);
        self.devices.len() != before
    }

    pub(crate) fn clear(&mut self) {
        self.offer = None;
        self.devices.clear();
    }

    pub(crate) fn devices(&self, now: u64) -> Vec<Device> {
        self.devices
            .iter()
            .filter(|device| now < device.paired_at + SESSION_TTL_SECS)
            .cloned()
            .collect()
    }

    fn prune(&mut self, now: u64) {
        self.devices
            .retain(|device| now < device.paired_at + SESSION_TTL_SECS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_single_use_and_creates_a_device() {
        let mut registry = Registry::default();
        let (token, _) = registry.issue(1_000).expect("issue");
        let (device, secret) = registry.redeem(&token, "iPhone", 1_010).expect("redeem");
        assert_eq!(device.label, "iPhone");
        assert!(registry.authenticate(&secret, 1_020));
        assert_eq!(
            registry.redeem(&token, "again", 1_030).unwrap_err(),
            RedeemError::Invalid
        );
    }

    #[test]
    fn a_wrong_token_does_not_burn_the_offer() {
        let mut registry = Registry::default();
        let (token, _) = registry.issue(0).expect("issue");
        assert_eq!(
            registry.redeem("nope", "x", 1).unwrap_err(),
            RedeemError::Invalid
        );
        assert!(registry.redeem(&token, "x", 2).is_ok());
    }

    #[test]
    fn an_expired_token_is_refused_and_closed() {
        let mut registry = Registry::default();
        let (token, expires) = registry.issue(0).expect("issue");
        assert_eq!(
            registry.redeem(&token, "x", expires).unwrap_err(),
            RedeemError::Expired
        );
        assert_eq!(
            registry.redeem(&token, "x", 1).unwrap_err(),
            RedeemError::Invalid
        );
    }

    #[test]
    fn a_new_offer_replaces_the_old_one() {
        let mut registry = Registry::default();
        let (first, _) = registry.issue(0).expect("issue");
        let (second, _) = registry.issue(1).expect("issue");
        assert_ne!(first, second);
        assert_eq!(
            registry.redeem(&first, "x", 2).unwrap_err(),
            RedeemError::Invalid
        );
        assert!(registry.redeem(&second, "x", 2).is_ok());
    }

    #[test]
    fn sessions_expire_and_can_be_revoked_or_cleared() {
        let mut registry = Registry::default();
        let (token, _) = registry.issue(0).expect("issue");
        let (device, secret) = registry.redeem(&token, "x", 10).expect("redeem");
        assert!(!registry.authenticate(&secret, 10 + SESSION_TTL_SECS));
        assert!(registry.authenticate(&secret, 11));
        assert!(!registry.authenticate("wrong", 11));
        assert!(registry.revoke(&device.id));
        assert!(!registry.authenticate(&secret, 11));
        let (token, _) = registry.issue(20).expect("issue");
        let (_, secret) = registry.redeem(&token, "y", 21).expect("redeem");
        registry.clear();
        assert!(!registry.authenticate(&secret, 22));
        assert!(registry.devices(22).is_empty());
    }

    #[test]
    fn the_device_count_is_capped() {
        let mut registry = Registry::default();
        for index in 0..MAX_DEVICES as u64 {
            let (token, _) = registry.issue(index).expect("issue");
            registry.redeem(&token, "d", index).expect("redeem");
        }
        let (token, _) = registry.issue(50).expect("issue");
        assert_eq!(
            registry.redeem(&token, "extra", 50).unwrap_err(),
            RedeemError::TooManyDevices
        );
    }

    #[test]
    fn constant_time_eq_compares_content_and_length() {
        assert!(constant_time_eq("abc", "abc"));
        assert!(!constant_time_eq("abc", "abd"));
        assert!(!constant_time_eq("abc", "abcd"));
        assert!(constant_time_eq("", ""));
    }

    #[test]
    fn secrets_are_256_bits_and_distinct() {
        let (a, b) = (random_secret().expect("a"), random_secret().expect("b"));
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
    }
}

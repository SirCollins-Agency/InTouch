//! Push notification product decision and wake-hint primitives.
//!
//! InTouch is UnifiedPush-only: there is no Google Play Services / FCM
//! dependency. A push message never carries message content or sender
//! metadata; it is only an opaque wake hint telling the client to run a sync.
//! That lets any UnifiedPush distributor wake the app while preserving the
//! same end-to-end encryption and metadata guarantees as relay-only delivery.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{Error, Result};
use crate::identity::IdentityId;

pub const PUSH_HINT_VERSION: u32 = 1;
pub const PUSH_HINT_MAX_BYTES: usize = 512;

/// Product decision: do not ship FCM as a silent fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PushPolicy {
    UnifiedPushOnly,
}

impl PushPolicy {
    pub const fn current() -> Self {
        Self::UnifiedPushOnly
    }

    /// Whether an FCM sender/project may be configured in this product build.
    pub const fn allows_fcm(self) -> bool {
        match self {
            Self::UnifiedPushOnly => false,
        }
    }

    pub const fn allows_google_play_services(self) -> bool {
        false
    }
}

/// One UnifiedPush endpoint registration for this device/instance.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnifiedPushRegistration {
    /// Opaque application instance identifier chosen by the client.
    pub instance: String,
    /// Distributor endpoint URL. Must be HTTPS outside local tests.
    pub endpoint: String,
    /// Distributor package/name for diagnostics; optional.
    pub distributor: Option<String>,
    pub registered_at: DateTime<Utc>,
}

impl UnifiedPushRegistration {
    pub fn new(instance: impl Into<String>, endpoint: impl Into<String>) -> Result<Self> {
        let instance = instance.into();
        if instance.trim().is_empty() || instance.len() > 128 {
            return Err(Error::InvalidEnvelope(
                "UnifiedPush instance must contain 1–128 characters".into(),
            ));
        }
        let endpoint = endpoint.into().trim().trim_end_matches('/').to_string();
        let parsed = url::Url::parse(&endpoint)?;
        let local = parsed
            .host_str()
            .is_some_and(|host| host == "localhost" || host == "127.0.0.1");
        match parsed.scheme() {
            "https" => {}
            "http" if local => {}
            _ => {
                return Err(Error::InvalidEnvelope(
                    "UnifiedPush endpoint must use https://".into(),
                ));
            }
        }
        Ok(Self {
            instance,
            endpoint,
            distributor: None,
            registered_at: Utc::now(),
        })
    }

    pub fn with_distributor(mut self, distributor: impl Into<String>) -> Self {
        self.distributor = Some(distributor.into());
        self
    }
}

/// Content-free wake hint delivered through UnifiedPush.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PushHint {
    pub version: u32,
    pub wake_id: Uuid,
    pub recipient_id: IdentityId,
    /// Relay the client should sync against. Public metadata only.
    pub relay_url: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

impl PushHint {
    pub fn new(recipient_id: IdentityId, relay_url: &str) -> Result<Self> {
        let relay_url = crate::invite::normalise_relay_url(relay_url)?;
        let now = Utc::now();
        Ok(Self {
            version: PUSH_HINT_VERSION,
            wake_id: Uuid::new_v4(),
            recipient_id,
            relay_url,
            created_at: now,
            expires_at: now + Duration::minutes(10),
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > PUSH_HINT_MAX_BYTES {
            return Err(Error::InvalidEnvelope("push hint is too large".into()));
        }
        Ok(bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > PUSH_HINT_MAX_BYTES {
            return Err(Error::InvalidEnvelope("push hint is too large".into()));
        }
        Ok(serde_json::from_slice(bytes)?)
    }

    /// Verify that this hint is meant for our identity and is still fresh.
    /// Hints are unauthenticated wake-ups by design: callers must only treat a
    /// valid hint as a reason to sync, never as trusted message content.
    pub fn verify_for(&self, identity: &IdentityId, now: DateTime<Utc>) -> Result<()> {
        if self.version != PUSH_HINT_VERSION {
            return Err(Error::UnsupportedVersion(self.version));
        }
        if &self.recipient_id != identity {
            return Err(Error::PermissionDenied(
                "push wake hint is addressed to another identity".into(),
            ));
        }
        if now > self.expires_at {
            return Err(Error::InviteExpired);
        }
        if now + Duration::minutes(1) < self.created_at {
            return Err(Error::InvalidEnvelope(
                "push wake hint was created in the future".into(),
            ));
        }
        crate::invite::normalise_relay_url(&self.relay_url)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Identity;

    #[test]
    fn unifiedpush_only_decision_is_explicit() {
        let policy = PushPolicy::current();
        assert_eq!(policy, PushPolicy::UnifiedPushOnly);
        assert!(!policy.allows_fcm());
        assert!(!policy.allows_google_play_services());
        let registration =
            UnifiedPushRegistration::new("device-1", "https://push.example/endpoint/abc").unwrap();
        assert_eq!(registration.instance, "device-1");
        assert!(UnifiedPushRegistration::new("device-1", "http://push.example/abc").is_err());
    }

    #[test]
    fn wake_hint_has_no_content_and_checks_recipient() {
        let alice = Identity::new("alice", "Alice").unwrap();
        let bob = Identity::new("bob", "Bob").unwrap();
        let hint = PushHint::new(alice.id().clone(), "https://relay.example").unwrap();
        let bytes = hint.to_bytes().unwrap();
        let decoded = PushHint::from_bytes(&bytes).unwrap();
        decoded.verify_for(alice.id(), Utc::now()).unwrap();
        assert!(decoded.verify_for(bob.id(), Utc::now()).is_err());
        assert!(!String::from_utf8_lossy(&bytes).contains("body"));
        assert!(bytes.len() <= PUSH_HINT_MAX_BYTES);
    }
}

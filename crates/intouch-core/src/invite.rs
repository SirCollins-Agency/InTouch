use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::config::DEFAULT_RELAY_URL;
use crate::crypto::{self, encryption_public_from_b64, verifying_key_from_b64};
use crate::encoding::{b64_decode, b64_encode};
use crate::error::{Error, Result};
use crate::identity::{Identity, IdentityId, validate_handle};

pub const INVITE_VERSION: u32 = 1;
pub const INVITE_PREFIX: &str = "intouch://invite/";
pub const DEFAULT_INVITE_TTL_HOURS: i64 = 168;

/// A verified remote identity that can be messaged.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contact {
    pub id: IdentityId,
    pub handle: String,
    pub display_name: String,
    pub signing_key: String,
    pub encryption_key: String,
    pub relay_url: String,
    pub verified_at: DateTime<Utc>,
    #[serde(default)]
    pub source: String,
}

impl Contact {
    pub fn short_id(&self) -> String {
        self.id.short()
    }
}

/// The signed payload carried by an InTouch invitation link.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InvitePayload {
    pub version: u32,
    pub id: IdentityId,
    pub handle: String,
    pub display_name: String,
    pub signing_key: String,
    pub encryption_key: String,
    pub relay_url: String,
    pub issued_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub nonce: String,
}

/// A portable, signed invitation to connect with an InTouch identity.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Invite {
    pub payload: InvitePayload,
    pub signature: String,
}

impl Invite {
    pub fn create(identity: &Identity, relay_url: &str, ttl_hours: i64) -> Result<Self> {
        let relay_url = normalise_relay_url(relay_url)?;
        let now = Utc::now();
        let payload = InvitePayload {
            version: INVITE_VERSION,
            id: identity.id().clone(),
            handle: identity.handle().to_string(),
            display_name: identity.display_name().to_string(),
            signing_key: identity.public().signing_key,
            encryption_key: identity.public().encryption_key,
            relay_url,
            issued_at: now,
            expires_at: now + Duration::hours(ttl_hours.clamp(1, 24 * 30)),
            nonce: crypto::random_token(),
        };
        let signature = crypto::sign_bytes(identity.signing_key(), &payload.signing_bytes());
        Ok(Self { payload, signature })
    }

    pub fn to_uri(&self) -> Result<String> {
        let json = serde_json::to_vec(self)?;
        Ok(format!("{INVITE_PREFIX}{}", b64_encode(&json)))
    }

    pub fn from_uri(uri: &str) -> Result<Self> {
        let trimmed = uri.trim();
        let Some(rest) = trimmed.strip_prefix(INVITE_PREFIX) else {
            return Err(Error::InvalidInvite(
                "invite links must begin with intouch://invite/".into(),
            ));
        };
        let token = rest
            .split(['?', '#'])
            .next()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| Error::InvalidInvite("invite token is missing".into()))?;
        let bytes = b64_decode(token)?;
        let invite: Self = serde_json::from_slice(&bytes)?;
        invite.verify()?;
        Ok(invite)
    }

    /// Verify the signature, identifier binding, encryption key and expiry.
    pub fn verify(&self) -> Result<()> {
        if self.payload.version != INVITE_VERSION {
            return Err(Error::UnsupportedVersion(self.payload.version));
        }
        if self.payload.expires_at < Utc::now() {
            return Err(Error::InviteExpired);
        }
        if self.payload.issued_at > Utc::now() + Duration::minutes(10) {
            return Err(Error::InvalidInvite(
                "invite issue time is in the future".into(),
            ));
        }
        let canonical_handle = validate_handle(&self.payload.handle)?;
        if canonical_handle != self.payload.handle {
            return Err(Error::InvalidInvite(
                "invite handle is not in canonical form".into(),
            ));
        }
        let signing_key = verifying_key_from_b64(&self.payload.signing_key)?;
        let derived_id = crypto::identity_id_for_signing_key(&signing_key);
        if derived_id != self.payload.id.as_str() {
            return Err(Error::InvalidInvite(
                "identity identifier does not match signing key".into(),
            ));
        }
        crypto::verify_bytes(&signing_key, &self.payload.signing_bytes(), &self.signature)?;
        encryption_public_from_b64(&self.payload.encryption_key)?;
        normalise_relay_url(&self.payload.relay_url)?;
        Ok(())
    }

    pub fn contact(&self) -> Result<Contact> {
        self.verify()?;
        Ok(Contact {
            id: self.payload.id.clone(),
            handle: self.payload.handle.clone(),
            display_name: self.payload.display_name.clone(),
            signing_key: self.payload.signing_key.clone(),
            encryption_key: self.payload.encryption_key.clone(),
            relay_url: self.payload.relay_url.clone(),
            verified_at: Utc::now(),
            source: "invite".into(),
        })
    }
}

impl InvitePayload {
    fn signing_bytes(&self) -> Vec<u8> {
        let mut bytes = b"intouch.invite.v1\n".to_vec();
        bytes.extend(serde_json::to_vec(self).expect("invite payload is serialisable"));
        bytes
    }
}

pub fn normalise_relay_url(value: &str) -> Result<String> {
    let value = if value.trim().is_empty() {
        DEFAULT_RELAY_URL
    } else {
        value.trim()
    };
    let mut url = Url::parse(value)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(Error::InvalidInvite(
            "relay URLs must use http or https".into(),
        ));
    }
    if url.host_str().is_none() {
        return Err(Error::InvalidInvite("relay URL must include a host".into()));
    }
    url.set_fragment(None);
    url.set_query(None);
    let path = url.path().trim_end_matches('/').to_string();
    url.set_path(&path);
    Ok(url.to_string().trim_end_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_round_trip() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let invite = Invite::create(&identity, "https://relay.example", 24).unwrap();
        let uri = invite.to_uri().unwrap();
        let parsed = Invite::from_uri(&uri).unwrap();
        let contact = parsed.contact().unwrap();
        assert_eq!(contact.id, *identity.id());
        assert_eq!(contact.handle, "@alice");
        assert_eq!(contact.relay_url, "https://relay.example");
    }

    #[test]
    fn tampered_invite_is_rejected() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let mut invite = Invite::create(&identity, "https://relay.example", 24).unwrap();
        invite.payload.display_name = "Mallory".into();
        assert!(invite.verify().is_err());
    }

    #[test]
    fn non_canonical_handle_is_rejected() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let mut invite = Invite::create(&identity, "https://relay.example", 24).unwrap();
        invite.payload.handle = "@Alice".into();
        assert!(invite.verify().is_err());
    }
}

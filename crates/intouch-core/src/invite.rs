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
pub const COMPACT_INVITE_PREFIX: &str = "intouch://i/";
pub const DEFAULT_INVITE_TTL_HOURS: i64 = 168;
const COMPACT_MAGIC: &[u8; 4] = b"ITI2";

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
    /// True when the signature covers the compact binary encoding. Skipped in
    /// JSON so the v1 wire format remains unchanged.
    #[serde(skip, default)]
    pub compact: bool,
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
        Ok(Self {
            payload,
            signature,
            compact: false,
        })
    }

    /// Create an invitation using the compact binary encoding.
    pub fn create_compact(identity: &Identity, relay_url: &str, ttl_hours: i64) -> Result<Self> {
        let mut invite = Self::create(identity, relay_url, ttl_hours)?;
        invite.compact = true;
        // Re-sign over the v2 byte layout.
        invite.signature =
            crypto::sign_bytes(identity.signing_key(), &invite.compact_signing_bytes()?);
        Ok(invite)
    }

    pub fn to_uri(&self) -> Result<String> {
        if self.compact {
            self.to_compact_uri()
        } else {
            let json = serde_json::to_vec(self)?;
            Ok(format!("{INVITE_PREFIX}{}", b64_encode(&json)))
        }
    }

    /// The long, self-contained JSON form. Useful for diagnostics and for
    /// relays that prefer to store the canonical v1 encoding.
    pub fn to_embedded_uri(&self) -> Result<String> {
        let payload = &self.payload;
        let json = serde_json::to_vec(&serde_json::json!({
            "payload": payload,
            "signature": self.signature,
        }))?;
        Ok(format!("{INVITE_PREFIX}{}", b64_encode(&json)))
    }

    fn to_compact_uri(&self) -> Result<String> {
        let mut bytes = COMPACT_MAGIC.to_vec();
        let signing = b64_decode(&self.payload.signing_key)?;
        let encryption = b64_decode(&self.payload.encryption_key)?;
        bytes.extend(fixed::<32>(&signing, "signing key")?);
        bytes.extend(fixed::<32>(&encryption, "encryption key")?);
        bytes.extend(self.payload.expires_at.timestamp().to_be_bytes());
        push_field(&mut bytes, self.payload.handle.as_bytes())?;
        push_field(&mut bytes, self.payload.display_name.as_bytes())?;
        push_field(&mut bytes, self.payload.relay_url.as_bytes())?;
        let signature = b64_decode(&self.signature)?;
        bytes.extend(fixed::<64>(&signature, "signature")?);
        Ok(format!("{COMPACT_INVITE_PREFIX}{}", b64_encode(&bytes)))
    }

    fn compact_signing_bytes(&self) -> Result<Vec<u8>> {
        let token = self.to_compact_uri()?;
        let raw = token
            .strip_prefix(COMPACT_INVITE_PREFIX)
            .ok_or_else(|| Error::InvalidInvite("invalid compact invite".into()))?;
        let bytes = b64_decode(raw)?;
        let signed_len = bytes
            .len()
            .checked_sub(64)
            .ok_or_else(|| Error::InvalidInvite("compact invite is truncated".into()))?;
        Ok(compact_signing_bytes(&bytes[..signed_len]))
    }

    pub fn from_uri(uri: &str) -> Result<Self> {
        let trimmed = uri.trim();
        if let Some(rest) = trimmed.strip_prefix(COMPACT_INVITE_PREFIX) {
            return Self::from_compact_token(rest);
        }
        let Some(rest) = trimmed.strip_prefix(INVITE_PREFIX) else {
            return Err(Error::InvalidInvite(
                "invite links must begin with intouch://invite/ or intouch://i/".into(),
            ));
        };
        let token = rest
            .split(['?', '#'])
            .next()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| Error::InvalidInvite("invite token is missing".into()))?;
        let bytes = b64_decode(token)?;
        let mut invite: Self = serde_json::from_slice(&bytes)?;
        invite.compact = false;
        invite.verify()?;
        Ok(invite)
    }

    fn from_compact_token(token: &str) -> Result<Self> {
        let token = token
            .split(['?', '#'])
            .next()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| Error::InvalidInvite("invite token is missing".into()))?;
        let bytes = b64_decode(token)?;
        if bytes.len() < 4 + 64 + 8 + 64 || &bytes[..4] != COMPACT_MAGIC {
            return Err(Error::InvalidInvite("unknown compact invite format".into()));
        }
        let mut cursor = 4;
        let signing_key = b64_encode(&take_array::<32>(&bytes, &mut cursor)?);
        let encryption_key = b64_encode(&take_array::<32>(&bytes, &mut cursor)?);
        let expires_at =
            DateTime::from_timestamp(i64::from_be_bytes(take_array::<8>(&bytes, &mut cursor)?), 0)
                .ok_or_else(|| Error::InvalidInvite("invalid expiry".into()))?;
        let handle = String::from_utf8(take_field(&bytes, &mut cursor)?)?;
        let display_name = String::from_utf8(take_field(&bytes, &mut cursor)?)?;
        let relay_url = String::from_utf8(take_field(&bytes, &mut cursor)?)?;
        let signature_bytes: [u8; 64] = take_array::<64>(&bytes, &mut cursor)?;
        if cursor != bytes.len() {
            return Err(Error::InvalidInvite(
                "trailing bytes in compact invite".into(),
            ));
        }
        let signature = b64_encode(&signature_bytes);
        let signed_len = bytes.len() - 64;
        let verification_key = verifying_key_from_b64(&signing_key)?;
        crypto::verify_bytes(
            &verification_key,
            &compact_signing_bytes(&bytes[..signed_len]),
            &signature,
        )?;
        let id = crypto::identity_id_for_signing_key(&verification_key);
        let payload = InvitePayload {
            version: INVITE_VERSION,
            id: IdentityId::parse(id)?,
            handle,
            display_name,
            signing_key,
            encryption_key,
            relay_url,
            issued_at: Utc::now(),
            expires_at,
            nonce: String::new(),
        };
        let invite = Self {
            payload,
            signature,
            compact: true,
        };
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
        if self.compact {
            let token = self.to_compact_uri()?;
            let raw = token
                .strip_prefix(COMPACT_INVITE_PREFIX)
                .ok_or_else(|| Error::InvalidInvite("invalid compact invite".into()))?;
            let bytes = b64_decode(raw)?;
            let signed_len = bytes
                .len()
                .checked_sub(64)
                .ok_or_else(|| Error::InvalidInvite("compact invite is truncated".into()))?;
            crypto::verify_bytes(
                &signing_key,
                &compact_signing_bytes(&bytes[..signed_len]),
                &self.signature,
            )?;
        } else {
            crypto::verify_bytes(&signing_key, &self.payload.signing_bytes(), &self.signature)?;
        }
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

fn compact_signing_bytes(payload: &[u8]) -> Vec<u8> {
    let mut bytes = b"intouch.invite.v2\n".to_vec();
    bytes.extend(payload);
    bytes
}

fn push_field(target: &mut Vec<u8>, value: &[u8]) -> Result<()> {
    if value.len() > u8::MAX as usize {
        return Err(Error::InvalidInvite("invite field is too long".into()));
    }
    target.push(value.len() as u8);
    target.extend_from_slice(value);
    Ok(())
}

fn fixed<const N: usize>(value: &[u8], label: &str) -> Result<[u8; N]> {
    value
        .try_into()
        .map_err(|_| Error::InvalidInvite(format!("compact invite {label} must be {N} bytes")))
}

fn take_array<const N: usize>(bytes: &[u8], cursor: &mut usize) -> Result<[u8; N]> {
    let end = cursor
        .checked_add(N)
        .ok_or_else(|| Error::InvalidInvite("compact invite overflow".into()))?;
    let slice = bytes
        .get(*cursor..end)
        .ok_or_else(|| Error::InvalidInvite("compact invite is truncated".into()))?;
    *cursor = end;
    fixed(slice, "field")
}

fn take_field(bytes: &[u8], cursor: &mut usize) -> Result<Vec<u8>> {
    let length = *bytes
        .get(*cursor)
        .ok_or_else(|| Error::InvalidInvite("compact invite is truncated".into()))?
        as usize;
    *cursor += 1;
    let end = cursor
        .checked_add(length)
        .ok_or_else(|| Error::InvalidInvite("compact invite overflow".into()))?;
    let slice = bytes
        .get(*cursor..end)
        .ok_or_else(|| Error::InvalidInvite("compact invite is truncated".into()))?;
    *cursor = end;
    Ok(slice.to_vec())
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

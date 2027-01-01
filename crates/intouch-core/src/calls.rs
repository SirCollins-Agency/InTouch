//! Signed call invitations and LiveKit stage lifecycle.
//!
//! LiveKit access tokens are minted server-side (they need the deployment's API
//! secret), so clients exchange a signed InTouch call invite carrying the room
//! URL and an end-to-end frame key, then ask a token provider for a short-lived
//! join token. This module owns the invite wire format and state machine; the
//! engine supplies the LiveKit transport bridge.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::canonical::signing_bytes;
use crate::crypto;
use crate::encoding::{b64_decode, b64_encode};
use crate::error::{Error, Result};
use crate::identity::{Identity, IdentityId};

pub const CALL_INVITE_VERSION: u32 = 1;
pub const CALL_INVITE_PREFIX: &str = "intouch://call/";
const CALL_DOMAIN: &str = "intouch.call.invite.v1";

/// A signed invitation to join a LiveKit room for a direct or Space call.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CallInvite {
    pub version: u32,
    pub id: Uuid,
    pub caller_id: IdentityId,
    pub caller_handle: String,
    pub caller_signing_key: String,
    /// Optional binding to a Space/channel stage.
    pub space_id: Option<String>,
    pub channel_id: Option<String>,
    /// Opaque LiveKit room name.
    pub room: String,
    /// `wss://` LiveKit server URL.
    pub livekit_url: String,
    /// Optional base64url 32-byte key for LiveKit E2EE frame encryption.
    pub e2ee_key: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub signature: String,
}

impl CallInvite {
    pub fn create(
        caller: &Identity,
        room: &str,
        livekit_url: &str,
        space_id: Option<String>,
        channel_id: Option<String>,
        ttl_minutes: i64,
    ) -> Result<Self> {
        let room = room.trim();
        if room.is_empty() || room.len() > 128 {
            return Err(Error::InvalidEnvelope(
                "call room must contain 1–128 characters".into(),
            ));
        }
        validate_livekit_url(livekit_url)?;
        let e2ee_key = b64_encode(&crypto::random_bytes::<32>());
        let now = Utc::now();
        let mut invite = Self {
            version: CALL_INVITE_VERSION,
            id: Uuid::new_v4(),
            caller_id: caller.id().clone(),
            caller_handle: caller.handle().to_string(),
            caller_signing_key: caller.public().signing_key,
            space_id,
            channel_id,
            room: room.to_string(),
            livekit_url: livekit_url.trim().trim_end_matches('/').to_string(),
            e2ee_key: Some(e2ee_key),
            created_at: now,
            expires_at: now + Duration::minutes(ttl_minutes.clamp(1, 240)),
            signature: String::new(),
        };
        invite.signature = crypto::sign_bytes(caller.signing_key(), &invite.signing_bytes());
        Ok(invite)
    }

    pub fn signing_bytes(&self) -> Vec<u8> {
        signing_bytes(
            CALL_DOMAIN,
            &serde_json::json!({
                "version": self.version,
                "id": self.id,
                "caller_id": self.caller_id,
                "caller_handle": self.caller_handle,
                "caller_signing_key": self.caller_signing_key,
                "space_id": self.space_id,
                "channel_id": self.channel_id,
                "room": self.room,
                "livekit_url": self.livekit_url,
                "e2ee_key": self.e2ee_key,
                "created_at": self.created_at,
                "expires_at": self.expires_at,
            }),
        )
    }

    pub fn verify(&self) -> Result<()> {
        self.verify_at(Utc::now())
    }

    pub fn verify_at(&self, now: DateTime<Utc>) -> Result<()> {
        if self.version != CALL_INVITE_VERSION {
            return Err(Error::UnsupportedVersion(self.version));
        }
        if now > self.expires_at {
            return Err(Error::InviteExpired);
        }
        let key = crypto::verifying_key_from_b64(&self.caller_signing_key)?;
        if crypto::identity_id_for_signing_key(&key) != self.caller_id.as_str() {
            return Err(Error::InvalidIdentity(
                "call invite identity does not match signing key".into(),
            ));
        }
        crypto::verify_bytes(&key, &self.signing_bytes(), &self.signature)?;
        validate_livekit_url(&self.livekit_url)?;
        if let Some(key) = &self.e2ee_key {
            let bytes = b64_decode(key)?;
            if bytes.len() != 32 {
                return Err(Error::Crypto("call e2ee key must be 32 bytes".into()));
            }
        }
        Ok(())
    }

    pub fn to_uri(&self) -> Result<String> {
        Ok(format!(
            "{CALL_INVITE_PREFIX}{}",
            b64_encode(&serde_json::to_vec(self)?)
        ))
    }

    pub fn parse_uri(value: &str) -> Result<Self> {
        let trimmed = value.trim();
        let encoded = trimmed.strip_prefix(CALL_INVITE_PREFIX).ok_or_else(|| {
            Error::InvalidInvite("call links must start with intouch://call/".into())
        })?;
        let invite: Self = serde_json::from_slice(&b64_decode(encoded)?)?;
        invite.verify()?;
        Ok(invite)
    }
}

fn validate_livekit_url(value: &str) -> Result<()> {
    let parsed = url::Url::parse(value.trim())?;
    match parsed.scheme() {
        "wss" | "https" => Ok(()),
        _ => Err(Error::InvalidEnvelope(
            "LiveKit URL must use wss:// or https://".into(),
        )),
    }
}

/// Stage lifecycle for one call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallState {
    Ringing,
    Joining,
    Active,
    Ended,
}

/// Client-side call state machine. Actual media stays in the LiveKit bridge.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CallSession {
    pub invite: CallInvite,
    pub state: CallState,
    pub local_id: IdentityId,
    pub joined_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
}

impl CallSession {
    pub fn incoming(invite: CallInvite, local_id: IdentityId) -> Result<Self> {
        invite.verify()?;
        Ok(Self {
            invite,
            state: CallState::Ringing,
            local_id,
            joined_at: None,
            ended_at: None,
        })
    }

    pub fn outgoing(invite: CallInvite, local_id: IdentityId) -> Result<Self> {
        invite.verify()?;
        Ok(Self {
            invite,
            state: CallState::Ringing,
            local_id,
            joined_at: None,
            ended_at: None,
        })
    }

    pub fn begin_join(&mut self) -> Result<()> {
        if self.state != CallState::Ringing {
            return Err(Error::Conflict("call is not ringing".into()));
        }
        self.state = CallState::Joining;
        Ok(())
    }

    pub fn mark_active(&mut self) -> Result<()> {
        if self.state != CallState::Joining {
            return Err(Error::Conflict(
                "call must be joining before it is active".into(),
            ));
        }
        self.state = CallState::Active;
        self.joined_at = Some(Utc::now());
        Ok(())
    }

    pub fn end(&mut self) {
        if self.state != CallState::Ended {
            self.state = CallState::Ended;
            self.ended_at = Some(Utc::now());
        }
    }

    pub fn is_terminal(&self) -> bool {
        self.state == CallState::Ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_invite_verifies_and_session_lifecycle_enforced() {
        let caller = Identity::new("caller", "Caller").unwrap();
        let invite =
            CallInvite::create(&caller, "room-42", "wss://livekit.example", None, None, 10)
                .unwrap();
        let parsed = CallInvite::parse_uri(&invite.to_uri().unwrap()).unwrap();
        assert_eq!(parsed.id, invite.id);
        let mut session = CallSession::incoming(parsed, caller.id().clone()).unwrap();
        assert!(!session.is_terminal());
        assert!(session.mark_active().is_err());
        session.begin_join().unwrap();
        session.mark_active().unwrap();
        session.end();
        assert!(session.is_terminal());
        assert!(session.begin_join().is_err());
    }

    #[test]
    fn call_invite_rejects_insecure_url_and_tampering() {
        let caller = Identity::new("caller", "Caller").unwrap();
        assert!(CallInvite::create(&caller, "r", "http://livekit.example", None, None, 5).is_err());
        let invite =
            CallInvite::create(&caller, "r", "https://livekit.example", None, None, 5).unwrap();
        let mut tampered = invite.clone();
        tampered.room = "other".into();
        assert!(tampered.verify().is_err());
    }
}

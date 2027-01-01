//! Signed, ordered operations that are the durable source of truth for local
//! projections.
//!
//! Every mutation that changes a projected table is represented by a
//! [`SignedOp`]. Operations are signed by the author identity with Ed25519 over
//! canonical JSON, chained to the previous operation hash, and stored in the
//! encrypted vault. `messages`, `reactions` and the FTS index are projections
//! that can be rebuilt deterministically from this log.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use uuid::Uuid;

use crate::canonical::signing_bytes;
use crate::crypto::{self, verifying_key_from_b64};
use crate::error::{Error, Result};
use crate::identity::Identity;
use crate::store::{MessageDirection, StoredMessage};

pub const OP_VERSION: u32 = 1;
const OP_DOMAIN: &str = "intouch.op.v1";

/// A message row as carried by a `message_create` operation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MessageOp {
    pub id: Uuid,
    pub peer_id: crate::IdentityId,
    pub peer_handle: String,
    pub direction: MessageDirection,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_of: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forwarded_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope_json: Option<String>,
}

impl MessageOp {
    pub fn from_stored(message: &StoredMessage) -> Self {
        Self {
            id: message.id,
            peer_id: message.peer_id.clone(),
            peer_handle: message.peer_handle.clone(),
            direction: message.direction,
            body: message.body.clone(),
            created_at: message.created_at,
            status: message.status.clone(),
            reply_to: message.reply_to,
            edit_of: message.edit_of,
            forwarded_from: message.forwarded_from.clone(),
            edited_at: message.edited_at,
            envelope_json: message.envelope_json.clone(),
        }
    }

    pub fn into_stored(self) -> StoredMessage {
        StoredMessage {
            id: self.id,
            peer_id: self.peer_id,
            peer_handle: self.peer_handle,
            direction: self.direction,
            body: self.body,
            created_at: self.created_at,
            status: self.status,
            reply_to: self.reply_to,
            edit_of: self.edit_of,
            forwarded_from: self.forwarded_from,
            edited_at: self.edited_at,
            envelope_json: self.envelope_json,
        }
    }
}

/// Typed operation payloads understood by the projection reducer.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OpPayload {
    MessageCreate {
        message: MessageOp,
    },
    MessageEdit {
        target_id: Uuid,
        body: String,
        edited_at: DateTime<Utc>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        envelope_json: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    MessageDelete {
        target_id: Uuid,
    },
    MessageStatus {
        target_id: Uuid,
        status: String,
    },
    ReactionSet {
        message_id: Uuid,
        actor_id: crate::IdentityId,
        emoji: String,
    },
    ReactionClear {
        message_id: Uuid,
        actor_id: crate::IdentityId,
    },
}

impl OpPayload {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::MessageCreate { .. } => "message.create",
            Self::MessageEdit { .. } => "message.edit",
            Self::MessageDelete { .. } => "message.delete",
            Self::MessageStatus { .. } => "message.status",
            Self::ReactionSet { .. } => "reaction.set",
            Self::ReactionClear { .. } => "reaction.clear",
        }
    }
}

/// A signed, hash-chained operation stored in the vault.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SignedOp {
    pub version: u32,
    pub id: Uuid,
    pub author_id: crate::IdentityId,
    pub author_signing_key: String,
    pub sequence: i64,
    pub prev_hash: String,
    pub payload: OpPayload,
    pub created_at: DateTime<Utc>,
    pub signature: String,
}

impl SignedOp {
    /// Build and sign a new operation.
    pub fn new(
        identity: &Identity,
        sequence: i64,
        prev_hash: String,
        payload: OpPayload,
    ) -> Result<Self> {
        let mut op = Self {
            version: OP_VERSION,
            id: Uuid::new_v4(),
            author_id: identity.id().clone(),
            author_signing_key: identity.public().signing_key,
            sequence,
            prev_hash,
            payload,
            created_at: Utc::now(),
            signature: String::new(),
        };
        op.signature = crypto::sign_bytes(identity.signing_key(), &op.signing_bytes());
        Ok(op)
    }

    /// Canonical bytes covered by the author's signature.
    pub fn signing_bytes(&self) -> Vec<u8> {
        let document = serde_json::json!({
            "version": self.version,
            "id": self.id,
            "author_id": self.author_id,
            "author_signing_key": self.author_signing_key,
            "sequence": self.sequence,
            "prev_hash": self.prev_hash,
            "payload": self.payload,
            "created_at": self.created_at,
        });
        signing_bytes(OP_DOMAIN, &document)
    }

    /// Hash of the complete signed operation, used as the next `prev_hash`.
    pub fn hash(&self) -> String {
        let bytes = serde_json::to_vec(self).expect("signed op is serialisable");
        blake3::hash(&bytes).to_hex().to_string()
    }

    /// Verify the operation's own signature, author binding and basic shape.
    pub fn verify(&self) -> Result<()> {
        if self.version != OP_VERSION {
            return Err(Error::UnsupportedVersion(self.version));
        }
        if self.sequence <= 0 {
            return Err(Error::Vault("operation sequence must be positive".into()));
        }
        let key = verifying_key_from_b64(&self.author_signing_key)?;
        if crypto::identity_id_for_signing_key(&key) != self.author_id.as_str() {
            return Err(Error::InvalidIdentity(
                "operation author does not match signing key".into(),
            ));
        }
        crypto::verify_bytes(&key, &self.signing_bytes(), &self.signature)
    }

    /// Verify that this operation directly follows `previous`, forming a
    /// tamper-evident chain.
    pub fn verify_after(&self, previous: Option<&SignedOp>) -> Result<()> {
        self.verify()?;
        match previous {
            Some(previous) => {
                if self.sequence != previous.sequence + 1 {
                    return Err(Error::Vault(format!(
                        "operation sequence gap: expected {}, found {}",
                        previous.sequence + 1,
                        self.sequence
                    )));
                }
                if self.prev_hash != previous.hash() {
                    return Err(Error::Vault(
                        "operation chain hash does not match its predecessor".into(),
                    ));
                }
            }
            None => {
                if self.sequence != 1 {
                    return Err(Error::Vault(format!(
                        "first operation must have sequence 1, found {}",
                        self.sequence
                    )));
                }
                if !self.prev_hash.is_empty() {
                    return Err(Error::Vault(
                        "first operation must have an empty previous hash".into(),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// A projected reaction on a message.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reaction {
    pub message_id: Uuid,
    pub actor_id: crate::IdentityId,
    pub emoji: String,
    pub created_at: DateTime<Utc>,
}

/// A simple SHA-256 helper used by callers that want a stable operation digest
/// without depending on blake3 directly.
pub fn digest_hex(bytes: &[u8]) -> String {
    hex::encode(sha2::Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operations_verify_and_chain() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let op = SignedOp::new(
            &identity,
            1,
            String::new(),
            OpPayload::MessageStatus {
                target_id: Uuid::new_v4(),
                status: "sent".into(),
            },
        )
        .unwrap();
        op.verify().unwrap();
        op.verify_after(None).unwrap();

        let next = SignedOp::new(
            &identity,
            2,
            op.hash(),
            OpPayload::MessageDelete {
                target_id: Uuid::new_v4(),
            },
        )
        .unwrap();
        next.verify_after(Some(&op)).unwrap();

        let mut tampered = next.clone();
        tampered.payload = OpPayload::MessageDelete {
            target_id: Uuid::new_v4(),
        };
        assert!(tampered.verify().is_err());
    }
}

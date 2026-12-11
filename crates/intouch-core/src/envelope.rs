use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use x25519_dalek::{EphemeralSecret, PublicKey};

use crate::PROTOCOL_VERSION;
use crate::crypto::{
    self, aead_decrypt, aead_encrypt, derive_aead_key, encryption_public_from_b64,
    verifying_key_from_b64,
};
use crate::encoding::{b64_decode, b64_encode};
use crate::error::{Error, Result};
use crate::identity::{Identity, IdentityId};
use crate::invite::Contact;

pub const ENVELOPE_VERSION: u32 = 1;
pub const MAX_MESSAGE_BYTES: usize = 32 * 1024;
const AEAD_INFO: &[u8] = b"intouch.envelope.aead.v1";

/// Public metadata and cryptographic routing information for a message.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EnvelopeHeader {
    pub version: u32,
    pub id: Uuid,
    pub sender_id: IdentityId,
    pub sender_handle: String,
    pub sender_signing_key: String,
    pub sender_encryption_key: String,
    pub recipient_id: IdentityId,
    pub created_at: DateTime<Utc>,
    pub content_type: String,
    pub ephemeral_key: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignedEnvelope {
    pub header: EnvelopeHeader,
    pub nonce: String,
    pub ciphertext: String,
}

/// A signed, end-to-end encrypted one-to-one message envelope.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope {
    #[serde(flatten)]
    pub signed: SignedEnvelope,
    pub signature: String,
}

impl Envelope {
    /// Encrypt and sign a text message for a verified contact.
    pub fn seal(sender: &Identity, recipient: &Contact, plaintext: &str) -> Result<Self> {
        Self::seal_with_type(sender, recipient, plaintext, "text/plain; charset=utf-8")
    }

    /// Encrypt and sign a message with an explicit content type.
    pub fn seal_with_type(
        sender: &Identity,
        recipient: &Contact,
        plaintext: &str,
        content_type: &str,
    ) -> Result<Self> {
        if plaintext.is_empty() {
            return Err(Error::InvalidEnvelope("message cannot be empty".into()));
        }
        if plaintext.len() > MAX_MESSAGE_BYTES {
            return Err(Error::InvalidEnvelope(format!(
                "message exceeds the {} byte limit",
                MAX_MESSAGE_BYTES
            )));
        }

        let recipient_signing = verifying_key_from_b64(&recipient.signing_key)?;
        let derived_recipient = crypto::identity_id_for_signing_key(&recipient_signing);
        if derived_recipient != recipient.id.as_str() {
            return Err(Error::InvalidEnvelope(
                "recipient identifier does not match signing key".into(),
            ));
        }
        let recipient_encryption = encryption_public_from_b64(&recipient.encryption_key)?;

        let ephemeral_secret = EphemeralSecret::random_from_rng(rand::rngs::OsRng);
        let ephemeral_public = PublicKey::from(&ephemeral_secret);
        let shared = ephemeral_secret.diffie_hellman(&recipient_encryption);
        if !shared.was_contributory() {
            return Err(Error::Crypto(
                "X25519 produced a low-order shared secret".into(),
            ));
        }

        let id = Uuid::new_v4();
        let created_at = Utc::now();
        let header = EnvelopeHeader {
            version: ENVELOPE_VERSION,
            id,
            sender_id: sender.id().clone(),
            sender_handle: sender.handle().to_string(),
            sender_signing_key: sender.public().signing_key,
            sender_encryption_key: sender.public().encryption_key,
            recipient_id: recipient.id.clone(),
            created_at,
            content_type: content_type.to_string(),
            ephemeral_key: b64_encode(ephemeral_public.as_bytes()),
        };

        let key = message_key(
            shared.as_bytes(),
            &header,
            sender.signing_key().verifying_key().as_bytes(),
            recipient_encryption.as_bytes(),
        )?;
        let nonce = crypto::random_aead_nonce();
        let ciphertext = aead_encrypt(&key, &nonce, plaintext.as_bytes(), &header.aad_bytes()?)?;

        let signed = SignedEnvelope {
            header,
            nonce: b64_encode(&nonce),
            ciphertext: b64_encode(&ciphertext),
        };
        let signature = crypto::sign_bytes(sender.signing_key(), &signed.signing_bytes());
        Ok(Self { signed, signature })
    }

    /// Verify the sender binding and signature before processing the envelope.
    pub fn verify(&self) -> Result<()> {
        if self.signed.header.version != ENVELOPE_VERSION {
            return Err(Error::UnsupportedVersion(self.signed.header.version));
        }
        if self.signed.header.created_at > Utc::now() + Duration::minutes(10) {
            return Err(Error::InvalidEnvelope(
                "message timestamp is in the future".into(),
            ));
        }
        let sender_key = verifying_key_from_b64(&self.signed.header.sender_signing_key)?;
        let derived_id = crypto::identity_id_for_signing_key(&sender_key);
        if derived_id != self.signed.header.sender_id.as_str() {
            return Err(Error::InvalidEnvelope(
                "sender identifier does not match signing key".into(),
            ));
        }
        encryption_public_from_b64(&self.signed.header.sender_encryption_key)?;
        crypto::verify_bytes(&sender_key, &self.signed.signing_bytes(), &self.signature)?;
        let nonce = b64_decode(&self.signed.nonce)?;
        if nonce.len() != crypto::AEAD_NONCE_LEN {
            return Err(Error::InvalidEnvelope("invalid nonce length".into()));
        }
        b64_decode(&self.signed.ciphertext)?;
        Ok(())
    }

    /// Verify and decrypt an envelope with the local identity.
    pub fn open(&self, recipient: &Identity) -> Result<String> {
        self.verify()?;
        if self.signed.header.recipient_id != *recipient.id() {
            return Err(Error::InvalidEnvelope(
                "message is addressed to a different identity".into(),
            ));
        }
        let ephemeral_public = encryption_public_from_b64(&self.signed.header.ephemeral_key)?;
        let shared = recipient.encryption_key().diffie_hellman(&ephemeral_public);
        if !shared.was_contributory() {
            return Err(Error::Crypto(
                "X25519 produced a low-order shared secret".into(),
            ));
        }
        let sender_signing = verifying_key_from_b64(&self.signed.header.sender_signing_key)?;
        let recipient_encryption = encryption_public_from_b64(&recipient.public().encryption_key)?;
        let key = message_key(
            shared.as_bytes(),
            &self.signed.header,
            sender_signing.as_bytes(),
            recipient_encryption.as_bytes(),
        )?;
        let nonce = b64_decode(&self.signed.nonce)?;
        let ciphertext = b64_decode(&self.signed.ciphertext)?;
        let plaintext = aead_decrypt(&key, &nonce, &ciphertext, &self.signed.header.aad_bytes()?)?;
        String::from_utf8(plaintext).map_err(Error::from)
    }

    pub fn id(&self) -> Uuid {
        self.signed.header.id
    }

    pub fn sender_id(&self) -> &IdentityId {
        &self.signed.header.sender_id
    }

    pub fn recipient_id(&self) -> &IdentityId {
        &self.signed.header.recipient_id
    }

    pub fn sender_handle(&self) -> &str {
        &self.signed.header.sender_handle
    }

    pub fn content_type(&self) -> &str {
        &self.signed.header.content_type
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.signed.header.created_at
    }

    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(value: &str) -> Result<Self> {
        let envelope: Self = serde_json::from_str(value)?;
        envelope.verify()?;
        Ok(envelope)
    }
}

impl EnvelopeHeader {
    fn aad_bytes(&self) -> Result<Vec<u8>> {
        let mut bytes = b"intouch.envelope.header.v1\n".to_vec();
        bytes.extend(serde_json::to_vec(self)?);
        Ok(bytes)
    }
}

impl SignedEnvelope {
    fn signing_bytes(&self) -> Vec<u8> {
        let mut bytes = b"intouch.envelope.v1\n".to_vec();
        bytes.extend(serde_json::to_vec(self).expect("envelope is serialisable"));
        bytes
    }
}

fn message_key(
    shared: &[u8; 32],
    header: &EnvelopeHeader,
    sender_signing: &[u8; 32],
    recipient_encryption: &[u8; 32],
) -> Result<[u8; 32]> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"intouch.envelope.key.v1");
    hasher.update(header.id.as_bytes());
    hasher.update(header.ephemeral_key.as_bytes());
    hasher.update(sender_signing);
    hasher.update(recipient_encryption);
    let salt = hasher.finalize();
    derive_aead_key(shared, salt.as_bytes(), AEAD_INFO)
}

/// Current envelope protocol version, exposed for diagnostics.
pub const fn protocol_version() -> u32 {
    PROTOCOL_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invite::Invite;

    fn pair() -> (Identity, Identity, Contact) {
        let alice = Identity::new("alice", "Alice").unwrap();
        let bob = Identity::new("bob", "Bob").unwrap();
        let invite = Invite::create(&bob, "http://127.0.0.1:8788", 24).unwrap();
        (alice, bob, invite.contact().unwrap())
    }

    #[test]
    fn encrypted_envelope_round_trip() {
        let (alice, bob, bob_contact) = pair();
        let envelope = Envelope::seal(&alice, &bob_contact, "Hello, Bob").unwrap();
        assert!(envelope.verify().is_ok());
        assert_eq!(envelope.sender_id(), alice.id());
        assert_eq!(envelope.recipient_id(), bob.id());
        assert_eq!(envelope.open(&bob).unwrap(), "Hello, Bob");
    }

    #[test]
    fn tampering_is_detected() {
        let (alice, _bob, bob_contact) = pair();
        let mut envelope = Envelope::seal(&alice, &bob_contact, "Hello").unwrap();
        envelope.signed.ciphertext = b64_encode(b"tampered");
        assert!(envelope.verify().is_err());
    }

    #[test]
    fn wrong_recipient_cannot_open() {
        let (alice, _bob, bob_contact) = pair();
        let mallory = Identity::new("mallory", "Mallory").unwrap();
        let envelope = Envelope::seal(&alice, &bob_contact, "Hello").unwrap();
        assert!(envelope.open(&mallory).is_err());
    }
}

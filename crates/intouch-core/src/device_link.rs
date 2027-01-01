//! Signed device-linking handshake and encrypted multi-device sync bundles.
//!
//! A primary device scans/produces a short-lived signed link containing an
//! ephemeral X25519 public key. A new device replies with a sealed join request
//! carrying its identity keys; the primary verifies it and sends the vault key
//! plus a page of signed operations sealed under the ephemeral shared secret.
//! The long-term identity key signs the offer and the sync bundle, so neither
//! side has to trust an unsigned relay record.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::canonical::signing_bytes;
use crate::crypto::{self, aead_decrypt, aead_encrypt};
use crate::encoding::{b64_decode, b64_encode};
use crate::error::{Error, Result};
use crate::identity::{Identity, IdentityId};
use crate::ops::SignedOp;

pub const DEVICE_LINK_VERSION: u32 = 1;
pub const DEVICE_LINK_PREFIX: &str = "intouch://device/";
const OFFER_DOMAIN: &str = "intouch.device_link.offer.v1";
const JOIN_DOMAIN: &str = "intouch.device_link.join.v1";
const BUNDLE_DOMAIN: &str = "intouch.device_link.bundle.v1";
const JOIN_INFO: &[u8] = b"intouch.device-link.join.v1";
const BUNDLE_INFO: &[u8] = b"intouch.device-link.bundle.v1";

/// Public, signed device-link offer. Safe to show as a QR code or link.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceLink {
    pub version: u32,
    pub id: Uuid,
    pub identity_id: IdentityId,
    pub handle: String,
    pub display_name: String,
    pub signing_key: String,
    pub encryption_key: String,
    pub relay_url: String,
    /// Base64url X25519 ephemeral public key generated for this link only.
    pub ephemeral_public_key: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub signature: String,
}

/// Secret half of a device-link offer, kept only on the primary device.
pub struct DeviceLinkSecret {
    pub link_id: Uuid,
    secret: Zeroizing<[u8; 32]>,
}

impl DeviceLinkSecret {
    pub fn from_bytes(link_id: Uuid, bytes: [u8; 32]) -> Self {
        Self {
            link_id,
            secret: Zeroizing::new(bytes),
        }
    }

    pub fn link_id(&self) -> Uuid {
        self.link_id
    }

    fn secret(&self) -> &[u8; 32] {
        &self.secret
    }
}

/// A freshly created offer: share `link`/`uri`, retain `secret` in memory.
pub struct CreatedDeviceLink {
    pub link: DeviceLink,
    pub uri: String,
    pub secret: DeviceLinkSecret,
}

impl DeviceLink {
    /// Create a signed offer valid for `ttl_minutes` (clamped to 1–60).
    pub fn create(
        identity: &Identity,
        relay_url: &str,
        ttl_minutes: i64,
    ) -> Result<CreatedDeviceLink> {
        let relay_url = crate::invite::normalise_relay_url(relay_url)?;
        let ephemeral_secret = crypto::generate_encryption_key();
        let ephemeral_public = x25519_dalek::PublicKey::from(&ephemeral_secret);
        let now = Utc::now();
        let mut link = Self {
            version: DEVICE_LINK_VERSION,
            id: Uuid::new_v4(),
            identity_id: identity.id().clone(),
            handle: identity.handle().to_string(),
            display_name: identity.display_name().to_string(),
            signing_key: identity.public().signing_key,
            encryption_key: identity.public().encryption_key,
            relay_url,
            ephemeral_public_key: b64_encode(ephemeral_public.as_bytes()),
            created_at: now,
            expires_at: now + Duration::minutes(ttl_minutes.clamp(1, 60)),
            signature: String::new(),
        };
        link.signature = crypto::sign_bytes(identity.signing_key(), &link.signing_bytes());
        let uri = link.to_uri()?;
        let secret = DeviceLinkSecret::from_bytes(link.id, *ephemeral_secret.as_bytes());
        Ok(CreatedDeviceLink { link, uri, secret })
    }

    pub fn signing_bytes(&self) -> Vec<u8> {
        signing_bytes(
            OFFER_DOMAIN,
            &serde_json::json!({
                "version": self.version,
                "id": self.id,
                "identity_id": self.identity_id,
                "handle": self.handle,
                "display_name": self.display_name,
                "signing_key": self.signing_key,
                "encryption_key": self.encryption_key,
                "relay_url": self.relay_url,
                "ephemeral_public_key": self.ephemeral_public_key,
                "created_at": self.created_at,
                "expires_at": self.expires_at,
            }),
        )
    }

    pub fn verify(&self) -> Result<()> {
        self.verify_at(Utc::now())
    }

    pub fn verify_at(&self, now: DateTime<Utc>) -> Result<()> {
        if self.version != DEVICE_LINK_VERSION {
            return Err(Error::UnsupportedVersion(self.version));
        }
        if now > self.expires_at {
            return Err(Error::InviteExpired);
        }
        let key = crypto::verifying_key_from_b64(&self.signing_key)?;
        if crypto::identity_id_for_signing_key(&key) != self.identity_id.as_str() {
            return Err(Error::InvalidIdentity(
                "device link identity does not match signing key".into(),
            ));
        }
        crypto::verify_bytes(&key, &self.signing_bytes(), &self.signature)?;
        let ephemeral = crypto::encryption_public_from_b64(&self.ephemeral_public_key)?;
        let _ = ephemeral.as_bytes();
        crate::invite::normalise_relay_url(&self.relay_url)?;
        Ok(())
    }

    pub fn to_uri(&self) -> Result<String> {
        let json = serde_json::to_vec(self)?;
        Ok(format!("{DEVICE_LINK_PREFIX}{}", b64_encode(&json)))
    }

    pub fn parse_uri(value: &str) -> Result<Self> {
        let trimmed = value.trim();
        let encoded = trimmed.strip_prefix(DEVICE_LINK_PREFIX).ok_or_else(|| {
            Error::InvalidInvite("device link must start with intouch://device/".into())
        })?;
        let bytes = b64_decode(encoded)?;
        let link: Self = serde_json::from_slice(&bytes)?;
        link.verify()?;
        Ok(link)
    }

    fn shared_key(&self, secret: &[u8; 32], peer_public: &[u8]) -> Result<[u8; 32]> {
        let secret = crypto::encryption_key_from_bytes(secret)?;
        let peer = crypto::encryption_public_from_b64(&b64_encode(peer_public))?;
        let shared = secret.diffie_hellman(&peer);
        crypto::derive_aead_key(shared.as_bytes(), self.id.as_bytes(), JOIN_INFO)
    }
}

/// Sealed join request sent by a new device back to the primary.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceJoinRequest {
    pub version: u32,
    pub offer_id: Uuid,
    /// New device's ephemeral X25519 public key for this pairing session.
    pub device_ephemeral_public_key: String,
    /// New device's long-term Ed25519 public signing key.
    pub device_signing_key: String,
    pub nonce: String,
    pub ciphertext: String,
    pub signature: String,
}

/// Plaintext payload inside a join request.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceJoinPayload {
    pub device_id: Uuid,
    pub handle: String,
    pub display_name: String,
    pub signing_key: String,
    pub encryption_key: String,
    pub requested_at: DateTime<Utc>,
}

/// Created join request plus the ephemeral secret needed to open the bundle.
pub struct PendingDeviceJoin {
    pub request: DeviceJoinRequest,
    pub device_id: Uuid,
    ephemeral_secret: Zeroizing<[u8; 32]>,
    shared_key: [u8; 32],
}

impl DeviceJoinRequest {
    /// Build a join request for `new_identity` from a scanned/opened device link.
    pub fn create(link: &DeviceLink, new_identity: &Identity) -> Result<PendingDeviceJoin> {
        link.verify()?;
        let ephemeral_secret = crypto::generate_encryption_key();
        let ephemeral_public = x25519_dalek::PublicKey::from(&ephemeral_secret);
        let offer_public = crypto::encryption_public_from_b64(&link.ephemeral_public_key)?;
        let shared = ephemeral_secret.diffie_hellman(&offer_public);
        let shared_key = crypto::derive_aead_key(shared.as_bytes(), link.id.as_bytes(), JOIN_INFO)?;
        let device_id = Uuid::new_v4();
        let payload = DeviceJoinPayload {
            device_id,
            handle: new_identity.handle().to_string(),
            display_name: new_identity.display_name().to_string(),
            signing_key: new_identity.public().signing_key,
            encryption_key: new_identity.public().encryption_key,
            requested_at: Utc::now(),
        };
        let nonce = crypto::random_aead_nonce();
        let ciphertext = aead_encrypt(
            &shared_key,
            &nonce,
            &serde_json::to_vec(&payload)?,
            link.id.as_bytes(),
        )?;
        let mut request = Self {
            version: DEVICE_LINK_VERSION,
            offer_id: link.id,
            device_ephemeral_public_key: b64_encode(ephemeral_public.as_bytes()),
            device_signing_key: new_identity.public().signing_key,
            nonce: b64_encode(&nonce),
            ciphertext: b64_encode(&ciphertext),
            signature: String::new(),
        };
        request.signature =
            crypto::sign_bytes(new_identity.signing_key(), &request.signing_bytes());
        let ephemeral_secret = Zeroizing::new(*ephemeral_secret.as_bytes());
        Ok(PendingDeviceJoin {
            request,
            device_id,
            ephemeral_secret,
            shared_key,
        })
    }

    pub fn signing_bytes(&self) -> Vec<u8> {
        signing_bytes(
            JOIN_DOMAIN,
            &serde_json::json!({
                "version": self.version,
                "offer_id": self.offer_id,
                "device_ephemeral_public_key": self.device_ephemeral_public_key,
                "device_signing_key": self.device_signing_key,
                "nonce": self.nonce,
                "ciphertext": self.ciphertext,
            }),
        )
    }

    pub fn verify_outer(&self) -> Result<()> {
        if self.version != DEVICE_LINK_VERSION {
            return Err(Error::UnsupportedVersion(self.version));
        }
        let key = crypto::verifying_key_from_b64(&self.device_signing_key)?;
        crypto::verify_bytes(&key, &self.signing_bytes(), &self.signature)?;
        let _ = crypto::encryption_public_from_b64(&self.device_ephemeral_public_key)?;
        Ok(())
    }
}

/// What the primary learns after opening a join request.
#[derive(Clone, Debug)]
pub struct AcceptedDevice {
    pub device_id: Uuid,
    pub identity_id: IdentityId,
    pub payload: DeviceJoinPayload,
    shared_key: [u8; 32],
}

impl AcceptedDevice {
    pub fn identity_id(&self) -> &IdentityId {
        &self.identity_id
    }
}

impl DeviceLink {
    /// Verify and decrypt a join request paired with this offer's secret.
    pub fn accept_join(
        &self,
        secret: &DeviceLinkSecret,
        request: &DeviceJoinRequest,
    ) -> Result<AcceptedDevice> {
        self.verify()?;
        if secret.link_id != self.id || request.offer_id != self.id {
            return Err(Error::InvalidInvite(
                "device join request is for a different link".into(),
            ));
        }
        request.verify_outer()?;
        let shared_key = self.shared_key(
            secret.secret(),
            &b64_decode(&request.device_ephemeral_public_key)?,
        )?;
        let nonce = b64_decode(&request.nonce)?;
        let ciphertext = b64_decode(&request.ciphertext)?;
        let plaintext = aead_decrypt(&shared_key, &nonce, &ciphertext, self.id.as_bytes())?;
        let payload: DeviceJoinPayload = serde_json::from_slice(&plaintext)?;
        if payload.signing_key != request.device_signing_key {
            return Err(Error::InvalidIdentity(
                "join request signing key changed inside the sealed payload".into(),
            ));
        }
        let key = crypto::verifying_key_from_b64(&payload.signing_key)?;
        let identity_id = IdentityId::parse(crypto::identity_id_for_signing_key(&key))?;
        Ok(AcceptedDevice {
            device_id: payload.device_id,
            identity_id,
            payload,
            shared_key,
        })
    }
}

/// Sealed payload with the vault key and signed operations for the new device.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceSyncBundle {
    pub version: u32,
    pub offer_id: Uuid,
    pub device_id: Uuid,
    pub sender_signing_key: String,
    pub nonce: String,
    pub ciphertext: String,
    pub signature: String,
}

/// Decrypted material delivered to the newly linked device.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceSyncPayload {
    pub relay_url: String,
    /// Base64url 32-byte vault database key. Zeroize after `open_with_key`.
    pub vault_key: String,
    pub ops: Vec<SignedOp>,
    pub issued_at: DateTime<Utc>,
}

impl DeviceSyncPayload {
    pub fn vault_key_bytes(&self) -> Result<[u8; 32]> {
        let bytes = b64_decode(&self.vault_key)?;
        bytes
            .try_into()
            .map_err(|_| Error::Vault("device sync vault key must be 32 bytes".into()))
    }
}

impl DeviceSyncBundle {
    pub fn seal(
        link: &DeviceLink,
        accepted: &AcceptedDevice,
        primary_identity: &Identity,
        vault_key: &[u8; 32],
        relay_url: &str,
        ops: Vec<SignedOp>,
    ) -> Result<Self> {
        if primary_identity.id() != &link.identity_id {
            return Err(Error::PermissionDenied(
                "only the identity that created the link can sync a device".into(),
            ));
        }
        let payload = DeviceSyncPayload {
            relay_url: relay_url.trim().trim_end_matches('/').to_string(),
            vault_key: b64_encode(vault_key),
            ops,
            issued_at: Utc::now(),
        };
        let bundle_key =
            crypto::derive_aead_key(&accepted.shared_key, link.id.as_bytes(), BUNDLE_INFO)?;
        let nonce = crypto::random_aead_nonce();
        let aad = bundle_aad(link.id, accepted.device_id);
        let ciphertext = aead_encrypt(&bundle_key, &nonce, &serde_json::to_vec(&payload)?, &aad)?;
        let mut bundle = Self {
            version: DEVICE_LINK_VERSION,
            offer_id: link.id,
            device_id: accepted.device_id,
            sender_signing_key: primary_identity.public().signing_key,
            nonce: b64_encode(&nonce),
            ciphertext: b64_encode(&ciphertext),
            signature: String::new(),
        };
        bundle.signature =
            crypto::sign_bytes(primary_identity.signing_key(), &bundle.signing_bytes());
        Ok(bundle)
    }

    pub fn signing_bytes(&self) -> Vec<u8> {
        signing_bytes(
            BUNDLE_DOMAIN,
            &serde_json::json!({
                "version": self.version,
                "offer_id": self.offer_id,
                "device_id": self.device_id,
                "sender_signing_key": self.sender_signing_key,
                "nonce": self.nonce,
                "ciphertext": self.ciphertext,
            }),
        )
    }

    pub fn verify(&self, link: &DeviceLink) -> Result<()> {
        link.verify()?;
        if self.version != DEVICE_LINK_VERSION {
            return Err(Error::UnsupportedVersion(self.version));
        }
        if self.offer_id != link.id || self.sender_signing_key != link.signing_key {
            return Err(Error::InvalidInvite(
                "sync bundle does not belong to this device link".into(),
            ));
        }
        let key = crypto::verifying_key_from_b64(&self.sender_signing_key)?;
        crypto::verify_bytes(&key, &self.signing_bytes(), &self.signature)
    }
}

impl PendingDeviceJoin {
    pub fn device_id(&self) -> Uuid {
        self.device_id
    }

    /// Open and authenticate the primary's sync bundle on the new device.
    pub fn open_bundle(
        &self,
        link: &DeviceLink,
        bundle: &DeviceSyncBundle,
    ) -> Result<DeviceSyncPayload> {
        bundle.verify(link)?;
        if bundle.offer_id != link.id || bundle.device_id != self.device_id {
            return Err(Error::InvalidInvite(
                "sync bundle was addressed to another device".into(),
            ));
        }
        let nonce = b64_decode(&bundle.nonce)?;
        let ciphertext = b64_decode(&bundle.ciphertext)?;
        let aad = bundle_aad(link.id, self.device_id);
        let bundle_key =
            crypto::derive_aead_key(&self.shared_key, link.id.as_bytes(), BUNDLE_INFO)?;
        let plaintext = aead_decrypt(&bundle_key, &nonce, &ciphertext, &aad)?;
        let payload: DeviceSyncPayload = serde_json::from_slice(&plaintext)?;
        let _ = &self.ephemeral_secret;
        Ok(payload)
    }
}

fn bundle_aad(offer_id: Uuid, device_id: Uuid) -> Vec<u8> {
    let mut aad = Vec::with_capacity(64);
    aad.extend_from_slice(offer_id.as_bytes());
    aad.extend_from_slice(device_id.as_bytes());
    aad
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{OpPayload, SignedOp};

    #[test]
    fn device_link_round_trips_ops_and_rejects_tampering() {
        let primary = Identity::new("ada", "Ada Lovelace").unwrap();
        let created =
            DeviceLink::create(&primary, "https://relay.example/", 15).expect("create link");
        let parsed = DeviceLink::parse_uri(&created.uri).expect("parse link");
        assert_eq!(parsed.id, created.link.id);
        assert_eq!(parsed.relay_url, "https://relay.example");

        let new_device = Identity::new("ada-phone", "Ada Phone").unwrap();
        let pending = DeviceJoinRequest::create(&created.link, &new_device).expect("join");
        let accepted = created
            .link
            .accept_join(&created.secret, &pending.request)
            .expect("accept");
        assert_eq!(accepted.identity_id, *new_device.id());
        assert_eq!(accepted.device_id, pending.device_id);

        let op = SignedOp::new(
            &primary,
            1,
            String::new(),
            OpPayload::MessageDelete {
                target_id: Uuid::new_v4(),
            },
        )
        .unwrap();
        let vault_key = crypto::random_bytes::<32>();
        let bundle = DeviceSyncBundle::seal(
            &created.link,
            &accepted,
            &primary,
            &vault_key,
            "https://relay.example",
            vec![op.clone()],
        )
        .expect("seal");
        let opened = pending
            .open_bundle(&created.link, &bundle)
            .expect("open bundle");
        assert_eq!(opened.vault_key_bytes().unwrap(), vault_key);
        assert_eq!(opened.ops, vec![op]);
        assert_eq!(opened.relay_url, "https://relay.example");

        let mut tampered = bundle.clone();
        tampered.ciphertext.push('A');
        assert!(pending.open_bundle(&created.link, &tampered).is_err());
    }

    #[test]
    fn join_request_from_wrong_offer_is_rejected() {
        let primary = Identity::new("ada", "Ada Lovelace").unwrap();
        let link_a = DeviceLink::create(&primary, "https://relay.example", 10).unwrap();
        let link_b = DeviceLink::create(&primary, "https://relay.example", 10).unwrap();
        let new_device = Identity::new("phone", "Phone").unwrap();
        let pending = DeviceJoinRequest::create(&link_a.link, &new_device).unwrap();
        assert!(
            link_b
                .link
                .accept_join(&link_b.secret, &pending.request)
                .is_err()
        );
    }
}

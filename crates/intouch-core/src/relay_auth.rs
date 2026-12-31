//! Signed authorization records for relay operations that used to be open.
//!
//! Blob uploads and short-link creation are bearer writes to a shared relay.
//! v0.4 binds each write to an Ed25519 identity, a timestamp, a single-use
//! nonce and the exact payload being written. The relay verifies the signature
//! before touching its database, so anonymous storage exhaustion and blob
//! replacement require a valid identity signature.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::canonical::{canonical_json, signing_bytes};
use crate::crypto;
use crate::encoding::b64_encode;
use crate::error::{Error, Result};
use crate::identity::{Identity, IdentityId};

pub const BLOB_AUTH_DOMAIN: &str = "intouch.relay.blob.v1";
pub const SHORTEN_AUTH_DOMAIN: &str = "intouch.relay.shorten.v1";
pub const BLOB_AUTH_HEADER: &str = "x-intouch-blob-auth";
pub const MAX_AUTH_SKEW_SECONDS: i64 = 300;

/// Signed authorization for uploading one encrypted blob.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlobUploadAuth {
    pub version: u32,
    pub owner_id: IdentityId,
    pub public_key: String,
    pub blob_id: String,
    /// BLAKE3 digest of the ciphertext being uploaded.
    pub digest: String,
    pub size: u64,
    pub timestamp: i64,
    pub nonce: String,
    pub expires_at: DateTime<Utc>,
    pub signature: String,
}

impl BlobUploadAuth {
    pub fn new(
        identity: &Identity,
        blob_id: &str,
        ciphertext: &[u8],
        expires_at: DateTime<Utc>,
    ) -> Result<Self> {
        let mut auth = Self {
            version: 1,
            owner_id: identity.id().clone(),
            public_key: identity.public().signing_key,
            blob_id: blob_id.to_string(),
            digest: blake3::hash(ciphertext).to_hex().to_string(),
            size: ciphertext.len() as u64,
            timestamp: Utc::now().timestamp(),
            nonce: crypto::random_token(),
            expires_at,
            signature: String::new(),
        };
        auth.signature = crypto::sign_bytes(identity.signing_key(), &auth.signing_bytes()?);
        Ok(auth)
    }

    pub fn signing_bytes(&self) -> Result<Vec<u8>> {
        Ok(signing_bytes(
            BLOB_AUTH_DOMAIN,
            &serde_json::json!({
                "version": self.version,
                "owner_id": self.owner_id,
                "public_key": self.public_key,
                "blob_id": self.blob_id,
                "digest": self.digest,
                "size": self.size,
                "timestamp": self.timestamp,
                "nonce": self.nonce,
                "expires_at": self.expires_at,
            }),
        ))
    }

    pub fn verify(&self, blob_id: &str, ciphertext: &[u8]) -> Result<()> {
        if self.version != 1 {
            return Err(Error::UnsupportedVersion(self.version));
        }
        if self.blob_id != blob_id {
            return Err(Error::Relay(
                "blob authorization is for another object".into(),
            ));
        }
        if self.size != ciphertext.len() as u64 {
            return Err(Error::Relay("blob authorization size mismatch".into()));
        }
        if self.digest != blake3::hash(ciphertext).to_hex().to_string() {
            return Err(Error::Relay("blob authorization digest mismatch".into()));
        }
        if self.expires_at <= Utc::now() {
            return Err(Error::Relay("blob authorization has expired".into()));
        }
        verify_common(
            &self.owner_id,
            &self.public_key,
            self.timestamp,
            &self.nonce,
            &self.signature,
            &self.signing_bytes()?,
        )
    }
}

/// Signed request to create a short link.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShortenAuth {
    pub version: u32,
    pub owner_id: IdentityId,
    pub public_key: String,
    pub kind: String,
    pub payload: String,
    pub expires_at: DateTime<Utc>,
    pub timestamp: i64,
    pub nonce: String,
    pub signature: String,
}

impl ShortenAuth {
    pub fn new(
        identity: &Identity,
        kind: &str,
        payload: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<Self> {
        let mut auth = Self {
            version: 1,
            owner_id: identity.id().clone(),
            public_key: identity.public().signing_key,
            kind: kind.to_string(),
            payload: payload.to_string(),
            expires_at,
            timestamp: Utc::now().timestamp(),
            nonce: crypto::random_token(),
            signature: String::new(),
        };
        auth.signature = crypto::sign_bytes(identity.signing_key(), &auth.signing_bytes()?);
        Ok(auth)
    }

    pub fn signing_bytes(&self) -> Result<Vec<u8>> {
        Ok(signing_bytes(
            SHORTEN_AUTH_DOMAIN,
            &serde_json::json!({
                "version": self.version,
                "owner_id": self.owner_id,
                "public_key": self.public_key,
                "kind": self.kind,
                "payload": self.payload,
                "expires_at": self.expires_at,
                "timestamp": self.timestamp,
                "nonce": self.nonce,
            }),
        ))
    }

    pub fn verify(&self) -> Result<()> {
        if self.version != 1 {
            return Err(Error::UnsupportedVersion(self.version));
        }
        verify_common(
            &self.owner_id,
            &self.public_key,
            self.timestamp,
            &self.nonce,
            &self.signature,
            &self.signing_bytes()?,
        )
    }
}

fn verify_common(
    owner_id: &IdentityId,
    public_key: &str,
    timestamp: i64,
    nonce: &str,
    signature: &str,
    message: &[u8],
) -> Result<()> {
    if (Utc::now().timestamp() - timestamp).abs() > MAX_AUTH_SKEW_SECONDS {
        return Err(Error::Relay(
            "authorization timestamp is outside the allowed window".into(),
        ));
    }
    if nonce.len() < 16 {
        return Err(Error::Relay("authorization nonce is too short".into()));
    }
    let signing_key = crypto::verifying_key_from_b64(public_key)?;
    if crypto::identity_id_for_signing_key(&signing_key) != owner_id.as_str() {
        return Err(Error::Relay(
            "authorization key does not match the owner identity".into(),
        ));
    }
    crypto::verify_bytes(&signing_key, message, signature)?;
    Ok(())
}

/// Encode a blob authorization for the `x-intouch-blob-auth` HTTP header.
pub fn encode_blob_auth(auth: &BlobUploadAuth) -> Result<String> {
    Ok(b64_encode(&canonical_json(
        &serde_json::to_value(auth).map_err(Error::from)?,
    )))
}

/// Decode a blob authorization header emitted by [`encode_blob_auth`].
pub fn decode_blob_auth(value: &str) -> Result<BlobUploadAuth> {
    // The canonical payload is URL-safe base64 without padding.
    let bytes = crate::encoding::b64_decode(value)?;
    Ok(serde_json::from_slice(&bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn blob_auth_round_trips_and_binds_ciphertext() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let bytes = b"ciphertext";
        let auth =
            BlobUploadAuth::new(&identity, &id, bytes, Utc::now() + Duration::hours(1)).unwrap();
        let header = encode_blob_auth(&auth).unwrap();
        let decoded = decode_blob_auth(&header).unwrap();
        decoded.verify(&id, bytes).unwrap();
        assert!(decoded.verify(&id, b"other").is_err());
    }

    #[test]
    fn shorten_auth_rejects_tampering() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let mut auth = ShortenAuth::new(
            &identity,
            "invite",
            "intouch://i/abc",
            Utc::now() + Duration::days(1),
        )
        .unwrap();
        auth.verify().unwrap();
        auth.payload = "intouch://i/tampered".into();
        assert!(auth.verify().is_err());
    }
}

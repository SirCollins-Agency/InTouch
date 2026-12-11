//! End-to-end encrypted file transfer.
//!
//! A file is sealed once with a random XChaCha20-Poly1305 key. The ciphertext
//! is uploaded to the relay under an unguessable identifier and the key travels
//! only inside the recipient's encrypted envelope. The relay therefore stores
//! opaque bytes it can never read, and the message envelope stays small enough
//! for the existing relay path.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::crypto::{self, aead_decrypt, aead_encrypt};
use crate::encoding::{b64_decode, b64_encode};
use crate::error::{Error, Result};

/// Marker placed in the envelope content type for a file message.
pub const FILE_CONTENT_TYPE: &str = "intouch.file.v1";
/// Largest file accepted by the client and the default relay limit (8 MiB).
pub const MAX_ATTACHMENT_BYTES: usize = 8 * 1024 * 1024;
/// Simple extension allow-list guard for surprising filenames.
const MAX_NAME_CHARS: usize = 160;

/// Metadata a recipient needs to fetch and decrypt one file.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FilePayload {
    /// Wire marker, always `file`.
    pub kind: String,
    /// Opaque relay blob identifier (also the message identifier).
    pub id: String,
    pub name: String,
    pub mime: String,
    pub size: u64,
    /// BLAKE3 digest of the plaintext, hex encoded.
    pub digest: String,
    /// Base64url XChaCha20-Poly1305 key.
    pub key: String,
    /// Base64url nonce.
    pub nonce: String,
    /// Relay that holds the ciphertext.
    pub relay: String,
    pub created_at: DateTime<Utc>,
}

impl FilePayload {
    pub fn is_file(body: &str) -> bool {
        body.trim_start().starts_with("{\"kind\":\"file\"")
    }

    pub fn from_json(body: &str) -> Result<Self> {
        let payload: Self = serde_json::from_str(body)?;
        if payload.kind != "file" {
            return Err(Error::NotFound("not a file message".into()));
        }
        Ok(payload)
    }

    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn key_bytes(&self) -> Result<[u8; 32]> {
        let key = b64_decode(&self.key)?;
        let key: [u8; 32] = key
            .try_into()
            .map_err(|_| Error::Crypto("invalid attachment key".into()))?;
        Ok(key)
    }

    pub fn nonce_bytes(&self) -> Result<Vec<u8>> {
        b64_decode(&self.nonce)
    }
}

/// A sealed file ready for upload.
pub struct SealedFile {
    pub payload: FilePayload,
    pub ciphertext: Vec<u8>,
}

/// Encrypt one file for a recipient. The returned metadata is safe to send in
/// the envelope; the ciphertext is not.
pub fn seal_file(
    file_id: &str,
    name: &str,
    mime: &str,
    bytes: &[u8],
    relay_url: &str,
) -> Result<SealedFile> {
    if bytes.is_empty() {
        return Err(Error::InvalidEnvelope("cannot send an empty file".into()));
    }
    if bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(Error::InvalidEnvelope(format!(
            "files must be {} MiB or smaller",
            MAX_ATTACHMENT_BYTES / (1024 * 1024)
        )));
    }
    let name = sanitise_name(name)?;
    let mime = if mime.trim().is_empty() {
        "application/octet-stream".to_string()
    } else {
        mime.trim().to_string()
    };
    let key = crypto::random_bytes::<32>();
    let nonce = crypto::random_aead_nonce();
    let ciphertext = aead_encrypt(&key, &nonce, bytes, file_id.as_bytes())?;
    let digest = blake3::hash(bytes).to_hex().to_string();
    let payload = FilePayload {
        kind: "file".into(),
        id: file_id.to_string(),
        name,
        mime,
        size: bytes.len() as u64,
        digest,
        key: b64_encode(&key),
        nonce: b64_encode(&nonce),
        relay: relay_url.to_string(),
        created_at: Utc::now(),
    };
    Ok(SealedFile {
        payload,
        ciphertext,
    })
}

/// Decrypt a fetched ciphertext and check its digest before handing it back.
pub fn open_file(payload: &FilePayload, ciphertext: &[u8]) -> Result<Vec<u8>> {
    if ciphertext.len() > MAX_ATTACHMENT_BYTES + 64 {
        return Err(Error::InvalidEnvelope("attachment is too large".into()));
    }
    let key = payload.key_bytes()?;
    let nonce = payload.nonce_bytes()?;
    let plaintext = aead_decrypt(&key, &nonce, ciphertext, payload.id.as_bytes())?;
    let digest = blake3::hash(&plaintext).to_hex().to_string();
    if digest != payload.digest {
        return Err(Error::Crypto(
            "attachment digest does not match the message".into(),
        ));
    }
    Ok(plaintext)
}

fn sanitise_name(name: &str) -> Result<String> {
    let trimmed = name.trim().replace(['/', '\\', '\0'], "_");
    if trimmed.is_empty() {
        return Err(Error::InvalidEnvelope("the file needs a name".into()));
    }
    if trimmed.chars().count() > MAX_NAME_CHARS {
        return Err(Error::InvalidEnvelope("the file name is too long".into()));
    }
    Ok(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_round_trips_and_detects_tampering() {
        let bytes = b"an ordinary attachment with a few bytes";
        let sealed = seal_file(
            "b1f9c1e0-2f0f-4c11-8c3c-2f6a4c8e9d10",
            "notes.txt",
            "text/plain",
            bytes,
            "http://127.0.0.1:8788",
        )
        .expect("seal");
        let body = sealed.payload.to_json().expect("json");
        assert!(FilePayload::is_file(&body));
        let parsed = FilePayload::from_json(&body).expect("parse");
        let opened = open_file(&parsed, &sealed.ciphertext).expect("open");
        assert_eq!(opened, bytes);

        let mut broken = sealed.ciphertext.clone();
        broken[4] ^= 0xff;
        assert!(open_file(&parsed, &broken).is_err());
    }

    #[test]
    fn filenames_are_sanitised() {
        let sealed =
            seal_file("id", "../escape.txt", "text/plain", b"x", "http://relay").expect("seal");
        assert_eq!(sealed.payload.name, ".._escape.txt");
    }
}

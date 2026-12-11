//! Signed, relay-assisted handle discovery.
//!
//! InTouch has no account server. A discoverable identity publishes a compact
//! record signed by its Ed25519 key: handle, identity, public keys and relay.
//! Anyone can fetch the record and verify it against the self-certifying
//! identity before adding a contact. Listing is opt-in and can be withdrawn by
//! publishing a newer record with `listed = false`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::crypto::{self, verifying_key_from_b64};
use crate::error::{Error, Result};
use crate::identity::{Identity, validate_handle};
use crate::invite::Contact;

pub const DIRECTORY_VERSION: u32 = 1;

/// One signed public handle record.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DirectoryRecord {
    pub version: u32,
    /// Canonical `@handle` string.
    pub handle: String,
    pub identity_id: String,
    pub display_name: String,
    pub signing_key: String,
    pub encryption_key: String,
    pub relay_url: String,
    /// When false the relay still pins the handle but hides the record.
    pub listed: bool,
    pub updated_at: DateTime<Utc>,
    pub signature: String,
}

impl DirectoryRecord {
    /// Build a record for the local identity. Call [`Self::sign`] before sending.
    pub fn new(identity: &Identity, relay_url: &str, listed: bool) -> Result<Self> {
        let public = identity.public();
        Ok(Self {
            version: DIRECTORY_VERSION,
            handle: validate_handle(identity.handle())?,
            identity_id: public.id.as_str().to_string(),
            display_name: public.display_name,
            signing_key: public.signing_key,
            encryption_key: public.encryption_key,
            relay_url: relay_url.trim().trim_end_matches('/').to_string(),
            listed,
            updated_at: Utc::now(),
            signature: String::new(),
        })
    }

    /// Canonical bytes covered by the signature.
    pub fn signing_bytes(&self) -> Vec<u8> {
        format!(
            "intouch.directory.v1\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
            self.version,
            self.handle,
            self.identity_id,
            self.display_name,
            self.signing_key,
            self.encryption_key,
            self.relay_url,
            self.listed,
        )
        .into_bytes()
    }

    pub fn sign(&mut self, identity: &Identity) -> Result<()> {
        if identity.id().as_str() != self.identity_id {
            return Err(Error::Crypto(
                "record belongs to a different identity".into(),
            ));
        }
        self.signature = crypto::sign_bytes(identity.signing_key(), &self.signing_bytes());
        Ok(())
    }

    /// Verify the self-certifying identity, handle and signature.
    pub fn verify(&self) -> Result<()> {
        if self.version != DIRECTORY_VERSION {
            return Err(Error::UnsupportedVersion(self.version));
        }
        if self.handle != validate_handle(&self.handle)? {
            return Err(Error::InvalidHandle(
                "directory handle is not canonical".into(),
            ));
        }
        let signing_key = verifying_key_from_b64(&self.signing_key)?;
        if crypto::identity_id_for_signing_key(&signing_key) != self.identity_id {
            return Err(Error::InvalidIdentity(
                "directory identity does not match its signing key".into(),
            ));
        }
        crypto::encryption_public_from_b64(&self.encryption_key)?;
        if self.relay_url.trim().is_empty() {
            return Err(Error::NotFound("directory record has no relay".into()));
        }
        crypto::verify_bytes(&signing_key, &self.signing_bytes(), &self.signature)
    }

    pub fn bare_handle(&self) -> &str {
        self.handle.trim_start_matches('@')
    }

    /// Turn a verified record into a pinned contact.
    pub fn contact(&self) -> Result<Contact> {
        self.verify()?;
        if !self.listed {
            return Err(Error::NotFound("this handle is not listed".into()));
        }
        let id = crate::identity::IdentityId::parse(&self.identity_id)?;
        Ok(Contact {
            id,
            handle: self.handle.clone(),
            display_name: self.display_name.clone(),
            signing_key: self.signing_key.clone(),
            encryption_key: self.encryption_key.clone(),
            relay_url: self.relay_url.clone(),
            verified_at: self.updated_at,
            source: "directory".into(),
        })
    }
}

/// Parse a stored record and verify its signature.
pub fn parse_record(json: &str) -> Result<DirectoryRecord> {
    let record: DirectoryRecord = serde_json::from_str(json)?;
    record.verify()?;
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_verifies_and_becomes_a_contact() {
        let identity = Identity::new("ada", "Ada Lovelace").expect("identity");
        let mut record =
            DirectoryRecord::new(&identity, "https://relay.example", true).expect("record");
        record.sign(&identity).expect("sign");
        record.verify().expect("verify");
        let contact = record.contact().expect("contact");
        assert_eq!(contact.handle, "@ada");
        assert_eq!(contact.source, "directory");
    }

    #[test]
    fn tampering_is_rejected() {
        let identity = Identity::new("ada", "Ada Lovelace").expect("identity");
        let mut record =
            DirectoryRecord::new(&identity, "https://relay.example", true).expect("record");
        record.sign(&identity).expect("sign");
        record.display_name = "Someone Else".into();
        assert!(record.verify().is_err());
    }
}

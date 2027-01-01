use std::fmt;

use chrono::{DateTime, Utc};
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use x25519_dalek::StaticSecret;

use crate::crypto::{
    self, encryption_key_from_b64, encryption_key_to_b64, signing_key_from_b64, signing_key_to_b64,
};
use crate::encoding::identity_id_decode;
use crate::error::{Error, Result};

/// Stable, cryptographic InTouch identifier derived from an Ed25519 public key.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IdentityId(String);

impl IdentityId {
    pub fn parse(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        identity_id_decode(&value)?;
        Ok(Self(value))
    }

    pub fn from_signing_key(key: &SigningKey) -> Self {
        Self(crypto::identity_id_for_signing_key(&key.verifying_key()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn short(&self) -> String {
        let value = self.as_str();
        if value.len() <= 18 {
            value.to_string()
        } else {
            format!("{}…{}", &value[..12], &value[value.len() - 5..])
        }
    }
}

impl fmt::Display for IdentityId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl fmt::Debug for IdentityId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("IdentityId")
            .field(&self.short())
            .finish()
    }
}

/// A local personal identity, including secret key material.
#[derive(Clone)]
pub struct Identity {
    id: IdentityId,
    handle: String,
    display_name: String,
    signing_key: SigningKey,
    encryption_key: StaticSecret,
    created_at: DateTime<Utc>,
}

impl fmt::Debug for Identity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Identity")
            .field("id", &self.id)
            .field("handle", &self.handle)
            .field("display_name", &self.display_name)
            .finish_non_exhaustive()
    }
}

impl Identity {
    pub fn new(handle: &str, display_name: &str) -> Result<Self> {
        let handle = validate_handle(handle)?;
        let display_name = validate_display_name(display_name)?;
        let signing_key = crypto::generate_signing_key();
        let encryption_key = crypto::generate_encryption_key();
        let id = IdentityId::from_signing_key(&signing_key);
        Ok(Self {
            id,
            handle,
            display_name,
            signing_key,
            encryption_key,
            created_at: Utc::now(),
        })
    }

    pub fn restore(
        handle: &str,
        display_name: &str,
        signing_secret_b64: &str,
        encryption_secret_b64: &str,
        created_at: DateTime<Utc>,
    ) -> Result<Self> {
        let handle = validate_handle(handle)?;
        let display_name = validate_display_name(display_name)?;
        let signing_key = signing_key_from_b64(signing_secret_b64)?;
        let encryption_key = encryption_key_from_b64(encryption_secret_b64)?;
        let id = IdentityId::from_signing_key(&signing_key);
        Ok(Self {
            id,
            handle,
            display_name,
            signing_key,
            encryption_key,
            created_at,
        })
    }

    pub fn id(&self) -> &IdentityId {
        &self.id
    }

    pub fn handle(&self) -> &str {
        &self.handle
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    /// Change the human-facing handle while keeping the cryptographic identity.
    pub fn set_handle(&mut self, handle: &str) -> Result<()> {
        self.handle = validate_handle(handle)?;
        Ok(())
    }

    /// Change the display name. The identity id never changes.
    pub fn set_display_name(&mut self, display_name: &str) -> Result<()> {
        self.display_name = validate_display_name(display_name)?;
        Ok(())
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn signing_key(&self) -> &SigningKey {
        &self.signing_key
    }

    pub fn encryption_key(&self) -> &StaticSecret {
        &self.encryption_key
    }

    pub fn signing_secret_b64(&self) -> String {
        signing_key_to_b64(&self.signing_key)
    }

    pub fn encryption_secret_b64(&self) -> String {
        encryption_key_to_b64(&self.encryption_key)
    }

    pub fn public(&self) -> PublicIdentity {
        PublicIdentity {
            id: self.id.clone(),
            handle: self.handle.clone(),
            display_name: self.display_name.clone(),
            signing_key: crypto::signing_public_b64(&self.signing_key),
            encryption_key: crypto::encryption_public_b64(&self.encryption_key),
            created_at: self.created_at,
        }
    }
}

/// Public identity material safe to share with contacts and relays.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicIdentity {
    pub id: IdentityId,
    pub handle: String,
    pub display_name: String,
    pub signing_key: String,
    pub encryption_key: String,
    pub created_at: DateTime<Utc>,
}

/// Validate and normalise a handle, returning the canonical `@lowercase` form.
pub fn validate_handle(input: &str) -> Result<String> {
    let trimmed = input.trim();
    let bare = trimmed.strip_prefix('@').unwrap_or(trimmed);
    if bare.len() < 2 || bare.len() > 32 {
        return Err(Error::InvalidHandle(
            "handles must contain between 2 and 32 characters".into(),
        ));
    }
    let mut chars = bare.chars();
    let Some(first) = chars.next() else {
        return Err(Error::InvalidHandle("handle cannot be empty".into()));
    };
    if !first.is_ascii_alphanumeric() {
        return Err(Error::InvalidHandle(
            "handles must start with a letter or number".into(),
        ));
    }
    if !bare
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.'))
    {
        return Err(Error::InvalidHandle(
            "handles may only contain letters, numbers, dots, hyphens and underscores".into(),
        ));
    }
    Ok(format!("@{}", bare.to_ascii_lowercase()))
}

pub fn validate_display_name(input: &str) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(Error::InvalidHandle("display name cannot be empty".into()));
    }
    if trimmed.chars().count() > 64 {
        return Err(Error::InvalidHandle(
            "display name cannot exceed 64 characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_is_canonicalised() {
        assert_eq!(validate_handle("Alice").unwrap(), "@alice");
        assert_eq!(validate_handle("@alice.example").unwrap(), "@alice.example");
        assert!(validate_handle("@").is_err());
        assert!(validate_handle("bad handle").is_err());
    }

    #[test]
    fn identity_has_stable_id() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let restored = Identity::restore(
            identity.handle(),
            identity.display_name(),
            &identity.signing_secret_b64(),
            &identity.encryption_secret_b64(),
            identity.created_at(),
        )
        .unwrap();
        assert_eq!(identity.id(), restored.id());
        assert_eq!(identity.public().signing_key, restored.public().signing_key);
    }
}

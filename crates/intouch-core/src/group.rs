//! Group messaging crypto seams.
//!
//! The current build ships a simple, audited-primitive group cipher for small
//! Spaces: one epoch key per group, rotated by the owner, XChaCha20-Poly1305
//! with associated data binding group, epoch and sender. The [`MlsAdapter`]
//! and [`MlsStore`] ports are the intended insertion point for OpenMLS +
//! vodozemac (Olm/Megolm) runtimes; they keep group state opaque so the vault
//! and engine never depend on a specific MLS crate.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::crypto::{self, aead_decrypt, aead_encrypt};
use crate::encoding::{b64_decode, b64_encode};
use crate::error::{Error, Result};
use crate::identity::IdentityId;
use crate::protocol::BoxFuture;

/// Content type for local epoch-encrypted group messages.
pub const GROUP_CONTENT_TYPE: &str = "application/intouch-group+json";
pub const GROUP_MESSAGE_VERSION: u32 = 1;

/// Opaque group state persisted by clients. The local cipher expects
/// `secret`/`epoch`; a real MLS adapter stores its serialized group state in
/// `state`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GroupState {
    pub version: u32,
    pub group_id: String,
    pub epoch: u64,
    pub members: BTreeSet<IdentityId>,
    /// Base64url 32-byte epoch secret for the local cipher.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    /// Opaque adapter state (OpenMLS group export / vodozemac sessions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

impl GroupState {
    pub fn new(group_id: impl Into<String>, owner: &IdentityId) -> Self {
        let mut members = BTreeSet::new();
        members.insert(owner.clone());
        Self {
            version: 1,
            group_id: group_id.into(),
            epoch: 1,
            members,
            secret: Some(b64_encode(&crypto::random_bytes::<32>())),
            state: None,
        }
    }

    /// Rotate the epoch secret after membership changes.
    pub fn rotate(&mut self) {
        self.epoch = self.epoch.saturating_add(1);
        self.secret = Some(b64_encode(&crypto::random_bytes::<32>()));
    }

    pub fn secret_bytes(&self) -> Result<[u8; 32]> {
        let value = self
            .secret
            .as_deref()
            .ok_or_else(|| Error::Crypto("group has no local epoch secret".into()))?;
        let bytes = b64_decode(value)?;
        bytes
            .try_into()
            .map_err(|_| Error::Crypto("group epoch secret must be 32 bytes".into()))
    }
}

/// A sealed group message with routing metadata in the clear.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GroupMessage {
    pub version: u32,
    pub group_id: String,
    pub epoch: u64,
    pub sender_id: IdentityId,
    pub nonce: String,
    pub ciphertext: String,
}

impl GroupMessage {
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(self)?)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Ok(serde_json::from_slice(bytes)?)
    }

    fn aad(&self) -> Vec<u8> {
        format!(
            "intouch.group.v1\n{}\n{}\n{}",
            self.group_id, self.epoch, self.sender_id
        )
        .into_bytes()
    }
}

/// Symmetric group cipher port. OpenMLS/vodozemac adapters implement this on
/// top of their own ratchets while the local cipher keeps Spaces working
/// before those runtimes are linked.
pub trait GroupCipher: Send + Sync {
    fn seal<'a>(
        &'a self,
        state: &'a GroupState,
        sender: &'a IdentityId,
        plaintext: &'a [u8],
    ) -> BoxFuture<'a, Result<GroupMessage>>;

    fn open<'a>(
        &'a self,
        state: &'a GroupState,
        message: &'a GroupMessage,
    ) -> BoxFuture<'a, Result<Vec<u8>>>;
}

/// Local epoch-key cipher. AAD prevents cross-group, cross-epoch and sender
/// substitution; a future MLS adapter can replace it without touching storage.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalGroupCipher;

impl GroupCipher for LocalGroupCipher {
    fn seal<'a>(
        &'a self,
        state: &'a GroupState,
        sender: &'a IdentityId,
        plaintext: &'a [u8],
    ) -> BoxFuture<'a, Result<GroupMessage>> {
        Box::pin(async move {
            let key = state.secret_bytes()?;
            let nonce = crypto::random_aead_nonce();
            let mut message = GroupMessage {
                version: GROUP_MESSAGE_VERSION,
                group_id: state.group_id.clone(),
                epoch: state.epoch,
                sender_id: sender.clone(),
                nonce: b64_encode(&nonce),
                ciphertext: String::new(),
            };
            let aad = message.aad();
            let ciphertext = aead_encrypt(&key, &nonce, plaintext, &aad)?;
            message.ciphertext = b64_encode(&ciphertext);
            Ok(message)
        })
    }

    fn open<'a>(
        &'a self,
        state: &'a GroupState,
        message: &'a GroupMessage,
    ) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            if message.version != GROUP_MESSAGE_VERSION {
                return Err(Error::UnsupportedVersion(message.version));
            }
            if message.group_id != state.group_id || message.epoch != state.epoch {
                return Err(Error::Crypto(
                    "group message is from another group or epoch".into(),
                ));
            }
            if !state.members.contains(&message.sender_id) {
                return Err(Error::PermissionDenied(
                    "group sender is not a current member".into(),
                ));
            }
            let key = state.secret_bytes()?;
            let nonce = b64_decode(&message.nonce)?;
            let ciphertext = b64_decode(&message.ciphertext)?;
            aead_decrypt(&key, &nonce, &ciphertext, &message.aad())
        })
    }
}

/// Persistence port for opaque MLS/vodozemac group state.
pub trait MlsStore: Send + Sync {
    fn load_group<'a>(&'a self, group_id: &'a str) -> BoxFuture<'a, Result<Option<GroupState>>>;
    fn save_group<'a>(&'a self, state: &'a GroupState) -> BoxFuture<'a, Result<()>>;
    fn remove_group<'a>(&'a self, group_id: &'a str) -> BoxFuture<'a, Result<()>>;
}

/// Runtime port for a real OpenMLS + vodozemac implementation. Keeping this
/// opaque lets feature-gated crates plug in without changing vault schema.
pub trait MlsAdapter: Send + Sync {
    fn create_group<'a>(
        &'a self,
        group_id: &'a str,
        owner: &'a IdentityId,
    ) -> BoxFuture<'a, Result<GroupState>>;
    fn add_member<'a>(
        &'a self,
        state: &'a mut GroupState,
        member: &'a IdentityId,
    ) -> BoxFuture<'a, Result<Vec<u8>>>;
    fn remove_member<'a>(
        &'a self,
        state: &'a mut GroupState,
        member: &'a IdentityId,
    ) -> BoxFuture<'a, Result<Vec<u8>>>;
    fn encrypt<'a>(
        &'a self,
        state: &'a GroupState,
        plaintext: &'a [u8],
    ) -> BoxFuture<'a, Result<Vec<u8>>>;
    fn decrypt<'a>(
        &'a self,
        state: &'a GroupState,
        ciphertext: &'a [u8],
    ) -> BoxFuture<'a, Result<Vec<u8>>>;
}

/// Adapter used when the crate is built without an OpenMLS/vodozemac runtime.
/// It wraps the local epoch cipher and rotates the secret on membership
/// changes so demoted members cannot decrypt future epochs.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalGroupAdapter;

impl MlsAdapter for LocalGroupAdapter {
    fn create_group<'a>(
        &'a self,
        group_id: &'a str,
        owner: &'a IdentityId,
    ) -> BoxFuture<'a, Result<GroupState>> {
        Box::pin(async move { Ok(GroupState::new(group_id, owner)) })
    }

    fn add_member<'a>(
        &'a self,
        state: &'a mut GroupState,
        member: &'a IdentityId,
    ) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            state.members.insert(member.clone());
            state.rotate();
            serde_json::to_vec(state).map_err(Error::from)
        })
    }

    fn remove_member<'a>(
        &'a self,
        state: &'a mut GroupState,
        member: &'a IdentityId,
    ) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            state.members.remove(member);
            state.rotate();
            serde_json::to_vec(state).map_err(Error::from)
        })
    }

    fn encrypt<'a>(
        &'a self,
        state: &'a GroupState,
        plaintext: &'a [u8],
    ) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            let sender = state
                .members
                .iter()
                .next()
                .ok_or_else(|| Error::Crypto("group has no members".into()))?;
            let message = LocalGroupCipher.seal(state, sender, plaintext).await?;
            message.to_bytes()
        })
    }

    fn decrypt<'a>(
        &'a self,
        state: &'a GroupState,
        ciphertext: &'a [u8],
    ) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            let message = GroupMessage::from_bytes(ciphertext)?;
            LocalGroupCipher.open(state, &message).await
        })
    }
}

/// Indicates whether a production OpenMLS/vodozemac adapter is linked.
/// Always false in the current build; capabilities only advertise MLS when a
/// real adapter crate supplies proof of implementation.
pub const fn mls_runtime_linked() -> bool {
    false
}

/// Helper for engines that persist a serialized group state blob.
pub fn group_state_for_storage(state: &GroupState) -> Zeroizing<String> {
    Zeroizing::new(serde_json::to_string(state).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Identity;

    #[tokio::test]
    async fn local_group_cipher_round_trips_and_rotates() {
        let owner = Identity::new("owner", "Owner").unwrap();
        let member = Identity::new("member", "Member").unwrap();
        let mut state = GroupState::new("group-1", owner.id());
        let adapter = LocalGroupAdapter;
        adapter.add_member(&mut state, member.id()).await.unwrap();
        let ciphertext = adapter.encrypt(&state, b"hello group").await.unwrap();
        assert_eq!(
            adapter.decrypt(&state, &ciphertext).await.unwrap(),
            b"hello group"
        );

        adapter
            .remove_member(&mut state, member.id())
            .await
            .unwrap();
        assert!(adapter.decrypt(&state, &ciphertext).await.is_err());
    }

    #[tokio::test]
    async fn tampering_and_wrong_epoch_are_rejected() {
        let owner = Identity::new("owner", "Owner").unwrap();
        let state = GroupState::new("group-2", owner.id());
        let sealed = LocalGroupCipher
            .seal(&state, owner.id(), b"secret")
            .await
            .unwrap();
        let mut tampered = sealed.clone();
        tampered.ciphertext.push('A');
        assert!(LocalGroupCipher.open(&state, &tampered).await.is_err());
        let mut next = state.clone();
        next.rotate();
        assert!(LocalGroupCipher.open(&next, &sealed).await.is_err());
    }
}

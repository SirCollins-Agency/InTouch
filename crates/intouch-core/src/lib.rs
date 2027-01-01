//! InTouch shared systems core.
//!
//! This crate contains the identity, cryptography, invitation, messaging and
//! local-vault primitives used by the InTouch CLI, relay and desktop client.

pub mod attachment;
pub mod calls;
pub mod canonical;
pub mod config;
pub mod crypto;
pub mod device_link;
pub mod directory;
pub mod encoding;
pub mod envelope;
pub mod error;
pub mod group;
pub mod identity;
pub mod invite;
pub mod message;
pub mod ops;
pub mod profile;
pub mod protocol;
pub mod push;
pub mod qr;
pub mod relay_auth;
pub mod relay_client;
pub mod space;
pub mod store;
pub mod workflow;

pub use attachment::{FILE_CONTENT_TYPE, FilePayload, MAX_ATTACHMENT_BYTES, open_file, seal_file};
pub use calls::{CallInvite, CallSession, CallState};
pub use canonical::{canonical_json, signing_bytes as canonical_signing_bytes};
pub use config::{DEFAULT_RELAY_URL, VaultPaths};
pub use device_link::{
    AcceptedDevice, CreatedDeviceLink, DeviceJoinPayload, DeviceJoinRequest, DeviceLink,
    DeviceLinkSecret, DeviceSyncBundle, DeviceSyncPayload, PendingDeviceJoin,
};
pub use directory::DirectoryRecord;
pub use envelope::Envelope;
pub use error::{Error, Result};
pub use group::{
    GROUP_CONTENT_TYPE, GroupCipher, GroupMessage, GroupState, LocalGroupAdapter, LocalGroupCipher,
    MlsAdapter, MlsStore,
};
pub use identity::{Identity, IdentityId, PublicIdentity};
pub use invite::{Contact, Invite};
pub use message::{DecodedMessage, MESSAGE_CONTENT_TYPE, MessagePayload, decode_direct_message};
pub use ops::{MessageOp, OpPayload, Reaction, SignedOp};
pub use profile::{Avatar, AvatarMode, Cover, Profile, ProfileLink};
pub use push::{PUSH_HINT_MAX_BYTES, PushHint, PushPolicy, UnifiedPushRegistration};
pub use qr::QrMatrix;
pub use relay_client::{RelayClient, ShortLink};
pub use space::{
    Channel, ChannelKind, JoinPolicy, Permission, Space, SpaceInvite, SpaceKind, SpaceMember,
    SpaceMessage, SpaceMessageRecord, SpaceRole, SpaceSummary, SpaceView, SpaceVisibility,
};
pub use store::{IngestOutcome, MessageDirection, OutboxItem, StoredMessage, Vault};
pub use workflow::{
    FileSendOutcome, SendOutcome, SpaceSendOutcome, SyncReport, edit_message, fetch_attachment,
    forward_message, send_file, send_message, send_message_with_reply, send_space_message,
    sync_vault,
};

/// Human-readable product version used in protocol metadata and the UI.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Protocol version implemented by this release.
///
/// Version 2 adds signed relay writes and structured message payloads while
/// remaining wire-compatible with v1 envelopes and v1 invites.
pub const PROTOCOL_VERSION: u32 = 2;

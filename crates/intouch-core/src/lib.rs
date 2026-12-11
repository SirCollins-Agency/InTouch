//! InTouch shared systems core.
//!
//! This crate contains the identity, cryptography, invitation, messaging and
//! local-vault primitives used by the InTouch CLI, relay and desktop client.

pub mod attachment;
pub mod config;
pub mod crypto;
pub mod directory;
pub mod encoding;
pub mod envelope;
pub mod error;
pub mod identity;
pub mod invite;
pub mod profile;
pub mod qr;
pub mod relay_client;
pub mod space;
pub mod store;
pub mod workflow;

pub use attachment::{FILE_CONTENT_TYPE, FilePayload, MAX_ATTACHMENT_BYTES, open_file, seal_file};
pub use config::{DEFAULT_RELAY_URL, VaultPaths};
pub use directory::DirectoryRecord;
pub use envelope::Envelope;
pub use error::{Error, Result};
pub use identity::{Identity, IdentityId, PublicIdentity};
pub use invite::{Contact, Invite};
pub use profile::{Avatar, AvatarMode, Profile, ProfileLink};
pub use qr::QrMatrix;
pub use relay_client::{RelayClient, ShortLink};
pub use space::{
    Channel, ChannelKind, JoinPolicy, Permission, Space, SpaceInvite, SpaceKind, SpaceMember,
    SpaceMessage, SpaceMessageRecord, SpaceRole, SpaceSummary, SpaceView, SpaceVisibility,
};
pub use store::{IngestOutcome, MessageDirection, OutboxItem, StoredMessage, Vault};
pub use workflow::{
    FileSendOutcome, SendOutcome, SpaceSendOutcome, SyncReport, fetch_attachment, send_file,
    send_message, send_space_message, sync_vault,
};

/// Human-readable product version used in protocol metadata and the UI.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Protocol version implemented by this release.
pub const PROTOCOL_VERSION: u32 = 1;

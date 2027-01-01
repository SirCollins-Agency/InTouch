//! UniFFI 0.33 Kotlin/Swift boundary for [`crate::Engine`].
//!
//! The facade keeps UniFFI records deliberately flat (strings instead of
//! chrono/runtime types) so the generated Kotlin surface stays small and
//! stable. Complex read-only structures such as profiles and Space summaries
//! are still strongly typed; signed operation bundles cross as canonical JSON
//! because they are consumed by the device-sync worker rather than UI code.
//!
//! Generate bindings after building the library:
//!
//! ```text
//! cargo run -p intouch-engine --features cli --bin intouch-uniffi-bindgen -- \
//!   generate --library target/<triple>/libintouch_engine.so \
//!   --language kotlin --out-dir mobile/app/src/main/java
//! ```

use std::sync::Arc;

use chrono::{DateTime, Utc};
use thiserror::Error as ThisError;
use uuid::Uuid;

use intouch_core::{
    Contact, MessageDirection, Profile, PublicIdentity, SignedOp, SpaceKind, SpaceSummary,
    StoredMessage, SyncReport,
};

use crate::engine::{
    CreateIdentityRequest, CreateSpaceRequest, Engine, EngineEvent, HeadlessUnlockRequest,
    SearchRequest, SendMessageRequest, UnlockRequest,
};
use crate::{EngineBootstrap, EngineError};

/// FFI-safe error. UniFFI flat errors surface `Display` as an exception message.
#[derive(Debug, ThisError, uniffi::Error)]
#[uniffi(flat_error)]
pub enum EngineFfiError {
    #[error("vault is locked")]
    Locked,
    #[error("engine actor stopped")]
    ActorStopped,
    #[error("{message}")]
    Failed { message: String },
}

impl From<EngineError> for EngineFfiError {
    fn from(error: EngineError) -> Self {
        match error {
            EngineError::Locked => Self::Locked,
            EngineError::ActorStopped => Self::ActorStopped,
            EngineError::Core(error) => Self::Failed {
                message: error.to_string(),
            },
        }
    }
}

type FfiResult<T> = std::result::Result<T, EngineFfiError>;

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiIdentity {
    pub id: String,
    pub handle: String,
    pub display_name: String,
    pub signing_key: String,
    pub encryption_key: String,
    pub created_at: String,
}

impl From<PublicIdentity> for FfiIdentity {
    fn from(identity: PublicIdentity) -> Self {
        Self {
            id: identity.id.as_str().to_string(),
            handle: identity.handle,
            display_name: identity.display_name,
            signing_key: identity.signing_key,
            encryption_key: identity.encryption_key,
            created_at: identity.created_at.to_rfc3339(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiProfile {
    pub version: u32,
    pub display_name: String,
    pub handle: String,
    pub status: String,
    pub bio: String,
    pub pronouns: String,
    pub location: String,
    pub website: String,
    pub updated_at: String,
    /// Serialized avatar configuration for clients that render custom photos.
    pub avatar_json: String,
    /// Serialized cover configuration.
    pub cover_json: String,
}

impl From<Profile> for FfiProfile {
    fn from(profile: Profile) -> Self {
        let avatar_json = serde_json::to_string(&profile.avatar).unwrap_or_else(|_| "{}".into());
        let cover_json = serde_json::to_string(&profile.cover).unwrap_or_else(|_| "{}".into());
        Self {
            version: profile.version,
            display_name: profile.display_name,
            handle: profile.handle,
            status: profile.status,
            bio: profile.bio,
            pronouns: profile.pronouns,
            location: profile.location,
            website: profile.website,
            updated_at: profile.updated_at.to_rfc3339(),
            avatar_json,
            cover_json,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiContact {
    pub id: String,
    pub handle: String,
    pub display_name: String,
    pub signing_key: String,
    pub encryption_key: String,
    pub relay_url: String,
    pub verified_at: String,
    pub source: String,
}

impl From<Contact> for FfiContact {
    fn from(contact: Contact) -> Self {
        Self {
            id: contact.id.as_str().to_string(),
            handle: contact.handle,
            display_name: contact.display_name,
            signing_key: contact.signing_key,
            encryption_key: contact.encryption_key,
            relay_url: contact.relay_url,
            verified_at: contact.verified_at.to_rfc3339(),
            source: contact.source,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiMessage {
    pub id: String,
    pub peer_id: String,
    pub peer_handle: String,
    pub direction: String,
    pub body: String,
    pub created_at: String,
    pub status: String,
    pub reply_to: Option<String>,
    pub edit_of: Option<String>,
    pub forwarded_from: Option<String>,
    pub edited_at: Option<String>,
}

impl From<StoredMessage> for FfiMessage {
    fn from(message: StoredMessage) -> Self {
        Self {
            id: message.id.to_string(),
            peer_id: message.peer_id.as_str().to_string(),
            peer_handle: message.peer_handle,
            direction: match message.direction {
                MessageDirection::In => "in".into(),
                MessageDirection::Out => "out".into(),
            },
            body: message.body,
            created_at: message.created_at.to_rfc3339(),
            status: message.status,
            reply_to: message.reply_to.map(|id| id.to_string()),
            edit_of: message.edit_of.map(|id| id.to_string()),
            forwarded_from: message.forwarded_from,
            edited_at: message.edited_at.map(|time| time.to_rfc3339()),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiSpaceSummary {
    pub id: String,
    pub kind: String,
    pub kind_label: String,
    pub name: String,
    pub handle: String,
    pub description: String,
    pub color: String,
    pub role: String,
    pub member_count: u32,
    pub channel_count: u32,
    pub event_count: u32,
    pub resource_count: u32,
    pub last_activity: Option<String>,
}

impl From<SpaceSummary> for FfiSpaceSummary {
    fn from(space: SpaceSummary) -> Self {
        Self {
            id: space.id,
            kind: serde_json::to_value(space.kind)
                .ok()
                .and_then(|value| value.as_str().map(str::to_string))
                .unwrap_or_else(|| "community".into()),
            kind_label: space.kind_label,
            name: space.name,
            handle: space.handle,
            description: space.description,
            color: space.color,
            role: serde_json::to_value(space.role)
                .ok()
                .and_then(|value| value.as_str().map(str::to_string))
                .unwrap_or_else(|| "member".into()),
            member_count: space.member_count as u32,
            channel_count: space.channel_count as u32,
            event_count: space.event_count as u32,
            resource_count: space.resource_count as u32,
            last_activity: space.last_activity.map(|time| time.to_rfc3339()),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiBootstrap {
    pub version: String,
    pub protocol_version: u32,
    pub identity: FfiIdentity,
    pub profile: FfiProfile,
    pub contacts: Vec<FfiContact>,
    pub messages: Vec<FfiMessage>,
    pub spaces: Vec<FfiSpaceSummary>,
    pub relay_url: String,
    pub outbox_count: i64,
    pub ops_count: i64,
    pub headless: bool,
    pub expires_at: Option<String>,
}

impl From<EngineBootstrap> for FfiBootstrap {
    fn from(bootstrap: EngineBootstrap) -> Self {
        Self {
            version: bootstrap.version,
            protocol_version: bootstrap.protocol_version,
            identity: bootstrap.identity.into(),
            profile: bootstrap.profile.into(),
            contacts: bootstrap.contacts.into_iter().map(Into::into).collect(),
            messages: bootstrap.messages.into_iter().map(Into::into).collect(),
            spaces: bootstrap.spaces.into_iter().map(Into::into).collect(),
            relay_url: bootstrap.relay_url,
            outbox_count: bootstrap.outbox_count,
            ops_count: bootstrap.ops_count,
            headless: bootstrap.headless,
            expires_at: bootstrap.expires_at.map(|time| time.to_rfc3339()),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiCreateIdentityRequest {
    pub paths: String,
    pub passphrase: String,
    pub handle: String,
    pub display_name: String,
    pub relay_url: Option<String>,
    pub session_ttl_seconds: Option<u64>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiUnlockRequest {
    pub paths: String,
    pub passphrase: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiHeadlessUnlockRequest {
    pub paths: String,
    pub key: Vec<u8>,
    pub ttl_seconds: Option<u64>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiSendMessageRequest {
    pub peer_id: String,
    pub body: String,
    pub reply_to: Option<String>,
    pub edit_of: Option<String>,
    pub forwarded_from: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiSearchRequest {
    pub query: String,
    pub peer_id: Option<String>,
    pub limit: u32,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiCreateSpaceRequest {
    pub kind: String,
    pub name: String,
    pub handle: String,
    pub description: String,
    pub color: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiSendOutcome {
    pub message: FfiMessage,
    pub delivered: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiSyncReport {
    pub received: u32,
    pub duplicates: u32,
    pub delivered: u32,
    pub errors: Vec<String>,
}

impl From<SyncReport> for FfiSyncReport {
    fn from(report: SyncReport) -> Self {
        Self {
            received: report.received as u32,
            duplicates: report.duplicates as u32,
            delivered: report.delivered as u32,
            errors: report.errors,
        }
    }
}

#[derive(Clone, Debug, uniffi::Enum)]
pub enum FfiEngineEvent {
    Unlocked {
        identity_id: String,
        headless: bool,
        expires_at: Option<String>,
    },
    Locked,
    SessionExpired,
    MessageSent {
        message_id: String,
        peer_id: String,
        delivered: bool,
    },
    MessageEdited {
        message_id: String,
        peer_id: String,
        delivered: bool,
    },
    SyncCompleted {
        received: u32,
        duplicates: u32,
        delivered: u32,
        errors: u32,
    },
    SpaceCreated {
        space_id: String,
        owner_id: String,
    },
    ContactAdded {
        contact_id: String,
        handle: String,
    },
    ProjectionRebuilt {
        ops_replayed: u32,
    },
    OpsImported {
        applied: u32,
    },
}

impl From<EngineEvent> for FfiEngineEvent {
    fn from(event: EngineEvent) -> Self {
        match event {
            EngineEvent::Unlocked {
                identity_id,
                headless,
                expires_at,
            } => Self::Unlocked {
                identity_id,
                headless,
                expires_at: expires_at.map(|time| time.to_rfc3339()),
            },
            EngineEvent::Locked => Self::Locked,
            EngineEvent::SessionExpired => Self::SessionExpired,
            EngineEvent::MessageSent {
                message_id,
                peer_id,
                delivered,
            } => Self::MessageSent {
                message_id: message_id.to_string(),
                peer_id,
                delivered,
            },
            EngineEvent::MessageEdited {
                message_id,
                peer_id,
                delivered,
            } => Self::MessageEdited {
                message_id: message_id.to_string(),
                peer_id,
                delivered,
            },
            EngineEvent::SyncCompleted {
                received,
                duplicates,
                delivered,
                errors,
            } => Self::SyncCompleted {
                received: received as u32,
                duplicates: duplicates as u32,
                delivered: delivered as u32,
                errors: errors as u32,
            },
            EngineEvent::SpaceCreated { space_id, owner_id } => {
                Self::SpaceCreated { space_id, owner_id }
            }
            EngineEvent::ContactAdded { contact_id, handle } => {
                Self::ContactAdded { contact_id, handle }
            }
            EngineEvent::ProjectionRebuilt { ops_replayed } => Self::ProjectionRebuilt {
                ops_replayed: ops_replayed as u32,
            },
            EngineEvent::OpsImported { applied } => Self::OpsImported {
                applied: applied as u32,
            },
        }
    }
}

/// Foreign listener implemented in Kotlin/Swift and called from the engine
/// event thread. Callbacks must not block; hand work to your UI dispatcher.
#[uniffi::export(callback_interface)]
pub trait EngineEventListener: Send + Sync {
    fn on_event(&self, event: FfiEngineEvent);
}

#[derive(uniffi::Object)]
pub struct InTouchEngine {
    inner: Engine,
}

#[uniffi::export(async_runtime = "tokio")]
impl InTouchEngine {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Engine::new(),
        })
    }

    pub async fn create(&self, request: FfiCreateIdentityRequest) -> FfiResult<FfiBootstrap> {
        let policy = request
            .session_ttl_seconds
            .map(crate::SessionPolicy::headless)
            .unwrap_or_else(crate::SessionPolicy::interactive);
        self.inner
            .create(CreateIdentityRequest {
                paths: request.paths.into(),
                passphrase: request.passphrase,
                handle: request.handle,
                display_name: request.display_name,
                relay_url: request.relay_url,
                policy: Some(policy),
            })
            .await
            .map(Into::into)
            .map_err(Into::into)
    }

    pub async fn unlock(&self, request: FfiUnlockRequest) -> FfiResult<FfiBootstrap> {
        self.inner
            .unlock(UnlockRequest {
                paths: request.paths.into(),
                passphrase: request.passphrase,
                policy: Some(crate::SessionPolicy::interactive()),
            })
            .await
            .map(Into::into)
            .map_err(Into::into)
    }

    /// Open a short-lived background session from the Keystore-wrapped key.
    pub async fn unlock_headless(
        &self,
        request: FfiHeadlessUnlockRequest,
    ) -> FfiResult<FfiBootstrap> {
        self.inner
            .unlock_headless(HeadlessUnlockRequest {
                paths: request.paths.into(),
                key: request.key,
                ttl_seconds: request.ttl_seconds,
            })
            .await
            .map(Into::into)
            .map_err(Into::into)
    }

    pub async fn lock(&self) -> FfiResult<()> {
        self.inner.lock().await.map_err(Into::into)
    }

    pub async fn bootstrap(&self) -> FfiResult<FfiBootstrap> {
        self.inner
            .bootstrap()
            .await
            .map(Into::into)
            .map_err(Into::into)
    }

    pub async fn send_message(&self, request: FfiSendMessageRequest) -> FfiResult<FfiSendOutcome> {
        let reply_to = parse_uuid(request.reply_to)?;
        let edit_of = parse_uuid(request.edit_of)?;
        let outcome = self
            .inner
            .send_message(SendMessageRequest {
                peer_id: request.peer_id,
                body: request.body,
                reply_to,
                edit_of,
                forwarded_from: request.forwarded_from,
            })
            .await?;
        Ok(FfiSendOutcome {
            message: outcome.message.into(),
            delivered: outcome.delivered,
            error: outcome.error,
        })
    }

    pub async fn sync(&self) -> FfiResult<FfiSyncReport> {
        self.inner.sync().await.map(Into::into).map_err(Into::into)
    }

    pub async fn search(&self, request: FfiSearchRequest) -> FfiResult<Vec<FfiMessage>> {
        self.inner
            .search(SearchRequest {
                query: request.query,
                peer_id: request.peer_id,
                limit: request.limit.clamp(1, 1000) as usize,
            })
            .await
            .map(|messages| messages.into_iter().map(Into::into).collect())
            .map_err(Into::into)
    }

    pub async fn create_space(&self, request: FfiCreateSpaceRequest) -> FfiResult<FfiSpaceSummary> {
        let kind = match request.kind.as_str() {
            "agency" => SpaceKind::Agency,
            "platform" => SpaceKind::Platform,
            _ => SpaceKind::Community,
        };
        let view = self
            .inner
            .create_space(CreateSpaceRequest {
                kind,
                name: request.name,
                handle: request.handle,
                description: request.description,
                color: request.color,
            })
            .await?;
        Ok(FfiSpaceSummary {
            id: view.id,
            kind: request_kind_label(kind).to_string(),
            kind_label: view.kind_label,
            name: view.name,
            handle: view.handle,
            description: view.description,
            color: view.color,
            role: "owner".into(),
            member_count: view.member_count as u32,
            channel_count: view.channel_count as u32,
            event_count: 0,
            resource_count: 0,
            last_activity: Some(view.updated_at.to_rfc3339()),
        })
    }

    pub async fn add_contact_from_invite(&self, uri: String) -> FfiResult<FfiContact> {
        self.inner
            .add_contact_from_invite(uri)
            .await
            .map(Into::into)
            .map_err(Into::into)
    }

    pub async fn delete_message(&self, id: String) -> FfiResult<bool> {
        let id = parse_required_uuid(&id)?;
        self.inner.delete_message(id).await.map_err(Into::into)
    }

    pub async fn set_reaction(&self, message_id: String, emoji: String) -> FfiResult<()> {
        let message_id = parse_required_uuid(&message_id)?;
        self.inner
            .set_reaction(message_id, emoji)
            .await
            .map_err(Into::into)
    }

    pub async fn clear_reaction(&self, message_id: String) -> FfiResult<bool> {
        let message_id = parse_required_uuid(&message_id)?;
        self.inner
            .clear_reaction(message_id)
            .await
            .map_err(Into::into)
    }

    pub async fn rebuild_projections(&self) -> FfiResult<u32> {
        self.inner
            .rebuild_projections()
            .await
            .map(|count| count as u32)
            .map_err(Into::into)
    }

    /// Export a page of signed ops for another linked device.
    pub async fn ops_since_json(&self, after_sequence: i64, limit: u32) -> FfiResult<String> {
        let ops = self
            .inner
            .ops_since(after_sequence, limit.clamp(1, 1000) as usize)
            .await?;
        serde_json::to_string(&ops).map_err(|error| EngineFfiError::Failed {
            message: error.to_string(),
        })
    }

    /// Verify and apply signed ops imported from another linked device.
    pub async fn import_ops_json(&self, json: String) -> FfiResult<u32> {
        let ops: Vec<SignedOp> =
            serde_json::from_str(&json).map_err(|error| EngineFfiError::Failed {
                message: error.to_string(),
            })?;
        self.inner
            .import_ops(ops)
            .await
            .map(|applied| applied as u32)
            .map_err(Into::into)
    }

    /// Subscribe a Kotlin listener to engine events. The listener runs on a
    /// dedicated thread and must dispatch to the main thread itself.
    pub fn subscribe(&self, listener: Box<dyn EngineEventListener>) -> FfiResult<()> {
        let listener: Arc<dyn EngineEventListener> = Arc::from(listener);
        let mut receiver = self.inner.subscribe();
        std::thread::Builder::new()
            .name("intouch-engine-events".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                let Ok(runtime) = runtime else { return };
                runtime.block_on(async move {
                    loop {
                        match receiver.recv().await {
                            Ok(event) => listener.on_event(event.into()),
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                        }
                    }
                });
            })
            .map_err(|error| EngineFfiError::Failed {
                message: error.to_string(),
            })?;
        Ok(())
    }
}

fn parse_uuid(value: Option<String>) -> FfiResult<Option<Uuid>> {
    value
        .filter(|value| !value.trim().is_empty())
        .map(|value| {
            Uuid::parse_str(&value).map_err(|error| EngineFfiError::Failed {
                message: format!("invalid id: {error}"),
            })
        })
        .transpose()
}

fn parse_required_uuid(value: &str) -> FfiResult<Uuid> {
    Uuid::parse_str(value.trim()).map_err(|error| EngineFfiError::Failed {
        message: format!("invalid id: {error}"),
    })
}

fn request_kind_label(kind: SpaceKind) -> &'static str {
    match kind {
        SpaceKind::Community => "community",
        SpaceKind::Agency => "agency",
        SpaceKind::Platform => "platform",
    }
}

/// Keep the unused import list honest if platform DateTime helpers change.
#[allow(dead_code)]
fn _datetime_type_marker(_value: DateTime<Utc>) {}

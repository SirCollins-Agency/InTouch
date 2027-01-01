//! Single-writer engine actor and typed command/event surface.

use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio::time::Instant;
use uuid::Uuid;
use zeroize::Zeroize;

use intouch_core::workflow::{self, SendOutcome, SyncReport};
use intouch_core::{
    Contact, MessageDirection, Profile, PublicIdentity, Space, SpaceKind, SpaceSummary, SpaceView,
    StoredMessage, Vault, VaultPaths,
};

use crate::{EngineError, EngineResult};

const COMMAND_CAPACITY: usize = 64;
const EVENT_CAPACITY: usize = 256;

/// Lifetime policy for an unlocked vault session.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionPolicy {
    /// `None` keeps an interactive foreground session open until explicit lock.
    /// Background/headless callers should always set a short TTL.
    pub ttl_seconds: Option<u64>,
    /// True when the session was opened without an Activity for background work.
    pub headless: bool,
}

impl SessionPolicy {
    pub fn interactive() -> Self {
        Self {
            ttl_seconds: None,
            headless: false,
        }
    }

    pub fn headless(ttl_seconds: u64) -> Self {
        Self {
            ttl_seconds: Some(ttl_seconds.clamp(1, 900)),
            headless: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateIdentityRequest {
    pub paths: PathBuf,
    pub passphrase: String,
    pub handle: String,
    pub display_name: String,
    pub relay_url: Option<String>,
    #[serde(default)]
    pub policy: Option<SessionPolicy>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnlockRequest {
    pub paths: PathBuf,
    pub passphrase: String,
    #[serde(default)]
    pub policy: Option<SessionPolicy>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeadlessUnlockRequest {
    pub paths: PathBuf,
    /// 32-byte vault key unwrapped from the platform Keystore.
    pub key: Vec<u8>,
    /// Short-lived by design. Defaults to 120 seconds and is clamped to 900.
    pub ttl_seconds: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SendMessageRequest {
    pub peer_id: String,
    pub body: String,
    #[serde(default)]
    pub reply_to: Option<Uuid>,
    #[serde(default)]
    pub edit_of: Option<Uuid>,
    #[serde(default)]
    pub forwarded_from: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchRequest {
    pub query: String,
    #[serde(default)]
    pub peer_id: Option<String>,
    #[serde(default = "default_search_limit")]
    pub limit: usize,
}

fn default_search_limit() -> usize {
    50
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateSpaceRequest {
    pub kind: SpaceKind,
    pub name: String,
    pub handle: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub color: Option<String>,
}

/// Snapshot returned after unlocking so a client can render without extra calls.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EngineBootstrap {
    pub version: String,
    pub protocol_version: u32,
    pub identity: PublicIdentity,
    pub profile: Profile,
    pub contacts: Vec<Contact>,
    pub messages: Vec<StoredMessage>,
    pub spaces: Vec<SpaceSummary>,
    pub relay_url: String,
    pub outbox_count: i64,
    pub ops_count: i64,
    pub headless: bool,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineEvent {
    Unlocked {
        identity_id: String,
        headless: bool,
        expires_at: Option<DateTime<Utc>>,
    },
    Locked,
    SessionExpired,
    MessageSent {
        message_id: Uuid,
        peer_id: String,
        delivered: bool,
    },
    MessageEdited {
        message_id: Uuid,
        peer_id: String,
        delivered: bool,
    },
    SyncCompleted {
        received: usize,
        duplicates: usize,
        delivered: usize,
        errors: usize,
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
        ops_replayed: usize,
    },
    OpsImported {
        applied: usize,
    },
}

struct ActiveSession {
    vault: Vault,
    deadline: Option<Instant>,
    expires_at: Option<DateTime<Utc>>,
    headless: bool,
}

impl ActiveSession {
    fn new(vault: Vault, policy: SessionPolicy) -> Self {
        let deadline = policy
            .ttl_seconds
            .map(|seconds| Instant::now() + Duration::from_secs(seconds));
        let expires_at = policy
            .ttl_seconds
            .map(|seconds| Utc::now() + chrono::Duration::seconds(seconds as i64));
        Self {
            vault,
            deadline,
            expires_at,
            headless: policy.headless,
        }
    }

    fn expired(&self) -> bool {
        self.deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
    }
}

type Reply<T> = oneshot::Sender<EngineResult<T>>;

enum Command {
    Create {
        request: CreateIdentityRequest,
        reply: Reply<EngineBootstrap>,
    },
    Unlock {
        request: UnlockRequest,
        reply: Reply<EngineBootstrap>,
    },
    HeadlessUnlock {
        request: HeadlessUnlockRequest,
        reply: Reply<EngineBootstrap>,
    },
    Lock {
        reply: Reply<()>,
    },
    Bootstrap {
        reply: Reply<EngineBootstrap>,
    },
    Send {
        request: SendMessageRequest,
        reply: Reply<SendOutcome>,
    },
    Sync {
        reply: Reply<SyncReport>,
    },
    Search {
        request: SearchRequest,
        reply: Reply<Vec<StoredMessage>>,
    },
    CreateSpace {
        request: CreateSpaceRequest,
        reply: Reply<SpaceView>,
    },
    DeleteMessage {
        id: Uuid,
        reply: Reply<bool>,
    },
    SetReaction {
        message_id: Uuid,
        emoji: String,
        reply: Reply<()>,
    },
    ClearReaction {
        message_id: Uuid,
        reply: Reply<bool>,
    },
    RebuildProjections {
        reply: Reply<usize>,
    },
    OpsSince {
        after_sequence: i64,
        limit: usize,
        reply: Reply<Vec<intouch_core::SignedOp>>,
    },
    ImportOps {
        ops: Vec<intouch_core::SignedOp>,
        reply: Reply<usize>,
    },
    AddContactFromInvite {
        uri: String,
        reply: Reply<Contact>,
    },
}

/// Client-facing async facade over one serialized vault actor.
#[derive(Clone)]
pub struct Engine {
    tx: mpsc::Sender<Command>,
    events: broadcast::Sender<EngineEvent>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// Spawn an isolated engine actor with its own event stream.
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel(COMMAND_CAPACITY);
        let (events, _) = broadcast::channel(EVENT_CAPACITY);
        let actor_events = events.clone();
        // The vault owns a rusqlite connection, which is Send but not Sync. A
        // dedicated current-thread runtime keeps borrowed vault access inside
        // one thread while callers can use any Tokio runtime.
        let _ = std::thread::Builder::new()
            .name("intouch-engine".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("engine runtime");
                runtime.block_on(run_actor(rx, actor_events));
            });
        Self { tx, events }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<EngineEvent> {
        self.events.subscribe()
    }

    async fn call<T>(&self, build: impl FnOnce(Reply<T>) -> Command) -> EngineResult<T> {
        let (reply, response) = oneshot::channel();
        self.tx
            .send(build(reply))
            .await
            .map_err(|_| EngineError::ActorStopped)?;
        response.await.map_err(|_| EngineError::ActorStopped)?
    }

    pub async fn create(&self, request: CreateIdentityRequest) -> EngineResult<EngineBootstrap> {
        self.call(|reply| Command::Create { request, reply }).await
    }

    pub async fn unlock(&self, request: UnlockRequest) -> EngineResult<EngineBootstrap> {
        self.call(|reply| Command::Unlock { request, reply }).await
    }

    /// Open a short-lived headless session from a Keystore-wrapped vault key.
    pub async fn unlock_headless(
        &self,
        request: HeadlessUnlockRequest,
    ) -> EngineResult<EngineBootstrap> {
        self.call(|reply| Command::HeadlessUnlock { request, reply })
            .await
    }

    pub async fn lock(&self) -> EngineResult<()> {
        self.call(|reply| Command::Lock { reply }).await
    }

    pub async fn bootstrap(&self) -> EngineResult<EngineBootstrap> {
        self.call(|reply| Command::Bootstrap { reply }).await
    }

    pub async fn send_message(&self, request: SendMessageRequest) -> EngineResult<SendOutcome> {
        self.call(|reply| Command::Send { request, reply }).await
    }

    pub async fn sync(&self) -> EngineResult<SyncReport> {
        self.call(|reply| Command::Sync { reply }).await
    }

    pub async fn search(&self, request: SearchRequest) -> EngineResult<Vec<StoredMessage>> {
        self.call(|reply| Command::Search { request, reply }).await
    }

    pub async fn create_space(&self, request: CreateSpaceRequest) -> EngineResult<SpaceView> {
        self.call(|reply| Command::CreateSpace { request, reply })
            .await
    }

    pub async fn delete_message(&self, id: Uuid) -> EngineResult<bool> {
        self.call(|reply| Command::DeleteMessage { id, reply })
            .await
    }

    pub async fn set_reaction(&self, message_id: Uuid, emoji: String) -> EngineResult<()> {
        self.call(|reply| Command::SetReaction {
            message_id,
            emoji,
            reply,
        })
        .await
    }

    pub async fn clear_reaction(&self, message_id: Uuid) -> EngineResult<bool> {
        self.call(|reply| Command::ClearReaction { message_id, reply })
            .await
    }

    pub async fn rebuild_projections(&self) -> EngineResult<usize> {
        self.call(|reply| Command::RebuildProjections { reply })
            .await
    }

    pub async fn ops_since(
        &self,
        after_sequence: i64,
        limit: usize,
    ) -> EngineResult<Vec<intouch_core::SignedOp>> {
        self.call(|reply| Command::OpsSince {
            after_sequence,
            limit,
            reply,
        })
        .await
    }

    pub async fn import_ops(&self, ops: Vec<intouch_core::SignedOp>) -> EngineResult<usize> {
        self.call(|reply| Command::ImportOps { ops, reply }).await
    }

    pub async fn add_contact_from_invite(&self, uri: String) -> EngineResult<Contact> {
        self.call(|reply| Command::AddContactFromInvite { uri, reply })
            .await
    }
}

struct Actor {
    active: Option<ActiveSession>,
    events: broadcast::Sender<EngineEvent>,
}

impl Actor {
    fn emit(&self, event: EngineEvent) {
        let _ = self.events.send(event);
    }

    fn expire_if_needed(&mut self) -> bool {
        let expired = self.active.as_ref().is_some_and(ActiveSession::expired);
        if expired {
            self.active = None;
            self.emit(EngineEvent::SessionExpired);
        }
        expired
    }

    fn require_vault(&self) -> EngineResult<&Vault> {
        self.active
            .as_ref()
            .map(|session| &session.vault)
            .ok_or(EngineError::Locked)
    }

    fn require_vault_mut(&mut self) -> EngineResult<&mut Vault> {
        self.active
            .as_mut()
            .map(|session| &mut session.vault)
            .ok_or(EngineError::Locked)
    }

    fn bootstrap(&self) -> EngineResult<EngineBootstrap> {
        let session = self.active.as_ref().ok_or(EngineError::Locked)?;
        let vault = &session.vault;
        Ok(EngineBootstrap {
            version: intouch_core::VERSION.to_string(),
            protocol_version: intouch_core::PROTOCOL_VERSION,
            identity: vault.public_identity(),
            profile: vault.profile()?,
            contacts: vault.list_contacts()?,
            messages: vault.list_messages(None, 500)?,
            spaces: vault.list_space_summaries(vault.identity().id())?,
            relay_url: vault.relay_url()?,
            outbox_count: vault.outbox_count()?,
            ops_count: vault.ops_count()?,
            headless: session.headless,
            expires_at: session.expires_at,
        })
    }

    fn install(&mut self, vault: Vault, policy: SessionPolicy) -> EngineResult<EngineBootstrap> {
        if self.active.is_some() {
            return Err(EngineError::core(intouch_core::Error::Conflict(
                "a vault session is already unlocked in this engine".into(),
            )));
        }
        let session = ActiveSession::new(vault, policy);
        let identity_id = session.vault.identity().id().as_str().to_string();
        let headless = session.headless;
        let expires_at = session.expires_at;
        self.active = Some(session);
        let bootstrap = self.bootstrap()?;
        self.emit(EngineEvent::Unlocked {
            identity_id,
            headless,
            expires_at,
        });
        Ok(bootstrap)
    }
}

async fn run_actor(mut rx: mpsc::Receiver<Command>, events: broadcast::Sender<EngineEvent>) {
    let mut actor = Actor {
        active: None,
        events,
    };
    loop {
        if actor.expire_if_needed() {
            // fall through and wait for the next command
        }
        let deadline = actor.active.as_ref().and_then(|session| session.deadline);
        tokio::select! {
            command = rx.recv() => {
                let Some(command) = command else { break; };
                handle_command(&mut actor, command).await;
            }
            _ = wait_until(deadline) => {
                actor.expire_if_needed();
            }
        }
    }
}

async fn wait_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending::<()>().await,
    }
}

async fn handle_command(actor: &mut Actor, command: Command) {
    if actor.expire_if_needed() {
        // Commands that only report lock state still get a clean Locked error.
    }
    match command {
        Command::Create { request, reply } => {
            let policy = request.policy.unwrap_or_else(SessionPolicy::interactive);
            let paths = VaultPaths::new(request.paths);
            let result = Vault::create(
                paths,
                &request.passphrase,
                &request.handle,
                &request.display_name,
            )
            .map_err(EngineError::from)
            .and_then(|vault| {
                if let Some(relay) = request.relay_url.filter(|value| !value.trim().is_empty()) {
                    vault.set_relay_url(&relay)?;
                }
                actor.install(vault, policy)
            });
            let _ = reply.send(result);
        }
        Command::Unlock { request, reply } => {
            let policy = request.policy.unwrap_or_else(SessionPolicy::interactive);
            let result = Vault::open(VaultPaths::new(request.paths), &request.passphrase)
                .map_err(EngineError::from)
                .and_then(|vault| actor.install(vault, policy));
            let _ = reply.send(result);
        }
        Command::HeadlessUnlock { request, reply } => {
            let mut key = request.key;
            let paths = VaultPaths::new(request.paths);
            let opened = Vault::open_with_key(paths, &key);
            key.zeroize();
            let policy = SessionPolicy::headless(request.ttl_seconds.unwrap_or(120));
            let result = opened
                .map_err(EngineError::from)
                .and_then(|vault| actor.install(vault, policy));
            let _ = reply.send(result);
        }
        Command::Lock { reply } => {
            actor.active = None;
            actor.emit(EngineEvent::Locked);
            let _ = reply.send(Ok(()));
        }
        Command::Bootstrap { reply } => {
            let _ = reply.send(actor.bootstrap());
        }
        Command::Send { request, reply } => {
            let result = {
                let vault = match actor.require_vault() {
                    Ok(vault) => vault,
                    Err(error) => {
                        let _ = reply.send(Err(error));
                        return;
                    }
                };
                send_request(vault, &request).await
            };
            match result {
                Ok(outcome) => {
                    let event = if request.edit_of.is_some() {
                        EngineEvent::MessageEdited {
                            message_id: request.edit_of.unwrap_or(outcome.message.id),
                            peer_id: outcome.message.peer_id.as_str().to_string(),
                            delivered: outcome.delivered,
                        }
                    } else {
                        EngineEvent::MessageSent {
                            message_id: outcome.message.id,
                            peer_id: outcome.message.peer_id.as_str().to_string(),
                            delivered: outcome.delivered,
                        }
                    };
                    let _ = reply.send(Ok(outcome));
                    actor.emit(event);
                }
                Err(error) => {
                    let _ = reply.send(Err(error));
                }
            }
        }
        Command::Sync { reply } => {
            let result = {
                let vault = match actor.require_vault() {
                    Ok(vault) => vault,
                    Err(error) => {
                        let _ = reply.send(Err(error));
                        return;
                    }
                };
                workflow::sync_vault(vault).await
            };
            match result {
                Ok(report) => {
                    actor.emit(EngineEvent::SyncCompleted {
                        received: report.received,
                        duplicates: report.duplicates,
                        delivered: report.delivered,
                        errors: report.errors.len(),
                    });
                    let _ = reply.send(Ok(report));
                }
                Err(error) => {
                    let _ = reply.send(Err(error.into()));
                }
            }
        }
        Command::Search { request, reply } => {
            let result = (|| -> EngineResult<Vec<StoredMessage>> {
                let vault = actor.require_vault()?;
                let mut hits = vault.search_messages(&request.query, request.limit.max(1))?;
                if let Some(peer_id) = request.peer_id.as_deref() {
                    hits.retain(|message| message.peer_id.as_str() == peer_id);
                }
                Ok(hits)
            })();
            let _ = reply.send(result);
        }
        Command::CreateSpace { request, reply } => {
            let result = (|| -> EngineResult<SpaceView> {
                let vault = actor.require_vault_mut()?;
                let space = Space::new(
                    request.kind,
                    &request.name,
                    &request.handle,
                    &request.description,
                    vault.identity(),
                    request.color.as_deref(),
                )?;
                vault.save_space(&space)?;
                Ok(space.view_for(vault.identity().id()))
            })();
            if let Ok(view) = &result {
                actor.emit(EngineEvent::SpaceCreated {
                    space_id: view.id.clone(),
                    owner_id: view.owner_id.as_str().to_string(),
                });
            }
            let _ = reply.send(result);
        }
        Command::DeleteMessage { id, reply } => {
            let result = (|| -> EngineResult<bool> {
                let vault = actor.require_vault()?;
                Ok(vault.delete_message(id)?)
            })();
            let _ = reply.send(result);
        }
        Command::SetReaction {
            message_id,
            emoji,
            reply,
        } => {
            let result = (|| -> EngineResult<()> {
                let vault = actor.require_vault()?;
                vault.set_reaction(message_id, &emoji)?;
                Ok(())
            })();
            let _ = reply.send(result);
        }
        Command::ClearReaction { message_id, reply } => {
            let result = (|| -> EngineResult<bool> {
                let vault = actor.require_vault()?;
                Ok(vault.clear_reaction(message_id)?)
            })();
            let _ = reply.send(result);
        }
        Command::RebuildProjections { reply } => {
            let result = (|| -> EngineResult<usize> {
                let vault = actor.require_vault()?;
                Ok(vault.rebuild_projections()?)
            })();
            match result {
                Ok(count) => {
                    actor.emit(EngineEvent::ProjectionRebuilt {
                        ops_replayed: count,
                    });
                    let _ = reply.send(Ok(count));
                }
                Err(error) => {
                    let _ = reply.send(Err(error));
                }
            }
        }
        Command::OpsSince {
            after_sequence,
            limit,
            reply,
        } => {
            let result = (|| -> EngineResult<Vec<intouch_core::SignedOp>> {
                let vault = actor.require_vault()?;
                Ok(vault.ops_since(after_sequence, limit)?)
            })();
            let _ = reply.send(result);
        }
        Command::ImportOps { ops, reply } => {
            let result = (|| -> EngineResult<usize> {
                let vault = actor.require_vault()?;
                Ok(vault.import_ops(&ops)?)
            })();
            match result {
                Ok(applied) => {
                    actor.emit(EngineEvent::OpsImported { applied });
                    let _ = reply.send(Ok(applied));
                }
                Err(error) => {
                    let _ = reply.send(Err(error));
                }
            }
        }
        Command::AddContactFromInvite { uri, reply } => {
            let result = (|| -> EngineResult<Contact> {
                let vault = actor.require_vault()?;
                let invite = intouch_core::Invite::from_uri(&uri)?;
                Ok(vault.add_invite(&invite)?)
            })();
            match result {
                Ok(contact) => {
                    actor.emit(EngineEvent::ContactAdded {
                        contact_id: contact.id.as_str().to_string(),
                        handle: contact.handle.clone(),
                    });
                    let _ = reply.send(Ok(contact));
                }
                Err(error) => {
                    let _ = reply.send(Err(error));
                }
            }
        }
    }
}

async fn send_request(vault: &Vault, request: &SendMessageRequest) -> EngineResult<SendOutcome> {
    let body = request.body.trim_end();
    if body.trim().is_empty() {
        return Err(EngineError::core(intouch_core::Error::InvalidEnvelope(
            "message cannot be empty".into(),
        )));
    }
    let peer = intouch_core::IdentityId::parse(request.peer_id.clone())?;
    let contact = vault.contact_by_id(&peer)?.ok_or_else(|| {
        EngineError::core(intouch_core::Error::NotFound("contact not found".into()))
    })?;
    if let Some(target) = request.edit_of {
        return Ok(workflow::edit_message(vault, &contact, target, body, None).await?);
    }
    if request.forwarded_from.is_some() {
        return Ok(workflow::forward_message(
            vault,
            &contact,
            body,
            request.forwarded_from.as_deref(),
            None,
        )
        .await?);
    }
    Ok(workflow::send_message_with_reply(vault, &contact, body, request.reply_to, None).await?)
}

/// Small helper for clients that want the direction marker without importing
/// the core workflow module directly.
pub fn direction_symbol(direction: MessageDirection) -> &'static str {
    workflow::direction_symbol(direction)
}

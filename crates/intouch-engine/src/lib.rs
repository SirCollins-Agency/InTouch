//! Typed client engine for InTouch.
//!
//! `intouch-core` owns pure protocol, cryptography and vault semantics. This
//! crate wraps a vault in a single-writer command actor, exposes an async Rust
//! API plus a typed event stream, and provides transport/discovery adapters
//! (relay today, iroh/PKARR ports for runtimes that supply them).

pub mod adapters;
pub mod engine;
pub mod media;
pub mod push;

#[cfg(feature = "uniffi")]
pub mod uniffi_api;

#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!();

pub use adapters::{
    FallbackDiscovery, FallbackTransport, InMemoryIrohBridge, InMemoryPkarrBackend, IrohBridge,
    IrohTransport, PkarrBackend, PkarrDiscovery, RelayTransport,
};
pub use engine::{
    CreateIdentityRequest, CreateSpaceRequest, Engine, EngineBootstrap, EngineEvent,
    HeadlessUnlockRequest, SearchRequest, SendMessageRequest, SessionPolicy, UnlockRequest,
    direction_symbol,
};
pub use intouch_core::{Error as CoreError, IdentityId, SignedOp};
pub use media::{
    BlobStore, FallbackBlobStore, InMemoryIrohBlobs, IrohBlobBridge, IrohBlobStore, LocalBlobStore,
    MemoryBlobStore, StoredMedia, load_media, store_media,
};
pub use push::{MemoryPushAdapter, PushAdapter, run_push_sync_loop, validate_registration};

use thiserror::Error;

/// Errors returned by engine commands.
#[derive(Debug, Error)]
pub enum EngineError {
    /// No vault session is currently unlocked (or the short-lived session
    /// expired and its key material was zeroized).
    #[error("vault is locked")]
    Locked,

    /// The engine actor stopped accepting commands.
    #[error("engine actor stopped")]
    ActorStopped,

    /// Error raised by the core domain layer.
    #[error(transparent)]
    Core(#[from] intouch_core::Error),
}

impl EngineError {
    pub fn core(error: intouch_core::Error) -> Self {
        Self::Core(error)
    }

    pub fn from_core(error: intouch_core::Error) -> Self {
        Self::Core(error)
    }
}

impl From<EngineError> for intouch_core::Error {
    fn from(error: EngineError) -> Self {
        match error {
            EngineError::Core(error) => error,
            EngineError::Locked => intouch_core::Error::Vault("vault is locked".into()),
            EngineError::ActorStopped => intouch_core::Error::Vault("engine actor stopped".into()),
        }
    }
}

/// Result alias for engine operations.
pub type EngineResult<T> = std::result::Result<T, EngineError>;

//! Event-driven push wake-ups (UnifiedPush-only).
//!
//! A push wake-up is a content-free [`intouch_core::PushHint`]. The runtime
//! waits on the adapter's wake stream and runs a sync; it never polls the
//! network or Kademlia/DH table while idle. The product policy allows
//! UnifiedPush distributors only — no FCM code path exists.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use intouch_core::protocol::BoxFuture;
use intouch_core::{Error, IdentityId, PushHint, PushPolicy, Result, UnifiedPushRegistration};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::{Engine, EngineError};

/// Platform push adapter contract. Implementations bridge the UnifiedPush
/// distributor's callbacks into `next_wake`; registration never includes
/// message content or keys.
pub trait PushAdapter: Send + Sync {
    fn register<'a>(
        &'a self,
        registration: &'a UnifiedPushRegistration,
    ) -> BoxFuture<'a, Result<()>>;
    fn unregister<'a>(&'a self, instance: &'a str) -> BoxFuture<'a, Result<()>>;
    /// Wait for the next wake hint. `Ok(None)` means the adapter shut down.
    fn next_wake<'a>(&'a self) -> BoxFuture<'a, Result<Option<PushHint>>>;
}

/// In-memory adapter for tests and local harnesses. Hints are queued by the
/// test/distributor and delivered one at a time.
pub struct MemoryPushAdapter {
    sender: UnboundedSender<PushHint>,
    receiver: tokio::sync::Mutex<Option<UnboundedReceiver<PushHint>>>,
    registrations: Mutex<Vec<UnifiedPushRegistration>>,
}

impl MemoryPushAdapter {
    pub fn new() -> (Arc<Self>, UnboundedSender<PushHint>) {
        let (sender, receiver) = unbounded_channel();
        let adapter = Arc::new(Self {
            sender,
            receiver: tokio::sync::Mutex::new(Some(receiver)),
            registrations: Mutex::new(Vec::new()),
        });
        (adapter.clone(), adapter.sender.clone())
    }

    pub fn registrations(&self) -> Vec<UnifiedPushRegistration> {
        self.registrations
            .lock()
            .map(|items| items.clone())
            .unwrap_or_default()
    }
}

impl PushAdapter for MemoryPushAdapter {
    fn register<'a>(
        &'a self,
        registration: &'a UnifiedPushRegistration,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            if registration.endpoint.is_empty() {
                return Err(Error::InvalidEnvelope("empty push endpoint".into()));
            }
            let mut registrations = self
                .registrations
                .lock()
                .map_err(|_| Error::Relay("push adapter lock poisoned".into()))?;
            registrations.retain(|item| item.instance != registration.instance);
            registrations.push(registration.clone());
            Ok(())
        })
    }

    fn unregister<'a>(&'a self, instance: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let mut registrations = self
                .registrations
                .lock()
                .map_err(|_| Error::Relay("push adapter lock poisoned".into()))?;
            registrations.retain(|item| item.instance != instance);
            Ok(())
        })
    }

    fn next_wake<'a>(&'a self) -> BoxFuture<'a, Result<Option<PushHint>>> {
        Box::pin(async move {
            let mut guard = self.receiver.lock().await;
            let Some(receiver) = guard.as_mut() else {
                return Ok(None);
            };
            Ok(receiver.recv().await)
        })
    }
}

/// Runs the wake→verify→sync loop. Designed to be spawned inside a
/// short-lived headless session; the caller owns `stop` and flips it when the
/// session expires or the app locks.
pub async fn run_push_sync_loop(
    engine: Engine,
    adapter: Arc<dyn PushAdapter>,
    identity_id: IdentityId,
    stop: Arc<AtomicBool>,
) -> std::result::Result<(), EngineError> {
    if !PushPolicy::current().allows_fcm() {
        // Explicit product decision: only UnifiedPush adapters are accepted.
        debug_assert!(matches!(PushPolicy::current(), PushPolicy::UnifiedPushOnly));
    }
    while !stop.load(Ordering::Relaxed) {
        let hint = match adapter.next_wake().await {
            Ok(Some(hint)) => hint,
            Ok(None) => break,
            Err(Error::NotFound(_)) => continue,
            Err(error) => return Err(EngineError::Core(error)),
        };
        if hint.verify_for(&identity_id, Utc::now()).is_err() {
            // Invalid, stale or misaddressed hints are ignored: they are not
            // authenticated content and can never grant access.
            continue;
        }
        let _ = engine.sync().await?;
    }
    Ok(())
}

/// Validate an incoming UnifiedPush endpoint before passing it to a distributor
/// connector. Rejects plaintext remote endpoints and the FCM policy.
pub fn validate_registration(
    instance: &str,
    endpoint: &str,
) -> std::result::Result<UnifiedPushRegistration, EngineError> {
    if PushPolicy::current().allows_fcm() {
        return Err(EngineError::Core(Error::InvalidEnvelope(
            "FCM is disabled by the UnifiedPush-only policy".into(),
        )));
    }
    UnifiedPushRegistration::new(instance, endpoint).map_err(EngineError::Core)
}

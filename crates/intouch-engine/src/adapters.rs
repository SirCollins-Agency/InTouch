//! Transport, discovery and endpoint adapters.
//!
//! The relay adapter is fully wired to [`intouch_core::RelayClient`]. Iroh and
//! PKARR are represented as object-safe ports with deterministic in-memory
//! implementations for tests and a fallback router, so higher layers can depend
//! on them without baking in a relay assumption. A real iroh runtime can be
//! plugged into [`IrohBridge`] without changing the engine or vault.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use intouch_core::protocol::{BoxFuture, DirectoryDiscovery, MessageTransport};
use intouch_core::{
    DirectoryRecord, Envelope, Error, Identity, IdentityId, RelayClient, Result, ShortLink,
};

/// Relay-backed transport and discovery adapter.
#[derive(Clone)]
pub struct RelayTransport {
    client: RelayClient,
}

impl RelayTransport {
    pub fn new(base_url: &str) -> Result<Self> {
        Ok(Self {
            client: RelayClient::new(base_url)?,
        })
    }

    pub fn from_client(client: RelayClient) -> Self {
        Self { client }
    }

    pub fn base_url(&self) -> &str {
        self.client.base_url()
    }

    pub fn client(&self) -> &RelayClient {
        &self.client
    }

    pub async fn shorten(
        &self,
        identity: &Identity,
        kind: &str,
        payload: &str,
        expires_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<ShortLink> {
        self.client
            .shorten(identity, kind, payload, expires_at)
            .await
    }

    pub async fn resolve_short(&self, link: &str) -> Result<ShortLink> {
        self.client.resolve_short(link).await
    }

    pub async fn put_blob(&self, identity: &Identity, id: &str, bytes: Vec<u8>) -> Result<()> {
        self.client.put_blob(identity, id, bytes).await
    }

    pub async fn get_blob(&self, id: &str) -> Result<Vec<u8>> {
        self.client.get_blob(id).await
    }
}

impl MessageTransport for RelayTransport {
    fn post_envelope<'a>(&'a self, envelope: &'a Envelope) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { self.client.post_envelope(envelope).await })
    }

    fn fetch_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
    ) -> BoxFuture<'a, Result<Vec<Envelope>>> {
        Box::pin(async move { self.client.fetch(identity).await })
    }

    fn ack_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
        ids: Vec<String>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { self.client.ack(identity, ids).await })
    }
}

impl DirectoryDiscovery for RelayTransport {
    fn resolve<'a>(&'a self, handle: &'a str) -> BoxFuture<'a, Result<Option<DirectoryRecord>>> {
        Box::pin(async move { self.client.resolve_directory(handle).await })
    }

    fn publish<'a>(&'a self, record: &'a DirectoryRecord) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { self.client.publish_directory(record).await })
    }
}

/// Port a production iroh endpoint runtime implements. Methods operate on
/// already-sealed envelopes so transport code never sees plaintext.
pub trait IrohBridge: Send + Sync {
    fn post_envelope<'a>(&'a self, envelope: &'a Envelope) -> BoxFuture<'a, Result<()>>;
    fn fetch_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
    ) -> BoxFuture<'a, Result<Vec<Envelope>>>;
    fn ack_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
        ids: Vec<String>,
    ) -> BoxFuture<'a, Result<()>>;
}

/// Iroh transport adapter driven by an injected endpoint bridge.
#[derive(Clone)]
pub struct IrohTransport<B> {
    bridge: B,
}

impl<B: IrohBridge> IrohTransport<B> {
    pub fn new(bridge: B) -> Self {
        Self { bridge }
    }

    pub fn bridge(&self) -> &B {
        &self.bridge
    }
}

impl<B: IrohBridge> MessageTransport for IrohTransport<B> {
    fn post_envelope<'a>(&'a self, envelope: &'a Envelope) -> BoxFuture<'a, Result<()>> {
        self.bridge.post_envelope(envelope)
    }

    fn fetch_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
    ) -> BoxFuture<'a, Result<Vec<Envelope>>> {
        self.bridge.fetch_envelopes(identity)
    }

    fn ack_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
        ids: Vec<String>,
    ) -> BoxFuture<'a, Result<()>> {
        self.bridge.ack_envelopes(identity, ids)
    }
}

/// Deterministic in-process bridge used by tests and local integration
/// harnesses. It preserves envelope signatures and never exposes plaintext.
#[derive(Clone, Default)]
pub struct InMemoryIrohBridge {
    queues: Arc<Mutex<HashMap<String, Vec<Envelope>>>>,
}

impl IrohBridge for InMemoryIrohBridge {
    fn post_envelope<'a>(&'a self, envelope: &'a Envelope) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            envelope.verify()?;
            let mut queues = self
                .queues
                .lock()
                .map_err(|_| Error::Relay("iroh bridge lock poisoned".into()))?;
            queues
                .entry(envelope.recipient_id().as_str().to_string())
                .or_default()
                .push(envelope.clone());
            Ok(())
        })
    }

    fn fetch_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
    ) -> BoxFuture<'a, Result<Vec<Envelope>>> {
        Box::pin(async move {
            let queues = self
                .queues
                .lock()
                .map_err(|_| Error::Relay("iroh bridge lock poisoned".into()))?;
            Ok(queues
                .get(identity.id().as_str())
                .cloned()
                .unwrap_or_default())
        })
    }

    fn ack_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
        ids: Vec<String>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let mut queues = self
                .queues
                .lock()
                .map_err(|_| Error::Relay("iroh bridge lock poisoned".into()))?;
            if let Some(queue) = queues.get_mut(identity.id().as_str()) {
                queue.retain(|envelope| !ids.iter().any(|id| id == &envelope.id().to_string()));
            }
            Ok(())
        })
    }
}

/// Try a preferred transport and fall back to the relay when it fails.
#[derive(Clone)]
pub struct FallbackTransport<P, F> {
    primary: P,
    fallback: F,
}

impl<P, F> FallbackTransport<P, F> {
    pub fn new(primary: P, fallback: F) -> Self {
        Self { primary, fallback }
    }
}

impl<P: MessageTransport + Sync, F: MessageTransport + Sync> MessageTransport
    for FallbackTransport<P, F>
{
    fn post_envelope<'a>(&'a self, envelope: &'a Envelope) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match self.primary.post_envelope(envelope).await {
                Ok(()) => Ok(()),
                Err(_) => self.fallback.post_envelope(envelope).await,
            }
        })
    }

    fn fetch_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
    ) -> BoxFuture<'a, Result<Vec<Envelope>>> {
        Box::pin(async move {
            match self.primary.fetch_envelopes(identity).await {
                Ok(envelopes) if !envelopes.is_empty() => Ok(envelopes),
                Ok(_) => self.fallback.fetch_envelopes(identity).await,
                Err(_) => self.fallback.fetch_envelopes(identity).await,
            }
        })
    }

    fn ack_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
        ids: Vec<String>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match self.primary.ack_envelopes(identity, ids.clone()).await {
                Ok(()) => Ok(()),
                Err(_) => self.fallback.ack_envelopes(identity, ids).await,
            }
        })
    }
}

/// Minimal backend contract for a PKARR-compatible signed packet store.
///
/// Real deployments use an Ed25519-keyed BEP44/DNS backend; the memory backend
/// below makes local discovery deterministic without network I/O. Records are
/// always verified by [`DirectoryRecord::verify`] before being returned.
pub trait PkarrBackend: Send + Sync {
    fn get<'a>(&'a self, identity: &'a IdentityId) -> BoxFuture<'a, Result<Option<Vec<u8>>>>;
    fn put<'a>(&'a self, identity: &'a IdentityId, packet: Vec<u8>) -> BoxFuture<'a, Result<()>>;
    fn lookup_handle<'a>(&'a self, handle: &'a str) -> BoxFuture<'a, Result<Option<IdentityId>>>;
    fn index_handle<'a>(
        &'a self,
        handle: &'a str,
        identity: &'a IdentityId,
    ) -> BoxFuture<'a, Result<()>>;
}

#[derive(Clone, Default)]
pub struct InMemoryPkarrBackend {
    records: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    handles: Arc<Mutex<HashMap<String, String>>>,
}

impl PkarrBackend for InMemoryPkarrBackend {
    fn get<'a>(&'a self, identity: &'a IdentityId) -> BoxFuture<'a, Result<Option<Vec<u8>>>> {
        Box::pin(async move {
            let records = self
                .records
                .lock()
                .map_err(|_| Error::Relay("pkarr store lock poisoned".into()))?;
            Ok(records.get(identity.as_str()).cloned())
        })
    }

    fn put<'a>(&'a self, identity: &'a IdentityId, packet: Vec<u8>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let mut records = self
                .records
                .lock()
                .map_err(|_| Error::Relay("pkarr store lock poisoned".into()))?;
            records.insert(identity.as_str().to_string(), packet);
            Ok(())
        })
    }

    fn lookup_handle<'a>(&'a self, handle: &'a str) -> BoxFuture<'a, Result<Option<IdentityId>>> {
        Box::pin(async move {
            let handles = self
                .handles
                .lock()
                .map_err(|_| Error::Relay("pkarr index lock poisoned".into()))?;
            let Some(identity) = handles.get(handle) else {
                return Ok(None);
            };
            Ok(Some(IdentityId::parse(identity.clone())?))
        })
    }

    fn index_handle<'a>(
        &'a self,
        handle: &'a str,
        identity: &'a IdentityId,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let mut handles = self
                .handles
                .lock()
                .map_err(|_| Error::Relay("pkarr index lock poisoned".into()))?;
            handles.insert(handle.to_string(), identity.as_str().to_string());
            Ok(())
        })
    }
}

/// Discovery adapter that publishes signed directory records to a PKARR
/// backend and resolves handles through its signed handle index.
#[derive(Clone)]
pub struct PkarrDiscovery<B> {
    backend: B,
}

impl<B: PkarrBackend> PkarrDiscovery<B> {
    pub fn new(backend: B) -> Self {
        Self { backend }
    }
}

impl<B: PkarrBackend> DirectoryDiscovery for PkarrDiscovery<B> {
    fn resolve<'a>(&'a self, handle: &'a str) -> BoxFuture<'a, Result<Option<DirectoryRecord>>> {
        Box::pin(async move {
            let canonical = intouch_core::identity::validate_handle(handle)?;
            let Some(identity) = self.backend.lookup_handle(&canonical).await? else {
                return Ok(None);
            };
            let Some(bytes) = self.backend.get(&identity).await? else {
                return Ok(None);
            };
            let record: DirectoryRecord = serde_json::from_slice(&bytes)?;
            record.verify()?;
            if record.handle != canonical || record.identity_id != identity.as_str() {
                return Err(Error::Relay(
                    "PKARR record does not match the handle index".into(),
                ));
            }
            if !record.listed {
                return Ok(None);
            }
            Ok(Some(record))
        })
    }

    fn publish<'a>(&'a self, record: &'a DirectoryRecord) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            record.verify()?;
            let identity = IdentityId::parse(record.identity_id.clone())?;
            let packet = serde_json::to_vec(record)?;
            self.backend.put(&identity, packet).await?;
            self.backend.index_handle(&record.handle, &identity).await?;
            Ok(())
        })
    }
}

/// Try PKARR discovery first, then fall back to the relay directory.
#[derive(Clone)]
pub struct FallbackDiscovery<P, F> {
    primary: P,
    fallback: F,
}

impl<P, F> FallbackDiscovery<P, F> {
    pub fn new(primary: P, fallback: F) -> Self {
        Self { primary, fallback }
    }
}

impl<P: DirectoryDiscovery + Sync, F: DirectoryDiscovery + Sync> DirectoryDiscovery
    for FallbackDiscovery<P, F>
{
    fn resolve<'a>(&'a self, handle: &'a str) -> BoxFuture<'a, Result<Option<DirectoryRecord>>> {
        Box::pin(async move {
            match self.primary.resolve(handle).await {
                Ok(Some(record)) => Ok(Some(record)),
                Ok(None) | Err(_) => self.fallback.resolve(handle).await,
            }
        })
    }

    fn publish<'a>(&'a self, record: &'a DirectoryRecord) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match self.primary.publish(record).await {
                Ok(()) => Ok(()),
                Err(_) => self.fallback.publish(record).await,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use intouch_core::Identity;
    use intouch_core::Invite;

    #[tokio::test]
    async fn iroh_port_and_fallback_preserve_envelopes() {
        let alice = Identity::new("alice", "Alice").unwrap();
        let bob = Identity::new("bob", "Bob").unwrap();
        let invite = Invite::create(&bob, "http://127.0.0.1:8788", 24).unwrap();
        let bob_contact = invite.contact().unwrap();
        let envelope = Envelope::seal(&alice, &bob_contact, "over iroh port").unwrap();

        let iroh = IrohTransport::new(InMemoryIrohBridge::default());
        iroh.post_envelope(&envelope).await.unwrap();
        let fetched = iroh.fetch_envelopes(&bob).await.unwrap();
        assert_eq!(fetched.len(), 1);
        assert_eq!(fetched[0].open(&bob).unwrap(), "over iroh port");
        iroh.ack_envelopes(&bob, vec![envelope.id().to_string()])
            .await
            .unwrap();
        assert!(iroh.fetch_envelopes(&bob).await.unwrap().is_empty());

        let relay = RelayTransport::new("http://127.0.0.1:8788").unwrap();
        let fallback = FallbackTransport::new(iroh, relay);
        // Primary accepts fresh envelopes; routing remains transparent.
        fallback.post_envelope(&envelope).await.unwrap();
    }

    #[tokio::test]
    async fn pkarr_discovery_verifies_and_resolves_signed_records() {
        let identity = Identity::new("ada", "Ada Lovelace").unwrap();
        let mut record = DirectoryRecord::new(&identity, "https://relay.example", true).unwrap();
        record.sign(&identity).unwrap();

        let discovery = PkarrDiscovery::new(InMemoryPkarrBackend::default());
        discovery.publish(&record).await.unwrap();
        let resolved = discovery.resolve("@ada").await.unwrap().expect("record");
        assert_eq!(resolved.identity_id, identity.id().as_str());
        assert_eq!(resolved.handle, "@ada");
    }
}

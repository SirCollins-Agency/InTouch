//! Versioned protocol descriptors and transport/discovery port seams.
//!
//! v0.4 keeps the encrypted envelope wire format backwards compatible with
//! v0.3 while introducing explicit version negotiation and hexagonal ports.
//! Application workflows depend on these small traits, not on the concrete
//! relay HTTP client, so a future iroh/QUIC transport or MLS group protocol can
//! be added as another compile-time adapter without touching store or UI code.

use std::future::Future;
use std::pin::Pin;

use serde::{Deserialize, Serialize};

use crate::directory::DirectoryRecord;
use crate::envelope::{ENVELOPE_VERSION, Envelope};
use crate::error::Result;
use crate::identity::Identity;
use crate::relay_client::RelayInfo;

/// Envelope formats this build can verify and decrypt.
pub const SUPPORTED_ENVELOPE_VERSIONS: &[u32] = &[ENVELOPE_VERSION];
/// Highest envelope format emitted by default.
pub const CURRENT_ENVELOPE_VERSION: u32 = ENVELOPE_VERSION;

/// Boxed future used by object-safe async ports.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Capability flags advertised during protocol negotiation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    #[serde(default)]
    pub structured_messages: bool,
    #[serde(default)]
    pub reply_context: bool,
    #[serde(default)]
    pub signed_relay_writes: bool,
    #[serde(default)]
    pub space_channels: bool,
    #[serde(default)]
    pub file_transfer: bool,
    #[serde(default)]
    pub mls_groups: bool,
}

impl Capabilities {
    /// Capabilities implemented by this build's core protocol.
    pub fn current() -> Self {
        Self {
            structured_messages: true,
            reply_context: true,
            signed_relay_writes: true,
            space_channels: true,
            file_transfer: true,
            // MLS adapter is planned for the next protocol stage. The flag is
            // advertised only when the crate is compiled with that adapter.
            mls_groups: false,
        }
    }
}

/// Public description of a client or relay protocol surface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolDescriptor {
    pub protocol_version: u32,
    pub envelope_versions: Vec<u32>,
    pub capabilities: Capabilities,
}

impl ProtocolDescriptor {
    pub fn current() -> Self {
        Self {
            protocol_version: crate::PROTOCOL_VERSION,
            envelope_versions: SUPPORTED_ENVELOPE_VERSIONS.to_vec(),
            capabilities: Capabilities::current(),
        }
    }

    pub fn supports_envelope(&self, version: u32) -> bool {
        self.envelope_versions.contains(&version)
    }

    /// Validate that a remote peer/relay speaks at least one shared envelope version.
    pub fn ensure_compatible(&self, remote: &RelayInfo) -> Result<()> {
        let version = remote.protocol_version;
        if version == 0 {
            return Err(crate::Error::UnsupportedVersion(version));
        }
        // A relay advertising protocol >= 2 is a v0.4 relay. Older v1 relays
        // remain usable for envelopes (without signed blob/shorten writes).
        if version > crate::PROTOCOL_VERSION {
            return Err(crate::Error::UnsupportedVersion(version));
        }
        Ok(())
    }
}

/// Transport port for opaque encrypted envelopes and encrypted blobs.
///
/// Implementations must be transport-agnostic from the workflow's point of
/// view: relay HTTP today, iroh QUIC/gossip or another store-and-forward
/// mechanism later.
pub trait MessageTransport {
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

/// Discovery port for signed handle records.
pub trait DirectoryDiscovery {
    fn resolve<'a>(&'a self, handle: &'a str) -> BoxFuture<'a, Result<Option<DirectoryRecord>>>;
    fn publish<'a>(&'a self, record: &'a DirectoryRecord) -> BoxFuture<'a, Result<()>>;
}

impl MessageTransport for crate::relay_client::RelayClient {
    fn post_envelope<'a>(&'a self, envelope: &'a Envelope) -> BoxFuture<'a, Result<()>> {
        Box::pin(
            async move { crate::relay_client::RelayClient::post_envelope(self, envelope).await },
        )
    }

    fn fetch_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
    ) -> BoxFuture<'a, Result<Vec<Envelope>>> {
        Box::pin(async move { self.fetch(identity).await })
    }

    fn ack_envelopes<'a>(
        &'a self,
        identity: &'a Identity,
        ids: Vec<String>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { self.ack(identity, ids).await })
    }
}

impl DirectoryDiscovery for crate::relay_client::RelayClient {
    fn resolve<'a>(&'a self, handle: &'a str) -> BoxFuture<'a, Result<Option<DirectoryRecord>>> {
        Box::pin(async move { self.resolve_directory(handle).await })
    }

    fn publish<'a>(&'a self, record: &'a DirectoryRecord) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { self.publish_directory(record).await })
    }
}

/// Minimal storage port used by higher-level Space ingestion code.
///
/// The SQLCipher vault implements this in [`crate::store::Vault`]; tests may
/// provide in-memory implementations without linking SQLite.
pub trait SpaceStore {
    fn is_space_member(&self, space_id: &str, identity: &crate::IdentityId) -> Result<bool>;
}

impl SpaceStore for crate::store::Vault {
    fn is_space_member(&self, space_id: &str, identity: &crate::IdentityId) -> Result<bool> {
        Ok(self
            .load_space(space_id)?
            .map(|space| space.is_member(identity))
            .unwrap_or(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_round_trips_and_advertises_current_envelope() {
        let descriptor = ProtocolDescriptor::current();
        assert!(descriptor.supports_envelope(CURRENT_ENVELOPE_VERSION));
        let encoded = serde_json::to_string(&descriptor).unwrap();
        let decoded: ProtocolDescriptor = serde_json::from_str(&encoded).unwrap();
        assert_eq!(descriptor, decoded);
    }

    #[test]
    fn future_relay_protocol_is_rejected() {
        let remote = RelayInfo {
            name: "future".into(),
            version: "9.0.0".into(),
            protocol_version: crate::PROTOCOL_VERSION + 1,
            max_envelope_bytes: 1,
            max_blob_bytes: 1,
            max_envelopes_per_recipient: 1,
        };
        assert!(
            ProtocolDescriptor::current()
                .ensure_compatible(&remote)
                .is_err()
        );
    }
}

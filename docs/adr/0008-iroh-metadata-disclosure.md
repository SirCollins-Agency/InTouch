# ADR 0008 — iroh/PKARR transports and metadata disclosure

**Status:** Accepted for adapter seams; production iroh runtime dependency pending.

## Context

The roadmap adds iroh QUIC/gossip transport and PKARR discovery with the relay as
fallback. iroh is not a metadata-free anonymity network: direct QUIC connections
expose IP/port relationships, path discovery may use relay servers, and PKARR
signed DNS/packet lookups can expose which identity/handle is being resolved to
DNS resolvers or DHT nodes. Users deserve explicit disclosure rather than a
"decentralized = private" claim.

## Decision

- Keep transport/discovery behind `MessageTransport`, `DirectoryDiscovery`,
  `IrohBridge`, and `PkarrBackend` ports. The engine includes deterministic
  in-memory implementations and fallback routers, and `RelayTransport` remains
  the fallback.
- Transport code only ever handles already-sealed envelopes and encrypted
  blobs; iroh/PKARR never see plaintext or vault keys.
- No idle Kademlia/DHT polling: discovery happens only on user action, invite
  resolution, or event-driven sync hints.
- Publish these disclosures in the app/docs before enabling the production iroh
  runtime:
  - **IP addresses and timing:** direct iroh peers learn each other's IP address
    and traffic timing; relays see the same when direct paths fail.
  - **PKARR/DNS queries:** resolving a handle or identity reveals the queried
    key/handle to DNS/DHT infrastructure; do not treat PKARR as hidden.
  - **Fallback relay:** when iroh is unavailable, encrypted envelopes and
    routing metadata flow through the configured HTTPS relay under its retention
    policy.
  - **Mitigation:** users can keep the default relay-only mode, rotate relay
    origins, or run their own iroh relay/PKARR/DNS infrastructure. The engine
    must not enable background DHT crawling.
- Real iroh/PKARR crates are gated adapters because they could not be fetched
  into this workspace's offline cache; the in-memory bridges are tested and the
  seams are stable for drop-in implementations.

## Consequences

- The architecture is ready for iroh/PKARR without introducing hidden metadata
  behavior or battery-draining background discovery today.

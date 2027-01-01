# ADR 0005 — Shared engine facade, typed UniFFI boundary and signed op-log

**Status:** Accepted for the v0.6 foundation slice.

## Context

`intouch-core` correctly owns protocol, cryptography, MLS seams, ratchets, envelope
formats, vault storage and the existing workflow helpers. Android reaches it through
`intouch-jni`, a single JSON `execute` entry point. That kept the first product rings
fast to ship, but it couples clients to hand-maintained JSON shapes and makes a second
platform, background delivery and projection rebuilds harder than they need to be.

The product roadmap now needs a stable client boundary, a durable source of truth for
edits/reactions/receipts, and event-driven delivery that does not drain the battery.

## Decision

Split the Rust side into two layers:

- **`intouch-core`** stays pure domain logic: identities, crypto, MLS/ratchet primitives,
  envelopes, storage schema, the signed op-log reducer, and FTS indexes. It has no
  network runtime, Android, UI or notification assumptions.
- **`intouch-engine`** becomes the client-facing facade. It owns an async `Engine`, a
  single serialized SQLite writer, typed commands and an event stream. Commands start
  with `send_message`, `sync`, `search` and `create_space`, then grow to reactions,
  receipts, media and calls. Events carry typed message, delivery, sync and presence
  updates so UI state is a projection of engine events rather than ad-hoc refreshes.
- Transport and platform pieces sit behind adapters: `RelayTransport`, `IrohTransport`,
  `PkarrDiscovery`, `MlsStore`, plus a push adapter. The relay remains the fallback
  transport, not an assumption baked into storage or UI.
- UniFFI 0.33 exposes the facade with Kotlin bindings first and Swift once the Kotlin
  surface is stable. The existing `intouch-jni` JSON bridge stays operational during
  migration; operations move to typed calls one by one until Compose screens no longer
  depend on JSON.

### Signed op-log and projections

Schema v4 starts the migration path with additive edit/forward projection columns and
outbox-to-message mapping. The next foundation slice adds a signed `ops` table and a
deterministic reducer:

- Every mutation (message, edit, delete/tombstone, reaction, receipt, profile/space
  change) is recorded as a signed, canonically encoded operation with a stable id,
  author, sequence/clock and causal reference.
- `messages`, reactions and unread counts become projections derived from `ops`.
  Writers append an op and apply the same reducer transactionally under one SQLite
  writer, so live state and rebuilds cannot drift.
- `rebuild_projections()` replays `ops` into empty projection tables; FTS5 indexes are
  rebuilt and verified against the projection. Tests cover crash replay, idempotent
  dedupe, out-of-order/duplicate ops and FTS rebuild equivalence.
- Headless unlock loads the Keystore-wrapped key without an Activity, creates only a
  short-lived process/session with a strict expiry and zeroizes keys on lock/eviction.
  Background work receives only the minimum capabilities needed for sync/push.

## Delivery order

1. `intouch-engine` facade, typed UniFFI 0.33 boundary, single-writer event stream,
   signed `ops` reducer, `rebuild_projections()` and FTS5 rebuild tests.
2. iroh + PKARR discovery, relay fallback policy and absolute, reliable invite links/QR.
3. Push (FCM or a documented UnifiedPush-only decision), media/iroh-blobs, photo and
   voice-note messages.
4. Recovery, device linking and multi-device sync.
5. OpenMLS + vodozemac integration and durable reactions, edits and delivery/read
   receipts.
6. LiveKit voice/video stages and release hardening.

## Budgets and operational prerequisites

- **APK size:** record delta in every PR; keep local vector glyphs instead of pulling
  `material-icons-extended`, and measure UniFFI/JNI binding size before removing the
  JSON bridge.
- **Battery:** event-driven wake-ups only. No idle Kademlia/DHT polling; push or relay
  hints schedule sync, and background sessions expire aggressively.
- **Infrastructure decisions required before claiming out-of-box delivery:**
  a real public HTTPS `DEFAULT_RELAY_URL` (today it is `http://127.0.0.1:8788`),
  a push project (FCM) or an explicit UnifiedPush-only product decision, and a published
  disclosure of iroh relay/DNS metadata exposure.

## Consequences

- Clients gain typed, testable APIs and a single event source; migration can proceed
  without breaking v0.5 vaults or the existing JNI bridge.
- The core becomes easier to embed on iOS and in headless sync workers.
- Until the engine, ops reducer and public relay/push infrastructure land, v0.5 remains
  a local-first client with relay fallback and no production default delivery claim.

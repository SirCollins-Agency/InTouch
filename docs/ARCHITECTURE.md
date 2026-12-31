# InTouch v0.4 — Architecture

**Status:** Ring 0, Ring 1 core and Ring 2 surface implemented; protocol v2 trust seams
**Blueprint:** [InTouch Blueprint v0.0.1](BLUEPRINT.md)  
**Release:** 0.4.0 (product milestone v0.4)

## 1. Scope

v0.4 is the current InTouch milestone. It keeps the local-first, cryptographically
verifiable core, signs the remaining shared relay writes, hardens Space ingestion and
outbox delivery, and rebuilds the conversation surface around reply context, drafts and
search:

1. Create a personal Ed25519/X25519 identity.
2. Store the identity, profile, contacts, messages and Spaces in a SQLCipher vault.
3. Reopen that vault with a Keystore-wrapped key behind biometric or device-credential
   auth, falling back to the passphrase.
4. Issue signed `intouch://` invitations, relay short links and QR matrices.
5. Seal messages and files with ephemeral X25519 keys and XChaCha20-Poly1305.
6. Transfer files up to 8 MiB as opaque, digest-verified relay blobs.
7. Publish and resolve opt-in signed `@handle` directory records.
8. Queue envelopes at a store-and-forward relay, fetch, verify, decrypt and acknowledge.
9. Run Spaces with roles, channels, announcements, events and resources.
10. Use the same vault from a CLI or the native Android app (Rust core over JNI).
11. Negotiate protocol version 2 and expose transport-agnostic ports for future
    transport, discovery and group-protocol adapters.

v0.4 deliberately does not claim to be the complete InTouch product. Direct iroh
peer-to-peer transport, a true PKARR/DHT backend, MLS group messaging, voice/video,
multi-device sync, an iOS client and the QVAC intelligence layer remain ahead. The
architectural boundaries are designed so those capabilities can be added without
replacing the identity, envelope or storage foundations.

### Protocol v2 seams

`intouch-core::protocol` exposes `ProtocolDescriptor`, `Capabilities`, and the
`MessageTransport`, `DirectoryDiscovery` and `SpaceStore` ports. `RelayClient`
implements the first two as compile-time adapters; the workflow and storage code depend
on the domain types rather than transport details, so an iroh/QUIC or PKARR adapter can
be added later. Relay descriptors advertising a protocol version newer than this build
are rejected. `intouch-core::canonical` provides deterministic sorted-key JSON and
domain-separated signing bytes; `intouch-core::relay_auth` defines signed blob-upload
and short-link authorization records. Envelope and invitation wire versions remain `1`,
so v0.3 peers and relays keep working.

## 2. System shape

```text
┌──────────────────────────────┐        ┌──────────────────────────────┐
│  Native Android app          │        │  Another InTouch client      │
│  (Kotlin + Compose)          │        │  (CLI / Android)             │
│  └─ JNI → intouch-core       │        └──────────────┬───────────────┘
└──────────────┬───────────────┘                       │
               │ signed + encrypted envelopes          │
               ▼                                       ▼
        ┌─────────────────────────────────────────────────────┐
        │              intouch-relay (HTTP/SQLite)            │
        │         opaque store-and-forward mailbox            │
        └─────────────────────────────────────────────────────┘

Local vault: vault.json (salt) + intouch.db (SQLCipher)
Shared core: intouch-core (Rust) — used by CLI, relay tooling, and mobile JNI
```

The relay is a delivery convenience, not a trust authority. It cannot decrypt message bodies or forge sender signatures. It can observe routing metadata (sender identifier, recipient identifier, timestamps and envelope size) and can drop or delay envelopes. Those limitations are documented in the [threat model](THREAT_MODEL.md).

## 3. Crates

| Crate | Responsibility |
|---|---|
| `intouch-core` | Identity, key handling, invitations, envelopes, SQLCipher vault, relay client |
| `intouch-cli` | `intouch` command-line client |
| `intouch-jni` | JNI bridge exposing the core to the Android app |
| `intouch-relay` | Store-and-forward HTTP relay with signed fetch/ack requests |

The shared core is intentionally free of UI and platform assumptions. The Android app calls it through `intouch-jni` (a single JSON `execute` entry point) so the same crypto/storage rules apply on every client. A future iOS client can use the same core through UniFFI/FFI.

## 4. Identity

An InTouch identity contains:

- An Ed25519 signing key.
- An X25519 static encryption key.
- A canonical `@handle`.
- A display name.
- A creation timestamp.

The public identifier is derived from the Ed25519 public key:

```text
itk1 + base32(ed25519_public_key)
```

The identifier is self-certifying: any peer can verify that a claimed identifier belongs to the signing key. The X25519 encryption key is published in the signed invitation.

### Key storage

All secret keys live inside the SQLCipher vault. The vault file itself (`vault.json`) contains only the Argon2id salt, KDF identifier, version and creation time. The database key is derived from the user's passphrase with Argon2id and is never written to disk.

## 5. Invitations

An invitation is a signed, expiring capability document:

```json
{
  "payload": {
    "version": 1,
    "id": "itk1…",
    "handle": "@alice",
    "display_name": "Alice",
    "signing_key": "base64…",
    "encryption_key": "base64…",
    "relay_url": "https://relay.example",
    "issued_at": "2026-12-10T…Z",
    "expires_at": "2026-12-17T…Z",
    "nonce": "base64…"
  },
  "signature": "base64…"
}
```

The signature covers a domain-separated canonical serialization of the payload. `intouch contact add` verifies:

- the protocol version,
- the expiry and issue time,
- canonical handle form,
- the identifier-to-signing-key binding,
- the Ed25519 signature,
- the X25519 encryption key encoding,
- the relay URL scheme and host.

Only then is the contact written to the vault.

Invitation links are `intouch://invite/<base64url-json>`. They are bearer capabilities: anyone who obtains a valid, unexpired link can initiate contact. Treat them like a phone number or an invitation card, not a password.

## 6. Message envelope

A message is an opaque, signed envelope:

```json
{
  "header": {
    "version": 1,
    "id": "uuid",
    "sender_id": "itk1…",
    "sender_handle": "@alice",
    "sender_signing_key": "base64…",
    "sender_encryption_key": "base64…",
    "recipient_id": "itk1…",
    "created_at": "…",
    "content_type": "text/plain; charset=utf-8",
    "ephemeral_key": "base64…"
  },
  "nonce": "base64…",
  "ciphertext": "base64…",
  "signature": "base64…"
}
```

### Sealing

1. Generate a fresh ephemeral X25519 key pair for the message.
2. Perform X25519 with the recipient's published encryption key.
3. Derive a 256-bit AEAD key with HKDF-SHA256. The salt binds the message ID, ephemeral key, sender signing key and recipient encryption key.
4. Encrypt the UTF-8 message with XChaCha20-Poly1305 using a fresh 24-byte nonce.
5. Use the canonical header as AEAD associated data.
6. Sign the canonical `{header, nonce, ciphertext}` structure with the sender's Ed25519 key.

### Opening

1. Verify the sender identifier matches the sender signing key.
2. Verify the Ed25519 signature over the envelope.
3. Reject envelopes addressed to a different identity.
4. Perform X25519 with the local encryption key and the envelope's ephemeral key.
5. Re-derive the AEAD key and verify/decrypt the ciphertext.
6. Deduplicate by envelope UUID before storing.

Per-message ephemeral keys provide limited forward secrecy against later compromise of the ephemeral secret, but the recipient's static X25519 key is long-lived. v0.4 does not yet implement a double ratchet, MLS or post-compromise security. Those are Ring 2 requirements.

## 7. Local vault

`rusqlite` is built with `bundled-sqlcipher-vendored-openssl`. The database is encrypted with a 256-bit Argon2id-derived key. The schema contains:

- `identity` — one local identity, including encrypted secret keys.
- `contacts` — verified contact profiles and their advertised relay.
- `messages` — plaintext bodies, optional reply context and envelope metadata, protected by SQLCipher.
- `outbox` — encrypted envelopes pending delivery, with attempts, last error and next-attempt scheduling.
- `spaces` / `space_messages` — Space definitions and per-channel history.
- `meta` — schema and relay configuration.

Schema migrations are additive and idempotent (current schema version `3`, adding
`messages.reply_to` and `outbox.next_attempt_at` from older vaults); a vault written by
a newer schema version is rejected rather than opened speculatively. `vault.json`
records the KDF identifier and parameter version and rejects unknown values.

The vault is local-first: reading messages, browsing contacts and composing envelopes work without a network. Delivery and synchronization require a reachable relay.

The Android client never writes the passphrase anywhere. Quick unlock stores only an
AES-GCM wrapping of the 256-bit vault key; the wrapping key is generated inside the
Android Keystore and released after `BIOMETRIC_STRONG` or device-credential auth. If
the biometric enrolment changes, the wrapped key fails to unwrap and the gate falls
back to the passphrase.

## 8. Relay

`intouch-relay` is an HTTP service with a SQLite queue. It exposes:

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/health` | Liveness |
| `GET` | `/v1/info` | Version and limits |
| `POST` | `/v1/envelopes` | Accept a signed envelope |
| `POST` | `/v1/fetch` | Return envelopes for a signed fetch request |
| `POST` | `/v1/ack` | Delete acknowledged envelope IDs |
| `POST` | `/v1/shorten` | Create a signed, expiring short link |
| `GET` | `/v1/s/{code}` | Resolve a short link payload |
| `PUT` | `/v1/blobs/{id}` | Store one opaque encrypted file blob (signed authorization) |
| `GET` | `/v1/blobs/{id}` | Fetch a blob by its random identifier |
| `PUT` | `/v1/users/{handle}` | Publish a signed handle record (first-come pin) |
| `GET` | `/v1/users/{handle}` | Resolve the current signed record |

Blobs are ciphertext only, expire after 30 days and are capped at 8 MiB by default.
Blob uploads require an `x-intouch-blob-auth` Ed25519 authorization bound to the blob
identifier, ciphertext digest and size, with a timestamp, expiry and single-use nonce;
short-link creation sends a similarly signed `ShortenAuth` record. The relay verifies
these before writing and applies per-identity rate limits to envelope, blob and
short-link writes. Handle records are signed `DirectoryRecord`s (v2 canonical JSON or
legacy v1); the relay pins a new handle first-come, requires updates to come from the
same identity and to be newer, and never inspects the profile. Posting requires a valid
envelope signature. Fetch and acknowledgement requests are signed by the recipient's
Ed25519 key, include a timestamp and nonce, and are protected against replay within a
ten-minute window. The relay stores only the opaque JSON envelope; message contents are
already encrypted.

## 9. Clients

### CLI

`intouch` provides `init`, `whoami`, `invite`, `contact add|list`, `send`, `sync`, `messages`, `relay set|show`, `export` and `doctor`.

### Android (native)

The v0.4 mobile client lives in `mobile/` and is a native Android app: Kotlin + Jetpack Compose (Material 3), no WebView and no web runtime. The Rust core is compiled as `libintouch_jni.so` and called through a single JNI `execute(json)` boundary; the UI never implements cryptography.

Design direction (real-world craft references, applied natively):
- **Signal / WhatsApp** — conversation clarity, message-bubble legibility, obvious delivery/queued state, low-friction compose.
- **iMessage** — calm hierarchy, confident spacing, and a polished default feel.
- **Linear** — typographic discipline, restrained chrome, purposeful color.
- **Airbnb / Material 3** — warmth, accessibility, motion with meaning, and touch-first ergonomics.

The vault is stored in app-private storage (`files/vault/`) and protected by the same
Argon2id + SQLCipher scheme as the CLI.

First run shows three welcome slides and a one-time coach-mark tour; the tour anchors
to live Home landmarks. The gate resumes the remembered identity, unlocks
automatically through quick unlock when available, and otherwise asks for the
passphrase. Conversations support persistent per-contact drafts, in-thread search,
reply previews, delivery/queued/failed metadata, local-only delete, emoji trays and
encrypted file attachments through the system file picker; the recipient opens or
saves files through a `FileProvider`. Space channels share the emoji composer and
jumbo-emoji presentation. While the vault is unlocked the app polls quietly every 45
seconds and raises a local notification only when new messages arrive while it is in
the background.

## 10. Deferred by design

| Capability | Status | Intended ring |
|---|---|---|
| Direct iroh QUIC transport | Relay transport only; `MessageTransport` port ready | Ring 1 (deferred) |
| PKARR / Mainline DHT discovery | Signed relay directory; `DirectoryDiscovery` port ready | Ring 1 (deferred) |
| Encrypted file transfer | **v0.3** — 8 MiB sealed blobs; signed upload auth **v0.4** | Ring 1 |
| Device management | Keystore quick unlock, device details, reset | Ring 1 |
| Basic notifications | **v0.3** — foreground polling + local notification | Ring 1 |
| Identity verification | **v0.3** — safety numbers; key export | Ring 1 |
| MLS group messaging | Per-member envelope fan-out; `SpaceStore` port ready | Ring 2 |
| Voice / video / broadcast | Modelled, not live | Ring 2 |
| Spaces, roles, delegation | **v0.2**; ingestion hardening **v0.4** | Ring 2 |
| Android client (native, Kotlin/Compose) | **v0.4** conversation surface | Ring 0/1 |
| iOS client (native Swift) | Not yet | Ring 1–2 |
| QVAC intelligence | Adapter seam only (`IntelligenceAdapter`); no models ship | Ring 3 |
| Key rotation and recovery | No rotation; passphrase recovery only | Ring 1 (partial) |

### Intelligence seam

`IntelligenceAdapter` (Kotlin) is the only contract the UI will use for optional AI. v0.4 ships `NoIntelligence`, so messaging never depends on a model. Ring 3 installs a QVAC-backed adapter behind `Intelligence.install(...)`, with on-demand model downloads and per-capability consent. See [ADR 0004](adr/0004-qvac-intelligence-adapter.md).

## 11. Design rules

- The relay is never trusted with plaintext or secret keys.
- UI code never invents cryptographic operations; it calls the shared core.
- Authorization is checked at the operation boundary, not by hiding UI controls.
- Metadata minimization is a continuing requirement, not a solved property.
- Protocol changes require versioning and documented migration.
- Security-sensitive changes require review and tests for tampering, replay and wrong-recipient behavior.

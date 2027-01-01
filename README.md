# InTouch v0.5

**Connect. Communicate. Collaborate. Coordinate.**

InTouch is a local-first, end-to-end encrypted messenger and Spaces platform for
Android, with a Rust systems core, a CLI and a store-and-forward relay. It implements
the Ring 0 foundation, the Ring 1 core and identity surface, and the Ring 2 Space
engine of the
[InTouch Blueprint v0.0.1](https://github.com/SirCollins-Agency/InTouch/blob/main/docs/BLUEPRINT.md).

## Download

### [⬇️ Download APK — InTouch v0.5 for Android](https://github.com/SirCollins-Agency/InTouch/releases/download/v0.5.0/InTouch-v0.5.0-android.apk)

Android 8.0+ · dual-ABI (32- and 64-bit ARM) · signed with the InTouch distribution key · [SHA-256 checksum](https://github.com/SirCollins-Agency/InTouch/releases/download/v0.5.0/InTouch-v0.5.0-android.apk.sha256)

The APK is published on the [v0.5.0 release](https://github.com/SirCollins-Agency/InTouch/releases/tag/v0.5.0)
and on the [InTouch download page](https://sircollins-agency.github.io/InTouch/). Allow
"install unknown apps" for your browser or file manager, then sideload it — there is no
store involved.

## Highlights

- **Trust spine (v0.4)** — protocol v2 negotiation, canonical signing, signed blob and
  short-link writes with nonce/timestamp/digest binding, directory v2 signatures,
  hardened Space ingestion and outbox backoff with poison-envelope quarantine. Clean
  transport/discovery/storage ports are ready for iroh, PKARR or OpenMLS adapters.
- **Conversation craft (v0.4)** — persistent per-contact drafts, in-thread search with
  highlighted matches, reply context, date grouping, scroll-to-latest, clear delivery
  states, local delete, quick emoji tray, jumbo emoji messages and lightweight custom
  vector icons.
- **Effortless re-entry** — three welcome slides, a one-time coach-mark tour, and
  biometric quick unlock that reopens the same vault without the passphrase. The
  passphrase stays the only recovery path and is never stored.
- **Ring 1 complete** — encrypted file transfer up to 8 MiB, an opt-in signed handle
  directory, local notifications, safety-number verification and a clean reset flow.
- **Turquoise Tide design** — a serene turquoise palette (`#2DD4BF`) with iris, mint and
  amber support tones, built for calm contrast in dark and light.
- **Structured profiles** — avatar, cover picture, presence, status, pronouns, location,
  bio, clickable links and ordered links in one deliberate, editable profile card.
- **Avatar & cover studio** — initials, solid, gradient or photo avatars and covers with
  shared in-app zoom and pan framing. Photos stay in app-private storage.
- **Short links and QR** — compact `intouch://i/` capabilities, `…/s/Ab3kP9xQ` relay
  links and on-device QR matrices. Links are always absolute, shareable, accessible and
  fall back to copying instead of dead-ending.
- **Conversation review (v0.5)** — edit your own messages with an encrypted replacement
  envelope, forward with provenance, reply, copy and delete locally, with accessible
  action bars and live-region feedback.
- **Spaces (Ring 2)** — communities, agencies and platforms with roles, channels,
  announcements, events, resources, boundaries and signed invitations.
- **Sealed Space conversation** — every Space message is an ordinary signed envelope
  for each member; the relay sees the same shape as direct traffic.
- **Self-certifying identity** — Ed25519 signing key, X25519 encryption key and an
  `itk1…` identifier derived from the signing key.
- **Encrypted local vault** — SQLCipher with an Argon2id-derived key; identity,
  profile, contacts, messages, Spaces and the outbox in one file.
- **End-to-end encryption** — a fresh X25519 ephemeral key per message, HKDF-SHA256
  and XChaCha20-Poly1305, signed by the sender.
- **Store-and-forward relay** — opaque envelopes, signed fetch/ack and signed
  blob/short-link writes, replay protection, per-identity rate limits and mailbox
  limits, with an optional NATS event stream for operators.
- **Offline-first** — compose and queue messages while the relay is unreachable;
  deliver on the next sync.
- **Native Android app** — Kotlin + Jetpack Compose (Material 3), powered by the Rust
  core over JNI. No WebView, no web runtime.

## Design

The mobile UI is native and built to feel intentional, not generic:

- **Signal/WhatsApp** — conversation clarity, readable bubbles, reply context,
  obvious delivery/queued/failed state and a low-friction composer.
- **iMessage** — calm hierarchy, date separators, grouped rhythm and emoji that feel
  at home.
- **Linear** — typographic discipline, restrained chrome and a compact icon set.
- **Material 3** — accessible, touch-first, motion with meaning.

## Install (CLI / relay)

```sh
# Private repository: a token with Contents: Read is required.
GITHUB_TOKEN=github_pat_... \
  curl -fsSL https://raw.githubusercontent.com/SirCollins-Agency/InTouch/main/install.sh | bash
```

Or build from source:

```sh
cargo build --release --workspace
```

## Quick start

```sh
# 1. Start a relay
intouch-relay --addr 127.0.0.1:8788

# 2. Create an identity (use a long passphrase)
export INTOUCH_PASSPHRASE='correct horse battery staple'
intouch init @alice --name "Alice Example"
intouch whoami

# 3. Invite a contact and exchange links
intouch invite
intouch contact add 'intouch://invite/...'
intouch contact list

# 4. Send, sync and read
intouch send @bob "Hello from InTouch"
intouch sync
intouch messages
```

## Android app

The Android client lives in [`mobile/`](mobile/) (native Kotlin/Compose). It uses the
same `intouch-core` through `intouch-jni`.

```sh
# Prereqs: Android SDK/NDK, Rust Android targets, cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi
cargo install cargo-ndk

# Build the JNI library for both device ABIs
cargo ndk -t arm64-v8a -t armeabi-v7a -o mobile/app/src/main/jniLibs build --profile mobile -p intouch-jni

# Build the APK
cd mobile
./gradlew :app:assembleRelease
# APK: mobile/app/build/outputs/apk/release/app-release.apk
```

Release builds read the distribution keystore from `INTOUCH_KEYSTORE`,
`INTOUCH_KEYSTORE_PASSWORD`, `INTOUCH_KEY_ALIAS` and `INTOUCH_KEY_PASSWORD`; without
them the release variant falls back to the local debug key. The same steps are
available as `fastlane android build` / `fastlane android release` — see
[Distribution](docs/DISTRIBUTION.md).

On-device flow: create/unlock identity → shape your profile → share a short link or QR
→ add a contact → open or create a Space → invite members and talk.

## Relay events (NATS)

Set `INTOUCH_RELAY_NATS_URL=nats://host:4222` to have the relay publish a small event
for each accepted envelope. Events carry identifiers and timestamps only — never
plaintext, keys, handles or message bodies. The publisher is best-effort: when NATS is
unreachable the relay keeps serving mail exactly as before.

## Commands

| Command | Purpose |
|---|---|
| `intouch init <handle>` | Create an identity and encrypted vault |
| `intouch whoami` | Show identity and vault location |
| `intouch invite [--ttl HOURS]` | Create a signed invitation link |
| `intouch contact add <link>` | Verify and add a contact |
| `intouch contact list` | List verified contacts |
| `intouch send <contact> <message>` | Encrypt and send (or queue) a message |
| `intouch sync` | Fetch new mail and flush the outbox |
| `intouch messages [--with <contact>]` | Show recent messages |
| `intouch relay set\|show` | Manage the default relay |
| `intouch export` | Export public vault JSON |
| `intouch doctor` | Check vault, relay and queue health |

Global options: `--home <dir>` (or `INTOUCH_HOME`), `--passphrase` (prefer prompt or
`INTOUCH_PASSPHRASE`).

Relay options: `--addr`, `--db`, `--max-envelope-bytes`, `--max-envelopes`, each with
an `INTOUCH_RELAY_*` environment variable. NATS is enabled with
`INTOUCH_RELAY_NATS_URL`.

## Docker

```sh
docker run --rm -p 8788:8788 -v intouch-relay-data:/data \
  -e INTOUCH_RELAY_NATS_URL=nats://nats:4222 \
  ghcr.io/sircollins-agency/intouch-relay:v0.5.0
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [v0.5 release notes](docs/releases/v0.5.0.md)
- [Roadmap implementation status](docs/ROADMAP_STATUS.md)
- [v0.4 release notes](docs/releases/v0.4.0.md)
- [v0.3 release notes](docs/releases/v0.3.0.md)
- [v0.01 foundation notes](docs/V0.01.md)
- [Threat model](docs/THREAT_MODEL.md)
- [Distribution](docs/DISTRIBUTION.md)
- [Blueprint](docs/BLUEPRINT.md)
- [Security policy](SECURITY.md)
- [ADR 0004 — QVAC intelligence adapter](docs/adr/0004-qvac-intelligence-adapter.md)
- [ADR 0005 — Shared engine and op-log](docs/adr/0005-shared-engine-and-oplog.md)

## Status and scope

InTouch is being built in rings. v0.1 delivered the Ring 0 foundation; v0.2 delivered
Ring 2, Spaces and real-time coordination; v0.3 closed the Ring 1 core with encrypted
files, handle discovery, notifications, verification and biometric quick unlock; v0.4
added the trust spine (protocol v2 seams, signed relay writes, hardened Space ingestion
and delivery) and a rebuilt conversation surface; v0.5 adds message edit/forward,
universal avatar and cover framing, resilient links and the Turquoise Tide design.
v0.5 also ships the shared
engine/UniFFI facade, signed op-log v5 with rebuildable projections and FTS5, short-lived
headless unlock, content-addressed media storage, signed device-link sync bundles and
transport/discovery/push/group/call ports with local fallbacks. Production iroh/PKARR
runtimes, OpenMLS/vodozemac adapters, the LiveKit token bridge, the UnifiedPush
distributor connector and a native iOS client remain planned; see
[docs/ROADMAP_STATUS.md](docs/ROADMAP_STATUS.md). On-device intelligence (QVAC) is
Ring 3: the adapter seam exists, but no models ship. See
[ARCHITECTURE.md](docs/ARCHITECTURE.md) §10 for the deferred-work table.

## Security

InTouch v0.5 is a working product, not a finished secure messenger. Read the
[threat model](docs/THREAT_MODEL.md) before relying on it for sensitive communication,
and report vulnerabilities privately per [SECURITY.md](SECURITY.md).

## License

Proprietary. © OneOrigin. All rights reserved.

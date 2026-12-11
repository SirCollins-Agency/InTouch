# InTouch v0.01

**Connect. Communicate. Collaborate. Coordinate.**

This is the first executable InTouch foundation: a local-first, end-to-end encrypted, one-to-one messaging loop with a Rust systems core, a CLI, a native Android app, and a store-and-forward relay. It implements the identity, envelope and storage layers of the [InTouch Blueprint v0.0.1](https://github.com/SirCollins-Agency/InTouch/blob/main/docs/BLUEPRINT.md) in Rust.

## Download

**Android 8.0+ (64-bit and 32-bit ARM) — [InTouch v0.01 APK](https://github.com/SirCollins-Agency/InTouch/releases/download/v0.1.0/InTouch-v0.1.0-android.apk)** · signed with the InTouch distribution key.

The APK is published on the [v0.1.0 release](https://github.com/SirCollins-Agency/InTouch/releases/tag/v0.1.0) beside its
`.sha256` checksum. Allow "install unknown apps" for your browser or file manager,
then sideload it — there is no store involved.

## Highlights

- **Self-certifying identity** — Ed25519 signing key, X25519 encryption key and an `itk1…` identifier derived from the signing key.
- **Encrypted local vault** — SQLCipher with an Argon2id-derived key; identity, contacts, messages and outbox in one file.
- **Signed invitations** — expiring `intouch://invite/...` capability links that are verified before a contact is stored.
- **End-to-end encryption** — a fresh X25519 ephemeral key per message, HKDF-SHA256 and XChaCha20-Poly1305, signed by the sender.
- **Store-and-forward relay** — opaque envelopes, signed fetch/ack, replay protection and mailbox limits.
- **Offline-first** — compose and queue messages while the relay is unreachable; deliver on the next sync.
- **Native Android app** — Kotlin + Jetpack Compose (Material 3), powered by the Rust core over JNI. No WebView, no web runtime.

## Design

The mobile UI is native and built to feel intentional, not generic:

- **Signal/WhatsApp** — conversation clarity, readable bubbles, obvious delivery/queued state.
- **iMessage** — calm hierarchy and polish.
- **Linear** — typographic discipline and restrained chrome.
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

The Android client lives in [`mobile/`](mobile/) (native Kotlin/Compose). It uses the same `intouch-core` via `intouch-jni`.

```sh
# Prereqs: Android SDK/NDK, Rust Android targets, cargo-ndk
rustup target add aarch64-linux-android
cargo install cargo-ndk

# Build the JNI library for the device ABI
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

On-device flow: create/unlock identity → create invite → share `intouch://` link → add contact → send/sync.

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

Global options: `--home <dir>` (or `INTOUCH_HOME`), `--passphrase` (prefer prompt or `INTOUCH_PASSPHRASE`).

Relay options: `--addr`, `--db`, `--max-envelope-bytes`, `--max-envelopes`, each with an `INTOUCH_RELAY_*` environment variable.

## Docker

```sh
docker run --rm -p 8788:8788 -v intouch-relay-data:/data \
  ghcr.io/sircollins-agency/intouch-relay:v0.1.0
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [v0.01 release notes](docs/V0.01.md)
- [Threat model](docs/THREAT_MODEL.md)
- [Distribution](docs/DISTRIBUTION.md)
- [Blueprint](docs/BLUEPRINT.md)
- [Security policy](SECURITY.md)
- [ADR 0004 — QVAC intelligence adapter](docs/adr/0004-qvac-intelligence-adapter.md)

## Status and scope

InTouch is being built in rings. v0.01 is the Ring 0 foundation. Direct iroh transport, PKARR discovery, MLS group messaging, Spaces, media, multi-device sync and a native iOS client are planned but not included. On-device intelligence (QVAC) is Ring 3: v0.01 defines the adapter seam but ships no models. See [ARCHITECTURE.md](docs/ARCHITECTURE.md) §10 for the deferred-work table.

## Security

InTouch v0.01 is a foundation, not a finished secure messenger. Read the [threat model](docs/THREAT_MODEL.md) before relying on it for sensitive communication, and report vulnerabilities privately per [SECURITY.md](SECURITY.md).

## License

Proprietary. © OneOrigin. All rights reserved.

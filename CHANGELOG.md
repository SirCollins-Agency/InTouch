# Changelog

All notable changes to InTouch are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses semantic versioning for releases, with blueprint-aligned product milestones (v0.01, v0.02, …).

## [0.1.0] — 2026-12-11

Product milestone: **InTouch v0.01 — Foundation**.

### Added

- Rust workspace with `intouch-core`, `intouch-cli` and `intouch-relay`.
- Ed25519 identity with X25519 encryption keys and self-certifying `itk1…` identifiers.
- Signed, expiring `intouch://invite/...` capability links with full verification.
- End-to-end encrypted envelopes: per-message ephemeral X25519, HKDF-SHA256, XChaCha20-Poly1305, Ed25519 signatures, tamper and wrong-recipient rejection.
- SQLCipher vault with Argon2id passphrase KDF, secure file permissions and JSON export.
- Store-and-forward relay with signed fetch/ack, replay protection, body limits and per-recipient mailbox caps.
- Offline outbox with retry through `intouch sync`.
- CLI: `init`, `whoami`, `invite`, `contact add|list`, `send`, `sync`, `messages`, `relay set|show`, `export`, `doctor`.
- Native Android app (Kotlin + Jetpack Compose, Material 3) with Rust core over JNI — no WebView, no web runtime.
- Optional intelligence seam (`IntelligenceAdapter`) per blueprint §10; v0.01 ships no models, and messaging never depends on AI (ADR 0004).
- Mobile-first UX inspired by best-in-class messaging craft (Signal/WhatsApp conversation clarity, iMessage polish, Linear typography discipline) implemented as native Compose.
- Release workflow for Linux, macOS and Windows archives plus a signed Android APK, each with SHA-256 checksums.
- Distribution keystore held out-of-band and mirrored into repository secrets, so tagged builds are signed without shipping key material.
- fastlane lanes (`test`, `lint`, `build`, `release`, `republish`) that publish to GitHub Releases, with no store dependency.
- Self-contained download page (`site/`) with install steps, checksum and signer fingerprint.
- GHCR relay container plus `Dockerfile` and `docker-compose.yml`.
- `install.sh` with checksum verification and private-release token support.
- CI: formatting, Clippy with warnings denied, and tests on Linux, macOS and Windows.
- Documentation: architecture, v0.01 scope, threat model, distribution guide and ADRs.

### Security

- Relay never receives plaintext or secret keys.
- Android app stores the encrypted vault in app-private storage; no local web API.
- Native UI renders user content as text (no HTML execution surface).
- Vault passphrase can be supplied interactively, through `INTOUCH_PASSPHRASE`, or a hidden CLI flag; interactive input is preferred.

### Known limitations

- No direct peer-to-peer transport, discovery, group messaging, media, multi-device sync, key rotation or an iOS client yet.
- No double-ratchet forward secrecy; static X25519 keys are long-lived.
- Relay metadata (sender, recipient, timing, size) is visible to the operator.
- Handles are not globally unique; identity IDs are authoritative.

## [0.0.1] — 2026-12-10

### Added

- InTouch Blueprint v0.0.1 and repository foundations.
- Initial README, security policy, editor configuration and docs layout.

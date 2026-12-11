# Changelog

All notable changes to InTouch are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses semantic versioning for releases, with blueprint-aligned product milestones (v0.01, v0.02, …).

## [0.2.0] — 2026-12-11

Product milestone: **InTouch v0.2 — Spaces & Presence**.

### Added

- **Lime Signal design system** — lime (`#C8FF4D`) is now the primary colour, with
  iris, mint and amber support tones, green-tinted surfaces, lime rings on avatars
  and lime outgoing message bubbles. The launcher, download page and app chrome
  follow the same palette.
- **Structured profiles** — display name, handle, status, presence (`active`,
  `focus`, `away`, `offline`), pronouns, location, bio and ordered links, stored in
  the encrypted vault and rendered as a layered profile card rather than a form.
- **Avatar studio** — initials, solid or gradient modes plus a real photo avatars
  with in-app zoom/pan framing. Photos are copied into app-private storage; no
  external image loader, no network fetch.
- **Short links and QR invitations** — compact `intouch://i/` capabilities, relay
  hosted `/s/{code}` short links (`POST /v1/shorten`, `GET /v1/s/{code}`), a
  `/s/{code}` landing page that deep-links into the app, and QR matrices rendered
  from the Rust core (`qrcode` crate) instead of a web renderer.
- **Contact and Space link resolution** — `intouch://`, `http(s)://` and short
  links opened from a browser, share sheet or clipboard resolve to the signed
  payload before routing: Space invitations open the join flow, everything else
  opens Add Contact.
- **Spaces (Ring 2)** — community, agency and platform Spaces with owner/admin/
  moderator/member/guest roles, text, announcement and stage channels, channel
  topics, announcements, events, resources, explicit boundaries and signed,
  expiring Space invitations.
- **Space conversation** — per-channel threads persisted in the vault, sealed to
  every member as ordinary signed envelopes (`application/intouch-space+json`),
  with offline queueing and the same sync path as direct messages.
- **Optional NATS event stream** — the relay publishes accepted-envelope
  identifiers and timestamps to NATS over the native text protocol when
  `INTOUCH_RELAY_NATS_URL` is set. It is best-effort, dependency-free and contains
  no plaintext, keys, handles or message bodies.
- **Relay hardening** — short-link codes are opaque and expiring, the landing page
  performs no message handling, and Space membership is never published.
- Parser and JNI surface expanded for profiles, QR, short links, Space views,
  messages and Space actions; bootstrap now returns the profile and Space list.

### Changed

- Android version `0.2.0` (versionCode 2), release workflow derives the APK name
  from Gradle and resolves release notes by tag.
- A home Space rail, Space screen, create/join sheets, presence picker, invite
  sheet and profile editor replace the earlier flat profile sheet.
- README, download page, distribution guide and release notes describe v0.2.

### Security

- Avatars and profile data never leave the device unless the user shares them.
- Short links resolve through the relay but only reveal a signed capability, not
  the Space or the contact behind it.
- Space traffic is indistinguishable from direct traffic to the relay: same
  envelope format, same mailbox rules, same signed fetch/ack.

### Known limitations

- Stage channels are modelled and can be created, but live voice/video is not yet
  implemented.
- No direct peer-to-peer transport, MLS/double-ratchet forward secrecy, media
  messages, multi-device sync or iOS client yet.
- Relay metadata (sender, recipient, timing, size) remains visible to the
  operator; NATS events carry identifiers only and are opt-in.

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

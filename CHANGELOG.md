# Changelog

All notable changes to InTouch are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses semantic versioning for releases, with blueprint-aligned product milestones (v0.01, v0.02, …).

## [0.5.0] — 2027-01-01

Product milestone: **InTouch v0.5 — Turquoise Tide & Message Review**.

### Added

- **Message review and edit/forward** — outgoing messages can be edited in place with
  an encrypted `edit_of` replacement envelope, incoming edits update the local
  projection, and forwarded messages carry a `forwarded_from` provenance label. The
  composer shows editing context, bubbles show edited/forwarded state, and a forward
  picker chooses among verified conversations.
- **Universal avatar & cover studio** — profiles now carry a cover picture alongside the
  avatar, using the same gradient/initials/solid/photo modes, colour choices, zoom and
  pan framing, shared core validation and reusable Android components.
- **Responsive, resilient links** — short-link resolution preserves explicit relay
  ports, short invite/space URLs are made absolute before sharing or QR encoding,
  `http://` links are accepted alongside `https://`, and every visible profile/link
  surface opens safely and copies instead of dead-ending when no app can handle it.
- **Accessible interaction pass** — live-region banners and search counts, labelled
  message actions, emoji and colour swatches with roles/selected state, larger touch
  targets, labelled link rows and avatar/cover descriptions.
- **Schema v4 projection fields** — additive `messages.edit_of`, `messages.forwarded_from`
  and `messages.edited_at` plus `outbox.message_id` mapping so edit delivery retries
  update the original message row. The latest-message query now returns the most recent
  `limit` rows in chronological order instead of the oldest.
- **Relay landing refresh** — turquoise landing page with accessible focus states,
  explicit app-open and copy fallbacks, and absolute short-link generation from request
  origin when no public URL is configured.
- **Engine foundation and signed op-log** — new `intouch-engine` crate provides a
  single-writer async actor, typed commands/events and UniFFI 0.33 Kotlin-ready
  bindings while the JNI JSON bridge remains operational. Vault schema v5 adds
  canonical Ed25519-signed operations, deterministic message/edit/delete/status/reaction
  projections, FTS5 search, `ops_since`/`import_ops`, transactional import and
  `rebuild_projections()` verification.
- **Headless background session** — Android `BackgroundUnlock` Keystore wrapper,
  short-lived `unlock_key_headless` sessions with expiry/zeroization, and a
  UnifiedPush-only receiver with content-free wake hints; idle sync polling removed.
- **Roadmap adapter seams** — content-addressed encrypted media storage with iroh-blobs
  and fallback ports, signed device-link/multi-device sync bundles, iroh/PKARR/relay
  transport-discovery seams, local group-epoch cipher with OpenMLS/vodozemac ports,
  and signed LiveKit call-invite/lifecycle models. ADRs 0006–0008 document the public
  HTTPS relay, UnifiedPush-only and iroh/PKARR metadata decisions.

### Changed

- **Turquoise Tide palette** — turquoise (`#2DD4BF`) replaces lime across Android
  Material themes, launcher artwork, profile/space defaults, relay landing page, site
  and documentation. Dark and light schemes use turquoise-tinted surfaces with iris,
  mint and amber support tones.
- Workspace and Android version `0.5.0` (versionCode 5).
- Profile and Space default accents now `#2DD4BF`.

### Fixed

- `Vault::list_messages` now returns the newest messages for a limit, preventing new
  messages from disappearing out of long conversations and the bootstrap window.
- `RelayClient::resolve_short` keeps an explicit host port when resolving shared links.
- Profile links and websites are clickable with accessibility labels; invite cards are
  tappable to copy and `http://` links are routed from Android intents.
- Relay landing pages no longer auto-redirect; opening the app is a deliberate tap with
  install and copy fallbacks.

### Known limitations

- `DEFAULT_RELAY_URL` still points at localhost for development; a public HTTPS relay
  deployment is required before out-of-box default delivery can be claimed.
- Real iroh/PKARR runtimes, OpenMLS/vodozemac production adapters, the LiveKit token
  bridge and the on-device UnifiedPush distributor connector remain deployment/CI-gated;
  tested ports and local fallbacks ship in their place.
- Android changes in this release were built in CI; local Gradle/APK builds are not
  available in the restricted development container.

## [0.4.0] — 2026-12-31

Product milestone: **InTouch v0.4 — Trust Spine**.

### Added

- **Protocol v2 seams** — protocol descriptor, capability negotiation, canonical JSON
  signing helpers and transport-agnostic `MessageTransport`, `DirectoryDiscovery` and
  `SpaceStore` ports. Relay HTTP remains the current adapter.
- **Signed relay writes** — blob uploads and short-link creation require Ed25519
  authorization records bound to the payload/digest, identity, timestamp, expiry and a
  single-use nonce. The relay verifies signatures and applies per-identity rate limits
  before writing.
- **Directory record v2** — canonical JSON signing covers `updated_at` with future
  timestamp rejection; v1 records remain verifiable read-only.
- **Structured direct messages** — optional reply context travels inside the encrypted
  `application/intouch-message+json` payload; plain messages keep the v1 text content
  type for older clients.
- **Hardened Space ingestion** — sender binding to the signed envelope, role/channel
  and archived checks, announcement permissions, authenticated timestamps and member
  display names.
- **Delivery discipline** — outbox exponential backoff, max-attempt failure, abandoned
  invalid envelopes and sync acknowledgement/quarantine of verified undecryptable
  envelopes.
- **Schema v3 migration** — additive message `reply_to` and outbox `next_attempt_at`
  columns, future-schema rejection, and vault-file KDF identifier/version validation.
- **Conversation rebuild** — persistent drafts, in-thread search with highlighting,
  reply previews, date separators and grouping, scroll-to-latest, delivery/queued/
  failed metadata, copy/reply/delete actions, quick emoji tray, jumbo emoji messages,
  refined attachments and new on-device vector glyphs.
- **Space composer parity** — emoji tray, jumbo emoji rendering and explicit failed or
  queued delivery text in Space channels.
- **Local-only message delete** through core, JNI and the Android UI.

### Changed

- Workspace and Android version `0.4.0` (versionCode 4).
- Protocol version is `2`; envelope and invitation wire versions remain `1`.
- Android conversation and Space screens share the refreshed composer behaviour and
  icon system without adding `material-icons-extended`.

### Security

- Anonymous blob uploads and unsigned short-link creation are rejected by the relay.
- Relay write endpoints are rate-limited per identity; fetch/ack keep replay protection.
- Space payload fields can no longer spoof sender identity or timestamps against the
  signed envelope.
- Outbox and sync no longer retry poison envelopes indefinitely, and invalid queued
  envelopes surface as failed local messages.

### Known limitations

- No OpenMLS, iroh, PKARR/DHT or double-ratchet adapter ships in this release; the
  ports and protocol negotiation are ready for them.
- Durable per-message reaction records are not stored yet; emoji are sent as content.

## [0.3.0] — 2026-12-11

Product milestone: **InTouch v0.3 — Ring 1 & Seamless Entry**.

### Added

- **Seamless entry** — three ultra-concise welcome slides (Seal, Link, Space), a
  one-time three-step coach-mark tour anchored to live Home landmarks, and a rebuilt
  gate that resumes the last identity instead of asking who you are.
- **Quick unlock** — the vault key is wrapped with an AES-GCM key held by the Android
  Keystore and released only after `BIOMETRIC_STRONG` or device-credential auth.
  Automatic on return, with passphrase fallback and an explicit device reset. The
  passphrase is never stored.
- **Encrypted file transfer (Ring 1)** — files up to 8 MiB are sealed with a random
  XChaCha20-Poly1305 key, uploaded to the relay as opaque blobs under random
  identifiers and referenced from the encrypted envelope by key, nonce and BLAKE3
  digest. The digest is verified before a file is opened or written.
- **Handle directory (Ring 1)** — opt-in signed `DirectoryRecord`s (handle, identity,
  public keys, relay, listed flag) published to the relay, pinned first-come,
  withdrawn with a newer unlisted record and verified client-side. Add Contact now
  accepts `@handle`.
- **Basic notifications (Ring 1)** — quiet 45-second polling while the vault is
  unlocked and a local notification only when the app is in the background. No push
  provider and no resident foreground service.
- **Verification and recovery (Ring 1)** — 40-digit safety numbers on every contact,
  exportable vault key, and a clean reset path from the profile sheet.
- **Device surface** — profile sheet shows the local identity, relay and device
  details alongside directory and quick-unlock controls.
- Relay endpoints `PUT/GET /v1/blobs/{id}` (30-day expiry, 8 MiB default cap) and
  `PUT/GET /v1/users/{handle}` with first-come binding and monotonic updates.
- Rust `attachment` and `directory` modules, `send_file`/`fetch_attachment` workflow
  operations, relay client methods and JNI operations for files, directory and
  handle contacts.

### Changed

- The lime palette is deeper and now load-bearing: primary `#B4E82F` (Lime 400) with
  `#9FD31F`, `#7CB013`, `#557A0C` and `#E4F7BE`, applied to the Android theme,
  launcher, relay page, site and docs.
- Android version `0.3.0` (versionCode 3).
- Conversation screen gains an attach action, file picker and encrypted file bubbles
  with open/download; the manifest adds a `FileProvider` and notification permission.

### Security

- File keys and digests travel only inside the end-to-end encrypted envelope; the
  relay stores ciphertext it cannot read and cannot forge.
- Quick unlock keeps the vault key inside Keystore-backed AES-GCM wrapping; removing
  the biometric or credential invalidates it and falls back to the passphrase.
- Directory records are signed by the identity key and rejected if the handle or keys
  do not verify; no plaintext profile is published.
- Blob identifiers are random and unguessable, and uploads are size-capped.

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

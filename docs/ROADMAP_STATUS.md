# Roadmap implementation status (engine foundation slice)

This tracks the post-v0.5 roadmap in `docs/adr/0005-shared-engine-and-oplog.md`.
Everything here is uncommitted work on top of v0.5 unless noted.

| Slice | Status | Notes |
| --- | --- | --- |
| `intouch-engine` facade | Implemented | Dedicated current-thread actor (single SQLite writer), typed commands `send_message`, `sync`, `search`, `create_space`, reactions/delete/ops/contact, broadcast `EngineEvent` stream. |
| UniFFI 0.33 boundary | Implemented behind feature `uniffi` | Proc-macro facade `crates/intouch-engine/src/uniffi_api.rs`, Kotlin-first records/events/callback listener, `cli` feature + `intouch-uniffi-bindgen` binary for regeneration. JNI JSON bridge stays operational. Generated Kotlin binding not committed because native library build/Gradle unavailable here; run the documented bindgen command in CI. |
| Signed op-log + reducer | Implemented | Schema v5 `ops`/`reactions`/`messages_fts`; Ed25519 canonical signing + hash chain; deterministic reducer for create/edit/delete/status/reaction; legacy message backfill; transactional append; `rebuild_projections()`; FTS5 rebuild/verification tests. |
| Headless unlock | Implemented | `Engine::unlock_headless` + JNI `unlock_key_headless` with strict deadline/eviction/zeroizing; Android `BackgroundUnlock` Keystore wrapper (no user-auth requirement, non-exportable), key wipes, short-lived `HeadlessSync`. |
| iroh/PKARR/relay fallback | Seams + relay implemented | `RelayTransport` wired to `RelayClient`; `IrohTransport`/`PkarrDiscovery` ports with verified in-memory bridges + `FallbackTransport`/`FallbackDiscovery`. Real iroh/PKARR runtime crates are not cached/linked; see ADR 0008. |
| Push | UnifiedPush-only plumbing | Content-free `PushHint`, `PushPolicy` decision, engine `PushAdapter`/event-driven wake loop, Android receiver + manifest + headless sync; no idle polling. Distributor connector dependency/Gradle build still needed; see ADR 0007. |
| Media / iroh-blobs | Implemented locally + seam | Content-addressed verified `LocalBlobStore`/`MemoryBlobStore`, `IrohBlobStore` bridge + fallback, sealed photo/voice/file helper with plaintext digest verification. |
| Device linking / multi-device sync | Implemented | Signed expiring `DeviceLink` QR/URI, ephemeral X25519 sealed join request, signed encrypted `DeviceSyncBundle` carrying vault key + signed ops; engine `ops_since`/`import_ops` for sync. |
| OpenMLS / vodozemac | Seam + local epoch cipher | `GroupCipher`/`MlsAdapter`/`MlsStore` ports and tested epoch cipher/rotation; `mls_runtime_linked()` remains `false` so capabilities do not falsely advertise MLS. Real OpenMLS/vodozemac adapters are the remaining dependency-gated work. |
| LiveKit calls | Model + seam | Signed `CallInvite` (wss/https validation, optional E2EE key) and lifecycle state machine; server-minted LiveKit token/transport bridge remains deployment-gated. |
| Public HTTPS relay default | Deployment-gated | `DEFAULT_RELAY_URL` remains localhost; deployment checklist and decision recorded in ADR 0006. |

## Verification completed in this slice

- `cargo fmt --all -- --check` and `git diff --check` pass.
- `intouch-engine` compiles with default features and with `--features uniffi`
  (UniFFI 0.33 proc-macro surface accepted; unused import cleaned).
- Rust tests ran against a temporary local SQLite feature substitute because
  the container's vendored OpenSSL build exited with an environment error
  (`os error 38`) and its disk is nearly full. Results:
  - `intouch-core`: 55 passed; `device_link` 2/2 passed; the only failure was
    `wrong_passphrase_is_rejected`, which depends on SQLCipher encryption and
    cannot be valid when SQLite is substituted. The real manifest still pins
    `bundled-sqlcipher-vendored-openssl` and was restored afterwards.
  - `intouch-engine`: 4 unit tests (adapters + media) and 3 integration tests
    (engine lifecycle/event/search/rebuild/lock, headless expiry, ops sync)
    passed.
- CI (`.github/workflows/ci.yml`) still runs fmt, clippy, tests with the real
  SQLCipher/OpenSSL build, and Android build.

## Known verification limits in this environment

- The vendored OpenSSL build could not run in this container, so the SQLCipher
  passphrase test and a full workspace clippy/test remain CI-only.
- Android Gradle/Compose compilation was unavailable (no working SDK/Gradle
  dependency cache), so Kotlin changes were reviewed statically. APK size delta
  budget must be measured in CI before release; no new Android dependencies were
  added in this slice (UnifiedPush connector is the noted follow-up).

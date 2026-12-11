# InTouch v0.3 — Distribution

This document describes how InTouch v0.3 is built, packaged, verified and installed.

## Artifacts

| Artifact | Where | Contents |
|---|---|---|
| `intouch-<target>.tar.gz` | GitHub Release | `intouch`, `intouch-relay`, `.sha256` |
| `intouch-x86_64-pc-windows-msvc.zip` | GitHub Release | `intouch.exe`, `intouch-relay.exe`, `.sha256` |
| `InTouch-v0.3.0-android.apk` | GitHub Release | Native Android app, dual-ABI (arm64-v8a + armeabi-v7a), Android 8.0+, signed with the InTouch distribution key. Built by the release CI. |
| `InTouch-v0.3.0-android-arm64.apk` | GitHub Release | Smaller arm64-v8a-only build of the same app, signed with the same key; built locally for the immediate release. |
| `ghcr.io/sircollins-agency/intouch-relay` | GHCR | Relay container (tag `v0.3.0`, `latest`) |
| `site/index.html` | GitHub Pages | Download page with install and verification steps |
| Source archive | GitHub | Auto-generated per tag |

Supported targets in the release workflow:

- `x86_64-unknown-linux-gnu`
- `aarch64-apple-darwin`
- `x86_64-apple-darwin`
- `x86_64-pc-windows-msvc`

The Linux release is built on the oldest current GitHub-hosted Ubuntu image. The relay container is built from `rust:1-bookworm` and runs on `debian:bookworm-slim` as a non-root user (`uid 10001`).

## Supported devices

| | |
|---|---|
| Minimum Android | 8.0 (API 26) |
| Target Android | 16 (API 36) |
| CPU | 64-bit (arm64-v8a) and 32-bit (armeabi-v7a) ARM. The universal v0.3.0 APK packs both ABIs (CI-built); a smaller arm64-only APK is also attached. |
| Memory | Runs on 4 GB devices: no `largeHeap`, no background service, and the vault snapshot is capped at 500 conversations/messages with 200-message threads |
| Storage | ~12–20 MB installed plus the vault, which grows with message history |
| Google Play | Not required — sideload the signed APK |

The release pipeline fails if the built APK does not declare `minSdkVersion 26` or
drops either ABI, so the floor cannot regress silently.

## Download page

`site/index.html` is a self-contained page (no fonts, scripts or assets from third
parties) that explains installation, shows the checksum and signer fingerprint, and
links straight to the APK. Serve it from any static host, or publish it with GitHub
Pages:

```sh
# Settings → Pages → Source: Deploy from a branch → main → /site
```

Pages is only available for this repository once it is public, because the account is
on the free plan and private Pages requires a paid tier.

## Release process

1. Update `CHANGELOG.md` and `docs/releases/v0.3.0.md`.
2. Confirm `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace --all-targets` pass.
3. Commit, then tag:
   ```sh
   git tag -a v0.3.0 -m "InTouch v0.3"
   git push origin main --tags
   ```
4. `.github/workflows/release.yml` builds the matrix, uploads artifacts and publishes the GitHub Release using `docs/releases/v0.3.0.md` as the body.
5. `.github/workflows/container.yml` publishes the relay image to GHCR.
6. Verify the release assets and `sha256` files, then install from a clean machine.

## Install from a release

```sh
curl -fsSL https://raw.githubusercontent.com/SirCollins-Agency/InTouch/main/install.sh | bash
```

Because the repository is private, the release API and asset downloads require a GitHub token with `Contents: Read`:

```sh
GITHUB_TOKEN=github_pat_... \
  curl -fsSL https://raw.githubusercontent.com/SirCollins-Agency/InTouch/main/install.sh | bash
```

Environment variables:

| Variable | Default | Purpose |
|---|---|---|
| `INTOUCH_REPO` | `SirCollins-Agency/InTouch` | Owner/repo to install from |
| `INTOUCH_VERSION` | `latest` | Tag such as `v0.3.0` |
| `INTOUCH_INSTALL_DIR` | `$HOME/.local/bin` | Install destination |
| `GITHUB_TOKEN` | unset | Authentication for private releases |

The installer picks the archive for the current platform, verifies the SHA-256 checksum when present, and installs both binaries with mode `0755`.

## Run the relay with Docker

```sh
docker run --rm -p 8788:8788 \
  -v intouch-relay-data:/data \
  --name intouch-relay \
  ghcr.io/sircollins-agency/intouch-relay:v0.3.0
```

Or with Compose:

```sh
docker compose up -d
```

Relay configuration:

| Environment variable | Default | Purpose |
|---|---|---|
| `INTOUCH_RELAY_ADDR` | `127.0.0.1:8788` (`0.0.0.0:8788` in the image) | Listen address |
| `INTOUCH_RELAY_DB` | `intouch-relay.db` (`/data/intouch-relay.db` in the image) | SQLite path |
| `INTOUCH_RELAY_MAX_ENVELOPE_BYTES` | `131072` | Largest accepted envelope |
| `INTOUCH_RELAY_MAX_ENVELOPES` | `10000` | Mailbox cap per recipient |
| `RUST_LOG` | `intouch_relay=info,tower_http=info` | Log filter |
| `INTOUCH_RELAY_NATS_URL` | unset | Optional NATS URL for accepted-envelope events (`nats://host:4222`) |

Put the relay behind a TLS-terminating reverse proxy before exposing it to the internet, and back up the `/data` volume. The relay stores only opaque envelopes, but losing the database drops undelivered messages.

Short links (`POST /v1/shorten`, `GET /v1/s/{code}`) are stored in the same database and expire. Encrypted file blobs (`PUT/GET /v1/blobs/{id}`) expire after 30 days and are capped at 8 MiB by default. Opt-in signed handle records (`PUT/GET /v1/users/{handle}`) are pinned first-come and replaced only by newer records from the same identity. The landing page at `/s/{code}` only redirects to `intouch://s/{code}`; it never renders message content. When `INTOUCH_RELAY_NATS_URL` is set, accepted envelopes also publish an identifier-and-timestamp event to NATS. Publication is best-effort and never blocks delivery.

## Build from source

Requirements: Rust 1.89+ (edition 2024), a C toolchain, `perl` and `make` for vendored OpenSSL, and `pkg-config`.

```sh
cargo build --release --workspace
./target/release/intouch --help
./target/release/intouch-relay --help
```

### Android

Requirements: Android SDK (platform 36), NDK 27, JDK 17+, Rust targets `aarch64-linux-android` (and others as needed), `cargo-ndk`.

```sh
cargo ndk -t arm64-v8a -t armeabi-v7a -o mobile/app/src/main/jniLibs build --profile mobile -p intouch-jni
cd mobile && ./gradlew :app:assembleRelease
```

SQLCipher is compiled from source through `rusqlite` feature `bundled-sqlcipher-vendored-openssl`; the first build is slow (roughly 10–15 minutes on a modest machine) and later builds are cached by Cargo.

On an ARM64 Linux host the NDK's prebuilt `clang` is an x86-64 binary and cannot run
directly. Point Cargo at the system clang with an explicit Android target instead; the
NDK clang runtime supplies `libunwind`:

```sh
NDK=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64
export CC_aarch64_linux_android=/usr/bin/clang
export CXX_aarch64_linux_android=/usr/bin/clang++
export CFLAGS_aarch64_linux_android="--target=aarch64-linux-android21 --sysroot=$NDK/sysroot"
export AR_aarch64_linux_android=/usr/bin/llvm-ar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=/usr/bin/clang
export RUSTFLAGS="-C link-arg=-fuse-ld=lld -L native=$NDK/sysroot/usr/lib/aarch64-linux-android/21 -L native=$NDK/lib/clang/18/lib/linux/aarch64"
cargo build --profile mobile --target aarch64-linux-android -p intouch-jni
cp target/aarch64-linux-android/mobile/libintouch_jni.so mobile/app/src/main/jniLibs/arm64-v8a/
```

Then build the APK with `-PintouchArm64Only`. CI uses `cargo ndk` on x86-64 runners and
produces the dual-ABI artifact.

#### Signing

Release builds are signed with an EC (P-256) distribution key. The keystore is never
committed; the build reads it from four environment variables:

| Variable | Purpose |
|---|---|
| `INTOUCH_KEYSTORE` | Absolute path to the `.jks` keystore |
| `INTOUCH_KEYSTORE_PASSWORD` | Keystore password |
| `INTOUCH_KEY_ALIAS` | Key alias (default `intouch`) |
| `INTOUCH_KEY_PASSWORD` | Key password |

Without `INTOUCH_KEYSTORE` the release variant falls back to the local debug key so a
clean checkout still produces an installable APK. CI reads the same values from the
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and
`ANDROID_KEY_PASSWORD` repository secrets.

The distribution certificate fingerprint is:

```
SHA-256  AE:BB:09:EA:78:C0:71:70:DE:4F:10:CA:05:C5:30:AA:D7:5B:BD:5C:43:6A:2B:39:75:DE:37:1C:6A:4E:63:0A
```

Keep the keystore off the repository and off CI: if it is lost, future versions cannot
be installed as an update over an existing InTouch install. The certificate digest is
stable for the lifetime of the app, so it is safe to publish.

### Release lanes (fastlane)

`fastlane/Fastfile` wraps the same steps that CI runs, without any store dependency:

```sh
bundle install
bundle exec fastlane android test          # JVM unit tests
bundle exec fastlane android build variant:release
GITHUB_TOKEN=... bundle exec fastlane android release tag:v0.3.0
```

`build` compiles the APK, stages it in `dist/` with a `.sha256` file. `release` runs
`build` and then `set_github_release`, uploading the staged artifacts to GitHub.
`republish` re-uploads `dist/*` to an existing release. Set `AAPT2_OVERRIDE` on hosts
where the SDK's `aapt2` cannot execute (see the aarch64 note below).

On an aarch64 host without an x86_64 emulator, pass an `aapt2` shim
(`-Pandroid.aapt2FromMavenOverride=/path/to/aapt2`) and build with a single Gradle
worker; the project's `mobile/gradle.properties` already limits memory and concurrency.

## Verification

```sh
curl -fsS https://api.github.com/repos/SirCollins-Agency/InTouch/releases/latest \
  | grep browser_download_url
sha256sum -c intouch-x86_64-unknown-linux-gnu.tar.gz.sha256
```

Container provenance can be checked with `docker buildx imagetools inspect ghcr.io/sircollins-agency/intouch-relay:v0.3.0`.

## Rollback

- Binaries are self-contained; keep the previous archive and reinstall it.
- The relay schema is created with `CREATE TABLE IF NOT EXISTS` and has no destructive migrations in v0.1, v0.2 or v0.3, so an older relay binary can open a newer database unless a future migration says otherwise.
- Vaults are forward-compatible across v0.1, v0.2 and v0.3; back up `vault.json` and `intouch.db` together before upgrading.

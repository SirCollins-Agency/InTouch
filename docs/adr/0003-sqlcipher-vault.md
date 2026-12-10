# ADR 0003 — SQLCipher vault with an Argon2id-derived key

**Status:** Accepted  
**Date:** 2026-12-10  
**Release:** v0.01

## Context

The vault holds long-lived secret keys, the plaintext message history and the contact graph. It must be encrypted at rest on every platform, survive process restarts, and remain simple enough to reason about in a v0.01 foundation.

## Decision

Store vault data in a single SQLCipher database encrypted with a 256-bit key derived from the user's passphrase using Argon2id and a per-vault random salt. Keep only the KDF identifier, salt, version and creation time in `vault.json`. Derive the key in memory on unlock and never write it to disk. Use `rusqlite` with `bundled-sqlcipher-vendored-openssl` so platforms get the same SQLCipher build.

## Consequences

- Secret keys and message plaintext are encrypted at rest with authenticated pages.
- Passphrase strength is the limiting factor; there is no key escrow or recovery in v0.01.
- The first build compiles SQLCipher/OpenSSL from source and is slow.
- Per-device vaults mean no multi-device sync yet; that is deferred to a later ring with an explicit key-management design.

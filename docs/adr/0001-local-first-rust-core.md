# ADR 0001 — A local-first Rust systems core

**Status:** Accepted  
**Date:** 2026-12-10  
**Release:** v0.01

## Context

InTouch targets Android, iOS and desktop, with a long-term plan for direct peer-to-peer transport, group messaging and optional intelligence. Cryptographic and storage behavior must be identical on every platform, and it must be testable without a UI.

## Decision

Put identity, cryptography, invitations, envelopes, vault storage and relay protocol in a shared Rust crate (`intouch-core`). Ship CLI (`intouch-cli`) and relay (`intouch-relay`) on top of it. Future Kotlin Multiplatform and Swift clients call the same core through FFI or a local service boundary rather than reimplementing protocol logic.

## Consequences

- One implementation of security-sensitive logic, exercised by one test suite.
- The core remains UI- and platform-agnostic, which keeps it auditable.
- FFI bindings become a first-class maintenance task later; v0.01 does not ship them.
- Contributors need a Rust toolchain even for client work.

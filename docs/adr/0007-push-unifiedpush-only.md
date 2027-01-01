# ADR 0007 — UnifiedPush-only push, content-free wake hints

**Status:** Accepted (client plumbing implemented; on-device distributor required).

## Context

FCM would add Google Play Services dependencies, an APK-size cost, a project
credential/service-account operational burden, and a second metadata channel.
The product requirement is event-driven wake-ups without idle Kademlia/DHT or
relay polling.

## Decision

Choose **UnifiedPush-only**:

- `intouch_core::push::PushPolicy::current()` is `UnifiedPushOnly` and
  `allows_fcm()` / `allows_google_play_services()` return `false`.
- A wake payload is a small content-free `PushHint` (wake id, recipient id,
  relay URL, timestamps). It never carries message text, sender metadata, or
  encryption keys. Invalid, stale, misaddressed or oversized hints are ignored.
- Android declares `UnifiedPushReceiver` for the standard connector actions
  (`MESSAGE`, `NEW_ENDPOINT`, `UNREGISTERED`), persists only endpoint metadata,
  rate-limits wakes, and runs one short-lived headless sync (`HeadlessSync`)
  using the background Keystore wrapper before locking again.
- The 45-second idle polling loop was removed from `InTouchViewModel`. Without a
  distributor installed, sync happens on unlock, explicit refresh, or inbound
  actions.
- The UnifiedPush connector dependency is intentionally not bundled in this
  dependency-fetch-limited environment; the receiver/bridge contract is ready
  for it. Distributor discovery/registration requires adding the connector
  library or an equivalent explicit distributor registration when Gradle
  dependency access is available.

## Consequences

- No FCM project or Google Play Services dependency is required.
- A device needs a user-installed UnifiedPush distributor for background wakeups.
  Relay-only installs remain local-first and sync when the app is opened.

# ADR 0006 — Public HTTPS relay deployment and fallback default

**Status:** Proposed/deployment-gated (implementation seam landed, infrastructure pending).

## Context

`DEFAULT_RELAY_URL` in `crates/intouch-core/src/config.rs` is still
`http://127.0.0.1:8788`, which is safe for local development but is not a
production delivery endpoint. The new `intouch-engine` `RelayTransport` adapter
is wired to `RelayClient`, and the iroh/PKARR adapters can prefer a peer path
before falling back to this relay. A default that points at a dead or plaintext
host would make a fresh install fail silently or leak metadata.

## Decision

- Keep the relay as the **fallback** store-and-forward transport, never as a
  requirement baked into vault storage or the engine facades.
- Ship a public `DEFAULT_RELAY_URL` only after a production deployment exists at
  an HTTPS origin with a valid certificate, e.g. `https://relay.intouch.example`.
  Deploy from the repository's `Dockerfile` / `docker-compose.yml` / release
  workflow behind a TLS-terminating reverse proxy. Require:
  - persistent encrypted-at-rest volume for envelopes/blobs,
  - `/health` and `/v1/info` monitoring,
  - configured envelope/blob/recipient limits and rate limiting,
  - automated backups and key rotation for the relay's signing key,
  - a published retention/abuse policy and privacy notice.
- Until that deployment is verified in CI/release smoke tests, `DEFAULT_RELAY_URL`
  stays local and clients never claim out-of-box public delivery. Invites and
  directory records carry the relay origin explicitly, so users can configure
  their own HTTPS relay today.
- `RelayTransport` is tried after `IrohTransport` fails or returns nothing; the
  fallback policy is exercised in `crates/intouch-engine/src/adapters.rs`.

## Consequences

- No false "production ready" default is hard-coded before operations exist.
- Operators can self-host; one environment variable/config update flips a
  release to the managed public relay once smoke tests pass.

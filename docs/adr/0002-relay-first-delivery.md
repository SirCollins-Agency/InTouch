# ADR 0002 — Relay-first store-and-forward delivery

**Status:** Accepted  
**Date:** 2026-12-10  
**Release:** v0.01

## Context

The blueprint prefers direct peer-to-peer connectivity through iroh/QUIC with relays as fallback. Building hole punching, discovery, NAT traversal and mobile background delivery before any usable messaging loop would delay validation of identity, envelopes and storage.

## Decision

v0.01 delivers messages through an HTTP store-and-forward relay with a SQLite queue. The relay treats envelopes as opaque, verifies signatures, serves them only to the authenticated recipient and deletes them on signed acknowledgement. The envelope format and core API are transport-agnostic so a direct iroh transport can be added later without changing identity, invitation or vault formats.

## Consequences

- End-to-end encryption is proven end-to-end before transport complexity is added.
- Offline delivery works through the relay; the outbox covers relay downtime.
- The relay observes routing metadata, and availability depends on the operator.
- Direct peer-to-peer transport, PKARR discovery and mailbox-free delivery remain Ring 1 work.

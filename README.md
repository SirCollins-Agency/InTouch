# InTouch v0.01

**Connect. Communicate. Collaborate. Coordinate.**

This is the first executable InTouch foundation: a local-first, end-to-end encrypted, one-to-one messaging loop with a CLI, a local web client and a store-and-forward relay. It implements the identity, envelope and storage layers of the [InTouch Blueprint v0.0.1](https://github.com/SirCollins-Agency/InTouch/blob/main/docs/BLUEPRINT.md) in Rust.

## Highlights

- **Self-certifying identity** — Ed25519 signing key, X25519 encryption key and an `itk1…` identifier derived from the signing key.
- **Encrypted local vault** — SQLCipher with an Argon2id-derived key; identity, contacts, messages and outbox in one file.
- **Signed invitations** — expiring `intouch://invite/...` capability links that are verified before a contact is stored.
- **End-to-end encryption** — a fresh X25519 ephemeral key per message, HKDF-SHA256 and XChaCha20-Poly1305, signed by the sender.
- **Store-and-forward relay** — opaque envelopes, signed fetch/ack, replay protection and mailbox limits.
- **Offline-first** — compose and queue messages while the relay is unreachable; deliver on the next sync.
- **Local web client** — `intouch web` serves a responsive, accessible UI on loopback.

## Install

```sh
# Private repository: a token with Contents: Read is required.
GITHUB_TOKEN=github_pat_... \
  curl -fsSL https://raw.githubusercontent.com/SirCollins-Agency/InTouch/main/install.sh | bash
```

Or build from source:

```sh
cargo build --release --workspace
```

## Quick start

```sh
# 1. Start a relay
intouch-relay --addr 127.0.0.1:8788

# 2. Create an identity (use a long passphrase)
export INTOUCH_PASSPHRASE='correct horse battery staple'
intouch init @alice --name "Alice Example"
intouch whoami

# 3. Invite a contact and exchange links
intouch invite
intouch contact add 'intouch://invite/...'
intouch contact list

# 4. Send, sync and read
intouch send @bob "Hello from InTouch"
intouch sync
intouch messages

# 5. Or use the web client
intouch web   # http://127.0.0.1:8787
```

## Commands

| Command | Purpose |
|---|---|
| `intouch init <handle>` | Create an identity and encrypted vault |
| `intouch whoami` | Show identity and vault location |
| `intouch invite [--ttl HOURS]` | Create a signed invitation link |
| `intouch contact add <link>` | Verify and add a contact |
| `intouch contact list` | List verified contacts |
| `intouch send <contact> <message>` | Encrypt and send (or queue) a message |
| `intouch sync` | Fetch new mail and flush the outbox |
| `intouch messages [--with <contact>]` | Show recent messages |
| `intouch relay set\|show` | Manage the default relay |
| `intouch web` | Open the local web client |
| `intouch export` | Export public vault JSON |
| `intouch doctor` | Check vault, relay and queue health |

Global options: `--home <dir>` (or `INTOUCH_HOME`), `--passphrase` (prefer prompt or `INTOUCH_PASSPHRASE`).

Relay options: `--addr`, `--db`, `--max-envelope-bytes`, `--max-envelopes`, each with an `INTOUCH_RELAY_*` environment variable.

## Docker

```sh
docker run --rm -p 8788:8788 -v intouch-relay-data:/data \
  ghcr.io/sircollins-agency/intouch-relay:v0.1.0
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [v0.01 release notes](docs/V0.01.md)
- [Threat model](docs/THREAT_MODEL.md)
- [Distribution](docs/DISTRIBUTION.md)
- [Blueprint](docs/BLUEPRINT.md)
- [Security policy](SECURITY.md)

## Status and scope

InTouch is being built in rings. v0.01 is the Ring 0 foundation. Direct iroh transport, PKARR discovery, MLS group messaging, Spaces, media, multi-device sync and mobile clients are planned but not included. See [ARCHITECTURE.md](docs/ARCHITECTURE.md) §10 for the deferred-work table.

## Security

InTouch v0.01 is a foundation, not a finished secure messenger. Read the [threat model](docs/THREAT_MODEL.md) before relying on it for sensitive communication, and report vulnerabilities privately per [SECURITY.md](SECURITY.md).

## License

Proprietary. © OneOrigin. All rights reserved.

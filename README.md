# InTouch

**Universal communication, collaboration & coordination infrastructure.**

InTouch is OneOrigin's decentralized, local-first communication environment and extensible technology platform. It connects individuals, communities, agencies, platforms and compatible external ecosystems through secure, interoperable and user-controlled communication.

> **Status:** Ring 0 — Architecture & Trust Foundation. This repository currently holds the foundational blueprint. Implementation begins with the Rust systems core and the cross-platform client foundation.

**Connect. Communicate. Collaborate. Coordinate.**

---

## Why InTouch

InTouch is not merely a messaging application. It is a universal communication environment, organizational coordination infrastructure and shared communication layer for the OneOrigin ecosystem.

The architecture is built around:

- **Communication sovereignty** — users and organizations control their identity, data and relationships.
- **Local-first operation** — essential functionality remains useful without a network connection.
- **Decentralization** — direct peer-to-peer connectivity is preferred, with relays as fallback.
- **Privacy and security by design** — end-to-end encryption, verifiable identity and granular authorization.
- **Universal accessibility** — an exceptional experience across Android, iOS and desktop.
- **Modularity** — capabilities compose without compromising the foundation.

## Product domains

| Domain | Responsibility |
|---|---|
| Identity | Personal and organizational digital identities |
| Connections | Contacts, relationships and presence |
| Messaging | Individual and group communication |
| Spaces | Communities, Agencies and Platforms |
| Channels | Organized communication environments |
| Media | Voice, video and file communication |
| Coordination | Events, meetings and activities |
| Resources | Documents, media and shared resources |
| Notifications | Alerts, updates and communication delivery |
| Intelligence | Optional AI-assisted capabilities |
| Integrations | APIs, SDKs and external connectivity |
| Observability | Product health, security and experience monitoring |
| Experience | Unified UI, UX and design system |

## Architecture at a glance

- **Systems core:** Rust, iroh, QUIC, iroh-gossip, iroh-blobs and Mainline DHT.
- **Identity:** Ed25519 roots, PKARR `@handles`, DNS-based institutional verification and device keys.
- **Security:** OpenMLS for group messaging, end-to-end encryption and SQLCipher-protected local state.
- **Client:** Kotlin Multiplatform and Compose Multiplatform, with native platform integrations.
- **Data:** SQLite/SQLCipher for persistence, Loro CRDTs for collaborative state and iroh-blobs for distributed files.
- **Intelligence:** Optional QVAC Adapter with on-demand, verified model distribution.

## Development rings

| Ring | Focus |
|---|---|
| **Ring 0** | Architecture, threat model, identity lifecycle, storage design, design system and engineering standards |
| **Ring 1** | Rust core, personal identity, PKARR, encrypted one-to-one messaging, files, devices and offline delivery |
| **Ring 2** | Spaces, membership, roles, channels, events, group communication, calls and developer APIs |
| **Ring 3** | Selective intelligence: translation, transcription, OCR and authorized GPU offloading |

Product observability, security, privacy, accessibility, UI/UX excellence and quality assurance are permanent cross-cutting capabilities across every ring.

## Repository map

```text
.
├── README.md              # Project overview and orientation
├── SECURITY.md            # Private vulnerability-reporting policy
├── docs/
│   └── BLUEPRINT.md       # Complete InTouch project blueprint (v0.0.1)
├── .editorconfig          # Shared editor defaults
├── .gitattributes         # Line-ending and binary-file handling
└── .gitignore             # Build, local-data and secret exclusions
```

As implementation begins, the repository is expected to grow into a workspace containing the shared Rust core, the Kotlin Multiplatform client, platform integrations, protocol documentation and integration SDKs.

## Read the blueprint

The complete founding document is available at **[docs/BLUEPRINT.md](docs/BLUEPRINT.md)**. It defines:

- Project identity, vision and constitutional alignment
- Governing product principles
- Identity, Space and communication architecture
- Connectivity, capability links and network sovereignty
- Security, privacy, storage and synchronization
- Selective intelligence and ecosystem integration
- Product observability and the design system
- Cross-platform system architecture and development rings
- Performance targets, engineering governance and success criteria

## Contributing

InTouch is currently in its foundational architecture phase. Contribution guidelines, engineering standards and decision-record conventions will be established as part of Ring 0 before implementation work is opened for broader contribution.

## Security

Security is foundational, not a later feature. Security-sensitive architecture and cryptographic operations will be independently reviewable. Please do not disclose potential vulnerabilities in public issues; use GitHub's private vulnerability reporting for this repository.

## Attribution

Made with love from OneOrigin.

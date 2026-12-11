# InTouch v0.01 — Threat Model

**Scope:** `intouch-core`, `intouch-cli`, `intouch-jni`, `intouch-relay` and the native Android app, as shipped in v0.01 (release 0.1.0).

This document describes what InTouch v0.01 protects, what it explicitly does not protect, and which assumptions the design depends on. It follows a lightweight STRIDE-style structure. It is a working document: every release must re-evaluate it.

## 1. Assets

| Asset | Where it lives | Why it matters |
|---|---|---|
| Ed25519 signing key | SQLCipher vault | Impersonation, forged invitations and forged envelopes |
| X25519 static encryption key | SQLCipher vault | Decrypting messages addressed to the user |
| Message plaintext | SQLCipher vault, process memory | Confidentiality of conversations |
| Contact graph | SQLCipher vault, relay metadata | Social graph privacy |
| Vault passphrase | User memory / environment | Unlocks every other local asset |
| Invitation links | Chat apps, email, clipboard | Bearer capability to initiate contact |
| Relay queue contents | Relay SQLite database | Opaque envelopes; metadata only |

## 2. Trust boundaries

```text
[user] ⇄ [Android app / CLI] ⇄ [intouch-core] ⇄ [vault files]
                                     │
                                     ▼
                              [intouch-relay]  ← untrusted for content
```

- **The local device is trusted** while it is not compromised. v0.01 has no secure enclave, no remote attestation and no protection against malware running as the same user.
- **The relay is untrusted for confidentiality and integrity of content.** It is trusted only for availability (and only to the extent the operator chooses).
- **Other InTouch users are untrusted** until their invitation signature and identifier binding verify.
- **The mobile OS is part of the trusted base.** The Android app keeps the vault in app-private storage and calls the Rust core in-process over JNI. A rooted/compromised device, malicious accessibility service, or compromised OS can defeat local protections.

## 3. Threats and mitigations

### 3.1 Spoofing

| Threat | Mitigation in v0.01 | Residual risk |
|---|---|---|
| Attacker claims someone else's handle | Identity ID is derived from the Ed25519 public key; invitations must verify ID-to-key binding | Handles are not globally unique or registry-backed in v0.01; two identities may use `@alice` |
| Forged invitation | Ed25519 signature over a domain-separated canonical payload | A stolen, unexpired invite can still be replayed |
| Forged message sender | Envelope signature covers header, nonce and ciphertext; recipient verifies sender ID binding | Sender's signing key compromise is undetectable |
| Relay impersonation | TLS when the relay URL is `https://` | v0.01 does not pin relay keys or certificate authorities |

### 3.2 Tampering

| Threat | Mitigation | Residual risk |
|---|---|---|
| Modified envelope in transit or at rest on the relay | Ed25519 signature + AEAD authentication | Relay can drop or delay messages (availability) |
| Modified local vault | SQLCipher page HMAC with Argon2id-derived key | Offline brute force depends on passphrase strength |
| Modified invitation | Signature verification before contact creation | None beyond key compromise |
| Replayed fetch/ack request | Signed timestamp + nonce, ten-minute replay window in relay memory | Replay cache is in-memory; a relay restart forgets it |

### 3.3 Repudiation

v0.01 provides cryptographic proof that a given key signed an envelope, but no durable, externally auditable log. A user who deletes their vault loses local evidence. This is acceptable for v0.01; auditability is a Ring 2 concern.

### 3.4 Information disclosure

| Threat | Mitigation | Residual risk |
|---|---|---|
| Relay operator reads messages | X25519 + HKDF-SHA256 + XChaCha20-Poly1305 end-to-end encryption | Metadata (sender, recipient, time, size) is visible |
| Stolen device reads vault | SQLCipher encryption with Argon2id KDF | Weak passphrases can be brute-forced offline |
| Local secret leakage through UI surface | Native Compose renders text; no HTML/JS execution surface, no local web API | Clipboard, screenshots, and Android backups are platform behaviors to harden further |
| Malicious rendered content executes code | Native UI renders message/contact strings as text (no WebView/HTML) | A compromised OS/app process can still access memory |
| Traffic analysis | None beyond TLS to the relay | Timing and envelope sizes are observable |

### 3.5 Denial of service

| Threat | Mitigation | Residual risk |
|---|---|---|
| Mailbox flooding | Per-recipient cap (`INTOUCH_RELAY_MAX_ENVELOPES`, default 10,000) and request body limit | An attacker who knows a recipient ID can fill their mailbox |
| Oversized envelopes | `INTOUCH_RELAY_MAX_ENVELOPE_BYTES` (default 128 KiB) plus Axum body limit | None beyond legitimate large messages |
| Fetch abuse | Signed fetch requests bound to the recipient identity | Any holder of the recipient key can fetch; that is the intended owner |
| Local disk exhaustion | SQLCipher vault and relay DB grow with use | v0.01 has no retention policy or quota management beyond mailbox cap |

### 3.6 Elevation of privilege

v0.01 has no roles, spaces or delegation, so there is no in-product privilege escalation surface. The main risk is local: any process that can read the vault passphrase (for example via `INTOUCH_PASSPHRASE`) has full control of the identity. Prefer the interactive prompt on shared systems.

## 4. Cryptographic design notes

- **Signatures:** Ed25519 (ed25519-dalek).
- **Key agreement:** X25519 (x25519-dalek) with a fresh ephemeral key per message.
- **KDF:** HKDF-SHA256 with a salt binding message ID, ephemeral key, sender signing key and recipient encryption key.
- **AEAD:** XChaCha20-Poly1305 with a random 24-byte nonce per message.
- **Vault KDF:** Argon2id over the user passphrase with a per-vault random salt.
- **Domain separation:** invitations and envelopes sign distinct canonical structures with versioned context.

### Forward secrecy

Per-message ephemeral keys limit the value of a later ephemeral-key compromise, but the recipient's static X25519 key is long-lived. **v0.01 does not provide double-ratchet forward secrecy or post-compromise security.** A future compromise of a static key can decrypt previously captured envelopes addressed to that key. Ratcheting/MLS is Ring 2 work and is called out as a release blocker for group messaging.

## 5. Metadata

The relay can observe:

- sender identity ID and handle included in the envelope header,
- recipient identity ID,
- envelope creation time and size,
- fetch and acknowledgement timing,
- source IP address at the HTTP layer.

v0.01 does not implement sealed sender, cover traffic, padding or onion routing. Operators should treat relay metadata as sensitive.

## 6. Out of scope for v0.01

- Compromised operating system, rooted device, or malicious co-resident app with elevated access.
- Malicious relay colluding with a network observer to correlate users.
- Global passive adversaries.
- Deniable messaging.
- Secure key backup or social recovery.
- Multi-device identity sync.
- Group messaging and MLS.
- Voice, video and file transfer.
- iOS client security (no iOS client ships in v0.01).

## 7. Reporting

Report vulnerabilities privately as described in [SECURITY.md](../SECURITY.md). Do not open a public issue for a suspected vulnerability.

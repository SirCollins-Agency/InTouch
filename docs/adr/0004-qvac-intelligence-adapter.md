# ADR 0004 — QVAC as an optional intelligence adapter

**Status:** Accepted  
**Date:** 2026-12-11  
**Release:** Seam in v0.01; implementation in Ring 3

## Context

Blueprint §10 requires an optional, modular intelligence layer: translation, transcription, document OCR and further inference, with models downloaded on demand, consent-gated processing, and no mandatory AI dependency for ordinary communication. §14 places this in Ring 3.

QVAC (Tether) is the intended provider. Its SDK runs models locally, ships a Kotlin/Android client (`io.tether:qvac-sdk-kotlin`) and an isolated `:qvac_worker` process. As of v0.26 it is preview-only: not on Maven Central, requires Kotlin 2.3+, API 29+, and arm64-v8a, and adds ~108 MB of native libraries. v0.01 targets Kotlin 2.0.21 / minSdk 26 so it can ship a small, verifiable messaging foundation now.

## Decision

1. Define `IntelligenceAdapter` in the Android app as the only contract the UI depends on, with capabilities matching the QVAC kit: text generation, transcription, translation, OCR, text-to-speech, embeddings and image generation.
2. Ship `NoIntelligence` in v0.01: the app is fully functional, and any future capability check is explicit rather than silently degraded.
3. Keep the swap point behind `Intelligence.install(...)` so the Ring 3 adapter can be added without touching screens.
4. Do not add the QVAC SDK, raise minSdk, or upgrade Kotlin until the Ring 3 milestone, where the Android baseline can change deliberately.
5. Ring 3 requirements: pinned SDK version with checksum verification, on-demand model download with provenance checks, per-capability consent surfaced in the UI, and a documented statement that model input is plaintext only after the user opts in.

## Consequences

- v0.01 stays small, builds on the current toolchain, and keeps the messaging loop independent of AI.
- The UI must not advertise capabilities it cannot perform; no intelligence controls appear until an adapter reports them available.
- QVAC's HTTP server remains a valid alternative transport for a trusted local/desktop GPU host (blueprint §10 offload allowance) and can implement the same interface.
- Users who never install a model never pay the storage, battery or privacy cost.

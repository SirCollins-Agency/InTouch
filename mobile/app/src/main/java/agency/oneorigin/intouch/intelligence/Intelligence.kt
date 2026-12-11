package agency.oneorigin.intouch.intelligence

/**
 * Optional on-device intelligence, per blueprint §10 (Selective Intelligence
 * Architecture). AI is never required for ordinary communication: the messaging
 * core must work with no adapter installed, and every capability here is
 * opt-in, local, and consent-gated.
 *
 * The concrete implementation is QVAC (https://qvac.tether.io), which ships a
 * Kotlin/Android runtime behind `io.tether:qvac-sdk-kotlin`. That SDK is still
 * preview-only (Kotlin 2.3+, API 29+, arm64), so v0.01 defines the seam and
 * ships [NoIntelligence]; the Ring 3 milestone wires QVAC into it.
 */
enum class IntelligenceCapability(val label: String) {
    TextGeneration("Draft and rewrite"),
    Transcription("Voice transcription"),
    Translation("Translate messages"),
    Ocr("Document scan"),
    TextToSpeech("Read aloud"),
    Embeddings("Search by meaning"),
    ImageGeneration("Create images"),
}

/** A single capability request. Text never leaves the device. */
data class IntelligenceRequest(
    val capability: IntelligenceCapability,
    val input: String,
    val options: Map<String, String> = emptyMap(),
)

sealed interface IntelligenceResult {
    data class Text(val value: String) : IntelligenceResult
    data class Bytes(val value: ByteArray) : IntelligenceResult
    data class Failure(val reason: String) : IntelligenceResult
}

/**
 * Contract the UI programs against. Implementations must be safe to call from
 * any dispatcher, must not block the main thread, and must return
 * [IntelligenceResult.Failure] rather than throwing when a model is missing.
 */
interface IntelligenceAdapter {
    /** Capabilities actually usable right now (models present and verified). */
    val available: Set<IntelligenceCapability>

    /** Human-readable explanation when [available] is empty. */
    val status: String

    suspend fun run(request: IntelligenceRequest): IntelligenceResult
}

/**
 * v0.01 default. Keeps the app fully functional while making the absence of
 * intelligence explicit instead of silently degrading.
 */
object NoIntelligence : IntelligenceAdapter {
    override val available: Set<IntelligenceCapability> = emptySet()
    override val status: String =
        "On-device intelligence is not installed. Messaging does not depend on it."

    override suspend fun run(request: IntelligenceRequest): IntelligenceResult =
        IntelligenceResult.Failure(status)
}

/**
 * Single swap point for the Ring 3 implementation. Nothing else in the app
 * references a concrete adapter, so installing QVAC does not ripple through the
 * screens.
 */
object Intelligence {
    @Volatile
    var adapter: IntelligenceAdapter = NoIntelligence
        private set

    fun install(next: IntelligenceAdapter) {
        adapter = next
    }

    fun supports(capability: IntelligenceCapability): Boolean =
        capability in adapter.available
}

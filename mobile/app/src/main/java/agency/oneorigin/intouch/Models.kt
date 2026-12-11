package agency.oneorigin.intouch

import org.json.JSONObject
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit

data class Identity(
    val id: String,
    val handle: String,
    val displayName: String,
    val signingKey: String,
    val encryptionKey: String,
    val createdAt: Instant,
) {
    val shortId: String get() = id.shorten()
    val initials: String get() = initialsOf(displayName)
}

data class Contact(
    val id: String,
    val handle: String,
    val displayName: String,
    val signingKey: String,
    val encryptionKey: String,
    val relayUrl: String,
    val verifiedAt: Instant,
    val source: String,
) {
    val shortId: String get() = id.shorten()
    val initials: String get() = initialsOf(displayName)
}

enum class Direction { In, Out }

data class Message(
    val id: String,
    val peerId: String,
    val peerHandle: String,
    val direction: Direction,
    val body: String,
    val createdAt: Instant,
    val status: String,
) {
    val outgoing: Boolean get() = direction == Direction.Out
    val queued: Boolean get() = outgoing && status == "queued"
}

data class InviteInfo(
    val uri: String,
    val relayUrl: String,
    val expiresAt: Instant,
)

data class SyncSummary(
    val received: Int,
    val duplicates: Int,
    val delivered: Int,
    val errors: List<String>,
)

data class RelayInfo(
    val name: String,
    val version: String,
    val protocolVersion: Int,
)

fun JSONObject.toIdentity(): Identity = Identity(
    id = getString("id"),
    handle = getString("handle"),
    displayName = getString("display_name"),
    signingKey = getString("signing_key"),
    encryptionKey = getString("encryption_key"),
    createdAt = parseInstant(optString("created_at")),
)

fun JSONObject.toContact(): Contact = Contact(
    id = getString("id"),
    handle = getString("handle"),
    displayName = getString("display_name"),
    signingKey = getString("signing_key"),
    encryptionKey = getString("encryption_key"),
    relayUrl = getString("relay_url"),
    verifiedAt = parseInstant(optString("verified_at")),
    source = optString("source", "invite"),
)

fun JSONObject.toMessage(): Message = Message(
    id = getString("id"),
    peerId = getString("peer_id"),
    peerHandle = getString("peer_handle"),
    direction = if (optString("direction") == "out") Direction.Out else Direction.In,
    body = getString("body"),
    createdAt = parseInstant(optString("created_at")),
    status = optString("status", "sent"),
)

fun parseInstant(value: String): Instant =
    runCatching { Instant.parse(value) }.getOrElse { Instant.now() }

fun initialsOf(value: String): String {
    val parts = value
        .removePrefix("@")
        .split(' ', '.', '_', '-')
        .filter { it.isNotBlank() }
    return when {
        parts.isEmpty() -> "?"
        parts.size == 1 -> parts.first().take(2).uppercase()
        else -> "${parts.first().first()}${parts.last().first()}".uppercase()
    }
}

fun String.shorten(): String =
    if (length <= 20) this else "${take(12)}…${takeLast(5)}"

fun handleHost(url: String): String = url
    .removePrefix("https://")
    .removePrefix("http://")
    .trimEnd('/')
    .ifBlank { "no relay" }

private val timeFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("HH:mm")
private val dayFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("EEE d MMM")
private val dateFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("d MMM")

fun Instant.timeLabel(): String = timeFormatter.format(atZone(ZoneId.systemDefault()))

fun Instant.relativeDayLabel(): String {
    val zone = ZoneId.systemDefault()
    val day = atZone(zone).toLocalDate()
    val today = LocalDate.now(zone)
    return when {
        day == today -> "Today"
        day == today.minusDays(1) -> "Yesterday"
        day.year != today.year -> dayFormatter.format(this.atZone(zone))
        else -> dateFormatter.format(this.atZone(zone))
    }
}

fun dayKey(instant: Instant): LocalDate =
    instant.atZone(ZoneId.systemDefault()).toLocalDate()

fun Instant.relativeTimeLabel(): String {
    val zone = ZoneId.systemDefault()
    val now = Instant.now()
    val minutes = ChronoUnit.MINUTES.between(this, now)
    val day = atZone(zone).toLocalDate()
    val today = LocalDate.now(zone)
    return when {
        minutes in 0..0 -> "now"
        minutes in 1..59 -> "${minutes}m"
        day == today -> timeLabel()
        day == today.minusDays(1) -> "Yesterday"
        else -> dateFormatter.format(atZone(zone))
    }
}

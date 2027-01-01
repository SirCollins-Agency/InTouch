package agency.oneorigin.intouch

import org.json.JSONArray
import org.json.JSONObject
import java.math.BigInteger
import java.security.MessageDigest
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

    /** Human-checkable digest of the keys pinned for this contact. */
    val safetyNumber: String
        get() {
            val digest = MessageDigest.getInstance("SHA-256")
            digest.update("intouch.safety.v1".toByteArray())
            digest.update(signingKey.toByteArray())
            digest.update(encryptionKey.toByteArray())
            val bytes = digest.digest().copyOfRange(0, 16)
            return BigInteger(1, bytes).toString().padStart(40, '0').take(40).chunked(5).joinToString(" ")
        }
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

    /** Human-checkable digest of the keys pinned for this contact. */
    val safetyNumber: String
        get() {
            val digest = MessageDigest.getInstance("SHA-256")
            digest.update("intouch.safety.v1".toByteArray())
            digest.update(signingKey.toByteArray())
            digest.update(encryptionKey.toByteArray())
            val bytes = digest.digest().copyOfRange(0, 16)
            return BigInteger(1, bytes).toString().padStart(40, '0').take(40).chunked(5).joinToString(" ")
        }
}

enum class Direction { In, Out }

data class FileAttachment(
    val id: String,
    val name: String,
    val mime: String,
    val size: Long,
    val digest: String,
    val relay: String,
) {
    val readableSize: String
        get() = when {
            size >= 1024 * 1024 -> String.format("%.1f MB", size / (1024.0 * 1024.0))
            size >= 1024 -> String.format("%.0f KB", size / 1024.0)
            else -> "$size B"
        }
}

data class Message(
    val id: String,
    val peerId: String,
    val peerHandle: String,
    val direction: Direction,
    val body: String,
    val createdAt: Instant,
    val status: String,
    val file: FileAttachment? = null,
    val replyTo: String? = null,
    val editOf: String? = null,
    val forwardedFrom: String? = null,
    val editedAt: Instant? = null,
) {
    val outgoing: Boolean get() = direction == Direction.Out
    val queued: Boolean get() = outgoing && status == "queued"
    val failed: Boolean get() = outgoing && status == "failed"
    val edited: Boolean get() = editedAt != null
    val text: String get() = file?.name ?: body
}

data class InviteInfo(
    val uri: String,
    val relayUrl: String,
    val expiresAt: Instant,
)

enum class AvatarMode(val wire: String) {
    Gradient("gradient"),
    Photo("photo"),
    Initials("initials"),
    Solid("solid");

    companion object {
        fun from(value: String): AvatarMode = entries.firstOrNull { it.wire == value } ?: Gradient
    }
}

data class Avatar(
    val mode: AvatarMode = AvatarMode.Gradient,
    val color: String = "#2DD4BF",
    val photo: String? = null,
    val scale: Float = 1f,
    val offsetX: Float = 0f,
    val offsetY: Float = 0f,
    val presence: String = "active",
)

/**
 * Cover/banner presentation. It shares the same mode, colour and non-destructive
 * photo focus model as [Avatar], so profile and cover editing behave the same.
 */
data class Cover(
    val mode: AvatarMode = AvatarMode.Gradient,
    val color: String = "#2DD4BF",
    val photo: String? = null,
    val scale: Float = 1f,
    val offsetX: Float = 0f,
    val offsetY: Float = 0f,
)

data class ProfileLink(
    val label: String,
    val url: String,
)

data class Profile(
    val displayName: String,
    val handle: String,
    val status: String,
    val bio: String,
    val pronouns: String,
    val location: String,
    val website: String,
    val avatar: Avatar,
    val cover: Cover = Cover(),
    val links: List<ProfileLink>,
    val updatedAt: Instant,
) {
    val initials: String get() = initialsOf(displayName)
    val primaryLink: ProfileLink? get() = links.firstOrNull()

    fun toJson(): JSONObject = JSONObject().apply {
        put("version", 1)
        put("display_name", displayName)
        put("handle", handle)
        put("status", status)
        put("bio", bio)
        put("pronouns", pronouns)
        put("location", location)
        put("website", website)
        put("updated_at", updatedAt.toString())
        put("avatar", JSONObject().apply {
            put("mode", avatar.mode.wire)
            put("color", avatar.color)
            avatar.photo?.let { put("photo", it) }
            put("scale", avatar.scale.toDouble())
            put("offset_x", avatar.offsetX.toDouble())
            put("offset_y", avatar.offsetY.toDouble())
            put("presence", avatar.presence)
        })
        put("cover", JSONObject().apply {
            put("mode", cover.mode.wire)
            put("color", cover.color)
            cover.photo?.let { put("photo", it) }
            put("scale", cover.scale.toDouble())
            put("offset_x", cover.offsetX.toDouble())
            put("offset_y", cover.offsetY.toDouble())
        })
        put("links", JSONArray().apply {
            links.forEach { link ->
                put(JSONObject().apply {
                    put("label", link.label)
                    put("url", link.url)
                })
            }
        })
    }
}

data class QrMatrix(
    val version: Int,
    val size: Int,
    val errorCorrection: String,
    val rows: List<String>,
)

data class InviteCard(
    val uri: String,
    val shareUrl: String,
    val shortUrl: String?,
    val relayUrl: String,
    val expiresAt: Instant,
    val qr: QrMatrix,
    val shortError: String?,
)

enum class SpaceKind(val wire: String, val label: String) {
    Community("community", "Community"),
    Agency("agency", "Agency"),
    Platform("platform", "Platform");

    companion object {
        fun from(value: String): SpaceKind = entries.firstOrNull { it.wire == value } ?: Community
    }
}

data class SpaceMember(
    val id: String,
    val handle: String,
    val displayName: String,
    val role: String,
    val joinedAt: Instant,
    val lastSeen: Instant?,
    val signingKey: String,
) {
    val initials: String get() = initialsOf(displayName)
}

enum class ChannelKind(val wire: String) {
    Text("text"),
    Announcement("announcement"),
    Stage("stage");

    companion object {
        fun from(value: String): ChannelKind = entries.firstOrNull { it.wire == value } ?: Text
    }
}

data class Channel(
    val id: String,
    val name: String,
    val kind: ChannelKind,
    val topic: String,
    val createdAt: Instant,
    val archived: Boolean,
    val position: Int,
)

data class Announcement(
    val id: String,
    val channelId: String,
    val authorId: String,
    val authorName: String,
    val title: String,
    val body: String,
    val createdAt: Instant,
    val pinned: Boolean,
)

data class SpaceEvent(
    val id: String,
    val title: String,
    val description: String,
    val startsAt: Instant,
    val endsAt: Instant?,
    val location: String,
    val createdBy: String,
    val createdAt: Instant,
)

data class SpaceResource(
    val id: String,
    val title: String,
    val reference: String,
    val kind: String,
    val addedBy: String,
    val createdAt: Instant,
)

data class Boundary(
    val id: String,
    val name: String,
    val description: String,
    val appliesToChannel: String,
)

data class SpaceSummary(
    val id: String,
    val kind: SpaceKind,
    val name: String,
    val handle: String,
    val description: String,
    val color: String,
    val role: String,
    val memberCount: Int,
    val channelCount: Int,
    val eventCount: Int,
    val resourceCount: Int,
    val lastActivity: Instant?,
) {
    val initials: String get() = initialsOf(name)
}

data class SpaceView(
    val id: String,
    val kind: SpaceKind,
    val name: String,
    val handle: String,
    val description: String,
    val color: String,
    val ownerId: String,
    val role: String,
    val visibility: String,
    val joinPolicy: String,
    val memberCount: Int,
    val members: List<SpaceMember>,
    val channels: List<Channel>,
    val announcements: List<Announcement>,
    val events: List<SpaceEvent>,
    val resources: List<SpaceResource>,
    val boundaries: List<Boundary>,
    val createdAt: Instant,
    val updatedAt: Instant,
) {
    val initials: String get() = initialsOf(name)

    fun channel(id: String): Channel? = channels.firstOrNull { it.id == id }
}

data class SpaceMessage(
    val id: String,
    val spaceId: String,
    val channelId: String,
    val senderId: String,
    val senderName: String,
    val body: String,
    val createdAt: Instant,
    val direction: Direction,
    val status: String,
) {
    val outgoing: Boolean get() = direction == Direction.Out
}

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

fun JSONObject.toMessage(): Message {
    val raw = optString("body")
    val file = runCatching {
        val json = JSONObject(raw)
        if (json.optString("kind") != "file") return@runCatching null
        FileAttachment(
            id = json.getString("id"),
            name = json.optString("name", "Attachment"),
            mime = json.optString("mime", "application/octet-stream"),
            size = json.optLong("size"),
            digest = json.optString("digest"),
            relay = json.optString("relay"),
        )
    }.getOrNull()
    return Message(
        id = getString("id"),
        peerId = getString("peer_id"),
        peerHandle = getString("peer_handle"),
        direction = if (optString("direction") == "out") Direction.Out else Direction.In,
        body = raw,
        createdAt = parseInstant(optString("created_at")),
        status = optString("status", "sent"),
        file = file,
        replyTo = optString("reply_to").takeIf { it.isNotBlank() && it != "null" },
        editOf = optString("edit_of").takeIf { it.isNotBlank() && it != "null" },
        forwardedFrom = optString("forwarded_from").takeIf { it.isNotBlank() && it != "null" },
        editedAt = optString("edited_at")
            .takeIf { it.isNotBlank() && it != "null" }
            ?.let(::parseInstant),
    )
}

fun JSONObject.toAvatar(): Avatar = Avatar(
    mode = AvatarMode.from(optString("mode", "gradient")),
    color = optString("color", "#2DD4BF"),
    photo = optString("photo").takeIf { it.isNotBlank() },
    scale = optDouble("scale", 1.0).toFloat(),
    offsetX = optDouble("offset_x", 0.0).toFloat(),
    offsetY = optDouble("offset_y", 0.0).toFloat(),
    presence = optString("presence", "active"),
)

fun JSONObject.toCover(): Cover = Cover(
    mode = AvatarMode.from(optString("mode", "gradient")),
    color = optString("color", "#2DD4BF"),
    photo = optString("photo").takeIf { it.isNotBlank() },
    scale = optDouble("scale", 1.0).toFloat(),
    offsetX = optDouble("offset_x", 0.0).toFloat(),
    offsetY = optDouble("offset_y", 0.0).toFloat(),
)

fun JSONObject.toProfile(): Profile = Profile(
    displayName = optString("display_name", "You"),
    handle = optString("handle", "@you"),
    status = optString("status"),
    bio = optString("bio"),
    pronouns = optString("pronouns"),
    location = optString("location"),
    website = optString("website"),
    avatar = optJSONObject("avatar")?.toAvatar() ?: Avatar(),
    cover = optJSONObject("cover")?.toCover() ?: Cover(),
    links = optJSONArray("links").mapObjects { link ->
        ProfileLink(
            label = link.optString("label"),
            url = link.optString("url"),
        )
    },
    updatedAt = parseInstant(optString("updated_at")),
)

fun JSONObject.toQrMatrix(): QrMatrix = QrMatrix(
    version = optInt("version"),
    size = optInt("size"),
    errorCorrection = optString("error_correction", "Q"),
    rows = optJSONArray("rows").mapStrings(),
)

fun JSONObject.toInviteCard(): InviteCard = InviteCard(
    uri = getString("uri"),
    shareUrl = optString("share_url", getString("uri")),
    shortUrl = optString("short_url").takeIf { it.isNotBlank() },
    relayUrl = optString("relay_url"),
    expiresAt = parseInstant(optString("expires_at")),
    qr = optJSONObject("qr")?.toQrMatrix() ?: QrMatrix(0, 0, "Q", emptyList()),
    shortError = optString("short_error").takeIf { it.isNotBlank() },
)

fun JSONObject.toSpaceSummary(): SpaceSummary = SpaceSummary(
    id = getString("id"),
    kind = SpaceKind.from(optString("kind")),
    name = optString("name", "Space"),
    handle = optString("handle"),
    description = optString("description"),
    color = optString("color", "#2DD4BF"),
    role = optString("role", "member"),
    memberCount = optInt("member_count"),
    channelCount = optInt("channel_count"),
    eventCount = optInt("event_count"),
    resourceCount = optInt("resource_count"),
    lastActivity = optString("last_activity").takeIf { it.isNotBlank() }?.let(::parseInstant),
)

fun JSONObject.toSpaceMember(): SpaceMember = SpaceMember(
    id = getString("id"),
    handle = optString("handle"),
    displayName = optString("display_name", "Member"),
    role = optString("role", "member"),
    joinedAt = parseInstant(optString("joined_at")),
    lastSeen = optString("last_seen").takeIf { it.isNotBlank() }?.let(::parseInstant),
    signingKey = optString("signing_key"),
)

fun JSONObject.toChannel(): Channel = Channel(
    id = getString("id"),
    name = optString("name", "channel"),
    kind = ChannelKind.from(optString("kind")),
    topic = optString("topic"),
    createdAt = parseInstant(optString("created_at")),
    archived = optBoolean("archived", false),
    position = optInt("position"),
)

fun JSONObject.toAnnouncement(): Announcement = Announcement(
    id = getString("id"),
    channelId = optString("channel_id"),
    authorId = optString("author_id"),
    authorName = optString("author_name", "Team"),
    title = optString("title"),
    body = optString("body"),
    createdAt = parseInstant(optString("created_at")),
    pinned = optBoolean("pinned", false),
)

fun JSONObject.toSpaceEvent(): SpaceEvent = SpaceEvent(
    id = getString("id"),
    title = optString("title"),
    description = optString("description"),
    startsAt = parseInstant(optString("starts_at")),
    endsAt = optString("ends_at").takeIf { it.isNotBlank() }?.let(::parseInstant),
    location = optString("location"),
    createdBy = optString("created_by"),
    createdAt = parseInstant(optString("created_at")),
)

fun JSONObject.toSpaceResource(): SpaceResource = SpaceResource(
    id = getString("id"),
    title = optString("title"),
    reference = optString("reference"),
    kind = optString("kind"),
    addedBy = optString("added_by"),
    createdAt = parseInstant(optString("created_at")),
)

fun JSONObject.toBoundary(): Boundary = Boundary(
    id = getString("id"),
    name = optString("name"),
    description = optString("description"),
    appliesToChannel = optString("applies_to_channel"),
)

fun JSONObject.toSpaceView(): SpaceView = SpaceView(
    id = getString("id"),
    kind = SpaceKind.from(optString("kind")),
    name = optString("name", "Space"),
    handle = optString("handle"),
    description = optString("description"),
    color = optString("color", "#2DD4BF"),
    ownerId = optString("owner_id"),
    role = optString("role", "member"),
    visibility = optString("visibility", "private"),
    joinPolicy = optString("join_policy", "invite"),
    memberCount = optInt("member_count"),
    members = optJSONArray("members").mapObjects { it.toSpaceMember() },
    channels = optJSONArray("channels").mapObjects { it.toChannel() },
    announcements = optJSONArray("announcements").mapObjects { it.toAnnouncement() },
    events = optJSONArray("events").mapObjects { it.toSpaceEvent() },
    resources = optJSONArray("resources").mapObjects { it.toSpaceResource() },
    boundaries = optJSONArray("boundaries").mapObjects { it.toBoundary() },
    createdAt = parseInstant(optString("created_at")),
    updatedAt = parseInstant(optString("updated_at")),
)

fun JSONObject.toSpaceMessage(): SpaceMessage = SpaceMessage(
    id = getString("id"),
    spaceId = optString("space_id"),
    channelId = optString("channel_id"),
    senderId = optString("sender_id"),
    senderName = optString("sender_name", "Member"),
    body = optString("body"),
    createdAt = parseInstant(optString("created_at")),
    direction = if (optString("direction") == "out") Direction.Out else Direction.In,
    status = optString("status", "sent"),
)

private inline fun <T> JSONArray?.mapObjects(transform: (JSONObject) -> T): List<T> {
    if (this == null) return emptyList()
    val result = ArrayList<T>(length())
    for (index in 0 until length()) {
        optJSONObject(index)?.let { result += transform(it) }
    }
    return result
}

private fun JSONArray?.mapStrings(): List<String> {
    if (this == null) return emptyList()
    val result = ArrayList<String>(length())
    for (index in 0 until length()) {
        result += optString(index)
    }
    return result
}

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

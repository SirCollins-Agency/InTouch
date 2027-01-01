package agency.oneorigin.intouch

import android.app.Application
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import android.webkit.MimeTypeMap
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import java.io.File
import java.time.Instant
import java.util.UUID

enum class Phase { Locked, Unlocked }

enum class Tone { Info, Success, Error }

data class Banner(val id: Int, val message: String, val tone: Tone)

data class AppState(
    val loading: Boolean = true,
    val phase: Phase = Phase.Locked,
    val hasVault: Boolean = false,
    val identity: Identity? = null,
    val profile: Profile? = null,
    val contacts: List<Contact> = emptyList(),
    val messages: List<Message> = emptyList(),
    val spaces: List<SpaceSummary> = emptyList(),
    val relayUrl: String = "",
    val outboxCount: Int = 0,
    val activePeerId: String? = null,
    val activeSpace: SpaceView? = null,
    val activeChannelId: String? = null,
    val spaceMessages: List<SpaceMessage> = emptyList(),
    val spaceLoading: Boolean = false,
    val busy: Boolean = false,
    val syncing: Boolean = false,
    val lastSynced: Instant? = null,
    val inviteCard: InviteCard? = null,
    val inviteLoading: Boolean = false,
    val spaceInvite: InviteCard? = null,
    val spaceInviteLoading: Boolean = false,
    val drafts: Map<String, String> = emptyMap(),
    val banner: Banner? = null,
) {
    val activeContact: Contact?
        get() = contacts.firstOrNull { it.id == activePeerId }

    val activeChannel: Channel?
        get() = activeSpace?.channel(activeChannelId ?: "")
}

class InTouchViewModel(application: Application) : AndroidViewModel(application) {
    private val home = File(application.filesDir, "vault").absolutePath
    private val api = InTouchApi(home)
    val session = SessionStore(application)
    private val _state = MutableStateFlow(AppState())
    val state: StateFlow<AppState> = _state.asStateFlow()
    private var bannerCounter = 0

    init {
        viewModelScope.launch {
            val exists = withContext(Dispatchers.IO) {
                File(home, "vault.json").exists() && File(home, "intouch.db").exists()
            }
            _state.update { it.copy(loading = false, hasVault = exists) }
        }
        // No idle polling loop: wake-ups come from the UnifiedPush receiver
        // (short-lived headless session) or explicit user actions. Relays stay
        // authoritative and envelopes are always verified on sync.
    }

    fun createIdentity(
        handle: String,
        displayName: String,
        passphrase: String,
        relay: String,
    ) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("init") {
                    put("passphrase", passphrase)
                    put("handle", handle)
                    put("display_name", displayName)
                    if (relay.isNotBlank()) put("relay", relay.trim())
                }
            }.onSuccess { data ->
                applyBootstrap(data)
                _state.update {
                    it.copy(
                        busy = false,
                        phase = Phase.Unlocked,
                        hasVault = true,
                        lastSynced = Instant.now(),
                    )
                }
                SessionState.foregroundUnlocked = true
                session.backgroundSessionExpiresAt = 0L
                banner("Your identity is ready. Invite someone you trust.", Tone.Success)
            }.onFailure { fail(it) }
        }
    }

    fun unlock(passphrase: String) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("unlock") { put("passphrase", passphrase) }
            }.onSuccess { data ->
                applyBootstrap(data)
                SessionState.foregroundUnlocked = true
                session.backgroundSessionExpiresAt = 0L
                _state.update {
                    it.copy(
                        busy = false,
                        phase = Phase.Unlocked,
                        lastSynced = Instant.now(),
                    )
                }
            }.onFailure { fail(it) }
        }
    }

    /**
     * Unlock from a hardware-wrapped vault key. The key is base64url-encoded for
     * the JNI bridge and never written to disk by the app.
     */
    fun unlockWithKey(key: ByteArray, onResult: (Boolean) -> Unit = {}) {
        if (_state.value.busy) {
            key.fill(0)
            return
        }
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                val encoded = Base64.encodeToString(
                    key,
                    Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP,
                )
                try {
                    api.call("unlock_key") { put("key", encoded) }
                } finally {
                    key.fill(0)
                }
            }.onSuccess { data ->
                applyBootstrap(data)
                SessionState.foregroundUnlocked = true
                session.backgroundSessionExpiresAt = 0L
                _state.update {
                    it.copy(
                        busy = false,
                        phase = Phase.Unlocked,
                        lastSynced = Instant.now(),
                    )
                }
                onResult(true)
            }.onFailure {
                fail(it)
                onResult(false)
            }
        }
    }

    /** Hand the unlocked vault key to a user-authenticated Keystore wrapper. */
    fun exportKey(onReady: (ByteArray) -> Unit, onError: (String) -> Unit) {
        viewModelScope.launch {
            runCatching { api.call("export_key") }
                .onSuccess { data ->
                    runCatching {
                        Base64.decode(
                            data.optString("key"),
                            Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP,
                        )
                    }.onSuccess(onReady)
                        .onFailure { onError("The vault key could not be read.") }
                }
                .onFailure { onError(it.message ?: "The vault key could not be read.") }
        }
    }

    fun lock() {
        viewModelScope.launch {
            runCatching { api.call("lock") }
            SessionState.foregroundUnlocked = false
            session.backgroundSessionExpiresAt = 0L
            _state.update {
                it.copy(
                    phase = Phase.Locked,
                    identity = null,
                    profile = null,
                    contacts = emptyList(),
                    messages = emptyList(),
                    spaces = emptyList(),
                    activePeerId = null,
                    activeSpace = null,
                    activeChannelId = null,
                    spaceMessages = emptyList(),
                    outboxCount = 0,
                    inviteCard = null,
                    spaceInvite = null,
                    drafts = emptyMap(),
                    lastSynced = null,
                )
            }
            banner("Vault locked.", Tone.Info)
        }
    }

    /** Erase the local vault and every unlock hint, returning to a fresh install. */
    fun resetVault() {
        viewModelScope.launch {
            runCatching { api.call("lock") }
            SessionState.foregroundUnlocked = false
            withContext(Dispatchers.IO) {
                File(home).deleteRecursively()
                File(getApplication<Application>().filesDir, "avatars").deleteRecursively()
            }
            runCatching {
                QuickUnlock(session).clear()
                BackgroundUnlock(session).clear()
            }
            session.resetForFreshStart()
            _state.value = AppState(loading = false, hasVault = false)
            banner("This device is fresh again.", Tone.Info)
        }
    }

    fun refresh() {
        if (_state.value.phase != Phase.Unlocked) return
        viewModelScope.launch {
            runCatching { api.call("bootstrap") }
                .onSuccess { data -> applyBootstrap(data) }
                .onFailure { fail(it) }
        }
    }

    fun selectPeer(peerId: String) {
        _state.update { it.copy(activePeerId = peerId) }
    }

    fun clearPeer() {
        _state.update { it.copy(activePeerId = null) }
    }

    fun updateDraft(peerId: String, text: String) {
        _state.update { state ->
            val drafts = state.drafts.toMutableMap()
            if (text.isEmpty()) drafts.remove(peerId) else drafts[peerId] = text
            state.copy(drafts = drafts)
        }
    }

    fun send(
        peerId: String,
        body: String,
        replyTo: String? = null,
        onSent: () -> Unit,
        editOf: String? = null,
        forward: Boolean = false,
        forwardedFrom: String? = null,
    ) {
        val trimmed = body.trim()
        if (trimmed.isEmpty() || _state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("send") {
                    put("peer_id", peerId)
                    put("body", trimmed)
                    if (!replyTo.isNullOrBlank()) put("reply_to", replyTo)
                    if (!editOf.isNullOrBlank()) put("edit_of", editOf)
                    if (forward) {
                        put("forward", true)
                        if (!forwardedFrom.isNullOrBlank()) put("forwarded_from", forwardedFrom)
                    }
                }
            }.onSuccess { data ->
                onSent()
                val delivered = data.optBoolean("delivered", false)
                val error = data.optString("error", "")
                val verb = when {
                    editOf != null -> "Edit"
                    forward -> "Forward"
                    else -> "Message"
                }
                refreshNow()
                _state.update { state ->
                    state.copy(busy = false, drafts = state.drafts - peerId)
                }
                if (delivered) {
                    banner("$verb delivered via relay.", Tone.Success)
                } else {
                    banner(
                        "$verb encrypted and queued. Sync when the relay is reachable." +
                            if (error.isNotBlank()) " ($error)" else "",
                        Tone.Info,
                    )
                }
            }.onFailure { fail(it) }
        }
    }

    /** Edit one of our own messages with an encrypted replacement envelope. */
    fun editMessage(
        peerId: String,
        messageId: String,
        body: String,
        onSent: () -> Unit,
    ) = send(peerId, body, onSent = onSent, editOf = messageId)

    /** Forward a message into another verified conversation. */
    fun forwardMessage(
        peerId: String,
        body: String,
        forwardedFrom: String?,
        onSent: () -> Unit,
    ) = send(peerId, body, onSent = onSent, forward = true, forwardedFrom = forwardedFrom)

    /** Remove a message from this device's vault (remote copies stay intact). */
    fun deleteMessage(messageId: String, onDone: () -> Unit = {}) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("delete_message") { put("id", messageId) }
            }.onSuccess {
                onDone()
                refreshNow()
                _state.update { it.copy(busy = false) }
            }.onFailure { fail(it) }
        }
    }

    fun sync(silent: Boolean = false) {
        if (_state.value.syncing) return
        _state.update { it.copy(syncing = true) }
        viewModelScope.launch {
            runCatching { api.call("sync") }
                .onSuccess { data ->
                    val received = data.optInt("received")
                    val delivered = data.optInt("delivered")
                    val duplicates = data.optInt("duplicates")
                    val errors = data.optJSONArray("errors").toStringList()
                    refreshNow()
                    refreshActiveSpace()
                    _state.update {
                        it.copy(syncing = false, lastSynced = Instant.now())
                    }
                    if (silent) {
                        if (received > 0 && !AppVisibility.foreground) {
                            Notifications.incoming(getApplication(), received)
                        }
                        return@onSuccess
                    }
                    val parts = buildList {
                        if (received > 0) add("$received new")
                        if (delivered > 0) add("$delivered delivered")
                        if (duplicates > 0) add("$duplicates duplicate")
                    }
                    if (errors.isNotEmpty()) {
                        banner(errors.first(), Tone.Error)
                    } else if (parts.isEmpty()) {
                        banner("You're up to date.", Tone.Info)
                    } else {
                        banner("Sync complete · ${parts.joinToString(", ")}.", Tone.Success)
                    }
                }
                .onFailure { if (!silent) fail(it) else _state.update { state -> state.copy(syncing = false) } }
        }
    }

    fun addContact(link: String, onSuccess: () -> Unit = {}) {
        val trimmed = link.trim()
        if (trimmed.isEmpty() || _state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("add_contact") { put("link", trimmed) }
            }.onSuccess { data ->
                val contact = data.toContact()
                refreshNow()
                _state.update { it.copy(busy = false) }
                onSuccess()
                banner("${contact.displayName} is now a verified contact.", Tone.Success)
            }.onFailure { fail(it) }
        }
    }

    /** Encrypt, upload and send one local file to a verified contact. */
    fun sendFile(peerId: String, uri: Uri) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                val staged = withContext(Dispatchers.IO) { stageFile(uri) }
                api.call("send_file") {
                    put("peer_id", peerId)
                    put("name", staged.name)
                    put("mime", staged.mime)
                    put("path", staged.file.absolutePath)
                }
            }.onSuccess { data ->
                refreshNow()
                _state.update { it.copy(busy = false) }
                val queued = data.optString("error").takeIf { it.isNotBlank() && it != "null" }
                if (queued != null) {
                    banner("File sealed and queued. It will retry automatically.", Tone.Info)
                } else {
                    banner("File sealed and delivered.", Tone.Success)
                }
            }.onFailure { fail(it) }
        }
    }

    /** Download, decrypt and verify an incoming attachment into the cache. */
    fun downloadAttachment(message: Message, onReady: (File, String) -> Unit) {
        val file = message.file ?: return
        viewModelScope.launch {
            runCatching {
                val safe = file.name.replace(Regex("[^A-Za-z0-9._-]"), "_").take(80)
                val target = File(
                    getApplication<Application>().cacheDir,
                    "in-${file.id.take(8)}-$safe",
                )
                if (!target.exists() || target.length() != file.size) {
                    api.call("fetch_attachment") {
                        put("body", message.body)
                        put("path", target.absolutePath)
                    }
                }
                onReady(target, file.mime)
            }.onFailure {
                banner("Attachment unavailable: ${it.message ?: "relay error"}", Tone.Error)
            }
        }
    }

    /** Publish or withdraw this identity's signed directory record. */
    fun publishDirectory(listed: Boolean, onResult: (Boolean) -> Unit = {}) {
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("publish_directory") { put("listed", listed) }
            }.onSuccess {
                _state.update { state -> state.copy(busy = false) }
                banner(
                    if (listed) "You are discoverable as ${_state.value.identity?.handle ?: "your handle"}."
                    else "Directory listing withdrawn.",
                    Tone.Success,
                )
                onResult(true)
            }.onFailure {
                fail(it)
                onResult(false)
            }
        }
    }

    /** Resolve @handle on the relay directory and add the verified contact. */
    fun addContactByHandle(handle: String, onSuccess: () -> Unit = {}) {
        val trimmed = handle.trim()
        if (trimmed.isEmpty() || _state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("add_directory_contact") { put("handle", trimmed) }
            }.onSuccess { data ->
                val contact = data.toContact()
                refreshNow()
                _state.update { it.copy(busy = false) }
                onSuccess()
                banner("${contact.displayName} is now a verified contact.", Tone.Success)
            }.onFailure { fail(it) }
        }
    }

    private data class StagedFile(val file: File, val name: String, val mime: String)

    private fun stageFile(uri: Uri): StagedFile {
        val resolver = getApplication<Application>().contentResolver
        var name = "attachment"
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (index >= 0) cursor.getString(index)?.takeIf { it.isNotBlank() }?.let { name = it }
            }
        }
        val mime = resolver.getType(uri)
            ?: MimeTypeMap.getSingleton()
                .getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
            ?: "application/octet-stream"
        val target = File(
            getApplication<Application>().cacheDir,
            "send-${UUID.randomUUID()}-${name.replace(Regex("[^A-Za-z0-9._-]"), "_").take(60)}",
        )
        resolver.openInputStream(uri)?.use { input ->
            target.outputStream().use { output -> input.copyTo(output, 64 * 1024) }
        } ?: error("The selected file could not be read.")
        if (target.length() > 8L * 1024 * 1024) {
            target.delete()
            error("Files must be 8 MiB or smaller.")
        }
        if (target.length() == 0L) {
            target.delete()
            error("The selected file is empty.")
        }
        return StagedFile(target, name, mime)
    }

    /**
     * Resolve a short link to its signed payload so the app can route it to
     * either a contact invitation or a Space invitation.
     */
    fun resolveLink(link: String, onResult: (String?) -> Unit) {
        val trimmed = link.trim()
        if (trimmed.isEmpty()) {
            onResult(null)
            return
        }
        viewModelScope.launch {
            runCatching {
                api.call("resolve_link") { put("link", trimmed) }
            }.onSuccess { data ->
                onResult(data.optString("uri").takeIf { it.isNotBlank() })
            }.onFailure {
                onResult(null)
            }
        }
    }

    fun openInvite() {
        if (_state.value.inviteLoading) return
        _state.update { it.copy(inviteLoading = true) }
        viewModelScope.launch {
            runCatching { api.call("invite") }
                .onSuccess { data ->
                    val card = data.toInviteCard()
                    _state.update { it.copy(inviteLoading = false, inviteCard = card) }
                }
                .onFailure {
                    _state.update { state -> state.copy(inviteLoading = false) }
                    fail(it)
                }
        }
    }

    fun dismissInvite() {
        _state.update { it.copy(inviteCard = null) }
    }

    fun saveProfile(profile: Profile, onSaved: () -> Unit = {}) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("update_profile") { put("profile", profile.toJson()) }
            }.onSuccess { data ->
                val saved = data.toProfile()
                _state.update { state ->
                    state.copy(
                        busy = false,
                        profile = saved,
                        identity = state.identity?.copy(
                            handle = saved.handle,
                            displayName = saved.displayName,
                        ),
                    )
                }
                onSaved()
                banner("Profile updated.", Tone.Success)
            }.onFailure { fail(it) }
        }
    }

    fun setPresence(presence: String) {
        viewModelScope.launch {
            runCatching {
                api.call("set_presence") { put("presence", presence) }
            }.onSuccess { data ->
                val value = data.optString("presence", presence)
                _state.update { state ->
                    state.copy(
                        profile = state.profile?.let {
                            it.copy(avatar = it.avatar.copy(presence = value))
                        },
                    )
                }
            }.onFailure { fail(it) }
        }
    }

    fun openSpace(spaceId: String) {
        _state.update { it.copy(spaceLoading = true) }
        viewModelScope.launch {
            runCatching {
                api.call("space") { put("space_id", spaceId) }
            }.onSuccess { data ->
                val view = data.toSpaceView()
                val channelId = _state.value.activeChannelId
                    ?.takeIf { id -> view.channels.any { it.id == id } }
                    ?: view.channels.firstOrNull { it.kind == ChannelKind.Text }?.id
                    ?: view.channels.firstOrNull()?.id
                _state.update {
                    it.copy(
                        spaceLoading = false,
                        activeSpace = view,
                        activeChannelId = channelId,
                        spaceMessages = if (channelId == null) {
                            emptyList()
                        } else {
                            it.spaceMessages
                        },
                    )
                }
                channelId?.let { loadSpaceMessages(spaceId, it) }
            }.onFailure {
                _state.update { state -> state.copy(spaceLoading = false) }
                fail(it)
            }
        }
    }

    fun closeSpace() {
        _state.update {
            it.copy(
                activeSpace = null,
                activeChannelId = null,
                spaceMessages = emptyList(),
            )
        }
    }

    fun selectChannel(channelId: String) {
        val space = _state.value.activeSpace ?: return
        _state.update { it.copy(activeChannelId = channelId, spaceMessages = emptyList()) }
        loadSpaceMessages(space.id, channelId)
    }

    private fun loadSpaceMessages(spaceId: String, channelId: String) {
        viewModelScope.launch {
            runCatching {
                api.call("space_messages") {
                    put("space_id", spaceId)
                    put("channel_id", channelId)
                    put("limit", 300)
                }
            }.onSuccess { data ->
                if (_state.value.activeSpace?.id != spaceId ||
                    _state.value.activeChannelId != channelId
                ) {
                    return@onSuccess
                }
                val messages = data.optJSONArray("messages").toSpaceMessageList()
                _state.update { it.copy(spaceMessages = messages) }
            }.onFailure { fail(it) }
        }
    }

    fun sendSpace(body: String, onSent: () -> Unit) {
        val trimmed = body.trim()
        val space = _state.value.activeSpace ?: return
        val channel = _state.value.activeChannelId ?: return
        if (trimmed.isEmpty() || _state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("space_send") {
                    put("space_id", space.id)
                    put("channel_id", channel)
                    put("body", trimmed)
                }
            }.onSuccess { data ->
                onSent()
                val delivered = data.optInt("delivered")
                val queued = data.optInt("queued")
                val errors = data.optJSONArray("errors").toStringList()
                loadSpaceMessages(space.id, channel)
                _state.update { it.copy(busy = false) }
                if (queued > 0) {
                    banner(
                        "Sealed to $delivered · $queued queued for later." +
                            if (errors.isNotEmpty()) " ${errors.first()}" else "",
                        Tone.Info,
                    )
                } else {
                    banner("Delivered to $delivered member${if (delivered == 1) "" else "s"}.", Tone.Success)
                }
            }.onFailure { fail(it) }
        }
    }

    fun createSpace(
        kind: SpaceKind,
        name: String,
        handle: String,
        description: String,
        color: String,
        onCreated: (String) -> Unit,
    ) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("space_create") {
                    put("kind", kind.wire)
                    put("name", name.trim())
                    put("handle", handle.trim())
                    put("description", description.trim())
                    put("color", color)
                }
            }.onSuccess { data ->
                val view = data.toSpaceView()
                refreshNow()
                _state.update { it.copy(busy = false, activeSpace = view) }
                onCreated(view.id)
                banner("${view.name} is ready.", Tone.Success)
            }.onFailure { fail(it) }
        }
    }

    fun joinSpace(link: String, onJoined: () -> Unit = {}) {
        val trimmed = link.trim()
        if (trimmed.isEmpty() || _state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("space_join") { put("link", trimmed) }
            }.onSuccess { data ->
                val view = data.toSpaceView()
                refreshNow()
                _state.update { it.copy(busy = false, activeSpace = view) }
                onJoined()
                banner("You joined ${view.name}.", Tone.Success)
            }.onFailure { fail(it) }
        }
    }

    fun openSpaceInvite(spaceId: String) {
        if (_state.value.spaceInviteLoading) return
        _state.update { it.copy(spaceInviteLoading = true) }
        viewModelScope.launch {
            runCatching {
                api.call("space_invite") { put("space_id", spaceId) }
            }.onSuccess { data ->
                val card = data.toInviteCard()
                _state.update { it.copy(spaceInviteLoading = false, spaceInvite = card) }
            }.onFailure {
                _state.update { state -> state.copy(spaceInviteLoading = false) }
                fail(it)
            }
        }
    }

    fun dismissSpaceInvite() {
        _state.update { it.copy(spaceInvite = null) }
    }

    fun spaceAction(
        op: String,
        payload: org.json.JSONObject.() -> Unit,
        onSuccess: () -> Unit = {},
    ) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching { api.call(op, payload) }
                .onSuccess {
                    _state.update { it.copy(busy = false) }
                    onSuccess()
                    _state.value.activeSpace?.id?.let(::openSpace)
                }
                .onFailure { fail(it) }
        }
    }

    fun leaveSpace(onLeft: () -> Unit = {}) {
        val space = _state.value.activeSpace ?: return
        viewModelScope.launch {
            runCatching {
                api.call("space_leave") { put("space_id", space.id) }
            }.onSuccess {
                closeSpace()
                refreshNow()
                onLeft()
                banner("You left ${space.name}.", Tone.Info)
            }.onFailure { fail(it) }
        }
    }

    fun setRelay(url: String, onSuccess: () -> Unit = {}) {
        val trimmed = url.trim()
        if (trimmed.isEmpty() || _state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("set_relay") { put("url", trimmed) }
            }.onSuccess {
                refreshNow()
                _state.update { it.copy(busy = false) }
                onSuccess()
                banner("Relay updated. New invitations use it.", Tone.Success)
            }.onFailure { fail(it) }
        }
    }

    fun checkRelay() {
        viewModelScope.launch {
            runCatching { api.call("relay_info") }
                .onSuccess { data ->
                    val info = RelayInfo(
                        name = data.optString("name", "Relay"),
                        version = data.optString("version", "?"),
                        protocolVersion = data.optInt("protocol_version"),
                    )
                    banner(
                        "${info.name} ${info.version} reachable · protocol ${info.protocolVersion}.",
                        Tone.Success,
                    )
                }
                .onFailure { banner(it.message ?: "Relay is unreachable.", Tone.Error) }
        }
    }

    /**
     * Queue one event-driven background sync using the Keystore-wrapped
     * background key and a short-lived native session. Does not reveal data in
     * the UI state when the foreground vault is locked.
     */
    fun wakeSync(ttlSeconds: Long = HeadlessSync.DEFAULT_TTL_SECONDS) {
        val app = getApplication<Application>()
        HeadlessSync.run(app, ttlSeconds) { received, error ->
            if (received > 0 && !AppVisibility.foreground) {
                Notifications.incoming(app, received)
            }
            if (error != null && AppVisibility.foreground) {
                banner("Background sync: $error", Tone.Info)
            }
        }
    }

    fun dismissBanner(id: Int) {
        _state.update { if (it.banner?.id == id) it.copy(banner = null) else it }
    }

    /** Surface a one-off message from the Activity-level session UI. */
    fun announce(message: String, tone: Tone = Tone.Info) {
        banner(message, tone)
    }

    private fun applyBootstrap(data: org.json.JSONObject) {
        val contacts = data.optJSONArray("contacts").toContactList()
        val messages = data.optJSONArray("messages").toMessageList()
        val spaces = data.optJSONArray("spaces").toSpaceSummaryList()
        val identity = data.optJSONObject("identity")?.toIdentity()
        val profile = data.optJSONObject("profile")?.toProfile()
        if (identity != null) {
            session.rememberIdentity(
                profile?.displayName ?: identity.displayName,
                profile?.handle ?: identity.handle,
            )
        }
        _state.update {
            it.copy(
                identity = identity,
                profile = profile,
                contacts = contacts,
                messages = messages,
                spaces = spaces,
                relayUrl = data.optString("relay_url"),
                outboxCount = data.optInt("outbox_count"),
                activePeerId = it.activePeerId?.takeIf { id -> contacts.any { c -> c.id == id } },
            )
        }
    }

    private suspend fun refreshNow() {
        runCatching { api.call("bootstrap") }
            .onSuccess { data -> applyBootstrap(data) }
    }

    private fun refreshActiveSpace() {
        val space = _state.value.activeSpace ?: return
        val channel = _state.value.activeChannelId
        viewModelScope.launch {
            runCatching { api.call("space") { put("space_id", space.id) } }
                .onSuccess { data ->
                    _state.update { it.copy(activeSpace = data.toSpaceView()) }
                }
            if (channel != null) loadSpaceMessages(space.id, channel)
        }
    }

    private fun fail(error: Throwable) {
        _state.update {
            it.copy(
                busy = false,
                syncing = false,
                inviteLoading = false,
                spaceLoading = false,
                spaceInviteLoading = false,
            )
        }
        banner(error.message ?: "Something went wrong.", Tone.Error)
    }

    private fun banner(message: String, tone: Tone) {
        bannerCounter += 1
        val banner = Banner(bannerCounter, message, tone)
        _state.update { it.copy(banner = banner) }
    }
}

private fun JSONArray?.toContactList(): List<Contact> {
    if (this == null) return emptyList()
    return buildList {
        for (index in 0 until length()) {
            optJSONObject(index)?.let { add(it.toContact()) }
        }
    }
}

private fun JSONArray?.toMessageList(): List<Message> {
    if (this == null) return emptyList()
    return buildList {
        for (index in 0 until length()) {
            optJSONObject(index)?.let { add(it.toMessage()) }
        }
    }
}

private fun JSONArray?.toSpaceSummaryList(): List<SpaceSummary> {
    if (this == null) return emptyList()
    return buildList {
        for (index in 0 until length()) {
            optJSONObject(index)?.let { add(it.toSpaceSummary()) }
        }
    }
}

private fun JSONArray?.toSpaceMessageList(): List<SpaceMessage> {
    if (this == null) return emptyList()
    return buildList {
        for (index in 0 until length()) {
            optJSONObject(index)?.let { add(it.toSpaceMessage()) }
        }
    }
}

private fun JSONArray?.toStringList(): List<String> {
    if (this == null) return emptyList()
    return buildList {
        for (index in 0 until length()) {
            optString(index).takeIf { it.isNotBlank() }?.let { add(it) }
        }
    }
}

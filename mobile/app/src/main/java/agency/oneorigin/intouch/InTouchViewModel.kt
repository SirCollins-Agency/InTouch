package agency.oneorigin.intouch

import android.app.Application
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

    fun lock() {
        viewModelScope.launch {
            runCatching { api.call("lock") }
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
                    lastSynced = null,
                )
            }
            banner("Vault locked.", Tone.Info)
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

    fun send(peerId: String, body: String, onSent: () -> Unit) {
        val trimmed = body.trim()
        if (trimmed.isEmpty() || _state.value.busy) return
        _state.update { it.copy(busy = true) }
        viewModelScope.launch {
            runCatching {
                api.call("send") {
                    put("peer_id", peerId)
                    put("body", trimmed)
                }
            }.onSuccess { data ->
                onSent()
                val delivered = data.optBoolean("delivered", false)
                val error = data.optString("error", "")
                refreshNow()
                _state.update { it.copy(busy = false) }
                if (delivered) {
                    banner("Delivered via relay.", Tone.Success)
                } else {
                    banner(
                        "Encrypted and queued. Sync when the relay is reachable." +
                            if (error.isNotBlank()) " ($error)" else "",
                        Tone.Info,
                    )
                }
            }.onFailure { fail(it) }
        }
    }

    fun sync() {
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
                .onFailure { fail(it) }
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

    /**
     * Resolve a short link to its signed payload so the app can route it to
     * either a contact invitation or a Space invitation.
     */
    fun resolveLink(link: String, onResult: (String) -> Unit) {
        val trimmed = link.trim()
        if (trimmed.isEmpty()) return
        viewModelScope.launch {
            runCatching {
                api.call("resolve_link") { put("link", trimmed) }
            }.onSuccess { data -> onResult(data.optString("uri", trimmed)) }
                .onFailure { onResult(trimmed) }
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

    fun dismissBanner(id: Int) {
        _state.update { if (it.banner?.id == id) it.copy(banner = null) else it }
    }

    private fun applyBootstrap(data: org.json.JSONObject) {
        val contacts = data.optJSONArray("contacts").toContactList()
        val messages = data.optJSONArray("messages").toMessageList()
        val spaces = data.optJSONArray("spaces").toSpaceSummaryList()
        _state.update {
            it.copy(
                identity = data.optJSONObject("identity")?.toIdentity(),
                profile = data.optJSONObject("profile")?.toProfile(),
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

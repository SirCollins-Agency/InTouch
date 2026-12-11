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
    val contacts: List<Contact> = emptyList(),
    val messages: List<Message> = emptyList(),
    val relayUrl: String = "",
    val outboxCount: Int = 0,
    val activePeerId: String? = null,
    val busy: Boolean = false,
    val syncing: Boolean = false,
    val lastSynced: Instant? = null,
    val invite: InviteInfo? = null,
    val inviteLoading: Boolean = false,
    val banner: Banner? = null,
) {
    val activeContact: Contact?
        get() = contacts.firstOrNull { it.id == activePeerId }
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
                    contacts = emptyList(),
                    messages = emptyList(),
                    activePeerId = null,
                    outboxCount = 0,
                    invite = null,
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

    fun openInvite() {
        if (_state.value.inviteLoading) return
        _state.update { it.copy(inviteLoading = true) }
        viewModelScope.launch {
            runCatching { api.call("invite") }
                .onSuccess { data ->
                    val invite = InviteInfo(
                        uri = data.getString("uri"),
                        relayUrl = data.getString("relay_url"),
                        expiresAt = parseInstant(data.optString("expires_at")),
                    )
                    _state.update { it.copy(inviteLoading = false, invite = invite) }
                }
                .onFailure {
                    _state.update { state -> state.copy(inviteLoading = false) }
                    fail(it)
                }
        }
    }

    fun dismissInvite() {
        _state.update { it.copy(invite = null) }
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
        _state.update {
            it.copy(
                identity = data.optJSONObject("identity")?.toIdentity(),
                contacts = contacts,
                messages = messages,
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

    private fun fail(error: Throwable) {
        _state.update { it.copy(busy = false, syncing = false, inviteLoading = false) }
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

private fun JSONArray?.toStringList(): List<String> {
    if (this == null) return emptyList()
    return buildList {
        for (index in 0 until length()) {
            optString(index).takeIf { it.isNotBlank() }?.let { add(it) }
        }
    }
}

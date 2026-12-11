package agency.oneorigin.intouch

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import agency.oneorigin.intouch.ui.AddContactSheet
import agency.oneorigin.intouch.ui.BannerHost
import agency.oneorigin.intouch.ui.BrandMark
import agency.oneorigin.intouch.ui.ContactSheet
import agency.oneorigin.intouch.ui.ConversationScreen
import agency.oneorigin.intouch.ui.GateScreen
import agency.oneorigin.intouch.ui.HomeScreen
import agency.oneorigin.intouch.ui.InviteSheet
import agency.oneorigin.intouch.ui.ProfileSheet
import agency.oneorigin.intouch.ui.RelaySheet
import agency.oneorigin.intouch.ui.theme.InTouchTheme
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        IntentBus.publish(intent)
        setContent {
            InTouchTheme {
                InTouchApp()
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        IntentBus.publish(intent)
    }
}

/** Carries `intouch://` links received through share sheets or deep links. */
object IntentBus {
    private val _incoming = MutableStateFlow<String?>(null)
    val incoming: StateFlow<String?> = _incoming

    fun publish(intent: Intent?) {
        val text = when (intent?.action) {
            Intent.ACTION_SEND -> intent.getStringExtra(Intent.EXTRA_TEXT)
            Intent.ACTION_VIEW -> intent.dataString
            else -> null
        }?.trim()
        if (!text.isNullOrBlank() && text.startsWith("intouch://")) {
            _incoming.value = text
        }
    }

    fun clear() {
        _incoming.value = null
    }
}

private sealed interface Sheet {
    data object Invite : Sheet
    data object AddContact : Sheet
    data object Relay : Sheet
    data object Profile : Sheet
    data class ContactInfo(val contact: Contact) : Sheet
}

@Composable
private fun InTouchApp() {
    val viewModel: InTouchViewModel = viewModel()
    val state by viewModel.state.collectAsStateWithLifecycle()
    val active = state.activeContact
    val clipboard = LocalClipboardManager.current
    var sheet by remember { mutableStateOf<Sheet?>(null) }
    var addPrefill by remember { mutableStateOf<String?>(null) }
    val incoming by IntentBus.incoming.collectAsStateWithLifecycle()

    // Sheet errors must outlive the transient banner (which auto-dismisses),
    // otherwise the reason a form failed disappears while the user is reading it.
    var sheetError by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(state.banner) {
        val banner = state.banner
        if (banner?.tone == Tone.Error) sheetError = banner.message
    }
    LaunchedEffect(sheet) { sheetError = null }

    LaunchedEffect(incoming) {
        val link = incoming ?: return@LaunchedEffect
        addPrefill = link
        sheet = Sheet.AddContact
        IntentBus.clear()
    }

    LaunchedEffect(state.phase) {
        if (state.phase == Phase.Unlocked) viewModel.sync()
    }

    LaunchedEffect(sheet) {
        if (sheet == Sheet.Invite) viewModel.openInvite()
    }

    BackHandler(enabled = active != null) { viewModel.clearPeer() }

    Box(Modifier.fillMaxSize()) {
        when {
            state.loading -> SplashScreen()
            state.phase == Phase.Locked || state.identity == null -> GateScreen(
                busy = state.busy,
                hasVault = state.hasVault,
                onCreate = { handle, name, passphrase, relay ->
                    viewModel.createIdentity(handle, name, passphrase, relay)
                },
                onUnlock = viewModel::unlock,
            )
            else -> AnimatedContent(
                targetState = active,
                transitionSpec = {
                    if (targetState != null) {
                        (slideInHorizontally { it / 3 } + fadeIn()) togetherWith
                            (slideOutHorizontally { -it / 6 } + fadeOut())
                    } else {
                        (slideInHorizontally { -it / 6 } + fadeIn()) togetherWith
                            (slideOutHorizontally { it / 3 } + fadeOut())
                    }
                },
                label = "screen",
            ) { contact ->
                if (contact == null) {
                    HomeScreen(
                        state = state,
                        onOpenConversation = { viewModel.selectPeer(it.id) },
                        onInvite = { sheet = Sheet.Invite },
                        onAddContact = {
                            addPrefill = null
                            sheet = Sheet.AddContact
                        },
                        onSync = viewModel::sync,
                        onProfile = { sheet = Sheet.Profile },
                        onRelay = { sheet = Sheet.Relay },
                    )
                } else {
                    ConversationScreen(
                        contact = contact,
                        messages = state.messages.filter { it.peerId == contact.id },
                        syncing = state.syncing,
                        onBack = viewModel::clearPeer,
                        onSend = { body, onSent ->
                            viewModel.send(contact.id, body, onSent)
                        },
                        onInfo = { sheet = Sheet.ContactInfo(contact) },
                    )
                }
            }
        }

        BannerHost(
            banner = state.banner,
            onDismiss = viewModel::dismissBanner,
            modifier = Modifier
                .align(Alignment.TopCenter)
                .statusBarsPadding(),
        )
    }

    when (val current = sheet) {
        null -> Unit

        Sheet.Invite -> InviteSheet(
            invite = state.invite,
            loading = state.inviteLoading,
            fallbackRelay = state.relayUrl,
            error = sheetError,
            onRegenerate = viewModel::openInvite,
            onDismiss = {
                sheet = null
                viewModel.dismissInvite()
            },
        )

        Sheet.AddContact -> AddContactSheet(
            initialLink = addPrefill,
            busy = state.busy,
            error = sheetError,
            onAdd = { link ->
                viewModel.addContact(link) {
                    sheet = null
                    addPrefill = null
                }
            },
            onDismiss = {
                sheet = null
                addPrefill = null
            },
        )

        Sheet.Relay -> RelaySheet(
            currentRelay = state.relayUrl,
            busy = state.busy,
            error = sheetError,
            onSave = { url ->
                viewModel.setRelay(url) { sheet = null }
            },
            onDismiss = { sheet = null },
        )

        Sheet.Profile -> state.identity?.let { identity ->
            ProfileSheet(
                identity = identity,
                relayUrl = state.relayUrl,
                outboxCount = state.outboxCount,
                messageCount = state.messages.size,
                contactCount = state.contacts.size,
                onRelay = { sheet = Sheet.Relay },
                onLock = {
                    sheet = null
                    viewModel.lock()
                },
                onDismiss = { sheet = null },
            )
        }

        is Sheet.ContactInfo -> ContactSheet(
            contact = current.contact,
            onDismiss = { sheet = null },
            onCopyId = {
                clipboard.setText(AnnotatedString(current.contact.id))
            },
        )
    }
}

@Composable
private fun SplashScreen() {
    Surface(color = MaterialTheme.colorScheme.background, modifier = Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            BrandMark(size = 76.dp)
            Spacer(Modifier.height(28.dp))
            CircularProgressIndicator(
                modifier = Modifier.size(22.dp),
                strokeWidth = 2.dp,
            )
        }
    }
}

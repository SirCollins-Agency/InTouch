package agency.oneorigin.intouch

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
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
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.core.content.FileProvider
import androidx.fragment.app.FragmentActivity
import agency.oneorigin.intouch.ui.AddContactSheet
import agency.oneorigin.intouch.ui.BannerHost
import agency.oneorigin.intouch.ui.BrandMark
import agency.oneorigin.intouch.ui.CoachAnchors
import agency.oneorigin.intouch.ui.CoachMarks
import agency.oneorigin.intouch.ui.CoachStep
import agency.oneorigin.intouch.ui.ContactSheet
import agency.oneorigin.intouch.ui.ConversationScreen
import agency.oneorigin.intouch.ui.CreateSpaceSheet
import agency.oneorigin.intouch.ui.GateScreen
import agency.oneorigin.intouch.ui.HomeScreen
import agency.oneorigin.intouch.ui.InviteSheet
import agency.oneorigin.intouch.ui.JoinSpaceSheet
import agency.oneorigin.intouch.ui.ProfileSheet
import agency.oneorigin.intouch.ui.RelaySheet
import agency.oneorigin.intouch.ui.SpaceScreen
import agency.oneorigin.intouch.ui.WelcomeSlides
import agency.oneorigin.intouch.ui.theme.InTouchTheme
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

class MainActivity : FragmentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        Notifications.ensureChannel(this)
        IntentBus.publish(intent)
        setContent {
            InTouchTheme {
                InTouchApp()
            }
        }
    }

    override fun onStart() {
        super.onStart()
        AppVisibility.foreground = true
    }

    override fun onStop() {
        AppVisibility.foreground = false
        super.onStop()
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
        if (!text.isNullOrBlank() &&
            (text.startsWith("intouch://") ||
                text.startsWith("https://") ||
                text.startsWith("http://"))
        ) {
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
    data object CreateSpace : Sheet
    data class JoinSpace(val prefill: String? = null) : Sheet
    data object SpaceInvite : Sheet
    data class ContactInfo(val contact: Contact) : Sheet
}

@Composable
private fun InTouchApp() {
    val viewModel: InTouchViewModel = viewModel()
    val state by viewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val activity = context as? FragmentActivity
    val session = viewModel.session
    val biometrics = remember(activity) { activity?.let { Biometrics(it, session) } }
    var quickUnlockEnabled by remember { mutableStateOf(biometrics?.enrolled() == true) }
    val quickUnlockAvailable = remember { biometrics?.supported() == true }
    var quickUnlockError by remember { mutableStateOf<String?>(null) }
    var quickUnlockDialog by remember { mutableStateOf(false) }
    var discoverable by remember { mutableStateOf(session.discoverable) }
    var welcomeSeen by remember { mutableStateOf(session.onboardingSeen) }
    var coachSeen by remember { mutableStateOf(session.tourSeen) }
    val notificationPermission = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { }
    LaunchedEffect(state.phase) {
        if (state.phase == Phase.Unlocked &&
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.POST_NOTIFICATIONS,
            ) != PackageManager.PERMISSION_GRANTED
        ) {
            notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
    var coachVisible by remember { mutableStateOf(false) }
    val coachAnchors = remember { CoachAnchors() }
    val knownName = remember(state.phase, state.profile) { session.knownName }
    val knownHandle = remember(state.phase, state.profile) { session.knownHandle }
    val active = state.activeContact
    val activeSpace = state.activeSpace
    val clipboard = LocalClipboardManager.current
    var sheet by remember { mutableStateOf<Sheet?>(null) }
    var addPrefill by remember { mutableStateOf<String?>(null) }
    var joinPrefill by remember { mutableStateOf<String?>(null) }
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
        IntentBus.clear()
        if (link.startsWith("intouch://space/")) {
            joinPrefill = link
            sheet = Sheet.JoinSpace(link)
        } else if (link.startsWith("intouch://i/") || link.startsWith("intouch://v/")) {
            addPrefill = link
            sheet = Sheet.AddContact
        } else {
            // Short links can point at either a contact or a Space invitation.
            viewModel.resolveLink(link) { resolved ->
                when {
                    resolved == null -> viewModel.announce(
                        "That link could not be opened. Check the address or paste the full link again.",
                        Tone.Error,
                    )
                    resolved.startsWith("intouch://space/") -> {
                        joinPrefill = resolved
                        sheet = Sheet.JoinSpace(resolved)
                    }
                    resolved.startsWith("intouch://i/") ||
                        resolved.startsWith("intouch://v/") ||
                        resolved.startsWith("intouch://invite/") -> {
                        addPrefill = resolved
                        sheet = Sheet.AddContact
                    }
                    else -> viewModel.announce(
                        "This link is not an InTouch invitation. Ask for a fresh invite link.",
                        Tone.Error,
                    )
                }
            }
        }
    }

    LaunchedEffect(state.phase) {
        if (state.phase == Phase.Unlocked) viewModel.sync()
    }

    LaunchedEffect(sheet) {
        when (sheet) {
            Sheet.Invite -> viewModel.openInvite()
            Sheet.SpaceInvite -> state.activeSpace?.id?.let(viewModel::openSpaceInvite)
            else -> Unit
        }
    }

    // The concise first-run tour appears once, after the first successful
    // unlock, then never again.
    LaunchedEffect(state.phase) {
        if (state.phase == Phase.Unlocked && !coachSeen) coachVisible = true
    }

    // Offer one-touch re-entry once the person is safely inside.
    LaunchedEffect(
        state.phase,
        state.hasVault,
        quickUnlockEnabled,
        quickUnlockAvailable,
        coachVisible,
        quickUnlockDialog,
    ) {
        if (state.phase == Phase.Unlocked &&
            state.hasVault &&
            quickUnlockAvailable &&
            !quickUnlockEnabled &&
            !session.quickUnlockPrompted &&
            !coachVisible &&
            !quickUnlockDialog
        ) {
            quickUnlockDialog = true
        }
    }

    val dismissQuickUnlockPrompt = {
        session.quickUnlockPrompted = true
        quickUnlockDialog = false
    }

    val enableQuickUnlock = {
        quickUnlockDialog = false
        val bio = biometrics
        if (bio == null || !bio.supported()) {
            session.quickUnlockPrompted = true
            viewModel.announce("Quick unlock is not available on this device.")
        } else {
            viewModel.exportKey(
                onReady = { key ->
                    // Keep one copy for the background wrapper; Biometrics wipes
                    // the original array once the prompt ends. We only enroll
                    // the background key after biometric enrollment succeeds.
                    val backgroundCopy = key.copyOf()
                    bio.enroll(key) { ok, message ->
                        val backgroundReady = if (ok) {
                            runCatching { BackgroundUnlock(session).enroll(backgroundCopy) }
                                .getOrDefault(false)
                        } else {
                            false
                        }
                        backgroundCopy.fill(0)
                        if (ok) {
                            quickUnlockEnabled = true
                            quickUnlockError = null
                            viewModel.announce(
                                if (backgroundReady) {
                                    "Quick unlock is on. Background sync is ready."
                                } else {
                                    "Quick unlock is on. One touch next time."
                                },
                                Tone.Success,
                            )
                        } else {
                            session.quickUnlockPrompted = true
                            if (message != null) viewModel.announce(message, Tone.Error)
                        }
                    }
                },
                onError = { message ->
                    session.quickUnlockPrompted = true
                    viewModel.announce(message, Tone.Error)
                },
            )
        }
    }

    val requestQuickUnlock = {
        quickUnlockError = null
        val bio = biometrics
        if (bio == null) {
            quickUnlockError = "Biometric unlock is unavailable."
        } else {
            bio.unlock(
                onKey = { key ->
                    viewModel.unlockWithKey(key) { ok ->
                        if (ok) {
                            quickUnlockError = null
                        } else {
                            bio.disable()
                            quickUnlockEnabled = false
                            quickUnlockError =
                                "Quick unlock needs to be set up again. Use your passphrase."
                        }
                    }
                },
                onFallback = { message ->
                    if (!bio.enrolled()) quickUnlockEnabled = false
                    if (message != null) quickUnlockError = message
                },
            )
        }
    }

    BackHandler(enabled = activeSpace != null) { viewModel.closeSpace() }
    BackHandler(enabled = activeSpace == null && active != null) { viewModel.clearPeer() }

    Box(Modifier.fillMaxSize()) {
        when {
            state.loading -> SplashScreen()
            !state.hasVault && !welcomeSeen -> WelcomeSlides(
                onDone = {
                    session.onboardingSeen = true
                    welcomeSeen = true
                },
            )
            state.phase == Phase.Locked || state.identity == null -> GateScreen(
                busy = state.busy,
                hasVault = state.hasVault,
                knownName = knownName,
                knownHandle = knownHandle,
                quickUnlockReady = quickUnlockEnabled,
                quickUnlockSupported = quickUnlockAvailable,
                quickUnlockError = quickUnlockError,
                onCreate = { handle, name, passphrase, relay ->
                    viewModel.createIdentity(handle, name, passphrase, relay)
                },
                onUnlock = { passphrase ->
                    quickUnlockError = null
                    viewModel.unlock(passphrase)
                },
                onQuickUnlock = requestQuickUnlock,
                onReset = viewModel::resetVault,
            )
            else -> AnimatedContent(
                targetState = when {
                    activeSpace != null -> Screen.Space
                    active != null -> Screen.Conversation
                    else -> Screen.Home
                },
                transitionSpec = {
                    (slideInHorizontally { it / 3 } + fadeIn()) togetherWith
                        (slideOutHorizontally { -it / 6 } + fadeOut())
                },
                label = "screen",
            ) { screen ->
                when (screen) {
                    Screen.Home -> HomeScreen(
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
                        onCreateSpace = { sheet = Sheet.CreateSpace },
                        onJoinSpace = {
                            joinPrefill = null
                            sheet = Sheet.JoinSpace()
                        },
                        onOpenSpace = viewModel::openSpace,
                        anchors = coachAnchors,
                    )

                    Screen.Conversation -> active?.let { contact ->
                        ConversationScreen(
                            contact = contact,
                            messages = state.messages.filter { it.peerId == contact.id },
                            syncing = state.syncing,
                            draft = state.drafts[contact.id].orEmpty(),
                            onDraftChange = { viewModel.updateDraft(contact.id, it) },
                            onBack = viewModel::clearPeer,
                            onSend = { body, replyTo, onSent ->
                                viewModel.send(contact.id, body, replyTo, onSent)
                            },
                            onDelete = { message ->
                                viewModel.deleteMessage(message.id)
                            },
                            onEdit = { message, body, onSent ->
                                viewModel.editMessage(contact.id, message.id, body, onSent)
                            },
                            onForward = { target, message, _ ->
                                val origin = message.forwardedFrom
                                    ?: if (message.outgoing) knownName else contact.displayName
                                viewModel.forwardMessage(target.id, message.body, origin) {}
                            },
                            contacts = state.contacts,
                            onSendFile = { uri -> viewModel.sendFile(contact.id, uri) },
                            onOpenFile = { message ->
                                viewModel.downloadAttachment(message) { file, mime ->
                                    runCatching {
                                        val uri = FileProvider.getUriForFile(
                                            context,
                                            "${context.packageName}.files",
                                            file,
                                        )
                                        context.startActivity(
                                            Intent(Intent.ACTION_VIEW)
                                                .setDataAndType(uri, mime)
                                                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),
                                        )
                                    }.onFailure {
                                        viewModel.announce(
                                            "No app on this device can open that file yet.",
                                            Tone.Info,
                                        )
                                    }
                                }
                            },
                            onInfo = { sheet = Sheet.ContactInfo(contact) },
                        )
                    }

                    Screen.Space -> SpaceScreen(
                        state = state,
                        onBack = viewModel::closeSpace,
                        onSelectChannel = viewModel::selectChannel,
                        onSend = { body, onSent -> viewModel.sendSpace(body, onSent) },
                        onInvite = { sheet = Sheet.SpaceInvite },
                        onAction = { op, payload, onSuccess ->
                            viewModel.spaceAction(op, payload, onSuccess)
                        },
                        onLeave = {
                            viewModel.leaveSpace {
                                sheet = null
                            }
                        },
                        onSync = viewModel::sync,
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

        if (coachVisible && state.phase == Phase.Unlocked) {
            CoachMarks(
                steps = listOf(
                    CoachStep(
                        target = { coachAnchors.profile },
                        title = "This is you",
                        body = "Tap your avatar to shape your profile, status and links.",
                    ),
                    CoachStep(
                        target = { coachAnchors.spaces },
                        title = "Spaces hold the work",
                        body = "Channels for projects, groups and quiet coordination.",
                    ),
                    CoachStep(
                        target = { coachAnchors.invite },
                        title = "One link is enough",
                        body = "Invite anyone — no account, no phone number.",
                    ),
                ),
                onDone = {
                    coachVisible = false
                    coachSeen = true
                    session.tourSeen = true
                },
            )
        }
    }

    when (val current = sheet) {
        null -> Unit

        Sheet.Invite -> InviteSheet(
            invite = state.inviteCard,
            loading = state.inviteLoading,
            fallbackRelay = state.relayUrl,
            error = sheetError,
            onRegenerate = viewModel::openInvite,
            onDismiss = {
                sheet = null
                viewModel.dismissInvite()
            },
        )

        Sheet.SpaceInvite -> InviteSheet(
            invite = state.spaceInvite,
            loading = state.spaceInviteLoading,
            fallbackRelay = state.relayUrl,
            error = sheetError,
            title = "Invite to ${state.activeSpace?.name ?: "this Space"}",
            subtitle = "The short link carries a signed, expiring Space capability. Members join without an account and the relay never sees the room.",
            onRegenerate = { state.activeSpace?.id?.let(viewModel::openSpaceInvite) },
            onDismiss = {
                sheet = null
                viewModel.dismissSpaceInvite()
            },
        )

        Sheet.AddContact -> AddContactSheet(
            initialLink = addPrefill,
            busy = state.busy,
            error = sheetError,
            onAdd = { input ->
                val done = {
                    sheet = null
                    addPrefill = null
                }
                if (Regex("^@?[A-Za-z0-9._-]{2,32}$").matches(input)) {
                    viewModel.addContactByHandle(input, done)
                } else {
                    viewModel.addContact(input, done)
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

        Sheet.CreateSpace -> CreateSpaceSheet(
            busy = state.busy,
            error = sheetError,
            onCreate = { kind, name, handle, description, color ->
                viewModel.createSpace(kind, name, handle, description, color) {
                    sheet = null
                }
            },
            onDismiss = { sheet = null },
        )

        is Sheet.JoinSpace -> JoinSpaceSheet(
            busy = state.busy,
            error = sheetError,
            initialLink = current.prefill,
            onJoin = { link ->
                viewModel.joinSpace(link) {
                    sheet = null
                    joinPrefill = null
                }
            },
            onDismiss = {
                sheet = null
                joinPrefill = null
            },
        )

        Sheet.Profile -> state.identity?.let { identity ->
            ProfileSheet(
                identity = identity,
                profile = state.profile,
                relayUrl = state.relayUrl,
                outboxCount = state.outboxCount,
                messageCount = state.messages.size,
                contactCount = state.contacts.size,
                quickUnlockEnabled = quickUnlockEnabled,
                quickUnlockSupported = quickUnlockAvailable,
                discoverable = discoverable,
                busy = state.busy,
                error = sheetError,
                onSave = { profile, onSaved -> viewModel.saveProfile(profile, onSaved) },
                onPresence = viewModel::setPresence,
                onShare = { sheet = Sheet.Invite },
                onRelay = { sheet = Sheet.Relay },
                onQuickUnlock = {
                    if (quickUnlockEnabled) {
                        biometrics?.disable()
                        quickUnlockEnabled = false
                        viewModel.announce("Quick unlock is off.")
                    } else if (quickUnlockAvailable) {
                        quickUnlockDialog = true
                    }
                },
                onDirectory = { listed ->
                    viewModel.publishDirectory(listed) { ok ->
                        if (ok) {
                            discoverable = listed
                            session.discoverable = listed
                        }
                    }
                },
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

    if (quickUnlockDialog) {
        AlertDialog(
            onDismissRequest = dismissQuickUnlockPrompt,
            title = { Text("Unlock in one touch?") },
            text = {
                Text(
                    "Use your fingerprint or face next time. Your passphrase stays the " +
                        "only recovery — the vault key is sealed by Android Keystore on this device.",
                )
            },
            confirmButton = {
                TextButton(onClick = enableQuickUnlock) { Text("Turn on") }
            },
            dismissButton = {
                TextButton(onClick = dismissQuickUnlockPrompt) { Text("Not now") }
            },
        )
    }
}

private sealed interface Screen {
    data object Home : Screen
    data object Conversation : Screen
    data object Space : Screen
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

package agency.oneorigin.intouch.ui

import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import agency.oneorigin.intouch.Avatar as ProfileAvatarModel
import agency.oneorigin.intouch.AvatarMode
import agency.oneorigin.intouch.BuildConfig
import agency.oneorigin.intouch.Contact
import agency.oneorigin.intouch.Cover as ProfileCoverModel
import agency.oneorigin.intouch.Identity
import agency.oneorigin.intouch.InviteCard
import agency.oneorigin.intouch.Profile
import agency.oneorigin.intouch.ProfileLink
import agency.oneorigin.intouch.QrMatrix
import agency.oneorigin.intouch.handleHost
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors
import kotlinx.coroutines.delay
import org.json.JSONObject
import java.io.File
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.UUID

private val expiryFormatter = DateTimeFormatter.ofPattern("d MMM, HH:mm")

private val PROFILE_COLORS = listOf(
    "#2DD4BF", "#0D9488", "#0F766E", "#1F7A5E",
    "#9483FF", "#5E47D8", "#3D74C9", "#EFB45E",
    "#C25A4A", "#9B4B8F", "#E8EEF6", "#3A4132",
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SheetShell(
    onDismiss: () -> Unit,
    content: @Composable () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        dragHandle = {
            Box(
                Modifier
                    .padding(top = 10.dp, bottom = 6.dp)
                    .size(width = 36.dp, height = 4.dp)
                    .background(
                        MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.35f),
                        CircleShape,
                    ),
            )
        },
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(start = 24.dp, end = 24.dp, bottom = 24.dp, top = 8.dp),
        ) {
            content()
            Spacer(Modifier.height(8.dp))
        }
    }
}

@Composable
private fun SheetTitle(title: String, subtitle: String, icon: (@Composable () -> Unit)? = null) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) {
            icon()
            Spacer(Modifier.width(12.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(text = title, style = MaterialTheme.typography.headlineSmall)
            Spacer(Modifier.height(4.dp))
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
    Spacer(Modifier.height(18.dp))
}

@Composable
private fun InlineError(message: String?) {
    if (message == null) return
    Surface(
        color = MaterialTheme.colorScheme.errorContainer,
        contentColor = MaterialTheme.colorScheme.onErrorContainer,
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 12.dp),
    ) {
        Text(
            text = message,
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(12.dp),
        )
    }
}

/** Render a QR matrix produced by the Rust core. */
@Composable
fun QrCodeView(
    matrix: QrMatrix,
    modifier: Modifier = Modifier,
) {
    Surface(
        color = Color.White,
        shape = RoundedCornerShape(24.dp),
        modifier = modifier,
    ) {
        Canvas(Modifier.fillMaxSize().padding(14.dp)) {
            if (matrix.size <= 0) return@Canvas
            val quiet = 2
            val total = matrix.size + quiet * 2
            val module = size.minDimension / total
            val offsetX = (size.width - module * total) / 2f
            val offsetY = (size.height - module * total) / 2f
            for (y in 0 until matrix.size) {
                val row = matrix.rows.getOrNull(y) ?: continue
                for (x in 0 until matrix.size) {
                    if (row.getOrNull(x) != '1') continue
                    drawRect(
                        color = Color(0xFF0A0F07),
                        topLeft = Offset(
                            offsetX + (x + quiet) * module,
                            offsetY + (y + quiet) * module,
                        ),
                        size = Size(module, module),
                    )
                }
            }
        }
    }
}

@Composable
fun InviteSheet(
    invite: InviteCard?,
    loading: Boolean,
    fallbackRelay: String,
    error: String?,
    title: String = "Invite someone",
    subtitle: String = "Scan the code or send the short link. It is signed with your Ed25519 key and expires automatically.",
    onRegenerate: () -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    var copied by remember { mutableStateOf(false) }
    var expanded by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(copied) {
        if (copied) {
            delay(1600)
            copied = false
        }
    }
    val shareValue = invite?.shareUrl ?: invite?.uri.orEmpty()

    SheetShell(onDismiss = onDismiss) {
        SheetTitle(
            title = title,
            subtitle = subtitle,
            icon = {
                Surface(
                    color = MaterialTheme.colorScheme.primary.copy(alpha = 0.18f),
                    shape = CircleShape,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Share,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier
                            .padding(10.dp)
                            .size(20.dp),
                    )
                }
            },
        )

        Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
            if (invite != null && invite.qr.size > 0) {
                QrCodeView(
                    matrix = invite.qr,
                    modifier = Modifier.size(236.dp),
                )
            } else {
                Surface(
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    shape = RoundedCornerShape(24.dp),
                    modifier = Modifier.size(236.dp),
                ) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text(
                            text = if (loading) "Drawing your code…" else "No code yet",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }

        Spacer(Modifier.height(16.dp))

        Surface(
            color = MaterialTheme.colorScheme.primaryContainer,
            contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier
                .fillMaxWidth()
                .semantics {
                    role = Role.Button
                    contentDescription = "Copy invite link"
                }
                .clickable(enabled = shareValue.isNotBlank()) {
                    clipboard.setText(AnnotatedString(shareValue))
                    copied = true
                },
        ) {
            Column(Modifier.padding(horizontal = 16.dp, vertical = 14.dp)) {
                Text(
                    text = "SHORT LINK",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.7f),
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = when {
                        invite == null && loading -> "Minting a private link…"
                        invite == null -> "Unavailable"
                        else -> invite.shareUrl
                    },
                    style = MaterialTheme.typography.titleSmall.copy(fontFamily = FontFamily.Monospace),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (invite?.shortError != null) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = "Short links need a reachable relay; the signed link below still works.",
                        style = MaterialTheme.typography.labelSmall,
                    )
                }
            }
        }

        InlineError(error)

        Spacer(Modifier.height(14.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Button(
                onClick = {
                    if (shareValue.isNotBlank()) {
                        clipboard.setText(AnnotatedString(shareValue))
                        copied = true
                    }
                },
                enabled = invite != null,
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.weight(1f),
            ) {
                Icon(InTouchIcons.ContentCopy, contentDescription = null, modifier = Modifier.size(17.dp))
                Spacer(Modifier.width(8.dp))
                Text(if (copied) "Copied" else "Copy link")
            }
            Button(
                onClick = {
                    if (shareValue.isNotBlank()) {
                        val send = Intent(Intent.ACTION_SEND).apply {
                            type = "text/plain"
                            putExtra(Intent.EXTRA_TEXT, shareValue)
                            putExtra(Intent.EXTRA_SUBJECT, "Connect with me on InTouch")
                        }
                        context.startActivity(Intent.createChooser(send, "Share invitation"))
                    }
                },
                enabled = invite != null,
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.weight(1f),
            ) {
                Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(17.dp))
                Spacer(Modifier.width(8.dp))
                Text("Share")
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = when {
                    invite == null && loading -> "Signing…"
                    invite == null -> "Try again in a moment."
                    else -> "Expires ${expiryFormatter.format(invite.expiresAt.atZone(ZoneId.systemDefault()))}"
                },
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = onRegenerate, enabled = !loading) {
                Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text("New link", style = MaterialTheme.typography.labelMedium)
            }
        }

        TextButton(onClick = { expanded = !expanded }) {
            Text(
                text = if (expanded) "Hide full signed link" else "Show full signed link",
                style = MaterialTheme.typography.labelMedium,
            )
        }
        if (expanded) {
            Surface(
                color = MaterialTheme.colorScheme.surfaceContainer,
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                SelectionContainer {
                    Text(
                        text = invite?.uri ?: "…",
                        style = MaterialTheme.typography.bodySmall,
                        fontFamily = FontFamily.Monospace,
                        lineHeight = 18.sp,
                        modifier = Modifier.padding(14.dp),
                    )
                }
            }
        }

        Spacer(Modifier.height(6.dp))
        Text(
            text = "Relay ${handleHost(invite?.relayUrl ?: fallbackRelay)} · the short link resolves to a signed payload; the relay never sees your keys.",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.8f),
        )
    }
}

@Composable
fun AddContactSheet(
    initialLink: String?,
    busy: Boolean,
    error: String?,
    onAdd: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var link by rememberSaveable(initialLink) { mutableStateOf(initialLink.orEmpty()) }
    val clipboard = LocalClipboardManager.current
    val trimmed = link.trim()
    val looksLikeHandle = Regex("^@?[A-Za-z0-9._-]{2,32}$").matches(trimmed)
    val looksValid = trimmed.startsWith("intouch://") ||
        trimmed.startsWith("https://") ||
        trimmed.startsWith("http://") ||
        looksLikeHandle

    SheetShell(onDismiss = onDismiss) {
        SheetTitle(
            title = "Add a contact",
            subtitle = "Paste an invitation, short link or @handle. InTouch verifies the signature before adding anyone.",
            icon = {
                Surface(
                    color = MaterialTheme.colorScheme.secondary.copy(alpha = 0.18f),
                    shape = CircleShape,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Lock,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.secondary,
                        modifier = Modifier
                            .padding(10.dp)
                            .size(20.dp),
                    )
                }
            },
        )

        OutlinedTextField(
            value = link,
            onValueChange = { link = it },
            label = { Text("Invitation, link or @handle") },
            placeholder = { Text("https://…/s/Ab3kP9xQ  ·  @ada") },
            minLines = 3,
            maxLines = 5,
            shape = RoundedCornerShape(18.dp),
            textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
            colors = OutlinedTextFieldDefaults.colors(
                focusedContainerColor = MaterialTheme.colorScheme.surfaceContainer,
                unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainer,
                unfocusedBorderColor = LocalInTouchColors.current.hairline,
                cursorColor = MaterialTheme.colorScheme.primary,
            ),
            modifier = Modifier.fillMaxWidth(),
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = when {
                    link.isBlank() -> "Short links, intouch:// invitations and @handles all work."
                    !looksValid -> "This does not look like an InTouch link or handle."
                    looksLikeHandle -> "Handle lookup — the relay record must verify."
                    else -> "Signed invitation detected."
                },
                style = MaterialTheme.typography.labelSmall,
                color = if (link.isNotBlank() && !looksValid) {
                    MaterialTheme.colorScheme.error
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                },
                modifier = Modifier.weight(1f),
            )
            TextButton(
                onClick = {
                    clipboard.getText()?.text?.let { link = it.trim() }
                },
            ) {
                Text("Paste", style = MaterialTheme.typography.labelMedium)
            }
        }

        InlineError(error)

        Spacer(Modifier.height(14.dp))
        PrimaryAction(
            text = if (looksLikeHandle) "Look up and add" else "Verify and add",
            loading = busy,
            enabled = looksValid,
            onClick = { onAdd(trimmed) },
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = "Only accept invitations from people you can recognise. Their keys become the anchor for everything you send them.",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.8f),
        )
    }
}

@Composable
fun RelaySheet(
    currentRelay: String,
    busy: Boolean,
    error: String?,
    onSave: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var url by rememberSaveable(currentRelay) { mutableStateOf(currentRelay) }

    SheetShell(onDismiss = onDismiss) {
        SheetTitle(
            title = "Relay",
            subtitle = "The store-and-forward server that holds sealed messages while you are offline. It never sees plaintext.",
            icon = {
                Surface(
                    color = MaterialTheme.colorScheme.tertiary.copy(alpha = 0.18f),
                    shape = CircleShape,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Refresh,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.tertiary,
                        modifier = Modifier
                            .padding(10.dp)
                            .size(20.dp),
                    )
                }
            },
        )

        OutlinedTextField(
            value = url,
            onValueChange = { url = it },
            label = { Text("Relay URL") },
            placeholder = { Text("https://relay.example") },
            singleLine = true,
            shape = RoundedCornerShape(18.dp),
            textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
            colors = OutlinedTextFieldDefaults.colors(
                focusedContainerColor = MaterialTheme.colorScheme.surfaceContainer,
                unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainer,
                unfocusedBorderColor = LocalInTouchColors.current.hairline,
                cursorColor = MaterialTheme.colorScheme.primary,
            ),
            modifier = Modifier.fillMaxWidth(),
        )
        InlineError(error)
        Spacer(Modifier.height(10.dp))
        Text(
            text = "New invitations advertise this relay. Existing contacts keep the relay they already know. Prefer https:// — over http:// the relay can still see who talks to whom, even though not what is said.",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(16.dp))
        PrimaryAction(
            text = "Save relay",
            loading = busy,
            enabled = url.trim().startsWith("http") && url.trim() != currentRelay,
            onClick = { onSave(url.trim()) },
        )
    }
}

@Composable
private fun Field(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    singleLine: Boolean = true,
    minLines: Int = 1,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = { Text(label) },
        singleLine = singleLine,
        minLines = minLines,
        shape = RoundedCornerShape(16.dp),
        textStyle = MaterialTheme.typography.bodyMedium,
        colors = OutlinedTextFieldDefaults.colors(
            focusedContainerColor = MaterialTheme.colorScheme.surfaceContainer,
            unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainer,
            unfocusedBorderColor = LocalInTouchColors.current.hairline,
            cursorColor = MaterialTheme.colorScheme.primary,
        ),
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
fun ProfileSheet(
    identity: Identity,
    profile: Profile?,
    relayUrl: String,
    outboxCount: Int,
    messageCount: Int,
    contactCount: Int,
    quickUnlockEnabled: Boolean,
    quickUnlockSupported: Boolean,
    discoverable: Boolean,
    busy: Boolean,
    error: String?,
    onSave: (Profile, () -> Unit) -> Unit,
    onPresence: (String) -> Unit,
    onShare: () -> Unit,
    onRelay: () -> Unit,
    onQuickUnlock: () -> Unit,
    onDirectory: (Boolean) -> Unit,
    onLock: () -> Unit,
    onDismiss: () -> Unit,
) {
    val current = profile ?: Profile(
        displayName = identity.displayName,
        handle = identity.handle,
        status = "",
        bio = "",
        pronouns = "",
        location = "",
        website = "",
        avatar = ProfileAvatarModel(),
        cover = ProfileCoverModel(),
        links = emptyList(),
        updatedAt = identity.createdAt,
    )
    var editing by rememberSaveable { mutableStateOf(false) }
    var copied by remember { mutableStateOf(false) }
    var avatarError by remember { mutableStateOf<String?>(null) }
    var coverError by remember { mutableStateOf<String?>(null) }
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current

    var displayName by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.displayName) }
    var handle by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.handle) }
    var status by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.status) }
    var bio by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.bio) }
    var pronouns by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.pronouns) }
    var location by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.location) }
    var website by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.website) }
    var avatarMode by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.avatar.mode) }
    var avatarColor by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.avatar.color) }
    var avatarPhoto by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.avatar.photo) }
    var avatarScale by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.avatar.scale) }
    var avatarOffsetX by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.avatar.offsetX) }
    var avatarOffsetY by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.avatar.offsetY) }
    var coverMode by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.cover.mode) }
    var coverColor by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.cover.color) }
    var coverPhoto by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.cover.photo) }
    var coverScale by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.cover.scale) }
    var coverOffsetX by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.cover.offsetX) }
    var coverOffsetY by rememberSaveable(current.updatedAt.toString()) { mutableStateOf(current.cover.offsetY) }
    val links = remember(current.updatedAt.toString()) {
        mutableStateListOf<ProfileLink>().apply { addAll(current.links) }
    }

    LaunchedEffect(copied) {
        if (copied) {
            delay(1600)
            copied = false
        }
    }

    val photoPicker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        runCatching {
            val directory = File(context.filesDir, "avatars").apply { mkdirs() }
            val target = File(directory, "avatar-${UUID.randomUUID()}.img")
            context.contentResolver.openInputStream(uri)?.use { input ->
                target.outputStream().use { output -> input.copyTo(output) }
            } ?: error("The selected image could not be read.")
            avatarPhoto = target.absolutePath
            avatarMode = AvatarMode.Photo
            avatarError = null
        }.onFailure { avatarError = it.message }
    }

    val coverPicker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        runCatching {
            val directory = File(context.filesDir, "covers").apply { mkdirs() }
            val target = File(directory, "cover-${UUID.randomUUID()}.img")
            context.contentResolver.openInputStream(uri)?.use { input ->
                target.outputStream().use { output -> input.copyTo(output) }
            } ?: error("The selected image could not be read.")
            coverPhoto = target.absolutePath
            coverMode = AvatarMode.Photo
            coverError = null
        }.onFailure { coverError = it.message }
    }

    val draftAvatar = ProfileAvatarModel(
        mode = avatarMode,
        color = avatarColor,
        photo = avatarPhoto,
        scale = avatarScale,
        offsetX = avatarOffsetX,
        offsetY = avatarOffsetY,
        presence = current.avatar.presence,
    )
    val draftCover = ProfileCoverModel(
        mode = coverMode,
        color = coverColor,
        photo = coverPhoto,
        scale = coverScale,
        offsetX = coverOffsetX,
        offsetY = coverOffsetY,
    )

    SheetShell(onDismiss = onDismiss) {
        if (!editing) {
            // ---------- Read view ----------
            CoverBanner(
                name = current.displayName,
                id = identity.id,
                cover = current.cover,
                height = 118.dp,
            )
            Spacer(Modifier.height(12.dp))
            Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
                Box {
                    Avatar(
                        name = current.displayName,
                        id = identity.id,
                        size = 104.dp,
                        ring = true,
                        profileAvatar = current.avatar,
                    )
                    Surface(
                        color = MaterialTheme.colorScheme.primary,
                        contentColor = MaterialTheme.colorScheme.onPrimary,
                        shape = CircleShape,
                        modifier = Modifier
                            .align(Alignment.BottomEnd)
                            .size(32.dp)
                            .clickable { editing = true },
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                Icons.Rounded.Edit,
                                contentDescription = "Edit profile",
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
                Spacer(Modifier.height(12.dp))
                Text(
                    text = current.displayName,
                    style = MaterialTheme.typography.headlineSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = current.handle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (current.status.isNotBlank()) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = current.status,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                }
                Spacer(Modifier.height(10.dp))
                PresencePicker(
                    selected = current.avatar.presence,
                    onSelect = onPresence,
                )
            }

            Spacer(Modifier.height(18.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Button(
                    onClick = onShare,
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("Share / QR")
                }
                OutlinedButton(
                    onClick = { editing = true },
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(Icons.Rounded.Edit, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("Edit profile")
                }
            }

            if (current.bio.isNotBlank() || current.location.isNotBlank() ||
                current.website.isNotBlank() || current.pronouns.isNotBlank()
            ) {
                Spacer(Modifier.height(18.dp))
                Surface(
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    shape = RoundedCornerShape(20.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(Modifier.padding(16.dp)) {
                        SectionLabel("About")
                        Spacer(Modifier.height(8.dp))
                        if (current.bio.isNotBlank()) {
                            Text(
                                text = current.bio,
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurface,
                            )
                        }
                        if (current.pronouns.isNotBlank() || current.location.isNotBlank()) {
                            Spacer(Modifier.height(10.dp))
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                if (current.pronouns.isNotBlank()) {
                                    Pill(text = current.pronouns, tone = agency.oneorigin.intouch.Tone.Info)
                                }
                                if (current.location.isNotBlank()) {
                                    Pill(text = current.location, tone = agency.oneorigin.intouch.Tone.Info)
                                }
                            }
                        }
                        if (current.website.isNotBlank()) {
                            Spacer(Modifier.height(8.dp))
                            ResponsiveLink(
                                label = "Website",
                                url = current.website,
                            )
                        }
                    }
                }
            }

            if (current.links.isNotEmpty()) {
                Spacer(Modifier.height(12.dp))
                Surface(
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    shape = RoundedCornerShape(20.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(Modifier.padding(16.dp)) {
                        SectionLabel("Links")
                        Spacer(Modifier.height(4.dp))
                        current.links.forEach { link ->
                            ResponsiveLink(
                                label = link.label,
                                url = link.url,
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(16.dp))
            Surface(
                color = MaterialTheme.colorScheme.surfaceContainer,
                shape = RoundedCornerShape(20.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(Modifier.padding(horizontal = 16.dp, vertical = 6.dp)) {
                    InfoRow("Identity", identity.id)
                    DividerLine()
                    InfoRow("Signing key", identity.signingKey.chunked(4).joinToString(" "), monospace = true)
                    DividerLine()
                    InfoRow("Relay", handleHost(relayUrl))
                    DividerLine()
                    InfoRow(
                        "Activity",
                        "$contactCount contacts · $messageCount messages" +
                            if (outboxCount > 0) " · $outboxCount queued" else "",
                    )
                    DividerLine()
                    InfoRow(
                        "Device",
                        "${Build.MANUFACTURER} ${Build.MODEL} · v${BuildConfig.VERSION_NAME.removeSuffix("-debug")}",
                    )
                    DividerLine()
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(enabled = !busy, onClick = { onDirectory(!discoverable) })
                            .padding(vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text("Directory", style = MaterialTheme.typography.titleSmall)
                            Text(
                                text = if (discoverable) {
                                    "Listed as ${identity.handle} on your relay"
                                } else {
                                    "Off — only people with your link can add you"
                                },
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Text(
                            if (discoverable) "On" else "Off",
                            style = MaterialTheme.typography.labelMedium,
                            color = if (discoverable) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            },
                        )
                    }
                    DividerLine()
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(enabled = quickUnlockSupported, onClick = onQuickUnlock)
                            .padding(vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text("Quick unlock", style = MaterialTheme.typography.titleSmall)
                            Text(
                                text = when {
                                    quickUnlockEnabled -> "Fingerprint or face is on"
                                    quickUnlockSupported -> "Unlock in one touch"
                                    else -> "Not available on this device"
                                },
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        if (quickUnlockEnabled) {
                            Text(
                                "On",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary,
                            )
                        } else if (quickUnlockSupported) {
                            Icon(
                                InTouchIcons.ChevronRight,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedButton(
                    onClick = {
                        clipboard.setText(AnnotatedString(identity.id))
                        copied = true
                    },
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(InTouchIcons.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(8.dp))
                    Text(if (copied) "Copied" else "Copy ID")
                }
                OutlinedButton(
                    onClick = onRelay,
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("Relay")
                }
            }

            Spacer(Modifier.height(14.dp))
            LockVaultCard(onLock = onLock)
        } else {
            // ---------- Edit view ----------
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("Edit profile", style = MaterialTheme.typography.headlineSmall)
                    Text(
                        "Your structured identity",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                IconButton(onClick = { editing = false }) {
                    Icon(Icons.Rounded.Close, contentDescription = "Cancel editing")
                }
            }
            Spacer(Modifier.height(14.dp))

            CoverBanner(
                name = displayName.ifBlank { current.displayName },
                id = identity.id,
                cover = draftCover,
                height = 118.dp,
            )
            Spacer(Modifier.height(10.dp))
            Row(
                modifier = Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                AvatarModeChip("Gradient", coverMode == AvatarMode.Gradient) {
                    coverMode = AvatarMode.Gradient
                }
                AvatarModeChip("Initials", coverMode == AvatarMode.Initials) {
                    coverMode = AvatarMode.Initials
                }
                AvatarModeChip("Solid", coverMode == AvatarMode.Solid) {
                    coverMode = AvatarMode.Solid
                }
                AvatarModeChip("Photo", coverMode == AvatarMode.Photo) {
                    if (coverPhoto == null) coverPicker.launch("image/*") else coverMode = AvatarMode.Photo
                }
            }
            Spacer(Modifier.height(8.dp))
            ProfileColorRow(
                selectedColor = coverColor,
                labelPrefix = "Cover colour",
                onSelect = { coverColor = it },
            )
            Spacer(Modifier.height(6.dp))
            TextButton(onClick = { coverPicker.launch("image/*") }) {
                Text(if (coverPhoto == null) "Choose a cover" else "Replace cover")
            }
            if (coverMode == AvatarMode.Photo && coverPhoto != null) {
                SliderRow("Cover zoom", coverScale, 1f, 4f) { coverScale = it }
                SliderRow("Cover horizontal", coverOffsetX, -1f, 1f) { coverOffsetX = it }
                SliderRow("Cover vertical", coverOffsetY, -1f, 1f) { coverOffsetY = it }
            }
            InlineError(coverError)
            Spacer(Modifier.height(14.dp))

            Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
                Avatar(
                    name = displayName.ifBlank { current.displayName },
                    id = identity.id,
                    size = 96.dp,
                    ring = true,
                    profileAvatar = draftAvatar,
                )
                Spacer(Modifier.height(10.dp))
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    AvatarModeChip("Gradient", avatarMode == AvatarMode.Gradient) {
                        avatarMode = AvatarMode.Gradient
                    }
                    AvatarModeChip("Initials", avatarMode == AvatarMode.Initials) {
                        avatarMode = AvatarMode.Initials
                    }
                    AvatarModeChip("Solid", avatarMode == AvatarMode.Solid) {
                        avatarMode = AvatarMode.Solid
                    }
                    AvatarModeChip("Photo", avatarMode == AvatarMode.Photo) {
                        if (avatarPhoto == null) {
                            photoPicker.launch("image/*")
                        } else {
                            avatarMode = AvatarMode.Photo
                        }
                    }
                }
                Spacer(Modifier.height(10.dp))
                ProfileColorRow(
                    selectedColor = avatarColor,
                    labelPrefix = "Avatar colour",
                    onSelect = { avatarColor = it },
                )
                Spacer(Modifier.height(8.dp))
                TextButton(onClick = { photoPicker.launch("image/*") }) {
                    Text(if (avatarPhoto == null) "Choose a photo" else "Replace photo")
                }
                if (avatarMode == AvatarMode.Photo && avatarPhoto != null) {
                    SliderRow("Zoom", avatarScale, 1f, 4f) { avatarScale = it }
                    SliderRow("Horizontal", avatarOffsetX, -1f, 1f) { avatarOffsetX = it }
                    SliderRow("Vertical", avatarOffsetY, -1f, 1f) { avatarOffsetY = it }
                }
                InlineError(avatarError)
            }

            Spacer(Modifier.height(10.dp))
            Field(displayName, { displayName = it }, "Display name")
            Spacer(Modifier.height(10.dp))
            Field(handle, { handle = it }, "Handle")
            Spacer(Modifier.height(10.dp))
            Field(status, { status = it }, "Status")
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(Modifier.weight(1f)) {
                    Field(pronouns, { pronouns = it }, "Pronouns")
                }
                Box(Modifier.weight(1f)) {
                    Field(location, { location = it }, "Location")
                }
            }
            Spacer(Modifier.height(10.dp))
            Field(website, { website = it }, "Website")
            Spacer(Modifier.height(10.dp))
            Field(bio, { bio = it }, "Bio", singleLine = false, minLines = 3)

            Spacer(Modifier.height(16.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Links", style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f))
                TextButton(
                    onClick = {
                        if (links.size < 8) links.add(ProfileLink("", ""))
                    },
                    enabled = links.size < 8,
                ) {
                    Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Add")
                }
            }
            links.forEachIndexed { index, link ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Column(Modifier.weight(1f)) {
                        Field(link.label, { links[index] = link.copy(label = it) }, "Label")
                        Spacer(Modifier.height(6.dp))
                        Field(link.url, { links[index] = link.copy(url = it) }, "URL")
                    }
                    IconButton(onClick = { links.removeAt(index) }) {
                        Icon(Icons.Rounded.Close, contentDescription = "Remove link", modifier = Modifier.size(18.dp))
                    }
                }
            }

            InlineError(error)
            Spacer(Modifier.height(16.dp))
            Button(
                onClick = {
                    val updated = current.copy(
                        displayName = displayName.trim(),
                        handle = handle.trim(),
                        status = status.trim(),
                        bio = bio.trim(),
                        pronouns = pronouns.trim(),
                        location = location.trim(),
                        website = website.trim(),
                        avatar = draftAvatar,
                        cover = draftCover,
                        links = links
                            .filter { it.label.isNotBlank() && it.url.isNotBlank() }
                            .map { ProfileLink(it.label.trim(), it.url.trim()) },
                    )
                    onSave(updated) { editing = false }
                },
                enabled = !busy && displayName.isNotBlank() && handle.isNotBlank(),
                shape = RoundedCornerShape(18.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(54.dp),
            ) {
                if (busy) {
                    androidx.compose.material3.CircularProgressIndicator(
                        modifier = Modifier.size(18.dp),
                        strokeWidth = 2.dp,
                        color = MaterialTheme.colorScheme.onPrimary,
                    )
                    Spacer(Modifier.width(10.dp))
                }
                Text(if (busy) "Saving…" else "Save profile", fontWeight = FontWeight.SemiBold)
            }
            TextButton(onClick = { editing = false }, modifier = Modifier.fillMaxWidth()) {
                Text("Cancel")
            }
        }
    }
}

@Composable
private fun PresencePicker(selected: String, onSelect: (String) -> Unit) {
    val presets = listOf("active" to "Active", "focus" to "Focus", "away" to "Away", "offline" to "Offline")
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        presets.forEach { (value, label) ->
            FilterChip(
                selected = selected == value,
                onClick = { onSelect(value) },
                label = { Text(label, style = MaterialTheme.typography.labelSmall) },
            )
        }
    }
}

@Composable
private fun ProfileColorRow(
    selectedColor: String,
    labelPrefix: String,
    onSelect: (String) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        PROFILE_COLORS.forEach { hex ->
            val isSelected = selectedColor.equals(hex, ignoreCase = true)
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .semantics {
                        role = Role.Button
                        contentDescription = "$labelPrefix $hex"
                        selected = isSelected
                    }
                    .clip(CircleShape)
                    .clickable { onSelect(hex) },
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    Modifier
                        .size(if (isSelected) 30.dp else 26.dp)
                        .clip(CircleShape)
                        .background(hexColor(hex))
                        .then(
                            if (isSelected) {
                                Modifier.border(2.dp, MaterialTheme.colorScheme.onSurface, CircleShape)
                            } else {
                                Modifier
                            },
                        ),
                )
            }
        }
    }
}

@Composable
private fun AvatarModeChip(label: String, selected: Boolean, onClick: () -> Unit) {
    FilterChip(
        selected = selected,
        onClick = onClick,
        label = { Text(label, style = MaterialTheme.typography.labelSmall) },
    )
}

@Composable
private fun SliderRow(
    label: String,
    value: Float,
    from: Float,
    to: Float,
    onChange: (Float) -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
        Text(
            label,
            style = MaterialTheme.typography.labelSmall,
            modifier = Modifier.width(76.dp),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Slider(
            value = value,
            onValueChange = onChange,
            valueRange = from..to,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun LockVaultCard(onLock: () -> Unit) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier
            .fillMaxWidth()
            .background(
                Brush.linearGradient(
                    listOf(
                        MaterialTheme.colorScheme.primary.copy(alpha = 0.10f),
                        MaterialTheme.colorScheme.surfaceContainer,
                    ),
                ),
                RoundedCornerShape(18.dp),
            ),
    ) {
        Column(Modifier.padding(16.dp)) {
            Text(
                text = "Held on this device",
                style = MaterialTheme.typography.titleSmall,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = "Your vault is encrypted with a key derived from your passphrase (Argon2id) and stored in SQLCipher. InTouch has no servers of its own and no account to recover.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(14.dp))
            Button(
                onClick = onLock,
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(50.dp),
            ) {
                Icon(Icons.Rounded.Lock, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(10.dp))
                Text("Lock vault", fontWeight = FontWeight.SemiBold)
            }
            Spacer(Modifier.height(8.dp))
            Text(
                text = "InTouch v${BuildConfig.VERSION_NAME.removeSuffix("-debug")} · local-first",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
            )
        }
    }
}

@Composable
fun ContactSheet(
    contact: Contact,
    onDismiss: () -> Unit,
    onCopyId: () -> Unit,
) {
    var copied by remember { mutableStateOf(false) }
    LaunchedEffect(copied) {
        if (copied) {
            delay(1600)
            copied = false
        }
    }
    SheetShell(onDismiss = onDismiss) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Avatar(name = contact.displayName, id = contact.id, size = 56.dp, ring = true)
            Spacer(Modifier.width(14.dp))
            Column(Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = contact.displayName,
                        style = MaterialTheme.typography.titleLarge,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.width(8.dp))
                    VerifiedBadge()
                }
                Text(
                    text = contact.handle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        Spacer(Modifier.height(18.dp))
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainer,
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(Modifier.padding(horizontal = 16.dp, vertical = 6.dp)) {
                InfoRow("Identity", contact.id)
                DividerLine()
                InfoRow("Signing key", contact.signingKey.chunked(4).joinToString(" "), monospace = true)
                DividerLine()
                InfoRow("Encryption key", contact.encryptionKey.chunked(4).joinToString(" "), monospace = true)
                DividerLine()
                InfoRow("Safety number", contact.safetyNumber, monospace = true)
                DividerLine()
                InfoRow("Relay", handleHost(contact.relayUrl))
                DividerLine()
                InfoRow("Verified", contact.verifiedAt.toString().take(19).replace('T', ' '))
                DividerLine()
                InfoRow("Source", contact.source)
            }
        }

        Spacer(Modifier.height(14.dp))
        Text(
            text = "These keys were pinned when you accepted the invitation. Every message you exchange is sealed to the encryption key above and signed with the signing key.",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        Spacer(Modifier.height(16.dp))
        OutlinedButton(
            onClick = {
                onCopyId()
                copied = true
            },
            shape = RoundedCornerShape(16.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Icon(InTouchIcons.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
            Spacer(Modifier.width(8.dp))
            Text(if (copied) "Copied" else "Copy contact ID")
        }
    }
}

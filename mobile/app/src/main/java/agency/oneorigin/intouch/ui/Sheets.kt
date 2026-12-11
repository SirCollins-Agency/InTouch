package agency.oneorigin.intouch.ui

import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import agency.oneorigin.intouch.BuildConfig
import agency.oneorigin.intouch.Contact
import agency.oneorigin.intouch.Identity
import agency.oneorigin.intouch.InviteInfo
import agency.oneorigin.intouch.handleHost
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors
import kotlinx.coroutines.delay
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private val expiryFormatter = DateTimeFormatter.ofPattern("d MMM, HH:mm")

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

@Composable
fun InviteSheet(
    invite: InviteInfo?,
    loading: Boolean,
    fallbackRelay: String,
    error: String?,
    onRegenerate: () -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    var copied by remember { mutableStateOf(false) }
    LaunchedEffect(copied) {
        if (copied) {
            delay(1600)
            copied = false
        }
    }

    SheetShell(onDismiss = onDismiss) {
        SheetTitle(
            title = "Invite someone",
            subtitle = "A signed link that carries your public keys. It works once they add you — no server account needed.",
            icon = {
                Surface(
                    color = MaterialTheme.colorScheme.primary.copy(alpha = 0.16f),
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

        Surface(
            color = MaterialTheme.colorScheme.surfaceContainer,
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            SelectionContainer {
                Text(
                    text = invite?.uri ?: if (loading) "Creating a signed invitation…" else "Invitation unavailable",
                    style = MaterialTheme.typography.bodySmall,
                    fontFamily = FontFamily.Monospace,
                    lineHeight = 18.sp,
                    color = if (invite == null) {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    } else {
                        MaterialTheme.colorScheme.onSurface
                    },
                    modifier = Modifier.padding(16.dp),
                )
            }
        }

        InlineError(error)

        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            androidx.compose.material3.Button(
                onClick = {
                    invite?.let {
                        clipboard.setText(AnnotatedString(it.uri))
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
            androidx.compose.material3.Button(
                onClick = {
                    invite?.let {
                        val send = Intent(Intent.ACTION_SEND).apply {
                            type = "text/plain"
                            putExtra(Intent.EXTRA_TEXT, it.uri)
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
                Text("New code", style = MaterialTheme.typography.labelMedium)
            }
        }

        Spacer(Modifier.height(8.dp))
        Text(
            text = "Relay ${handleHost(invite?.relayUrl ?: fallbackRelay)} · invitations are signed with your Ed25519 key, so nobody can impersonate you.",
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
    val looksValid = link.trim().startsWith("intouch://")

    SheetShell(onDismiss = onDismiss) {
        SheetTitle(
            title = "Add a contact",
            subtitle = "Paste the invitation link they sent you. InTouch checks the signature before adding anyone.",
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
            label = { Text("Invitation link") },
            placeholder = { Text("intouch://contact?…") },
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
                    link.isBlank() -> "Tip: invitations start with intouch://"
                    !looksValid -> "This does not look like an InTouch invitation."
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
            text = "Verify and add",
            loading = busy,
            enabled = looksValid,
            onClick = { onAdd(link.trim()) },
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
fun ProfileSheet(
    identity: Identity,
    relayUrl: String,
    outboxCount: Int,
    messageCount: Int,
    contactCount: Int,
    onRelay: () -> Unit,
    onLock: () -> Unit,
    onDismiss: () -> Unit,
) {
    val clipboard = LocalClipboardManager.current
    var copied by remember { mutableStateOf(false) }
    LaunchedEffect(copied) {
        if (copied) {
            delay(1600)
            copied = false
        }
    }
    val colors = LocalInTouchColors.current

    SheetShell(onDismiss = onDismiss) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Avatar(name = identity.displayName, id = identity.id, size = 56.dp, ring = true)
            Spacer(Modifier.width(14.dp))
            Column(Modifier.weight(1f)) {
                Text(text = identity.displayName, style = MaterialTheme.typography.titleLarge)
                Text(
                    text = identity.handle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Pill(text = "Local vault", tone = agency.oneorigin.intouch.Tone.Success) {
                Box(
                    Modifier
                        .size(7.dp)
                        .background(colors.success, CircleShape),
                )
            }
        }

        Spacer(Modifier.height(20.dp))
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
            }
        }

        Spacer(Modifier.height(14.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            androidx.compose.material3.OutlinedButton(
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
            androidx.compose.material3.OutlinedButton(
                onClick = onRelay,
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.weight(1f),
            ) {
                Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(8.dp))
                Text("Relay")
            }
        }

        Spacer(Modifier.height(18.dp))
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
            }
        }

        Spacer(Modifier.height(18.dp))
        androidx.compose.material3.Button(
            onClick = onLock,
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp),
        ) {
            Icon(Icons.Rounded.Lock, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(10.dp))
            Text("Lock vault", fontWeight = FontWeight.SemiBold)
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = "InTouch v${BuildConfig.VERSION_NAME.removeSuffix("-debug")} · local-first",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
            modifier = Modifier.fillMaxWidth(),
        )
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
        androidx.compose.material3.OutlinedButton(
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

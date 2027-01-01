package agency.oneorigin.intouch.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import agency.oneorigin.intouch.SpaceKind
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors

private val SPACE_COLORS = listOf(
    "#2DD4BF", "#9483FF", "#57C7A5", "#EFB45E", "#6FA8FF", "#FF8FA3",
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SpaceSheetShell(onDismiss: () -> Unit, content: @Composable () -> Unit) {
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
                .padding(start = 24.dp, end = 24.dp, bottom = 32.dp, top = 8.dp),
        ) {
            content()
        }
    }
}

@Composable
fun CreateSpaceSheet(
    busy: Boolean,
    error: String?,
    onCreate: (SpaceKind, String, String, String, String) -> Unit,
    onDismiss: () -> Unit,
) {
    var kind by rememberSaveable { mutableStateOf(SpaceKind.Community) }
    var name by rememberSaveable { mutableStateOf("") }
    var handle by rememberSaveable { mutableStateOf("") }
    var description by rememberSaveable { mutableStateOf("") }
    var color by rememberSaveable { mutableStateOf(SPACE_COLORS.first()) }
    val slug = name.trim().lowercase()
        .replace(Regex("[^a-z0-9]+"), "-")
        .trim('-')
        .take(24)
    val effectiveHandle = handle.trim().ifBlank { slug }
    val valid = name.trim().length >= 2 && effectiveHandle.length >= 2

    SpaceSheetShell(onDismiss = onDismiss) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Create a Space", style = MaterialTheme.typography.headlineSmall)
                Text(
                    "A community, an agency or a platform — with its own members, roles, channels and culture.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            IconButton(onClick = onDismiss) {
                Icon(Icons.Rounded.Close, contentDescription = "Close")
            }
        }
        Spacer(Modifier.height(16.dp))

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SpaceKind.entries.forEach { option ->
                FilterChip(
                    selected = kind == option,
                    onClick = { kind = option },
                    label = { Text(option.label) },
                )
            }
        }

        Spacer(Modifier.height(14.dp))
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainer,
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Row(
                Modifier.padding(14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SpaceAvatar(
                    name = name.ifBlank { kind.label },
                    color = color,
                    size = 56.dp,
                )
                Spacer(Modifier.size(14.dp))
                Column {
                    Text(
                        name.ifBlank { "Your ${kind.label.lowercase()}" },
                        style = MaterialTheme.typography.titleMedium,
                    )
                    Text(
                        "@${effectiveHandle.ifBlank { "space" }}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }

        Spacer(Modifier.height(12.dp))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            SPACE_COLORS.forEach { hex ->
                val isSelected = color.equals(hex, ignoreCase = true)
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .semantics {
                            role = Role.Button
                            contentDescription = "Space colour $hex"
                            selected = isSelected
                        }
                        .clip(CircleShape)
                        .clickable { color = hex },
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

        Spacer(Modifier.height(14.dp))
        OutlinedTextField(
            value = name,
            onValueChange = { name = it.take(48) },
            label = { Text("Name") },
            placeholder = { Text("Studio North") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = handle,
            onValueChange = { value ->
                handle = value.lowercase().filter { it.isLetterOrDigit() || it == '-' || it == '_' }.take(24)
            },
            label = { Text("Handle") },
            placeholder = { Text(effectiveHandle.ifBlank { "studio-north" }) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
            supportingText = { Text("People find and share this Space by its handle.") },
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = description,
            onValueChange = { description = it.take(500) },
            label = { Text("What is this Space for?") },
            minLines = 2,
            modifier = Modifier.fillMaxWidth(),
        )

        if (error != null) {
            Spacer(Modifier.height(10.dp))
            Surface(
                color = MaterialTheme.colorScheme.errorContainer,
                contentColor = MaterialTheme.colorScheme.onErrorContainer,
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = error,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(12.dp),
                )
            }
        }

        Spacer(Modifier.height(16.dp))
        Button(
            onClick = { onCreate(kind, name.trim(), effectiveHandle, description.trim(), color) },
            enabled = valid && !busy,
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier
                .fillMaxWidth()
                .height(54.dp),
        ) {
            Text(if (busy) "Creating…" else "Create Space", fontWeight = FontWeight.SemiBold)
        }
        Spacer(Modifier.height(6.dp))
        Text(
            text = "The Space lives on this device first. Its group key is shared only with invited members, inside signed envelopes.",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
fun JoinSpaceSheet(
    busy: Boolean,
    error: String?,
    initialLink: String? = null,
    onJoin: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var link by rememberSaveable(initialLink) { mutableStateOf(initialLink.orEmpty()) }
    val clipboard = LocalClipboardManager.current
    val trimmed = link.trim()
    val looksValid = trimmed.startsWith("intouch://") ||
        trimmed.startsWith("https://") ||
        trimmed.startsWith("http://")

    SpaceSheetShell(onDismiss = onDismiss) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Join a Space", style = MaterialTheme.typography.headlineSmall)
                Text(
                    "Paste the signed invitation or short link you were sent. The Space key is verified before anything is stored.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            IconButton(onClick = onDismiss) {
                Icon(Icons.Rounded.Close, contentDescription = "Close")
            }
        }
        Spacer(Modifier.height(16.dp))

        Surface(
            color = MaterialTheme.colorScheme.surfaceContainer,
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Box(
                Modifier.background(
                    Brush.linearGradient(
                        listOf(
                            MaterialTheme.colorScheme.primary.copy(alpha = 0.16f),
                            MaterialTheme.colorScheme.surfaceContainer,
                        ),
                    ),
                ),
            ) {
                Column(Modifier.padding(16.dp)) {
                    Text("INVITATION", style = MaterialTheme.typography.labelSmall)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Short links resolve to a signed, expiring capability. Nothing about the Space is exposed to the relay.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }

        Spacer(Modifier.height(14.dp))
        OutlinedTextField(
            value = link,
            onValueChange = { link = it },
            label = { Text("Space invitation or short link") },
            placeholder = { Text("https://…/s/Ab3kP9xQ") },
            minLines = 3,
            maxLines = 5,
            shape = RoundedCornerShape(18.dp),
            textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
            modifier = Modifier.fillMaxWidth(),
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = when {
                    link.isBlank() -> "Short links and intouch://space/ invitations both work."
                    !looksValid -> "This does not look like an InTouch link."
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
            TextButton(onClick = { clipboard.getText()?.text?.let { link = it.trim() } }) {
                Text("Paste", style = MaterialTheme.typography.labelMedium)
            }
        }

        if (error != null) {
            Spacer(Modifier.height(10.dp))
            Surface(
                color = MaterialTheme.colorScheme.errorContainer,
                contentColor = MaterialTheme.colorScheme.onErrorContainer,
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = error,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(12.dp),
                )
            }
        }

        Spacer(Modifier.height(14.dp))
        Button(
            onClick = { onJoin(trimmed) },
            enabled = looksValid && !busy,
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier
                .fillMaxWidth()
                .height(54.dp),
        ) {
            Text(if (busy) "Verifying…" else "Verify and join", fontWeight = FontWeight.SemiBold)
        }
        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Icon(
                InTouchIcons.Shield,
                contentDescription = null,
                modifier = Modifier.size(13.dp),
                tint = LocalInTouchColors.current.presenceActive,
            )
            Text(
                text = "Only join Spaces you can recognise. Membership is not published anywhere.",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

package agency.oneorigin.intouch.ui

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Send
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import agency.oneorigin.intouch.Contact
import agency.oneorigin.intouch.Message
import agency.oneorigin.intouch.dayKey
import agency.oneorigin.intouch.timeLabel
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private sealed interface ThreadEntry {
    data class Day(val label: String) : ThreadEntry
    data class Msg(val message: Message) : ThreadEntry
}

private val dayFormatter = DateTimeFormatter.ofPattern("EEEE d MMMM")

private fun dayLabel(instant: Instant): String {
    val zone = ZoneId.systemDefault()
    val day = instant.atZone(zone).toLocalDate()
    val today = LocalDate.now(zone)
    return when {
        day == today -> "Today"
        day == today.minusDays(1) -> "Yesterday"
        day.year == today.year -> dayFormatter.format(day)
        else -> DateTimeFormatter.ofPattern("d MMMM yyyy").format(day)
    }
}

private fun threadEntries(messages: List<Message>): List<ThreadEntry> {
    val entries = mutableListOf<ThreadEntry>()
    var lastDay: LocalDate? = null
    for (message in messages.sortedBy { it.createdAt }) {
        val day = dayKey(message.createdAt)
        if (day != lastDay) {
            entries += ThreadEntry.Day(dayLabel(message.createdAt))
            lastDay = day
        }
        entries += ThreadEntry.Msg(message)
    }
    return entries
}

@Composable
fun ConversationScreen(
    contact: Contact,
    messages: List<Message>,
    syncing: Boolean,
    onBack: () -> Unit,
    onSend: (String, () -> Unit) -> Unit,
    onSendFile: (Uri) -> Unit,
    onOpenFile: (Message) -> Unit,
    onInfo: () -> Unit,
) {
    val colors = LocalInTouchColors.current
    var draft by rememberSaveable(contact.id) { mutableStateOf("") }
    val filePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) onSendFile(uri)
    }
    val listState = rememberLazyListState()
    val entries = remember(messages) { threadEntries(messages) }
    val maxBubble = (LocalConfiguration.current.screenWidthDp * 0.78f).dp

    LaunchedEffect(entries.size) {
        if (entries.isNotEmpty()) {
            runCatching { listState.animateScrollToItem(entries.lastIndex) }
        }
    }

    Column(
        Modifier
            .fillMaxSize()
            .background(colors.chatBackground)
            .imePadding(),
    ) {
        ConversationTopBar(
            contact = contact,
            syncing = syncing,
            onBack = onBack,
            onInfo = onInfo,
        )
        DividerLine()

        LazyColumn(
            state = listState,
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            contentPadding = PaddingValues(start = 14.dp, end = 14.dp, top = 16.dp, bottom = 12.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            item(key = "intro") {
                ThreadIntro(contact)
            }
            items(entries, key = { entry ->
                when (entry) {
                    is ThreadEntry.Day -> "day-${entry.label}"
                    is ThreadEntry.Msg -> entry.message.id
                }
            }) { entry ->
                when (entry) {
                    is ThreadEntry.Day -> DaySeparator(entry.label)
                    is ThreadEntry.Msg -> MessageRow(entry.message, maxBubble, onOpenFile)
                }
            }
        }

        Composer(
            value = draft,
            onValueChange = { draft = it },
            onSend = {
                val body = draft.trim()
                if (body.isNotEmpty()) {
                    onSend(body) { draft = "" }
                }
            },
            onAttach = { filePicker.launch(arrayOf("*/*")) },
            modifier = Modifier.navigationBarsPadding(),
        )
    }
}

@Composable
private fun ConversationTopBar(
    contact: Contact,
    syncing: Boolean,
    onBack: () -> Unit,
    onInfo: () -> Unit,
) {
    Surface(color = MaterialTheme.colorScheme.surfaceContainerLow) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .statusBarsPadding()
                .padding(start = 4.dp, end = 8.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = "Back",
                    tint = MaterialTheme.colorScheme.onSurface,
                )
            }
            Avatar(name = contact.displayName, id = contact.id, size = 38.dp)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = contact.displayName,
                        style = MaterialTheme.typography.titleMedium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.width(6.dp))
                    VerifiedBadge(size = 15.dp)
                }
                Text(
                    text = if (syncing) "Checking for messages…" else contact.handle,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            if (syncing) {
                CircularProgressIndicator(
                    modifier = Modifier
                        .padding(end = 8.dp)
                        .size(18.dp),
                    strokeWidth = 2.dp,
                )
            }
            IconButton(onClick = onInfo) {
                Icon(
                    imageVector = Icons.Rounded.Info,
                    contentDescription = "Contact details",
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun ThreadIntro(contact: Contact) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 24.dp, vertical = 14.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Avatar(name = contact.displayName, id = contact.id, size = 72.dp, ring = true)
        Spacer(Modifier.height(12.dp))
        Text(
            text = contact.displayName,
            style = MaterialTheme.typography.titleLarge,
        )
        Text(
            text = "${contact.handle} · verified",
            style = MaterialTheme.typography.labelMedium,
            color = LocalInTouchColors.current.success,
        )
        Spacer(Modifier.height(12.dp))
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainer,
            shape = CircleShape,
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Lock,
                    contentDescription = null,
                    modifier = Modifier.size(12.dp),
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    text = "Messages are end-to-end encrypted",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        Spacer(Modifier.height(4.dp))
    }
}

@Composable
private fun DaySeparator(label: String) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainerHigh.copy(alpha = 0.75f),
            shape = CircleShape,
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 5.dp),
            )
        }
    }
}

@Composable
private fun MessageRow(
    message: Message,
    maxWidth: androidx.compose.ui.unit.Dp,
    onOpenFile: (Message) -> Unit,
) {
    val colors = LocalInTouchColors.current
    val outgoing = message.outgoing
    val scheme = MaterialTheme.colorScheme
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = if (outgoing) Arrangement.End else Arrangement.Start,
        verticalAlignment = Alignment.Bottom,
    ) {
        Column(
            horizontalAlignment = if (outgoing) Alignment.End else Alignment.Start,
            modifier = Modifier.widthIn(max = maxWidth),
        ) {
            Surface(
                color = if (outgoing) colors.bubbleOut else colors.bubbleIn,
                contentColor = if (outgoing) colors.onBubbleOut else colors.onBubbleIn,
                shape = if (outgoing) {
                    RoundedCornerShape(22.dp, 22.dp, 7.dp, 22.dp)
                } else {
                    RoundedCornerShape(22.dp, 22.dp, 22.dp, 7.dp)
                },
                modifier = if (outgoing) {
                    Modifier
                } else {
                    Modifier.border(1.dp, colors.hairline, RoundedCornerShape(22.dp, 22.dp, 22.dp, 7.dp))
                }.let { base ->
                    if (message.file != null) base.clickable { onOpenFile(message) } else base
                },
            ) {
                Column(
                    Modifier.padding(start = 15.dp, end = 12.dp, top = 10.dp, bottom = 7.dp),
                ) {
                    val file = message.file
                    if (file != null) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Surface(
                                color = if (outgoing) {
                                    colors.onBubbleOut.copy(alpha = 0.14f)
                                } else {
                                    colors.bubbleOut.copy(alpha = 0.16f)
                                },
                                shape = RoundedCornerShape(12.dp),
                            ) {
                                Icon(
                                    imageVector = InTouchIcons.Attach,
                                    contentDescription = null,
                                    modifier = Modifier.padding(8.dp).size(20.dp),
                                    tint = if (outgoing) colors.onBubbleOut else colors.bubbleOut,
                                )
                            }
                            Spacer(Modifier.width(10.dp))
                            Column(Modifier.widthIn(max = maxWidth - 86.dp)) {
                                Text(
                                    text = file.name,
                                    style = MaterialTheme.typography.bodyMedium.copy(
                                        lineHeight = 18.sp,
                                        fontWeight = FontWeight.Medium,
                                    ),
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = "${file.readableSize} · encrypted",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = if (outgoing) {
                                        colors.onBubbleOut.copy(alpha = 0.66f)
                                    } else {
                                        MaterialTheme.colorScheme.onSurfaceVariant
                                    },
                                )
                            }
                        }
                    } else {
                        Text(
                            text = message.body,
                            style = MaterialTheme.typography.bodyLarge.copy(lineHeight = 22.sp),
                        )
                    }
                    Spacer(Modifier.height(3.dp))
                    Row(
                        modifier = Modifier.align(Alignment.End),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        if (message.queued) {
                            Icon(
                                imageVector = InTouchIcons.Schedule,
                                contentDescription = null,
                                modifier = Modifier.size(11.dp),
                                tint = colors.warning,
                            )
                        }
                        Text(
                            text = message.createdAt.timeLabel(),
                            style = MaterialTheme.typography.labelSmall,
                            fontSize = 10.sp,
                            color = if (outgoing) {
                                colors.onBubbleOut.copy(alpha = 0.62f)
                            } else {
                                scheme.onSurfaceVariant.copy(alpha = 0.75f)
                            },
                        )
                    }
                }
            }
            AnimatedVisibility(
                visible = message.queued,
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                Text(
                    text = "Queued · sends on next sync",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 4.dp, end = 6.dp),
                )
            }
        }
    }
}

@Composable
private fun Composer(
    value: String,
    onValueChange: (String) -> Unit,
    onSend: () -> Unit,
    onAttach: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val canSend = value.isNotBlank()
    val haptics = LocalHapticFeedback.current
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.Bottom,
        ) {
            IconButton(
                onClick = onAttach,
                modifier = Modifier.padding(bottom = 2.dp),
            ) {
                Icon(
                    imageVector = InTouchIcons.Attach,
                    contentDescription = "Attach a file",
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Spacer(Modifier.width(4.dp))
            Surface(
                color = MaterialTheme.colorScheme.surfaceContainer,
                shape = RoundedCornerShape(24.dp),
                modifier = Modifier.weight(1f),
            ) {
                Row(
                    modifier = Modifier.padding(start = 16.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
                    verticalAlignment = Alignment.Bottom,
                ) {
                    BasicTextField(
                        value = value,
                        onValueChange = onValueChange,
                        textStyle = MaterialTheme.typography.bodyLarge.copy(
                            color = MaterialTheme.colorScheme.onSurface,
                        ),
                        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                        maxLines = 6,
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Default),
                        decorationBox = { innerTextField ->
                            Box(
                                Modifier
                                    .padding(vertical = 9.dp)
                                    .fillMaxWidth(),
                            ) {
                                if (value.isEmpty()) {
                                    Text(
                                        text = "Message",
                                        style = MaterialTheme.typography.bodyLarge,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f),
                                    )
                                }
                                innerTextField()
                            }
                        },
                        modifier = Modifier.weight(1f),
                    )
                    FilledIconButton(
                        onClick = {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            onSend()
                        },
                        enabled = canSend,
                        colors = IconButtonDefaults.filledIconButtonColors(
                            containerColor = MaterialTheme.colorScheme.primary,
                            contentColor = MaterialTheme.colorScheme.onPrimary,
                            disabledContainerColor = Color.Transparent,
                            disabledContentColor = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.4f),
                        ),
                        modifier = Modifier
                            .padding(2.dp)
                            .size(40.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Send,
                            contentDescription = "Send message",
                            modifier = Modifier.size(19.dp),
                        )
                    }
                }
            }
        }
    }
}

package agency.oneorigin.intouch.ui

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Send
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import agency.oneorigin.intouch.Contact
import agency.oneorigin.intouch.Message
import agency.oneorigin.intouch.dayKey
import agency.oneorigin.intouch.timeLabel
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private sealed interface ThreadEntry {
    data class Day(val date: LocalDate, val label: String) : ThreadEntry
    data class Msg(
        val message: Message,
        val isFirstInGroup: Boolean,
        val isLastInGroup: Boolean,
    ) : ThreadEntry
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

private fun threadEntries(messages: List<Message>, group: Boolean): List<ThreadEntry> {
    val sorted = messages.sortedBy { it.createdAt }
    val entries = mutableListOf<ThreadEntry>()
    var lastDay: LocalDate? = null
    sorted.forEachIndexed { index, message ->
        val day = dayKey(message.createdAt)
        if (day != lastDay) {
            entries += ThreadEntry.Day(day, dayLabel(message.createdAt))
            lastDay = day
        }
        val previous = sorted.getOrNull(index - 1)
        val next = sorted.getOrNull(index + 1)
        val connectedPrevious = group &&
            previous != null &&
            previous.direction == message.direction &&
            dayKey(previous.createdAt) == day &&
            Duration.between(previous.createdAt, message.createdAt).abs().seconds <= 300
        val connectedNext = group &&
            next != null &&
            next.direction == message.direction &&
            dayKey(next.createdAt) == day &&
            Duration.between(message.createdAt, next.createdAt).abs().seconds <= 300
        entries += ThreadEntry.Msg(
            message = message,
            isFirstInGroup = !connectedPrevious,
            isLastInGroup = !connectedNext,
        )
    }
    return entries
}

private val quickEmojis = listOf(
    "😊", "😂", "❤️", "🙏", "👍", "🔥", "✨", "😍",
    "🤝", "🎉", "😅", "🙌", "👀", "💯", "🌱", "🔒",
    "💬", "🤔", "😌", "🥳", "😇", "💚", "📎", "✅",
)

@Composable
fun ConversationScreen(
    contact: Contact,
    messages: List<Message>,
    syncing: Boolean,
    draft: String,
    onDraftChange: (String) -> Unit,
    onBack: () -> Unit,
    onSend: (String, String?, () -> Unit) -> Unit,
    onDelete: (Message) -> Unit,
    onEdit: (Message, String, () -> Unit) -> Unit,
    onForward: (Contact, Message, () -> Unit) -> Unit,
    contacts: List<Contact>,
    onSendFile: (Uri) -> Unit,
    onOpenFile: (Message) -> Unit,
    onInfo: () -> Unit,
) {
    val colors = LocalInTouchColors.current
    val haptics = LocalHapticFeedback.current
    val clipboard = LocalClipboardManager.current
    var searchOpen by rememberSaveable(contact.id) { mutableStateOf(false) }
    var query by rememberSaveable(contact.id) { mutableStateOf("") }
    var replyToId by rememberSaveable(contact.id) { mutableStateOf<String?>(null) }
    var editingId by rememberSaveable(contact.id) { mutableStateOf<String?>(null) }
    var forwardingId by rememberSaveable(contact.id) { mutableStateOf<String?>(null) }
    var selectedId by rememberSaveable(contact.id) { mutableStateOf<String?>(null) }
    var emojiOpen by rememberSaveable(contact.id) { mutableStateOf(false) }

    val filePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) onSendFile(uri)
    }
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()

    val sortedMessages = remember(messages) { messages.sortedBy { it.createdAt } }
    val messagesById = remember(sortedMessages) { sortedMessages.associateBy { it.id } }
    val searching = searchOpen && query.isNotBlank()
    val visibleMessages = remember(sortedMessages, searching, query) {
        if (searching) {
            val needle = query.trim()
            sortedMessages.filter { message ->
                message.body.contains(needle, ignoreCase = true) ||
                    message.file?.name?.contains(needle, ignoreCase = true) == true
            }
        } else {
            sortedMessages
        }
    }
    val entries = remember(visibleMessages, searching) {
        threadEntries(visibleMessages, group = !searching)
    }
    val showIntro = !searching
    val replyingTo = replyToId?.let { messagesById[it] }
    val editing = editingId?.let { messagesById[it] }
    val forwarding = forwardingId?.let { messagesById[it] }
    val selected = selectedId?.let { messagesById[it] }
    val maxBubble = (LocalConfiguration.current.screenWidthDp * 0.80f).dp
    val nearBottom by remember {
        derivedStateOf { !listState.canScrollForward }
    }
    var wasNearBottom by remember(contact.id) { mutableStateOf(true) }

    LaunchedEffect(replyToId, editingId, forwardingId, selectedId, messagesById) {
        if (replyToId != null && replyingTo == null) replyToId = null
        if (editingId != null && editing == null) editingId = null
        if (forwardingId != null && forwarding == null) forwardingId = null
        if (selectedId != null && selected == null) selectedId = null
    }

    LaunchedEffect(listState) {
        snapshotFlow {
            val layout = listState.layoutInfo
            val lastVisible = layout.visibleItemsInfo.lastOrNull()?.index ?: -1
            layout.totalItemsCount == 0 || lastVisible >= layout.totalItemsCount - 2
        }.collectLatest { wasNearBottom = it }
    }

    LaunchedEffect(entries, searching) {
        if (!searching && entries.isNotEmpty()) {
            val latest = entries.lastOrNull()
            val outgoingNew = latest is ThreadEntry.Msg && latest.message.outgoing
            if (wasNearBottom || outgoingNew) {
                listState.animateScrollToItem(
                    (if (showIntro) 1 else 0) + entries.lastIndex,
                )
            }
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
            searchOpen = searchOpen,
            onBack = onBack,
            onToggleSearch = {
                searchOpen = !searchOpen
                if (!searchOpen) query = ""
                selectedId = null
            },
            onInfo = onInfo,
        )
        if (searchOpen) {
            SearchBar(
                query = query,
                onQueryChange = { query = it },
                resultCount = if (query.isNotBlank()) visibleMessages.size else null,
                onClose = {
                    searchOpen = false
                    query = ""
                },
            )
        }
        DividerLine()

        Box(Modifier.weight(1f).fillMaxWidth()) {
            LazyColumn(
                state = listState,
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 14.dp),
                verticalArrangement = Arrangement.Top,
            ) {
                if (showIntro) {
                    item(key = "intro") {
                        ThreadIntro(contact, empty = sortedMessages.isEmpty())
                    }
                }
                if (searching && entries.isEmpty()) {
                    item(key = "search-empty") {
                        SearchEmpty(query = query.trim())
                    }
                }
                items(entries, key = { entry ->
                    when (entry) {
                        is ThreadEntry.Day -> "day-${entry.date}"
                        is ThreadEntry.Msg -> entry.message.id
                    }
                }) { entry ->
                    when (entry) {
                        is ThreadEntry.Day -> DaySeparator(entry.label)
                        is ThreadEntry.Msg -> MessageRow(
                            entry = entry,
                            contactName = contact.displayName,
                            replyTo = entry.message.replyTo?.let { messagesById[it] },
                            searchQuery = if (searching) query.trim() else "",
                            maxWidth = maxBubble,
                            selected = selectedId == entry.message.id,
                            onOpenFile = onOpenFile,
                            onToggleSelected = {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                selectedId = if (selectedId == entry.message.id) null else entry.message.id
                                if (selectedId != null) emojiOpen = false
                            },
                        )
                    }
                }
            }

            ScrollToLatestPill(
                visible = !nearBottom && entries.isNotEmpty() && !searching,
                onClick = {
                    scope.launch {
                        val target = (if (showIntro) 1 else 0) + entries.lastIndex
                        listState.animateScrollToItem(target.coerceAtLeast(0))
                    }
                },
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 12.dp),
            )
        }

        AnimatedVisibility(visible = selected != null) {
            selected?.let { message ->
                MessageActionBar(
                    onReply = {
                        replyToId = message.id
                        editingId = null
                        selectedId = null
                        emojiOpen = false
                    },
                    onEdit = if (message.outgoing && message.file == null) {
                        {
                            replyToId = null
                            editingId = message.id
                            forwardingId = null
                            selectedId = null
                            emojiOpen = false
                            onDraftChange(message.body)
                        }
                    } else {
                        null
                    },
                    onForward = if (message.file == null) {
                        {
                            forwardingId = message.id
                            selectedId = null
                        }
                    } else {
                        null
                    },
                    onCopy = {
                        clipboard.setText(AnnotatedString(message.file?.name ?: message.body))
                        selectedId = null
                    },
                    onDelete = {
                        onDelete(message)
                        selectedId = null
                    },
                    onClose = { selectedId = null },
                )
            }
        }

        forwarding?.let { message ->
            ForwardDialog(
                message = message,
                contacts = contacts,
                currentPeerId = contact.id,
                onForward = { target ->
                    forwardingId = null
                    onForward(target, message) {}
                },
                onDismiss = { forwardingId = null },
            )
        }

        Composer(
            contactName = contact.displayName,
            value = draft,
            onValueChange = onDraftChange,
            replyingTo = replyingTo,
            onCancelReply = { replyToId = null },
            editing = editing,
            onCancelEdit = {
                editingId = null
                onDraftChange("")
            },
            emojiOpen = emojiOpen,
            onToggleEmoji = { emojiOpen = !emojiOpen },
            onPickEmoji = { emoji -> onDraftChange(draft + emoji) },
            onSend = {
                val body = draft.trim()
                if (body.isNotEmpty()) {
                    val editingMessage = editing
                    if (editingMessage != null) {
                        onEdit(editingMessage, body) {
                            editingId = null
                            replyToId = null
                            emojiOpen = false
                        }
                    } else {
                        val replyId = replyingTo?.id
                        onSend(body, replyId) {
                            replyToId = null
                            emojiOpen = false
                        }
                    }
                }
            },
            onAttach = {
                emojiOpen = false
                filePicker.launch(arrayOf("*/*"))
            },
            modifier = Modifier.navigationBarsPadding(),
        )
    }
}

@Composable
private fun ScrollToLatestPill(
    visible: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    AnimatedVisibility(
        visible = visible,
        enter = fadeIn() + slideInVertically { it / 2 },
        exit = fadeOut() + slideOutVertically { it / 2 },
        modifier = modifier,
    ) {
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
            contentColor = MaterialTheme.colorScheme.onSurface,
            shape = CircleShape,
            shadowElevation = 2.dp,
            modifier = Modifier
                .clip(CircleShape)
                .semantics {
                    role = Role.Button
                    contentDescription = "Jump to latest messages"
                }
                .clickable(onClick = onClick),
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    imageVector = InTouchIcons.ArrowDown,
                    contentDescription = null,
                    modifier = Modifier.size(15.dp),
                    tint = MaterialTheme.colorScheme.primary,
                )
                Spacer(Modifier.width(6.dp))
                Text("Latest", style = MaterialTheme.typography.labelSmall)
            }
        }
    }
}

@Composable
private fun ConversationTopBar(
    contact: Contact,
    syncing: Boolean,
    searchOpen: Boolean,
    onBack: () -> Unit,
    onToggleSearch: () -> Unit,
    onInfo: () -> Unit,
) {
    Surface(color = MaterialTheme.colorScheme.surfaceContainerLow) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .statusBarsPadding()
                .padding(start = 4.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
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
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (syncing) {
                        Text(
                            text = "Checking for messages…",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else {
                        Icon(
                            imageVector = Icons.Rounded.Lock,
                            contentDescription = null,
                            modifier = Modifier.size(11.dp),
                            tint = LocalInTouchColors.current.success,
                        )
                        Spacer(Modifier.width(4.dp))
                        Text(
                            text = contact.handle,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
            if (syncing) {
                CircularProgressIndicator(
                    modifier = Modifier
                        .padding(end = 4.dp)
                        .size(16.dp),
                    strokeWidth = 2.dp,
                )
            }
            IconButton(onClick = onToggleSearch) {
                Icon(
                    imageVector = if (searchOpen) Icons.Rounded.Close else InTouchIcons.Search,
                    contentDescription = if (searchOpen) "Close search" else "Search this conversation",
                    tint = if (searchOpen) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    },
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
private fun SearchBar(
    query: String,
    onQueryChange: (String) -> Unit,
    resultCount: Int?,
    onClose: () -> Unit,
) {
    Surface(color = MaterialTheme.colorScheme.surfaceContainerLow) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 14.dp, end = 8.dp, bottom = 8.dp, top = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Surface(
                color = MaterialTheme.colorScheme.surfaceContainer,
                shape = RoundedCornerShape(22.dp),
                modifier = Modifier.weight(1f),
            ) {
                Row(
                    modifier = Modifier.padding(start = 12.dp, end = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = InTouchIcons.Search,
                        contentDescription = null,
                        modifier = Modifier.size(17.dp),
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.width(8.dp))
                    BasicTextField(
                        value = query,
                        onValueChange = onQueryChange,
                        singleLine = true,
                        textStyle = MaterialTheme.typography.bodyMedium.copy(
                            color = MaterialTheme.colorScheme.onSurface,
                        ),
                        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                        decorationBox = { inner ->
                            Box(Modifier.fillMaxWidth().padding(vertical = 9.dp)) {
                                if (query.isEmpty()) {
                                    Text(
                                        text = "Search messages",
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.65f),
                                    )
                                }
                                inner()
                            }
                        },
                        modifier = Modifier.weight(1f),
                    )
                    if (resultCount != null) {
                        Text(
                            text = "$resultCount ${if (resultCount == 1) "match" else "matches"}",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier
                                .padding(horizontal = 8.dp)
                                .semantics { liveRegion = LiveRegionMode.Polite },
                        )
                    }
                    if (query.isNotEmpty()) {
                        IconButton(onClick = { onQueryChange("") }, modifier = Modifier.size(32.dp)) {
                            Icon(
                                imageVector = Icons.Rounded.Close,
                                contentDescription = "Clear search",
                                modifier = Modifier.size(16.dp),
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }
            IconButton(onClick = onClose) {
                Text(
                    text = "Cancel",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.primary,
                )
            }
        }
    }
}

@Composable
private fun SearchEmpty(query: String) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 32.dp, vertical = 48.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(
            imageVector = InTouchIcons.Search,
            contentDescription = null,
            modifier = Modifier.size(32.dp),
            tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f),
        )
        Spacer(Modifier.height(12.dp))
        Text(
            text = "No messages match “$query”",
            style = MaterialTheme.typography.titleSmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = "Only messages stored on this device are searched.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun ThreadIntro(contact: Contact, empty: Boolean) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 24.dp, vertical = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Avatar(name = contact.displayName, id = contact.id, size = 76.dp, ring = true)
        Spacer(Modifier.height(12.dp))
        Text(
            text = contact.displayName,
            style = MaterialTheme.typography.titleLarge,
        )
        Spacer(Modifier.height(2.dp))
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
        if (empty) {
            Spacer(Modifier.height(14.dp))
            Text(
                text = "This is the start of your private thread with ${contact.displayName}.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 16.dp),
            )
        }
        Spacer(Modifier.height(4.dp))
    }
}

@Composable
private fun DaySeparator(label: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 12.dp, horizontal = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .weight(1f)
                .height(1.dp)
                .background(MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.7f)),
        )
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainerHigh.copy(alpha = 0.75f),
            shape = CircleShape,
            modifier = Modifier.padding(horizontal = 10.dp),
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 5.dp),
            )
        }
        Box(
            Modifier
                .weight(1f)
                .height(1.dp)
                .background(MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.7f)),
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun MessageRow(
    entry: ThreadEntry.Msg,
    contactName: String,
    replyTo: Message?,
    searchQuery: String,
    maxWidth: Dp,
    selected: Boolean,
    onOpenFile: (Message) -> Unit,
    onToggleSelected: () -> Unit,
) {
    val message = entry.message
    val colors = LocalInTouchColors.current
    val outgoing = message.outgoing
    val scheme = MaterialTheme.colorScheme
    val shape = bubbleShape(outgoing, entry.isFirstInGroup, entry.isLastInGroup)
    val baseColor = if (outgoing) colors.bubbleOut else colors.bubbleIn
    val baseContent = if (outgoing) colors.onBubbleOut else colors.onBubbleIn
    val quoteAccent = if (outgoing) colors.onBubbleOut.copy(alpha = 0.85f) else colors.bubbleOut
    val quoteContainer = if (outgoing) {
        colors.onBubbleOut.copy(alpha = 0.12f)
    } else {
        colors.bubbleOut.copy(alpha = 0.13f)
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = if (entry.isFirstInGroup) 9.dp else 2.dp),
        horizontalArrangement = if (outgoing) Arrangement.End else Arrangement.Start,
        verticalAlignment = Alignment.Bottom,
    ) {
        Column(
            horizontalAlignment = if (outgoing) Alignment.End else Alignment.Start,
            modifier = Modifier.widthIn(max = maxWidth),
        ) {
            val borderModifier = when {
                selected -> Modifier.border(1.5.dp, colors.turquoise, shape)
                !outgoing -> Modifier.border(1.dp, colors.hairline, shape)
                else -> Modifier
            }
            Surface(
                color = baseColor,
                contentColor = baseContent,
                shape = shape,
                modifier = Modifier
                    .then(borderModifier)
                    .combinedClickable(
                        onClickLabel = if (message.file != null) "Open attachment" else "Select message",
                        onLongClickLabel = "Select message",
                        onClick = {
                            if (message.file != null) onOpenFile(message) else onToggleSelected()
                        },
                        onLongClick = onToggleSelected,
                    ),
            ) {
                Column(
                    Modifier.padding(start = 14.dp, end = 12.dp, top = 9.dp, bottom = 7.dp),
                ) {
                    message.forwardedFrom?.let { origin ->
                        Text(
                            text = "Forwarded from $origin",
                            style = MaterialTheme.typography.labelSmall,
                            color = baseContent.copy(alpha = 0.72f),
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(bottom = 5.dp),
                        )
                    }
                    if (replyTo != null) {
                        Surface(
                            color = quoteContainer,
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier.padding(bottom = 6.dp),
                        ) {
                            Row(
                                modifier = Modifier.padding(start = 6.dp, end = 8.dp, top = 5.dp, bottom = 5.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    Modifier
                                        .width(3.dp)
                                        .height(28.dp)
                                        .clip(RoundedCornerShape(2.dp))
                                        .background(quoteAccent),
                                )
                                Spacer(Modifier.width(7.dp))
                                Column {
                                    Text(
                                        text = if (replyTo.outgoing) "You" else contactName,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = quoteAccent,
                                        fontWeight = FontWeight.SemiBold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = replyTo.file?.name ?: replyTo.body,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = baseContent.copy(alpha = 0.82f),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                    }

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
                                    text = "${file.readableSize} · encrypted file",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = if (outgoing) {
                                        colors.onBubbleOut.copy(alpha = 0.66f)
                                    } else {
                                        scheme.onSurfaceVariant
                                    },
                                )
                            }
                        }
                    } else {
                        val jumbo = isJumboEmoji(message.body)
                        Text(
                            text = if (searchQuery.isNotEmpty()) {
                                highlightMatches(message.body, searchQuery, colors.turquoise.copy(alpha = 0.30f))
                            } else {
                                AnnotatedString(message.body)
                            },
                            style = if (jumbo) {
                                MaterialTheme.typography.headlineMedium.copy(
                                    lineHeight = 40.sp,
                                    fontSize = 34.sp,
                                )
                            } else {
                                MaterialTheme.typography.bodyLarge.copy(lineHeight = 22.sp)
                            },
                        )
                    }
                    Spacer(Modifier.height(3.dp))
                    Row(
                        modifier = Modifier.align(Alignment.End),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        if (outgoing) {
                            val (icon, tint, description) = when {
                                message.failed -> Triple(
                                    InTouchIcons.PriorityHigh,
                                    scheme.error,
                                    "Not delivered",
                                )
                                message.queued -> Triple(
                                    InTouchIcons.Schedule,
                                    colors.onBubbleOut.copy(alpha = 0.62f),
                                    "Queued",
                                )
                                else -> Triple(
                                    Icons.Rounded.Check,
                                    colors.onBubbleOut.copy(alpha = 0.68f),
                                    "Sent",
                                )
                            }
                            Icon(
                                imageVector = icon,
                                contentDescription = description,
                                modifier = Modifier.size(12.dp),
                                tint = tint,
                            )
                        }
                        Text(
                            text = if (message.edited) {
                                "${message.createdAt.timeLabel()} · edited"
                            } else {
                                message.createdAt.timeLabel()
                            },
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
                visible = message.queued || message.failed,
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                Text(
                    text = if (message.failed) {
                        "Not delivered · remove and send again"
                    } else {
                        "Queued · retries automatically"
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = if (message.failed) scheme.error else scheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 4.dp, end = 6.dp),
                )
            }
        }
    }
}

private fun bubbleShape(outgoing: Boolean, first: Boolean, last: Boolean): RoundedCornerShape =
    if (outgoing) {
        RoundedCornerShape(
            topStart = if (first) 22.dp else 18.dp,
            topEnd = if (first) 22.dp else 9.dp,
            bottomStart = 22.dp,
            bottomEnd = if (last) 6.dp else 9.dp,
        )
    } else {
        RoundedCornerShape(
            topStart = if (first) 22.dp else 9.dp,
            topEnd = if (first) 22.dp else 18.dp,
            bottomStart = if (last) 6.dp else 9.dp,
            bottomEnd = 22.dp,
        )
    }

private fun highlightMatches(text: String, query: String, highlight: Color): AnnotatedString {
    if (query.isEmpty()) return AnnotatedString(text)
    val lower = text.lowercase()
    val needle = query.lowercase()
    return buildAnnotatedString {
        var cursor = 0
        while (cursor < text.length) {
            val match = lower.indexOf(needle, cursor)
            if (match < 0) {
                append(text.substring(cursor))
                break
            }
            if (match > cursor) append(text.substring(cursor, match))
            val end = (match + needle.length).coerceAtMost(text.length)
            withStyle(SpanStyle(background = highlight, fontWeight = FontWeight.SemiBold)) {
                append(text.substring(match, end))
            }
            cursor = end
        }
    }
}

@Composable
private fun ForwardDialog(
    message: Message,
    contacts: List<Contact>,
    currentPeerId: String,
    onForward: (Contact) -> Unit,
    onDismiss: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Forward message") },
        text = {
            Column {
                Text(
                    text = message.body.replace('\n', ' ').take(140),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(10.dp))
                if (contacts.isEmpty()) {
                    Text(
                        "Add a verified contact first, then forward this message.",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                } else {
                    LazyColumn(Modifier.heightIn(max = 300.dp)) {
                        items(contacts, key = { it.id }) { target ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .semantics {
                                        role = Role.Button
                                        contentDescription = "Forward to ${target.displayName}" +
                                            if (target.id == currentPeerId) ", current conversation" else ""
                                    }
                                    .clickable { onForward(target) }
                                    .padding(vertical = 10.dp, horizontal = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Avatar(name = target.displayName, id = target.id, size = 36.dp)
                                Spacer(Modifier.width(10.dp))
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        target.displayName,
                                        style = MaterialTheme.typography.titleSmall,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        if (target.id == currentPeerId) "This conversation" else target.handle,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {},
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel") }
        },
    )
}

@Composable
private fun MessageActionBar(
    onReply: () -> Unit,
    onEdit: (() -> Unit)?,
    onForward: (() -> Unit)?,
    onCopy: () -> Unit,
    onDelete: () -> Unit,
    onClose: () -> Unit,
) {
    Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 4.dp, top = 7.dp, bottom = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            MessageActionChip(InTouchIcons.Reply, "Reply", onClick = onReply)
            if (onEdit != null) {
                MessageActionChip(InTouchIcons.Edit, "Edit", onClick = onEdit)
            }
            if (onForward != null) {
                MessageActionChip(InTouchIcons.Forward, "Forward", onClick = onForward)
            }
            MessageActionChip(InTouchIcons.ContentCopy, "Copy", onClick = onCopy)
            MessageActionChip(
                icon = InTouchIcons.Delete,
                label = "Delete",
                tint = MaterialTheme.colorScheme.error,
                onClick = onDelete,
            )
            Spacer(Modifier.weight(1f))
            IconButton(onClick = onClose, modifier = Modifier.size(34.dp)) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "Close message actions",
                    modifier = Modifier.size(17.dp),
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun MessageActionChip(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    tint: Color = MaterialTheme.colorScheme.onSurface,
    onClick: () -> Unit,
) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        shape = CircleShape,
        modifier = Modifier
            .clip(CircleShape)
            .defaultMinSize(minWidth = 48.dp, minHeight = 44.dp)
            .semantics {
                role = Role.Button
                contentDescription = label
            }
            .clickable(onClick = onClick),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                modifier = Modifier.size(15.dp),
                tint = tint,
            )
            Spacer(Modifier.width(5.dp))
            Text(label, style = MaterialTheme.typography.labelSmall, color = tint)
        }
    }
}

@Composable
private fun Composer(
    contactName: String,
    value: String,
    onValueChange: (String) -> Unit,
    replyingTo: Message?,
    onCancelReply: () -> Unit,
    editing: Message?,
    onCancelEdit: () -> Unit,
    emojiOpen: Boolean,
    onToggleEmoji: () -> Unit,
    onPickEmoji: (String) -> Unit,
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
        Column(Modifier.fillMaxWidth()) {
            AnimatedVisibility(visible = editing != null) {
                editing?.let {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 12.dp, end = 8.dp, top = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Surface(
                            color = MaterialTheme.colorScheme.primaryContainer,
                            contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.weight(1f),
                        ) {
                            Row(
                                modifier = Modifier.padding(start = 12.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        text = "Editing message",
                                        style = MaterialTheme.typography.labelSmall,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                    Text(
                                        text = "Send to save the edit for both sides",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.75f),
                                    )
                                }
                                IconButton(onClick = onCancelEdit, modifier = Modifier.size(40.dp)) {
                                    Icon(
                                        imageVector = Icons.Rounded.Close,
                                        contentDescription = "Cancel editing",
                                        modifier = Modifier.size(17.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }
            AnimatedVisibility(visible = replyingTo != null && editing == null) {
                replyingTo?.let { reply ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 12.dp, end = 8.dp, top = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Surface(
                            color = MaterialTheme.colorScheme.surfaceContainer,
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.weight(1f),
                        ) {
                            Row(
                                modifier = Modifier.padding(start = 8.dp, end = 8.dp, top = 6.dp, bottom = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    Modifier
                                        .width(3.dp)
                                        .height(30.dp)
                                        .clip(RoundedCornerShape(2.dp))
                                        .background(MaterialTheme.colorScheme.primary),
                                )
                                Spacer(Modifier.width(8.dp))
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        text = "Replying to ${if (reply.outgoing) "yourself" else contactName}",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.primary,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                    Text(
                                        text = reply.file?.name ?: reply.body,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                IconButton(onClick = onCancelReply, modifier = Modifier.size(28.dp)) {
                                    Icon(
                                        imageVector = Icons.Rounded.Close,
                                        contentDescription = "Cancel reply",
                                        modifier = Modifier.size(16.dp),
                                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                }
            }

            AnimatedVisibility(visible = emojiOpen) {
                Surface(
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                    shape = RoundedCornerShape(18.dp),
                ) {
                    Column(Modifier.padding(horizontal = 10.dp, vertical = 8.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "Add a feeling",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Spacer(Modifier.weight(1f))
                            Text(
                                text = "tap to insert",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.65f),
                            )
                        }
                        LazyRow(
                            modifier = Modifier.fillMaxWidth().height(46.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            items(quickEmojis) { emoji ->
                                Box(
                                    modifier = Modifier
                                        .size(46.dp)
                                        .clip(CircleShape)
                                        .semantics {
                                            role = Role.Button
                                            contentDescription = "Insert $emoji"
                                        }
                                        .clickable { onPickEmoji(emoji) },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(text = emoji, fontSize = 22.sp)
                                }
                            }
                        }
                    }
                }
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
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
                Spacer(Modifier.width(2.dp))
                Surface(
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    shape = RoundedCornerShape(26.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Row(
                        modifier = Modifier.padding(start = 16.dp, end = 4.dp, top = 3.dp, bottom = 3.dp),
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
                                        .padding(vertical = 10.dp)
                                        .fillMaxWidth(),
                                ) {
                                    if (value.isEmpty()) {
                                        Text(
                                            text = when {
                                                editing != null -> "Edit message…"
                                                replyingTo != null -> "Write a reply…"
                                                else -> "Message"
                                            },
                                            style = MaterialTheme.typography.bodyLarge,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f),
                                        )
                                    }
                                    innerTextField()
                                }
                            },
                            modifier = Modifier.weight(1f),
                        )
                        IconButton(
                            onClick = onToggleEmoji,
                            modifier = Modifier.size(42.dp),
                        ) {
                            Icon(
                                imageVector = InTouchIcons.Mood,
                                contentDescription = if (emojiOpen) "Close emoji picker" else "Add emoji",
                                modifier = Modifier.size(21.dp),
                                tint = if (emojiOpen) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    MaterialTheme.colorScheme.onSurfaceVariant
                                },
                            )
                        }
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
}

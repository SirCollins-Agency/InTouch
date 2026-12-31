package agency.oneorigin.intouch.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DateRange
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Notifications
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import agency.oneorigin.intouch.AppState
import agency.oneorigin.intouch.Announcement
import agency.oneorigin.intouch.Boundary
import agency.oneorigin.intouch.Channel
import agency.oneorigin.intouch.ChannelKind
import agency.oneorigin.intouch.SpaceEvent
import agency.oneorigin.intouch.SpaceMember
import agency.oneorigin.intouch.SpaceMessage
import agency.oneorigin.intouch.SpaceResource
import agency.oneorigin.intouch.SpaceView
import agency.oneorigin.intouch.Tone
import agency.oneorigin.intouch.relativeTimeLabel
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors
import org.json.JSONObject
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private val spaceQuickEmojis = listOf(
    "😊", "😂", "❤️", "🙏", "👍", "🔥", "✨", "😍",
    "🤝", "🎉", "😅", "🙌", "👀", "💯", "🌱", "🔒",
    "💬", "🤔", "😌", "🥳", "😇", "💚", "📎", "✅",
)

private val eventInputFormat: DateTimeFormatter = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm")
private val eventLabelFormat: DateTimeFormatter = DateTimeFormatter.ofPattern("EEE d MMM · HH:mm")
private val infoDateFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("d MMM yyyy")

private sealed interface SpaceDialog {
    data object AddChannel : SpaceDialog
    data object Announce : SpaceDialog
    data object Event : SpaceDialog
    data object Resource : SpaceDialog
    data object Boundary : SpaceDialog
    data object Leave : SpaceDialog
    data class Roles(val member: SpaceMember) : SpaceDialog
}

@Composable
fun SpaceScreen(
    state: AppState,
    onBack: () -> Unit,
    onSelectChannel: (String) -> Unit,
    onSend: (String, () -> Unit) -> Unit,
    onInvite: () -> Unit,
    onAction: (String, JSONObject.() -> Unit, () -> Unit) -> Unit,
    onLeave: () -> Unit,
    onSync: () -> Unit,
) {
    val space = state.activeSpace ?: return
    var tab by rememberSaveable(space.id) { mutableStateOf(0) }
    var dialog by remember { mutableStateOf<SpaceDialog?>(null) }
    val channel = space.channel(state.activeChannelId ?: "")
    val canManage = space.role in setOf("owner", "admin", "moderator")
    val canAdminister = space.role in setOf("owner", "admin")

    Column(
        Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background),
    ) {
        SpaceHeader(
            space = space,
            onBack = onBack,
            onInvite = onInvite,
            onSync = onSync,
            syncing = state.syncing,
        )

        TabPill(
            selected = tab,
            labels = listOf("Conversation", "Space"),
            onSelect = { tab = it },
        )

        if (tab == 0) {
            ChannelRail(
                space = space,
                activeChannelId = state.activeChannelId,
                onSelect = onSelectChannel,
                onAdd = { dialog = SpaceDialog.AddChannel },
            )
            if (channel == null) {
                EmptyState(
                    title = "No channels yet",
                    body = "Channels keep a Space legible: one for conversation, one for announcements, one for the stage.",
                    action = {
                        if (canManage) {
                            Button(onClick = { dialog = SpaceDialog.AddChannel }) {
                                Text("Create the first channel")
                            }
                        }
                    },
                    modifier = Modifier.weight(1f),
                )
            } else {
                SpaceThread(
                    messages = state.spaceMessages,
                    channel = channel,
                    selfName = state.profile?.displayName ?: "You",
                    busy = state.busy,
                    onSend = onSend,
                    modifier = Modifier.weight(1f),
                )
            }
        } else {
            SpaceOverview(
                space = space,
                canManage = canManage,
                canAdminister = canAdminister,
                onAddChannel = { dialog = SpaceDialog.AddChannel },
                onAnnounce = { dialog = SpaceDialog.Announce },
                onEvent = { dialog = SpaceDialog.Event },
                onResource = { dialog = SpaceDialog.Resource },
                onBoundary = { dialog = SpaceDialog.Boundary },
                onRoles = { dialog = SpaceDialog.Roles(it) },
                onInvite = onInvite,
                onLeave = { dialog = SpaceDialog.Leave },
                modifier = Modifier.weight(1f),
            )
        }
    }

    val close = { dialog = null }
    val runAction: (String, JSONObject.() -> Unit) -> Unit = { op, payload ->
        onAction(op, payload) {}
    }
    when (val current = dialog) {
        null -> Unit
        SpaceDialog.AddChannel -> AddChannelDialog(
            space = space,
            onDismiss = close,
            onSubmit = { name, topic, kind ->
                close()
                runAction("space_add_channel", {
                    put("space_id", space.id)
                    put("name", name)
                    put("topic", topic)
                    put("kind", kind)
                })
            },
        )
        SpaceDialog.Announce -> AnnounceDialog(
            space = space,
            channelId = state.activeChannelId ?: "",
            onDismiss = close,
            onSubmit = { title, body, channelId ->
                close()
                runAction("space_announce", {
                    put("space_id", space.id)
                    put("channel_id", channelId)
                    put("title", title)
                    put("body", body)
                })
            },
        )
        SpaceDialog.Event -> EventDialog(
            onDismiss = close,
            onSubmit = { title, description, location, startsAt, endsAt ->
                close()
                runAction("space_add_event", {
                    put("space_id", space.id)
                    put("title", title)
                    put("description", description)
                    put("location", location)
                    put("starts_at", startsAt)
                    if (endsAt.isNotBlank()) put("ends_at", endsAt)
                })
            },
        )
        SpaceDialog.Resource -> ResourceDialog(
            onDismiss = close,
            onSubmit = { title, reference, kind ->
                close()
                runAction("space_add_resource", {
                    put("space_id", space.id)
                    put("title", title)
                    put("reference", reference)
                    put("kind", kind)
                })
            },
        )
        SpaceDialog.Boundary -> BoundaryDialog(
            space = space,
            onDismiss = close,
            onSubmit = { name, description, channelId ->
                close()
                runAction("space_add_boundary", {
                    put("space_id", space.id)
                    put("name", name)
                    put("description", description)
                    put("channel_id", channelId)
                })
            },
        )
        SpaceDialog.Leave -> AlertDialog(
            onDismissRequest = close,
            title = { Text("Leave ${space.name}?") },
            text = {
                Text(
                    "The Space stays on the relay for its members. You can rejoin later with a new invitation.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        close()
                        onLeave()
                    },
                ) {
                    Text("Leave", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = close) { Text("Stay") }
            },
        )
        is SpaceDialog.Roles -> RoleDialog(
            member = current.member,
            canAdminister = canAdminister,
            onDismiss = close,
            onSelect = { role ->
                close()
                runAction("space_set_role", {
                    put("space_id", space.id)
                    put("member_id", current.member.id)
                    put("role", role)
                })
            },
        )
    }
}

@Composable
private fun SpaceHeader(
    space: SpaceView,
    onBack: () -> Unit,
    onInvite: () -> Unit,
    onSync: () -> Unit,
    syncing: Boolean,
) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(
                Brush.verticalGradient(
                    listOf(
                        MaterialTheme.colorScheme.primary.copy(alpha = 0.12f),
                        MaterialTheme.colorScheme.background,
                    ),
                ),
            )
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 4.dp, end = 8.dp, top = 6.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = "Back to spaces",
                )
            }
            SpaceAvatar(name = space.name, color = space.color, size = 40.dp)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = space.name,
                    style = MaterialTheme.typography.titleLarge,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = "${space.kind.label} · ${space.memberCount} member${if (space.memberCount == 1) "" else "s"}",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
            IconButton(onClick = onSync, enabled = !syncing) {
                if (syncing) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(17.dp),
                        strokeWidth = 2.dp,
                    )
                } else {
                    Icon(
                        InTouchIcons.Sync,
                        contentDescription = "Sync this space",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            IconButton(onClick = onInvite) {
                Icon(
                    Icons.Rounded.Share,
                    contentDescription = "Invite to this space",
                    tint = MaterialTheme.colorScheme.primary,
                )
            }
        }
    }
}

@Composable
private fun TabPill(selected: Int, labels: List<String>, onSelect: (Int) -> Unit) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        shape = CircleShape,
        modifier = Modifier
            .padding(horizontal = 20.dp, vertical = 6.dp)
            .fillMaxWidth(),
    ) {
        Row(Modifier.padding(4.dp)) {
            labels.forEachIndexed { index, label ->
                val active = index == selected
                Surface(
                    color = if (active) MaterialTheme.colorScheme.primary else androidx.compose.ui.graphics.Color.Transparent,
                    contentColor = if (active) {
                        MaterialTheme.colorScheme.onPrimary
                    } else {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    },
                    shape = CircleShape,
                    modifier = Modifier
                        .weight(1f)
                        .clip(CircleShape)
                        .clickable { onSelect(index) },
                ) {
                    Box(Modifier.padding(vertical = 9.dp), contentAlignment = Alignment.Center) {
                        Text(
                            text = label,
                            style = MaterialTheme.typography.labelLarge,
                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ChannelRail(
    space: SpaceView,
    activeChannelId: String?,
    onSelect: (String) -> Unit,
    onAdd: () -> Unit,
) {
    val canManage = space.role in setOf("owner", "admin", "moderator")
    LazyRow(
        contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        modifier = Modifier.padding(bottom = 6.dp),
    ) {
        items(space.channels, key = { it.id }) { channel ->
            val active = channel.id == activeChannelId
            Surface(
                color = if (active) {
                    MaterialTheme.colorScheme.primaryContainer
                } else {
                    MaterialTheme.colorScheme.surfaceContainer
                },
                contentColor = if (active) {
                    MaterialTheme.colorScheme.onPrimaryContainer
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                },
                shape = CircleShape,
                modifier = Modifier
                    .clip(CircleShape)
                    .clickable { onSelect(channel.id) },
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Icon(
                        imageVector = channel.kind.icon(),
                        contentDescription = null,
                        modifier = Modifier.size(14.dp),
                    )
                    Text(
                        text = channel.name,
                        style = MaterialTheme.typography.labelLarge,
                        maxLines = 1,
                    )
                }
            }
        }
        if (canManage) {
            item {
                Surface(
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    contentColor = MaterialTheme.colorScheme.primary,
                    shape = CircleShape,
                    modifier = Modifier
                        .clip(CircleShape)
                        .clickable(onClick = onAdd),
                ) {
                    Box(
                        Modifier
                            .padding(horizontal = 12.dp, vertical = 8.dp)
                            .size(16.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            Icons.Rounded.Add,
                            contentDescription = "Add channel",
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SpaceThread(
    messages: List<SpaceMessage>,
    channel: Channel,
    selfName: String,
    busy: Boolean,
    onSend: (String, () -> Unit) -> Unit,
    modifier: Modifier = Modifier,
) {
    var draft by rememberSaveable(channel.id) { mutableStateOf("") }
    var emojiOpen by rememberSaveable(channel.id) { mutableStateOf(false) }
    val listState = rememberLazyListState()

    LaunchedEffect(messages.size, channel.id) {
        if (messages.isNotEmpty()) {
            listState.animateScrollToItem(messages.lastIndex)
        }
    }

    Column(modifier) {
        if (messages.isEmpty()) {
            EmptyState(
                title = "A quiet ${channel.name}",
                body = when (channel.kind) {
                    ChannelKind.Announcement -> "Announcements you post are sealed for every member of the Space."
                    else -> "Say the first thing. Members receive it end-to-end encrypted, the relay only sees sealed envelopes."
                },
                modifier = Modifier.weight(1f),
            )
        } else {
            LazyColumn(
                state = listState,
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                contentPadding = androidx.compose.foundation.layout.PaddingValues(
                    start = 16.dp,
                    end = 16.dp,
                    top = 8.dp,
                    bottom = 12.dp,
                ),
                verticalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                items(messages, key = { it.id }) { message ->
                    SpaceMessageRow(message = message, selfName = selfName)
                }
            }
        }

        Surface(
            color = MaterialTheme.colorScheme.surfaceContainerLow,
            tonalElevation = 0.dp,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .imePadding()
                    .navigationBarsPadding(),
            ) {
                AnimatedVisibility(visible = emojiOpen) {
                    Surface(
                        color = MaterialTheme.colorScheme.surfaceContainer,
                        shape = RoundedCornerShape(18.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 12.dp, end = 12.dp, top = 8.dp),
                    ) {
                        LazyRow(
                            modifier = Modifier.fillMaxWidth().height(46.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 6.dp),
                        ) {
                            items(spaceQuickEmojis) { emoji ->
                                Box(
                                    modifier = Modifier
                                        .size(42.dp)
                                        .clip(CircleShape)
                                        .clickable { draft += emoji },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(text = emoji, fontSize = 22.sp)
                                }
                            }
                        }
                    }
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 6.dp, end = 10.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.Bottom,
                ) {
                    IconButton(
                        onClick = { emojiOpen = !emojiOpen },
                        modifier = Modifier.padding(bottom = 4.dp),
                    ) {
                        Icon(
                            imageVector = InTouchIcons.Mood,
                            contentDescription = if (emojiOpen) "Close emoji picker" else "Add emoji",
                            tint = if (emojiOpen) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            },
                        )
                    }
                    OutlinedTextField(
                        value = draft,
                        onValueChange = { draft = it },
                        placeholder = {
                            Text(
                                if (channel.kind == ChannelKind.Announcement) {
                                    "Announce to ${channel.name}"
                                } else {
                                    "Message ${channel.name}"
                                },
                            )
                        },
                        maxLines = 5,
                        shape = RoundedCornerShape(22.dp),
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(8.dp))
                    val canSend = draft.trim().isNotEmpty() && !busy
                    IconButton(
                        onClick = {
                            val body = draft.trim()
                            if (body.isNotEmpty()) {
                                onSend(body) {
                                    draft = ""
                                    emojiOpen = false
                                }
                            }
                        },
                        enabled = canSend,
                        modifier = Modifier
                            .padding(bottom = 4.dp)
                            .size(48.dp)
                            .clip(CircleShape)
                            .background(
                                if (canSend) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    MaterialTheme.colorScheme.surfaceContainerHigh
                                },
                            ),
                    ) {
                        Icon(
                            Icons.AutoMirrored.Rounded.Send,
                            contentDescription = "Send",
                            tint = if (canSend) {
                                MaterialTheme.colorScheme.onPrimary
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SpaceMessageRow(message: SpaceMessage, selfName: String) {
    val outgoing = message.outgoing
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp),
        horizontalAlignment = if (outgoing) Alignment.End else Alignment.Start,
    ) {
        if (!outgoing) {
            Text(
                text = message.senderName.ifBlank { "Member" },
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(start = 12.dp, bottom = 2.dp),
            )
        }
        Surface(
            color = if (outgoing) {
                LocalInTouchColors.current.bubbleOut
            } else {
                LocalInTouchColors.current.bubbleIn
            },
            contentColor = if (outgoing) {
                LocalInTouchColors.current.onBubbleOut
            } else {
                LocalInTouchColors.current.onBubbleIn
            },
            shape = RoundedCornerShape(
                topStart = 20.dp,
                topEnd = 20.dp,
                bottomStart = if (outgoing) 20.dp else 6.dp,
                bottomEnd = if (outgoing) 6.dp else 20.dp,
            ),
            modifier = Modifier.fillMaxWidth(0.86f),
        ) {
            Column(Modifier.padding(horizontal = 14.dp, vertical = 9.dp)) {
                Text(
                    text = message.body,
                    style = if (isJumboEmoji(message.body)) {
                        MaterialTheme.typography.headlineMedium.copy(
                            lineHeight = 38.sp,
                            fontSize = 30.sp,
                        )
                    } else {
                        MaterialTheme.typography.bodyMedium
                    },
                )
                Spacer(Modifier.height(3.dp))
                Text(
                    text = buildString {
                        append(message.createdAt.relativeTimeLabel())
                        if (outgoing && message.status == "queued") append(" · queued")
                        if (outgoing && message.status == "failed") append(" · failed")
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = if (outgoing) {
                        LocalInTouchColors.current.onBubbleOut.copy(alpha = 0.62f)
                    } else {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    },
                    fontSize = 10.sp,
                )
            }
        }
    }
}

@Composable
private fun SpaceOverview(
    space: SpaceView,
    canManage: Boolean,
    canAdminister: Boolean,
    onAddChannel: () -> Unit,
    onAnnounce: () -> Unit,
    onEvent: () -> Unit,
    onResource: () -> Unit,
    onBoundary: () -> Unit,
    onRoles: (SpaceMember) -> Unit,
    onInvite: () -> Unit,
    onLeave: () -> Unit,
    modifier: Modifier = Modifier,
) {
    LazyColumn(
        modifier = modifier.fillMaxWidth(),
        contentPadding = androidx.compose.foundation.layout.PaddingValues(
            start = 16.dp,
            end = 16.dp,
            top = 8.dp,
            bottom = 40.dp,
        ),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            SpaceIdentityCard(space = space, onInvite = onInvite)
        }

        item {
            SpaceSectionCard(
                title = "Announcements",
                icon = { Icon(Icons.Rounded.Notifications, contentDescription = null) },
                actionLabel = if (canManage) "New" else null,
                onAction = onAnnounce,
            ) {
                if (space.announcements.isEmpty()) {
                    SpaceHint("No announcements yet. Important news stays pinned here instead of scrolling away.")
                } else {
                    space.announcements.sortedByDescending { it.createdAt }.take(6).forEachIndexed { index, item ->
                        if (index > 0) DividerLine()
                        AnnouncementRow(item)
                    }
                }
            }
        }

        item {
            SpaceSectionCard(
                title = "Events",
                icon = { Icon(Icons.Rounded.DateRange, contentDescription = null) },
                actionLabel = if (canManage) "Add" else null,
                onAction = onEvent,
            ) {
                if (space.events.isEmpty()) {
                    SpaceHint("Bring the Space together: add a launch, a call, or an open studio.")
                } else {
                    space.events.sortedBy { it.startsAt }.forEachIndexed { index, event ->
                        if (index > 0) DividerLine()
                        EventRow(event)
                    }
                }
            }
        }

        item {
            SpaceSectionCard(
                title = "Resources",
                icon = { Icon(Icons.Rounded.Star, contentDescription = null) },
                actionLabel = if (canManage) "Add" else null,
                onAction = onResource,
            ) {
                if (space.resources.isEmpty()) {
                    SpaceHint("Keep the canonical links, documents and references in one trusted place.")
                } else {
                    space.resources.forEachIndexed { index, resource ->
                        if (index > 0) DividerLine()
                        ResourceRow(resource)
                    }
                }
            }
        }

        item {
            SpaceSectionCard(
                title = "Boundaries",
                icon = { Icon(Icons.Rounded.Lock, contentDescription = null) },
                actionLabel = if (canManage) "Add" else null,
                onAction = onBoundary,
            ) {
                if (space.boundaries.isEmpty()) {
                    SpaceHint("Boundaries make the culture explicit: what stays inside, what may leave, how members are expected to behave.")
                } else {
                    space.boundaries.forEachIndexed { index, boundary ->
                        if (index > 0) DividerLine()
                        BoundaryRow(boundary, space)
                    }
                }
            }
        }

        item {
            SpaceSectionCard(
                title = "Channels",
                icon = { Icon(InTouchIcons.Chat, contentDescription = null) },
                actionLabel = if (canManage) "New" else null,
                onAction = onAddChannel,
            ) {
                space.channels.forEachIndexed { index, channel ->
                    if (index > 0) DividerLine()
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            channel.kind.icon(),
                            contentDescription = null,
                            modifier = Modifier.size(16.dp),
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(Modifier.width(10.dp))
                        Column(Modifier.weight(1f)) {
                            Text("#${channel.name}", style = MaterialTheme.typography.titleSmall)
                            if (channel.topic.isNotBlank()) {
                                Text(
                                    channel.topic,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                        Text(
                            channel.kind.label,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }

        item {
            SpaceSectionCard(
                title = "Members",
                icon = { Icon(Icons.Rounded.Person, contentDescription = null) },
                actionLabel = "Invite",
                onAction = onInvite,
            ) {
                space.members.sortedByDescending { it.role.roleRank() }.forEachIndexed { index, member ->
                    if (index > 0) DividerLine()
                    MemberRow(
                        member = member,
                        enabled = canAdminister && member.role != "owner",
                        onClick = { onRoles(member) },
                    )
                }
            }
        }

        item {
            OutlinedButton(
                onClick = onLeave,
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Leave space", color = MaterialTheme.colorScheme.error)
            }
        }

        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Icon(
                    Icons.Rounded.Lock,
                    contentDescription = null,
                    modifier = Modifier.size(12.dp),
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    text = "Every Space message is sealed to each member. The relay sees envelopes, never the room.",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun SpaceIdentityCard(space: SpaceView, onInvite: () -> Unit) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        shape = RoundedCornerShape(24.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Box(
            Modifier.background(
                Brush.linearGradient(
                    listOf(
                        hexColor(space.color).copy(alpha = 0.24f),
                        MaterialTheme.colorScheme.surfaceContainerLow,
                    ),
                ),
            ),
        ) {
            Column(Modifier.padding(18.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    SpaceAvatar(name = space.name, color = space.color, size = 56.dp)
                    Spacer(Modifier.width(14.dp))
                    Column(Modifier.weight(1f)) {
                        Text(space.name, style = MaterialTheme.typography.headlineSmall)
                        Text(
                            space.handle,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Pill(text = space.role.replaceFirstChar { it.uppercase() }, tone = Tone.Info)
                }
                if (space.description.isNotBlank()) {
                    Spacer(Modifier.height(12.dp))
                    Text(
                        text = space.description,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                }
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Pill(text = space.kind.label, tone = Tone.Success)
                    Pill(text = space.visibility.replaceFirstChar { it.uppercase() })
                    Pill(text = "Join · ${space.joinPolicy.replaceFirstChar { it.uppercase() }}")
                }
                Spacer(Modifier.height(14.dp))
                Button(
                    onClick = onInvite,
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(17.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("Invite with a short link")
                }
            }
        }
    }
}

@Composable
private fun SpaceSectionCard(
    title: String,
    icon: @Composable () -> Unit,
    actionLabel: String?,
    onAction: () -> Unit,
    content: @Composable () -> Unit,
) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        shape = RoundedCornerShape(22.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(MaterialTheme.colorScheme.primary.copy(alpha = 0.16f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Box(Modifier.size(16.dp)) { icon() }
                }
                Spacer(Modifier.width(10.dp))
                Text(title, style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
                if (actionLabel != null) {
                    TextButton(onClick = onAction) {
                        Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(4.dp))
                        Text(actionLabel, style = MaterialTheme.typography.labelMedium)
                    }
                }
            }
            Spacer(Modifier.height(6.dp))
            content()
        }
    }
}

@Composable
private fun SpaceHint(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(vertical = 6.dp),
    )
}

@Composable
private fun AnnouncementRow(item: Announcement) {
    Column(Modifier.padding(vertical = 9.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = item.title.ifBlank { "Announcement" },
                style = MaterialTheme.typography.titleSmall,
                modifier = Modifier.weight(1f),
            )
            if (item.pinned) {
                Pill(text = "Pinned", tone = Tone.Success)
            }
        }
        if (item.body.isNotBlank()) {
            Spacer(Modifier.height(3.dp))
            Text(
                text = item.body,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            text = "${item.authorName} · ${item.createdAt.relativeTimeLabel()}",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.8f),
        )
    }
}

@Composable
private fun EventRow(event: SpaceEvent) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 9.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Surface(
            color = MaterialTheme.colorScheme.primaryContainer,
            contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
            shape = RoundedCornerShape(14.dp),
        ) {
            Column(
                Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    text = event.startsAt.atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern("d")),
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.Bold,
                )
                Text(
                    text = event.startsAt.atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern("MMM")),
                    style = MaterialTheme.typography.labelSmall,
                )
            }
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(event.title, style = MaterialTheme.typography.titleSmall)
            Text(
                text = event.startsAt.atZone(ZoneId.systemDefault()).format(eventLabelFormat) +
                    if (event.location.isNotBlank()) " · ${event.location}" else "",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (event.description.isNotBlank()) {
                Spacer(Modifier.height(3.dp))
                Text(
                    event.description,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun ResourceRow(resource: SpaceResource) {
    Column(Modifier.padding(vertical = 9.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(resource.title, style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f))
            if (resource.kind.isNotBlank()) {
                Pill(text = resource.kind)
            }
        }
        Text(
            text = resource.reference,
            style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
            color = MaterialTheme.colorScheme.primary,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun BoundaryRow(boundary: Boundary, space: SpaceView) {
    val channel = space.channels.firstOrNull { it.id == boundary.appliesToChannel }
    Column(Modifier.padding(vertical = 9.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(
                Icons.Rounded.Lock,
                contentDescription = null,
                modifier = Modifier.size(14.dp),
                tint = MaterialTheme.colorScheme.primary,
            )
            Spacer(Modifier.width(6.dp))
            Text(boundary.name, style = MaterialTheme.typography.titleSmall)
        }
        if (boundary.description.isNotBlank()) {
            Spacer(Modifier.height(3.dp))
            Text(
                boundary.description,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        if (channel != null) {
            Spacer(Modifier.height(4.dp))
            Text(
                text = "Applies to #${channel.name}",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.8f),
            )
        }
    }
}

@Composable
private fun MemberRow(member: SpaceMember, enabled: Boolean, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .then(if (enabled) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Avatar(name = member.displayName, id = member.id, size = 38.dp)
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                member.displayName,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                member.handle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Pill(
            text = member.role.replaceFirstChar { it.uppercase() },
            tone = if (member.role == "owner") Tone.Success else Tone.Info,
        )
        if (enabled) {
            Spacer(Modifier.width(4.dp))
            Icon(
                InTouchIcons.ChevronRight,
                contentDescription = null,
                modifier = Modifier.size(14.dp),
                tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f),
            )
        }
    }
}

private fun String.roleRank(): Int = when (this) {
    "owner" -> 4
    "admin" -> 3
    "moderator" -> 2
    "member" -> 1
    else -> 0
}

private val ChannelKind.label: String
    get() = when (this) {
        ChannelKind.Text -> "Conversation"
        ChannelKind.Announcement -> "Announcements"
        ChannelKind.Stage -> "Stage"
    }

private fun ChannelKind.icon() = when (this) {
    ChannelKind.Text -> InTouchIcons.Chat
    ChannelKind.Announcement -> Icons.Rounded.Notifications
    ChannelKind.Stage -> Icons.Rounded.PlayArrow
}

// ---------------------------------------------------------------------------
// Dialogs
// ---------------------------------------------------------------------------

@Composable
private fun AddChannelDialog(
    space: SpaceView,
    onDismiss: () -> Unit,
    onSubmit: (name: String, topic: String, kind: String) -> Unit,
) {
    var name by rememberSaveable { mutableStateOf("") }
    var topic by rememberSaveable { mutableStateOf("") }
    var kind by rememberSaveable { mutableStateOf("text") }
    DialogShell(
        title = "New channel",
        onDismiss = onDismiss,
        confirmLabel = "Create channel",
        enabled = name.isNotBlank(),
        onConfirm = { onSubmit(name.trim(), topic.trim(), kind) },
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(selected = kind == "text", onClick = { kind = "text" }, label = { Text("Conversation") })
            FilterChip(selected = kind == "announcement", onClick = { kind = "announcement" }, label = { Text("Announce") })
            FilterChip(selected = kind == "stage", onClick = { kind = "stage" }, label = { Text("Stage") })
        }
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = name,
            onValueChange = { name = it.lowercase().replace(' ', '-') },
            label = { Text("Name") },
            placeholder = { Text("studio") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = topic,
            onValueChange = { topic = it },
            label = { Text("Topic (optional)") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun AnnounceDialog(
    space: SpaceView,
    channelId: String,
    onDismiss: () -> Unit,
    onSubmit: (title: String, body: String, channelId: String) -> Unit,
) {
    var title by rememberSaveable { mutableStateOf("") }
    var body by rememberSaveable { mutableStateOf("") }
    var channel by rememberSaveable(channelId) { mutableStateOf(channelId) }
    DialogShell(
        title = "Post an announcement",
        onDismiss = onDismiss,
        confirmLabel = "Post",
        enabled = title.isNotBlank() && body.isNotBlank(),
        onConfirm = { onSubmit(title.trim(), body.trim(), channel) },
    ) {
        OutlinedTextField(
            value = title,
            onValueChange = { title = it },
            label = { Text("Title") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = body,
            onValueChange = { body = it },
            label = { Text("What changed?") },
            minLines = 3,
            modifier = Modifier.fillMaxWidth(),
        )
        val channels = space.channels.filter { it.kind != ChannelKind.Stage }
        if (channels.isNotEmpty()) {
            Spacer(Modifier.height(10.dp))
            Text(
                "Channel",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                channels.take(4).forEach { item ->
                    FilterChip(
                        selected = channel == item.id,
                        onClick = { channel = item.id },
                        label = { Text(item.name) },
                    )
                }
            }
        }
    }
}

@Composable
private fun EventDialog(
    onDismiss: () -> Unit,
    onSubmit: (title: String, description: String, location: String, startsAt: String, endsAt: String) -> Unit,
) {
    val defaultStart = remember {
        LocalDateTime.now().plusDays(1).withMinute(0).withSecond(0).withNano(0).format(eventInputFormat)
    }
    var title by rememberSaveable { mutableStateOf("") }
    var description by rememberSaveable { mutableStateOf("") }
    var location by rememberSaveable { mutableStateOf("") }
    var startsAt by rememberSaveable { mutableStateOf(defaultStart) }
    var error by remember { mutableStateOf<String?>(null) }
    DialogShell(
        title = "Add an event",
        onDismiss = onDismiss,
        confirmLabel = "Add event",
        enabled = title.isNotBlank(),
        onConfirm = {
            val start = runCatching {
                LocalDateTime.parse(startsAt, eventInputFormat)
            }.getOrNull()
            if (start == null) {
                error = "Use the format 2026-03-14 18:00."
            } else {
                onSubmit(
                    title.trim(),
                    description.trim(),
                    location.trim(),
                    start.atZone(ZoneId.systemDefault()).toInstant().toString(),
                    "",
                )
            }
        },
    ) {
        OutlinedTextField(
            value = title,
            onValueChange = { title = it },
            label = { Text("Title") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = startsAt,
            onValueChange = { startsAt = it },
            label = { Text("Starts (yyyy-MM-dd HH:mm)") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = location,
            onValueChange = { location = it },
            label = { Text("Place or link (optional)") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = description,
            onValueChange = { description = it },
            label = { Text("Details (optional)") },
            minLines = 2,
            modifier = Modifier.fillMaxWidth(),
        )
        if (error != null) {
            Spacer(Modifier.height(8.dp))
            Text(error!!, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.error)
        }
    }
}

@Composable
private fun ResourceDialog(
    onDismiss: () -> Unit,
    onSubmit: (title: String, reference: String, kind: String) -> Unit,
) {
    var title by rememberSaveable { mutableStateOf("") }
    var reference by rememberSaveable { mutableStateOf("") }
    var kind by rememberSaveable { mutableStateOf("link") }
    DialogShell(
        title = "Add a resource",
        onDismiss = onDismiss,
        confirmLabel = "Add resource",
        enabled = title.isNotBlank() && reference.isNotBlank(),
        onConfirm = { onSubmit(title.trim(), reference.trim(), kind) },
    ) {
        OutlinedTextField(
            value = title,
            onValueChange = { title = it },
            label = { Text("Title") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = reference,
            onValueChange = { reference = it },
            label = { Text("Link, handle or note") },
            minLines = 2,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("link", "document", "note").forEach { option ->
                FilterChip(
                    selected = kind == option,
                    onClick = { kind = option },
                    label = { Text(option.replaceFirstChar { it.uppercase() }) },
                )
            }
        }
    }
}

@Composable
private fun BoundaryDialog(
    space: SpaceView,
    onDismiss: () -> Unit,
    onSubmit: (name: String, description: String, channelId: String) -> Unit,
) {
    var name by rememberSaveable { mutableStateOf("") }
    var description by rememberSaveable { mutableStateOf("") }
    var channel by rememberSaveable { mutableStateOf("") }
    DialogShell(
        title = "Add a boundary",
        onDismiss = onDismiss,
        confirmLabel = "Add boundary",
        enabled = name.isNotBlank(),
        onConfirm = { onSubmit(name.trim(), description.trim(), channel) },
    ) {
        OutlinedTextField(
            value = name,
            onValueChange = { name = it },
            label = { Text("Name") },
            placeholder = { Text("What is said here stays here") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = description,
            onValueChange = { description = it },
            label = { Text("What it means") },
            minLines = 2,
            modifier = Modifier.fillMaxWidth(),
        )
        if (space.channels.isNotEmpty()) {
            Spacer(Modifier.height(10.dp))
            Text(
                "Channel (optional)",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = channel.isEmpty(),
                    onClick = { channel = "" },
                    label = { Text("Whole space") },
                )
                space.channels.take(3).forEach { item ->
                    FilterChip(
                        selected = channel == item.id,
                        onClick = { channel = item.id },
                        label = { Text(item.name) },
                    )
                }
            }
        }
    }
}

@Composable
private fun RoleDialog(
    member: SpaceMember,
    canAdminister: Boolean,
    onDismiss: () -> Unit,
    onSelect: (String) -> Unit,
) {
    val roles = if (canAdminister) {
        listOf("admin", "moderator", "member", "guest")
    } else {
        listOf("moderator", "member", "guest")
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(member.displayName) },
        text = {
            Column {
                Text(
                    "Choose their role. Moderators can post announcements; admins can also manage spaces and members.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(Modifier.height(12.dp))
                val current = member.role
                roles.forEach { role ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .clickable { onSelect(role) }
                            .padding(vertical = 10.dp, horizontal = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = role.replaceFirstChar { it.uppercase() },
                            style = MaterialTheme.typography.titleSmall,
                            modifier = Modifier.weight(1f),
                        )
                        if (current == role) {
                            Icon(
                                Icons.Rounded.Check,
                                contentDescription = "Current role",
                                modifier = Modifier.size(18.dp),
                                tint = MaterialTheme.colorScheme.primary,
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Close") }
        },
    )
}

@Composable
private fun DialogShell(
    title: String,
    onDismiss: () -> Unit,
    confirmLabel: String,
    enabled: Boolean,
    onConfirm: () -> Unit,
    content: @Composable () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column {
                content()
            }
        },
        confirmButton = {
            Button(onClick = onConfirm, enabled = enabled) { Text(confirmLabel) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel") }
        },
    )
}

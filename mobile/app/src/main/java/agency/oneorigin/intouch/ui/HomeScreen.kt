package agency.oneorigin.intouch.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import agency.oneorigin.intouch.AppState
import agency.oneorigin.intouch.Contact
import agency.oneorigin.intouch.Message
import agency.oneorigin.intouch.handleHost
import agency.oneorigin.intouch.relativeTimeLabel
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors

@Composable
fun HomeScreen(
    state: AppState,
    onOpenConversation: (Contact) -> Unit,
    onInvite: () -> Unit,
    onAddContact: () -> Unit,
    onSync: () -> Unit,
    onProfile: () -> Unit,
    onRelay: () -> Unit,
    onCreateSpace: () -> Unit,
    onJoinSpace: () -> Unit,
    onOpenSpace: (String) -> Unit,
    anchors: CoachAnchors? = null,
) {
    var query by rememberSaveable { mutableStateOf("") }
    var searching by rememberSaveable { mutableStateOf(false) }

    val lastByPeer = remember(state.messages) {
        state.messages
            .groupBy { it.peerId }
            .mapValues { (_, messages) -> messages.maxByOrNull { it.createdAt } }
    }
    val contacts = remember(state.contacts, query) {
        val filtered = if (query.isBlank()) {
            state.contacts
        } else {
            state.contacts.filter {
                it.displayName.contains(query, ignoreCase = true) ||
                    it.handle.contains(query, ignoreCase = true)
            }
        }
        filtered.sortedWith(
            compareByDescending<Contact> { lastByPeer[it.id]?.createdAt }
                .thenBy { it.displayName.lowercase() },
        )
    }

    Box(
        Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background),
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = androidx.compose.foundation.layout.PaddingValues(bottom = 120.dp),
        ) {
            item {
                HomeHeader(
                    state = state,
                    anchors = anchors,
                    searching = searching,
                    query = query,
                    onQueryChange = { query = it },
                    onToggleSearch = {
                        searching = !searching
                        if (!searching) query = ""
                    },
                    onProfile = onProfile,
                    onSync = onSync,
                    onAddContact = onAddContact,
                )
            }

            item {
                SpacesSection(
                    spaces = state.spaces,
                    anchors = anchors,
                    onCreate = onCreateSpace,
                    onJoin = onJoinSpace,
                    onOpen = onOpenSpace,
                )
            }

            if (state.contacts.isEmpty()) {
                item {
                    Spacer(Modifier.height(8.dp))
                    InviteHero(
                        onInvite = onInvite,
                        onAddContact = onAddContact,
                        anchors = anchors,
                    )
                    Spacer(Modifier.height(16.dp))
                    EmptyState(
                        title = "No one here yet",
                        body = "InTouch has no directory to browse. Share a signed invitation with someone you trust, or add the link they sent you.",
                        action = {
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                GhostButton("Add a link", onClick = onAddContact)
                                androidx.compose.material3.Button(
                                    onClick = onInvite,
                                    shape = RoundedCornerShape(14.dp),
                                ) {
                                    Text("Create invite")
                                }
                            }
                        },
                    )
                }
            } else {
                item {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 24.dp, end = 16.dp, top = 8.dp, bottom = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Messages",
                            style = MaterialTheme.typography.titleMedium,
                        )
                        Spacer(Modifier.width(10.dp))
                        if (state.outboxCount > 0) {
                            Pill(
                                text = "${state.outboxCount} queued",
                                tone = agency.oneorigin.intouch.Tone.Info,
                            ) {
                                Icon(
                                    InTouchIcons.Schedule,
                                    contentDescription = null,
                                    modifier = Modifier.size(12.dp),
                                    tint = LocalInTouchColors.current.warning,
                                )
                            }
                        }
                    }
                }

                if (contacts.isEmpty()) {
                    item {
                        EmptyState(
                            title = "No matches",
                            body = "Nobody in your contacts matches “$query”.",
                        )
                    }
                }

                items(contacts, key = { it.id }) { contact ->
                    ContactRow(
                        contact = contact,
                        last = lastByPeer[contact.id],
                        onClick = { onOpenConversation(contact) },
                    )
                }

                item {
                    Spacer(Modifier.height(12.dp))
                    RelayCard(
                        relayUrl = state.relayUrl,
                        lastSynced = state.lastSynced,
                        syncing = state.syncing,
                        onRelay = onRelay,
                        onSync = onSync,
                    )
                }
            }
        }

        if (state.contacts.isNotEmpty()) {
            ExtendedAction(
                text = "New invite",
                onClick = onInvite,
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .navigationBarsPadding()
                    .padding(end = 20.dp, bottom = 20.dp)
                    .onGloballyPositioned { anchors?.invite = it.boundsInRoot() },
            )
        }
    }
}

@Composable
private fun HomeHeader(
    state: AppState,
    anchors: CoachAnchors?,
    searching: Boolean,
    query: String,
    onQueryChange: (String) -> Unit,
    onToggleSearch: () -> Unit,
    onProfile: () -> Unit,
    onSync: () -> Unit,
    onAddContact: () -> Unit,
) {
    val identity = state.identity ?: return
    val profile = state.profile
    Column(
        Modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .padding(horizontal = 16.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 10.dp, bottom = 8.dp)
                .onGloballyPositioned { anchors?.profile = it.boundsInRoot() },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.clip(CircleShape).clickable(onClick = onProfile)) {
                Avatar(
                    name = profile?.displayName ?: identity.displayName,
                    id = identity.id,
                    size = 44.dp,
                    ring = true,
                    profileAvatar = profile?.avatar,
                )
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = profile?.displayName?.takeIf { it.isNotBlank() } ?: identity.handle,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = profile?.status?.takeIf { it.isNotBlank() } ?: when {
                        state.syncing -> "Checking for messages…"
                        state.outboxCount > 0 -> "${state.outboxCount} message${if (state.outboxCount == 1) "" else "s"} waiting to send"
                        else -> identity.handle
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            IconButton(onClick = onToggleSearch) {
                Icon(
                    Icons.Rounded.Search,
                    contentDescription = if (searching) "Close search" else "Search contacts",
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            IconButton(onClick = onAddContact) {
                Icon(
                    Icons.Rounded.Add,
                    contentDescription = "Add contact",
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        AnimatedVisibility(visible = searching) {
            Surface(
                color = MaterialTheme.colorScheme.surfaceContainer,
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 12.dp),
            ) {
                androidx.compose.material3.TextField(
                    value = query,
                    onValueChange = onQueryChange,
                    placeholder = {
                        Text(
                            "Search by name or @handle",
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    },
                    singleLine = true,
                    colors = androidx.compose.material3.TextFieldDefaults.colors(
                        focusedContainerColor = MaterialTheme.colorScheme.surfaceContainer,
                        unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainer,
                        focusedIndicatorColor = androidx.compose.ui.graphics.Color.Transparent,
                        unfocusedIndicatorColor = androidx.compose.ui.graphics.Color.Transparent,
                    ),
                    leadingIcon = {
                        Icon(
                            Icons.Rounded.Search,
                            contentDescription = null,
                            modifier = Modifier.size(18.dp),
                        )
                    },
                    textStyle = MaterialTheme.typography.bodyMedium,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "InTouch",
                style = MaterialTheme.typography.displaySmall,
                fontSize = 30.sp,
            )
            Spacer(Modifier.weight(1f))
            IconButton(onClick = onSync, enabled = !state.syncing) {
                SyncingIcon(state.syncing)
            }
        }
    }
}

@Composable
private fun SyncingIcon(syncing: Boolean) {
    val reduceMotion = rememberReduceMotion()
    val transition = rememberInfiniteTransition(label = "sync")
    val angle by transition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(
            animation = tween(900, easing = androidx.compose.animation.core.LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "sync-angle",
    )
    Icon(
        imageVector = InTouchIcons.Sync,
        contentDescription = if (syncing) "Syncing" else "Sync now",
        modifier = Modifier
            .size(22.dp)
            .rotate(if (syncing && !reduceMotion) angle else 0f),
        tint = if (syncing) {
            MaterialTheme.colorScheme.primary
        } else {
            MaterialTheme.colorScheme.onSurfaceVariant
        },
    )
}

@Composable
private fun ContactRow(contact: Contact, last: Message?, onClick: () -> Unit) {
    val colors = LocalInTouchColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box {
            Avatar(name = contact.displayName, id = contact.id, size = 52.dp)
            if (last?.queued == true) {
                Box(
                    Modifier
                        .align(Alignment.BottomEnd)
                        .size(16.dp)
                        .clip(CircleShape)
                        .background(MaterialTheme.colorScheme.surfaceContainerHighest),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        InTouchIcons.Schedule,
                        contentDescription = "Queued",
                        modifier = Modifier.size(10.dp),
                        tint = colors.warning,
                    )
                }
            }
        }
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = contact.displayName,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                Spacer(Modifier.width(6.dp))
                VerifiedBadge(size = 14.dp)
            }
            Spacer(Modifier.height(2.dp))
            Text(
                text = when {
                    last == null -> "Say hello — messages are sealed for ${contact.handle}"
                    last.outgoing -> "You: ${last.body.replace('\n', ' ')}"
                    else -> last.body.replace('\n', ' ')
                },
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Spacer(Modifier.width(8.dp))
        Column(horizontalAlignment = Alignment.End) {
            Text(
                text = last?.createdAt?.relativeTimeLabel() ?: "",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(6.dp))
            Icon(
                imageVector = InTouchIcons.ChevronRight,
                contentDescription = null,
                modifier = Modifier.size(16.dp),
                tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f),
            )
        }
    }
}

@Composable
private fun InviteHero(
    onInvite: () -> Unit,
    onAddContact: () -> Unit,
    anchors: CoachAnchors?,
) {
    Surface(
        shape = RoundedCornerShape(26.dp),
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp)
            .onGloballyPositioned { anchors?.invite = it.boundsInRoot() },
    ) {
        Box(
            Modifier.background(
                Brush.linearGradient(
                    listOf(
                        MaterialTheme.colorScheme.primary.copy(alpha = 0.20f),
                        MaterialTheme.colorScheme.surfaceContainerLow,
                        LocalInTouchColors.current.warning.copy(alpha = 0.10f),
                    ),
                ),
            ),
        ) {
            Column(Modifier.padding(22.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Surface(
                        color = MaterialTheme.colorScheme.primary.copy(alpha = 0.20f),
                        shape = CircleShape,
                    ) {
                        Icon(
                            imageVector = InTouchIcons.GroupAdd,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier
                                .padding(10.dp)
                                .size(22.dp),
                        )
                    }
                    Spacer(Modifier.width(12.dp))
                    Text(
                        text = "Start a conversation",
                        style = MaterialTheme.typography.titleLarge,
                    )
                }
                Spacer(Modifier.height(12.dp))
                Text(
                    text = "Send a signed invitation link. They add you, you add them — no accounts, no discovery, no metadata trail.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(Modifier.height(18.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    androidx.compose.material3.Button(
                        onClick = onInvite,
                        shape = RoundedCornerShape(16.dp),
                        modifier = Modifier.height(46.dp),
                    ) {
                        Text("Invite someone", fontWeight = FontWeight.SemiBold)
                    }
                    androidx.compose.material3.OutlinedButton(
                        onClick = onAddContact,
                        shape = RoundedCornerShape(16.dp),
                        modifier = Modifier.height(46.dp),
                    ) {
                        Text("I have a link")
                    }
                }
            }
        }
    }
}

@Composable
private fun RelayCard(
    relayUrl: String,
    lastSynced: java.time.Instant?,
    syncing: Boolean,
    onRelay: () -> Unit,
    onSync: () -> Unit,
) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        shape = RoundedCornerShape(22.dp),
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 8.dp),
    ) {
        Column(Modifier.padding(18.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(
                        text = "Relay",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = handleHost(relayUrl),
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Pill(
                    text = if (syncing) "Syncing" else "Ready",
                    tone = if (syncing) {
                        agency.oneorigin.intouch.Tone.Info
                    } else {
                        agency.oneorigin.intouch.Tone.Success
                    },
                ) {
                    if (!syncing) BreathingDot()
                }
            }
            Spacer(Modifier.height(12.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = when {
                        syncing -> "Exchanging envelopes…"
                        lastSynced == null -> "Not synced yet"
                        else -> "Last sync ${lastSynced.relativeTimeLabel()}"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.weight(1f),
                )
                GhostButton("Sync", onClick = onSync)
                GhostButton("Change", onClick = onRelay)
            }
        }
    }
}

@Composable
private fun SpacesSection(
    spaces: List<agency.oneorigin.intouch.SpaceSummary>,
    anchors: CoachAnchors?,
    onCreate: () -> Unit,
    onJoin: () -> Unit,
    onOpen: (String) -> Unit,
) {
    Column(
        Modifier
            .fillMaxWidth()
            .padding(top = 6.dp, bottom = 4.dp)
            .onGloballyPositioned { anchors?.spaces = it.boundsInRoot() },
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 24.dp, end = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Spaces",
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.weight(1f),
            )
            androidx.compose.material3.TextButton(onClick = onCreate) {
                Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(4.dp))
                Text("Create", style = MaterialTheme.typography.labelMedium)
            }
            androidx.compose.material3.TextButton(onClick = onJoin) {
                Text("Join", style = MaterialTheme.typography.labelMedium)
            }
        }

        if (spaces.isEmpty()) {
            Surface(
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                shape = RoundedCornerShape(22.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
            ) {
                Box(
                    Modifier.background(
                        Brush.linearGradient(
                            listOf(
                                MaterialTheme.colorScheme.primary.copy(alpha = 0.14f),
                                MaterialTheme.colorScheme.surfaceContainerLow,
                            ),
                        ),
                    ),
                ) {
                    Row(
                        Modifier.padding(16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Surface(
                            color = MaterialTheme.colorScheme.primary.copy(alpha = 0.18f),
                            shape = CircleShape,
                        ) {
                            Icon(
                                InTouchIcons.Shield,
                                contentDescription = null,
                                modifier = Modifier
                                    .padding(10.dp)
                                    .size(20.dp),
                                tint = MaterialTheme.colorScheme.primary,
                            )
                        }
                        Spacer(Modifier.width(12.dp))
                        Column(Modifier.weight(1f)) {
                            Text("A room of your own", style = MaterialTheme.typography.titleSmall)
                            Text(
                                "Communities, agencies and platforms with roles, channels and real-time conversation.",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }
        } else {
            androidx.compose.foundation.lazy.LazyRow(
                contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(spaces, key = { it.id }) { space ->
                    Surface(
                        color = MaterialTheme.colorScheme.surfaceContainerLow,
                        shape = RoundedCornerShape(22.dp),
                        modifier = Modifier
                            .width(198.dp)
                            .clip(RoundedCornerShape(22.dp))
                            .clickable { onOpen(space.id) },
                    ) {
                        Box(
                            Modifier.background(
                                Brush.linearGradient(
                                    listOf(
                                        hexColor(space.color).copy(alpha = 0.22f),
                                        MaterialTheme.colorScheme.surfaceContainerLow,
                                    ),
                                ),
                            ),
                        ) {
                            Column(Modifier.padding(14.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    SpaceAvatar(name = space.name, color = space.color, size = 38.dp)
                                    Spacer(Modifier.weight(1f))
                                    Pill(
                                        text = space.role.replaceFirstChar { it.uppercase() },
                                        tone = if (space.role == "owner") {
                                            agency.oneorigin.intouch.Tone.Success
                                        } else {
                                            agency.oneorigin.intouch.Tone.Info
                                        },
                                    )
                                }
                                Spacer(Modifier.height(10.dp))
                                Text(
                                    text = space.name,
                                    style = MaterialTheme.typography.titleSmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = space.kind.label,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                Spacer(Modifier.height(8.dp))
                                Text(
                                    text = "${space.memberCount} member${if (space.memberCount == 1) "" else "s"} · " +
                                        "${space.channelCount} channel${if (space.channelCount == 1) "" else "s"}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ExtendedAction(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    androidx.compose.material3.ExtendedFloatingActionButton(
        onClick = onClick,
        shape = RoundedCornerShape(20.dp),
        containerColor = MaterialTheme.colorScheme.primary,
        contentColor = MaterialTheme.colorScheme.onPrimary,
        modifier = modifier.animateContentSize(),
    ) {
        Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(20.dp))
        Spacer(Modifier.width(10.dp))
        Text(text, style = MaterialTheme.typography.labelLarge)
    }
}

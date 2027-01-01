package agency.oneorigin.intouch.ui

import android.graphics.BitmapFactory
import android.provider.Settings
import android.widget.Toast
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import agency.oneorigin.intouch.Avatar
import agency.oneorigin.intouch.AvatarMode
import agency.oneorigin.intouch.Banner
import agency.oneorigin.intouch.Cover
import agency.oneorigin.intouch.Tone
import agency.oneorigin.intouch.initialsOf
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors
import kotlinx.coroutines.delay

/**
 * Honour the system "remove animations" accessibility setting. Motion is a
 * garnish here — information is always conveyed by text and iconography too.
 */
@Composable
fun rememberReduceMotion(): Boolean {
    val context = LocalContext.current
    return remember(context) {
        runCatching {
            Settings.Global.getFloat(
                context.contentResolver,
                Settings.Global.ANIMATOR_DURATION_SCALE,
                1f,
            ) == 0f
        }.getOrDefault(false)
    }
}

/**
 * Avatar with an optional structured profile.
 *
 * Without a profile it falls back to a deterministic gradient derived from the
 * identity id, so the same person always looks the same without uploading a
 * photo. With a profile it can render a photo (with non-destructive zoom/pan),
 * a flat initials chip, a solid colour, a chosen accent and a presence dot.
 */
@Composable
fun Avatar(
    name: String,
    id: String,
    size: Dp = 48.dp,
    ring: Boolean = false,
    modifier: Modifier = Modifier,
    profileAvatar: Avatar? = null,
) {
    val palette = LocalInTouchColors.current.avatarPalette
    val seed = (id.hashCode() and Int.MAX_VALUE)
    val startIndex = seed % palette.size
    val start = palette[startIndex]
    val end = palette[(startIndex + 1 + (seed / 7) % (palette.size - 1)) % palette.size]
    val initials = initialsOf(name)
    val fontSize = with(LocalDensity.current) { (size.value * 0.34f).sp }
    val accent = profileAvatar?.color?.let(::hexColor)
    val mode = profileAvatar?.mode ?: AvatarMode.Gradient
    val photo = profileAvatar?.photo?.takeIf { mode == AvatarMode.Photo }
    val bitmap = remember(photo) {
        photo?.let { runCatching { BitmapFactory.decodeFile(it) }.getOrNull() }
    }
    val presence = profileAvatar?.presence
    val presenceLabel = when (presence) {
        "away" -> "away"
        "focus" -> "focusing"
        "offline" -> "offline"
        else -> "active"
    }

    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .then(
                if (bitmap != null) {
                    Modifier
                } else {
                    Modifier.background(
                        when (mode) {
                            AvatarMode.Solid, AvatarMode.Initials ->
                                Brush.linearGradient(listOf(accent ?: start, accent ?: start))
                            else -> Brush.linearGradient(listOf(start, end))
                        },
                    )
                },
            )
            .then(
                if (ring) {
                    Modifier.border(1.5.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.45f), CircleShape)
                } else {
                    Modifier
                },
            )
            .semantics(mergeDescendants = true) {
                contentDescription = "$name avatar"
                if (!presence.isNullOrBlank()) stateDescription = presenceLabel
            },
        contentAlignment = Alignment.Center,
    ) {
        if (bitmap != null) {
            val scale = profileAvatar?.scale?.coerceIn(1f, 4f) ?: 1f
            val shift = with(LocalDensity.current) { size.toPx() }
            Image(
                bitmap = bitmap.asImageBitmap(),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        scaleX = scale
                        scaleY = scale
                        translationX = (profileAvatar?.offsetX ?: 0f) * shift * 0.5f
                        translationY = (profileAvatar?.offsetY ?: 0f) * shift * 0.5f
                    },
            )
        } else if (mode != AvatarMode.Solid) {
            Text(
                text = initials,
                color = if (mode == AvatarMode.Initials || mode == AvatarMode.Solid) {
                    Color(0xFF04211D)
                } else {
                    Color.White
                },
                fontSize = fontSize,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = 0.5.sp,
            )
        }
        if (!presence.isNullOrBlank() && presence != "offline" && size >= 34.dp) {
            val colors = LocalInTouchColors.current
            Box(
                Modifier
                    .align(Alignment.BottomEnd)
                    .size(size * 0.24f)
                    .clip(CircleShape)
                    .background(MaterialTheme.colorScheme.surface)
                    .padding(size * 0.035f)
                    .clip(CircleShape)
                    .background(
                        when (presence) {
                            "away" -> colors.presenceAway
                            "focus" -> colors.presenceFocus
                            else -> colors.presenceActive
                        },
                    ),
            )
        }
    }
}

/**
 * Cover/banner picture with the same non-destructive photo focus model as
 * [Avatar]. The fallback gradient is deterministic from the identity id, so a
 * profile always has a composed header even before a photo is chosen.
 */
@Composable
fun CoverBanner(
    name: String,
    id: String,
    cover: Cover? = null,
    height: Dp = 120.dp,
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 24.dp,
) {
    val palette = LocalInTouchColors.current.avatarPalette
    val seed = (id.hashCode() and Int.MAX_VALUE)
    val startIndex = seed % palette.size
    val start = palette[startIndex]
    val end = palette[(startIndex + 1 + (seed / 7) % (palette.size - 1)) % palette.size]
    val accent = cover?.color?.let(::hexColor)
    val mode = cover?.mode ?: AvatarMode.Gradient
    val photo = cover?.photo?.takeIf { mode == AvatarMode.Photo }
    val bitmap = remember(photo) {
        photo?.let { runCatching { BitmapFactory.decodeFile(it) }.getOrNull() }
    }
    val shape = RoundedCornerShape(cornerRadius)
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(height)
            .clip(shape)
            .then(
                if (bitmap != null) {
                    Modifier
                } else {
                    Modifier.background(
                        when (mode) {
                            AvatarMode.Solid, AvatarMode.Initials ->
                                Brush.linearGradient(listOf(accent ?: start, accent ?: start))
                            else -> Brush.linearGradient(
                                listOf(
                                    accent ?: start,
                                    end.copy(alpha = 0.88f),
                                    MaterialTheme.colorScheme.surfaceContainerLow,
                                ),
                            )
                        },
                    )
                },
            )
            .semantics(mergeDescendants = true) {
                contentDescription = "$name cover picture"
            },
    ) {
        if (bitmap != null) {
            val scale = cover?.scale?.coerceIn(1f, 4f) ?: 1f
            val shift = with(LocalDensity.current) { height.toPx() }
            Image(
                bitmap = bitmap.asImageBitmap(),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        scaleX = scale
                        scaleY = scale
                        translationX = (cover?.offsetX ?: 0f) * shift * 0.5f
                        translationY = (cover?.offsetY ?: 0f) * shift * 0.5f
                    },
            )
        }
        if (mode == AvatarMode.Initials) {
            Text(
                text = initialsOf(name),
                color = Color.White.copy(alpha = 0.28f),
                fontWeight = FontWeight.Bold,
                fontSize = with(LocalDensity.current) { (height.value * 0.34f).sp },
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(14.dp),
            )
        }
    }
}

/**
 * One responsive, accessible treatment for every visible link in the product.
 * It normalises bare domains, opens the link with the system handler, and if no
 * app can handle it copies the link instead so the tap never dead-ends.
 */
@Composable
fun ResponsiveLink(
    label: String,
    url: String,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val uriHandler = LocalUriHandler.current
    val trimmed = url.trim()
    val displayLabel = label.trim().ifBlank { trimmed }
    val open: () -> Unit = {
        val target = if (
            trimmed.contains("://") ||
            trimmed.startsWith("mailto:") ||
            trimmed.startsWith("tel:")
        ) {
            trimmed
        } else {
            "https://$trimmed"
        }
        val opened = runCatching { uriHandler.openUri(target) }.isSuccess
        if (!opened) {
            clipboard.setText(AnnotatedString(target))
            Toast.makeText(context, "Link copied — no app could open it", Toast.LENGTH_SHORT).show()
        }
    }
    Column(
        modifier = modifier
            .fillMaxWidth()
            .semantics(mergeDescendants = true) {
                role = Role.Button
                contentDescription = "Open link $displayLabel, $trimmed"
            }
            .clickable(onClick = open)
            .padding(vertical = 8.dp),
    ) {
        if (label.isNotBlank()) {
            Text(
                text = label.trim(),
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
            )
        }
        Text(
            text = trimmed,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.primary,
            maxLines = 2,
            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
        )
    }
}

/** Parse `#RRGGBB` into a Compose colour, falling back to turquoise. */
fun hexColor(value: String): Color = runCatching {
    Color(android.graphics.Color.parseColor(value))
}.getOrDefault(Color(0xFF2DD4BF))

/** A rounded-square badge for a Space, using its own colour. */
@Composable
fun SpaceAvatar(
    name: String,
    color: String,
    size: Dp = 44.dp,
    modifier: Modifier = Modifier,
) {
    val accent = hexColor(color)
    val initials = initialsOf(name)
    val fontSize = with(LocalDensity.current) { (size.value * 0.30f).sp }
    Box(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(size * 0.30f))
            .background(
                Brush.linearGradient(
                    listOf(accent, LerpToSurface(accent)),
                ),
            )
            .semantics { contentDescription = "$name space" },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = initials,
            color = Color(0xFF12180A),
            fontSize = fontSize,
            fontWeight = FontWeight.Bold,
        )
    }
}

private fun LerpToSurface(color: Color): Color = Color(
    red = color.red * 0.55f,
    green = color.green * 0.55f,
    blue = color.blue * 0.55f,
    alpha = 1f,
)

@Composable
fun VerifiedBadge(modifier: Modifier = Modifier, size: Dp = 16.dp) {
    val colors = LocalInTouchColors.current
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(colors.success.copy(alpha = 0.18f)),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = Icons.Rounded.Check,
            contentDescription = "Verified contact",
            tint = colors.success,
            modifier = Modifier.size(size * 0.68f),
        )
    }
}

@Composable
fun BrandMark(size: Dp = 56.dp, modifier: Modifier = Modifier) {
    val colors = LocalInTouchColors.current
    val primary = MaterialTheme.colorScheme.primary
    val secondary = MaterialTheme.colorScheme.secondary
    Canvas(
        modifier = modifier
            .size(size)
            .semantics { contentDescription = "InTouch" },
    ) {
        val unit = this.size.minDimension
        val stroke = unit * 0.11f
        drawCircle(
            brush = Brush.linearGradient(
                colors = listOf(
                    primary,
                    colors.avatarPalette[1],
                ),
                start = Offset(0f, 0f),
                end = Offset(unit, unit),
            ),
            radius = unit * 0.30f,
            center = Offset(unit * 0.36f, unit * 0.5f),
        )
        drawCircle(
            color = secondary,
            radius = unit * 0.30f,
            center = Offset(unit * 0.64f, unit * 0.5f),
            style = Stroke(width = stroke * 1.05f),
        )
    }
}

@Composable
fun SectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text.uppercase(),
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = modifier.padding(horizontal = 4.dp),
    )
}

@Composable
fun InfoRow(label: String, value: String, monospace: Boolean = false) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 10.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.widthIn(min = 96.dp, max = 120.dp),
        )
        Spacer(Modifier.width(16.dp))
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium,
            fontFamily = if (monospace) FontFamily.Monospace else FontFamily.SansSerif,
            color = MaterialTheme.colorScheme.onSurface,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
fun Pill(
    text: String,
    tone: Tone = Tone.Info,
    icon: (@Composable () -> Unit)? = null,
) {
    val colors = LocalInTouchColors.current
    val scheme = MaterialTheme.colorScheme
    val (container, content) = when (tone) {
        Tone.Success -> colors.successContainer to colors.onSuccessContainer
        Tone.Error -> scheme.errorContainer to scheme.onErrorContainer
        Tone.Info -> scheme.surfaceContainerHigh to scheme.onSurfaceVariant
    }
    Surface(
        color = container,
        contentColor = content,
        shape = CircleShape,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            icon?.invoke()
            Text(text = text, style = MaterialTheme.typography.labelMedium)
        }
    }
}

@Composable
fun QueuedPill() {
    val colors = LocalInTouchColors.current
    Pill(text = "Queued", tone = Tone.Info) {
        Icon(
            imageVector = InTouchIcons.Schedule,
            contentDescription = null,
            tint = colors.warning,
            modifier = Modifier.size(13.dp),
        )
    }
}

@Composable
fun BannerHost(
    banner: Banner?,
    onDismiss: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalInTouchColors.current
    val scheme = MaterialTheme.colorScheme
    AnimatedVisibility(
        visible = banner != null,
        enter = slideInVertically(initialOffsetY = { -it }) + fadeIn(),
        exit = slideOutVertically(targetOffsetY = { -it }) + fadeOut(),
        modifier = modifier,
    ) {
        val current = banner ?: return@AnimatedVisibility
        LaunchedEffect(current.id) {
            delay(4200)
            onDismiss(current.id)
        }
        val (container, content, icon) = when (current.tone) {
            Tone.Success -> Triple(colors.successContainer, colors.onSuccessContainer, Icons.Rounded.Check)
            Tone.Error -> Triple(scheme.errorContainer, scheme.onErrorContainer, InTouchIcons.PriorityHigh)
            Tone.Info -> Triple(scheme.surfaceContainerHigh, scheme.onSurface, Icons.Rounded.Lock)
        }
        Surface(
            color = container,
            contentColor = content,
            shape = RoundedCornerShape(18.dp),
            shadowElevation = 8.dp,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 8.dp)
                .semantics { liveRegion = LiveRegionMode.Polite },
        ) {
            Row(
                modifier = Modifier.padding(start = 14.dp, end = 8.dp, top = 12.dp, bottom = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(10.dp))
                Text(
                    text = current.message,
                    style = MaterialTheme.typography.bodyMedium,
                    modifier = Modifier.weight(1f),
                )
                IconButton(
                    onClick = { onDismiss(current.id) },
                    modifier = Modifier.size(32.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = "Dismiss",
                        modifier = Modifier.size(17.dp),
                        tint = content.copy(alpha = 0.7f),
                    )
                }
            }
        }
    }
}

@Composable
fun EmptyThreadArt(modifier: Modifier = Modifier) {
    val colors = LocalInTouchColors.current
    val scheme = MaterialTheme.colorScheme
    Canvas(modifier = modifier.size(140.dp)) {
        val unit = size.minDimension
        val center = Offset(unit / 2, unit / 2)
        drawCircle(
            color = scheme.primary.copy(alpha = 0.10f),
            radius = unit * 0.48f,
            center = center,
        )
        drawCircle(
            color = scheme.primary.copy(alpha = 0.16f),
            radius = unit * 0.34f,
            center = center,
        )
        drawArc(
            color = scheme.primary.copy(alpha = 0.55f),
            startAngle = -30f,
            sweepAngle = 220f,
            useCenter = false,
            topLeft = Offset(unit * 0.18f, unit * 0.18f),
            size = Size(unit * 0.64f, unit * 0.64f),
            style = Stroke(width = unit * 0.02f, cap = StrokeCap.Round),
        )
        drawArc(
            color = colors.warning.copy(alpha = 0.75f),
            startAngle = 150f,
            sweepAngle = 90f,
            useCenter = false,
            topLeft = Offset(unit * 0.30f, unit * 0.30f),
            size = Size(unit * 0.40f, unit * 0.40f),
            style = Stroke(width = unit * 0.02f, cap = StrokeCap.Round),
        )
        drawCircle(color = colors.warning, radius = unit * 0.035f, center = Offset(unit * 0.74f, unit * 0.38f))
    }
}

@Composable
fun EmptyState(
    title: String,
    body: String,
    action: (@Composable () -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 32.dp, vertical = 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        EmptyThreadArt()
        Spacer(Modifier.height(20.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.headlineSmall,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = body,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        if (action != null) {
            Spacer(Modifier.height(20.dp))
            action()
        }
    }
}

@Composable
fun BreathingDot() {
    val reduceMotion = rememberReduceMotion()
    val transition = rememberInfiniteTransition(label = "pulse")
    val animatedAlpha by transition.animateFloat(
        initialValue = 0.35f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(1100),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "pulse-alpha",
    )
    val alpha = if (reduceMotion) 0.85f else animatedAlpha
    Box(
        Modifier
            .size(8.dp)
            .clip(CircleShape)
            .background(LocalInTouchColors.current.success.copy(alpha = alpha)),
    )
}

@Composable
fun PrimaryAction(
    text: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    loading: Boolean = false,
    onClick: () -> Unit,
) {
    androidx.compose.material3.Button(
        onClick = onClick,
        enabled = enabled && !loading,
        shape = RoundedCornerShape(18.dp),
        modifier = modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 54.dp),
        contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 24.dp),
    ) {
        AnimatedVisibility(visible = loading) {
            Row {
                androidx.compose.material3.CircularProgressIndicator(
                    modifier = Modifier.size(18.dp),
                    strokeWidth = 2.dp,
                    color = MaterialTheme.colorScheme.onPrimary,
                )
                Spacer(Modifier.width(12.dp))
            }
        }
        Text(
            text = if (loading) "Working…" else text,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

@Composable
fun GhostButton(
    text: String,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    androidx.compose.material3.TextButton(
        onClick = onClick,
        shape = RoundedCornerShape(14.dp),
        modifier = modifier.defaultMinSize(minHeight = 44.dp),
    ) {
        Text(text, style = MaterialTheme.typography.labelLarge)
    }
}

@Composable
fun DividerLine(modifier: Modifier = Modifier) {
    Box(
        modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(LocalInTouchColors.current.hairline),
    )
}

/**
 * True when a message is just a small handful of emoji, so it can be rendered
 * as a larger, more expressive glyph instead of body-sized text.
 */
fun isJumboEmoji(text: String): Boolean {
    val trimmed = text.trim()
    if (trimmed.isEmpty() || trimmed.length > 32) return false
    val points = trimmed.codePoints().toArray()
    val meaningful = points.filter { it != 0xFE0F && it != 0x200D }
    if (meaningful.isEmpty() || meaningful.size > 6) return false
    return meaningful.all { codePoint ->
        codePoint in 0x1F000..0x1FAFF ||
            codePoint in 0x2600..0x27BF ||
            codePoint in 0x1F1E6..0x1F1FF
    }
}

@Composable
fun LockNote(text: String, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(
            imageVector = Icons.Rounded.Lock,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(12.dp),
        )
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

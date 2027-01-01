package agency.oneorigin.intouch.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors

/**
 * Live positions of the Home landmarks the first-run tour points at. Home
 * writes them during layout; the overlay reads them so it stays correct on
 * every screen size and after rotation.
 */
class CoachAnchors {
    var profile by mutableStateOf<Rect?>(null)
    var spaces by mutableStateOf<Rect?>(null)
    var invite by mutableStateOf<Rect?>(null)
}

data class CoachStep(
    val target: () -> Rect?,
    val title: String,
    val body: String,
)

/**
 * A three-beat tour that dims the app around one live landmark at a time.
 * Concise on purpose: the product should explain itself in under ten seconds.
 */
@Composable
fun CoachMarks(
    steps: List<CoachStep>,
    onDone: () -> Unit,
) {
    if (steps.isEmpty()) return
    var index by rememberSaveable { mutableIntStateOf(0) }
    val step = steps[index.coerceIn(0, steps.lastIndex)]
    val target = step.target()
    val turquoise = LocalInTouchColors.current.turquoise
    val onTurquoise = LocalInTouchColors.current.onTurquoise
    val scrim = MaterialTheme.colorScheme.background.copy(alpha = 0.82f)
    val density = LocalDensity.current

    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .pointerInput(Unit) { detectTapGestures { } },
    ) {
        val screenHeight = with(density) { maxHeight.toPx() }
        val placeTop = target != null && target.center.y > screenHeight * 0.54f
        val holeRadius = with(density) { 22.dp.toPx() }
        val pad = with(density) { 8.dp.toPx() }
        val hole = target?.let {
            Rect(it.left - pad, it.top - pad, it.right + pad, it.bottom + pad)
        }

        Canvas(Modifier.fillMaxSize()) {
            val overlay = Path().apply {
                fillType = PathFillType.EvenOdd
                addRect(Rect(0f, 0f, size.width, size.height))
                hole?.let {
                    addRoundRect(
                        RoundRect(
                            rect = Rect(
                                it.left.coerceAtLeast(0f),
                                it.top.coerceAtLeast(0f),
                                it.right.coerceAtMost(size.width),
                                it.bottom.coerceAtMost(size.height),
                            ),
                            cornerRadius = CornerRadius(holeRadius),
                        ),
                    )
                }
            }
            drawPath(overlay, scrim)
            hole?.let {
                drawRoundRect(
                    color = turquoise,
                    topLeft = Offset(it.left, it.top),
                    size = androidx.compose.ui.geometry.Size(it.width, it.height),
                    cornerRadius = CornerRadius(holeRadius),
                    style = Stroke(width = 2.dp.toPx()),
                )
            }
        }

        AnimatedContent(
            targetState = index,
            transitionSpec = { fadeIn() togetherWith fadeOut() },
            label = "coach-step",
            modifier = Modifier
                .align(if (placeTop) Alignment.TopCenter else Alignment.BottomCenter)
                .then(if (placeTop) Modifier.statusBarsPadding() else Modifier.navigationBarsPadding())
                .padding(horizontal = 20.dp, vertical = 18.dp),
        ) { current ->
            val shown = steps[current.coerceIn(0, steps.lastIndex)]
            Surface(
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                shape = RoundedCornerShape(26.dp),
                tonalElevation = 6.dp,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(Modifier.padding(22.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            Modifier
                                .background(turquoise, CircleShape)
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                        ) {
                            Text(
                                text = "${current + 1} / ${steps.size}",
                                style = MaterialTheme.typography.labelSmall,
                                color = onTurquoise,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                        Spacer(Modifier.width(10.dp))
                        TextButton(
                            onClick = onDone,
                            shape = CircleShape,
                            modifier = Modifier.padding(0.dp),
                        ) {
                            Text(
                                "Skip",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    Spacer(Modifier.height(12.dp))
                    Text(shown.title, style = MaterialTheme.typography.headlineSmall)
                    Spacer(Modifier.height(6.dp))
                    Text(
                        shown.body,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(18.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Button(
                            onClick = {
                                if (current == steps.lastIndex) {
                                    onDone()
                                } else {
                                    index = current + 1
                                }
                            },
                            shape = RoundedCornerShape(16.dp),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text(if (current == steps.lastIndex) "Start" else "Next")
                        }
                    }
                }
            }
        }
    }
}

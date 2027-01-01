package agency.oneorigin.intouch.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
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
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors
import kotlinx.coroutines.launch

private enum class WelcomeArt { Seal, Link, Space }

private data class WelcomeSlide(
    val art: WelcomeArt,
    val title: String,
    val body: String,
)

private val slides = listOf(
    WelcomeSlide(
        art = WelcomeArt.Seal,
        title = "Yours alone.",
        body = "Your keys stay on this device. No account, no phone number.",
    ),
    WelcomeSlide(
        art = WelcomeArt.Link,
        title = "One link. Anyone.",
        body = "Invite with a short link or QR. Everything is sealed end to end.",
    ),
    WelcomeSlide(
        art = WelcomeArt.Space,
        title = "Move as one.",
        body = "Direct messages and Spaces in one calm, private place.",
    ),
)

/**
 * The first thing a new person sees: three sentences, one screen each, no
 * signup. Tapping through takes seconds and lands directly in identity
 * creation.
 */
@Composable
fun WelcomeSlides(onDone: () -> Unit) {
    val pager = rememberPagerState(pageCount = { slides.size })
    val scope = rememberCoroutineScope()
    val turquoise = LocalInTouchColors.current.turquoise
    val last = pager.currentPage == slides.lastIndex

    Box(
        Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    0f to MaterialTheme.colorScheme.background,
                    0.62f to MaterialTheme.colorScheme.background,
                    1f to MaterialTheme.colorScheme.surfaceContainerLow,
                ),
            ),
    ) {
        Column(
            Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 24.dp),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BrandMark(size = 30.dp)
                Spacer(Modifier.width(10.dp))
                Text(
                    text = "InTouch",
                    style = MaterialTheme.typography.titleMedium,
                    letterSpacing = (-0.4).sp,
                )
                Spacer(Modifier.weight(1f))
                TextButton(onClick = onDone, shape = CircleShape) {
                    Text(
                        "Skip",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            HorizontalPager(
                state = pager,
                modifier = Modifier.weight(1f),
                verticalAlignment = Alignment.CenterVertically,
            ) { page ->
                val slide = slides[page]
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    WelcomeArtwork(slide.art, turquoise)
                    Spacer(Modifier.height(34.dp))
                    Text(
                        text = slide.title,
                        style = MaterialTheme.typography.displaySmall,
                        textAlign = TextAlign.Center,
                        letterSpacing = (-0.8).sp,
                    )
                    Spacer(Modifier.height(12.dp))
                    Text(
                        text = slide.body,
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth(0.82f),
                    )
                }
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 18.dp),
                horizontalArrangement = Arrangement.Center,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                slides.indices.forEach { index ->
                    val selected = index == pager.currentPage
                    Box(
                        Modifier
                            .padding(horizontal = 3.dp)
                            .size(width = if (selected) 22.dp else 6.dp, height = 6.dp)
                            .background(
                                color = if (selected) turquoise else LocalInTouchColors.current.hairline,
                                shape = CircleShape,
                            ),
                    )
                }
            }

            PrimaryAction(
                text = if (last) "Begin" else "Continue",
                onClick = {
                    if (last) {
                        onDone()
                    } else {
                        scope.launch { pager.animateScrollToPage(pager.currentPage + 1) }
                    }
                },
            )
            Spacer(Modifier.height(14.dp))
            Text(
                text = "Private by default · no account needed",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(18.dp))
        }
    }
}

@Composable
private fun WelcomeArtwork(kind: WelcomeArt, turquoise: Color) {
    val hairline = LocalInTouchColors.current.hairline
    Canvas(Modifier.size(176.dp)) {
        val w = size.width
        val h = size.height
        val glow = Brush.radialGradient(
            colors = listOf(turquoise.copy(alpha = 0.22f), Color.Transparent),
            center = Offset(w / 2f, h / 2f),
            radius = w * 0.62f,
        )
        drawCircle(brush = glow, radius = w * 0.62f, center = Offset(w / 2f, h / 2f))

        when (kind) {
            WelcomeArt.Seal -> {
                val inset = w * 0.2f
                drawRoundRect(
                    color = turquoise,
                    topLeft = Offset(inset, inset),
                    size = Size(w - inset * 2, h - inset * 2),
                    cornerRadius = CornerRadius(w * 0.16f),
                    style = Stroke(width = w * 0.045f),
                )
                drawCircle(color = turquoise, radius = w * 0.13f, center = Offset(w / 2, h * 0.45f))
                drawRoundRect(
                    color = turquoise,
                    topLeft = Offset(w * 0.46f, h * 0.5f),
                    size = Size(w * 0.08f, h * 0.13f),
                    cornerRadius = CornerRadius(w * 0.04f),
                )
                drawCircle(
                    color = hairline,
                    radius = w * 0.075f,
                    center = Offset(w / 2, h * 0.45f),
                )
            }

            WelcomeArt.Link -> {
                val stroke = w * 0.075f
                val r = CornerRadius(w * 0.1f)
                rotate(-32f, pivot = Offset(w / 2, h / 2)) {
                    drawRoundRect(
                        color = turquoise.copy(alpha = 0.9f),
                        topLeft = Offset(w * 0.18f, h * 0.38f),
                        size = Size(w * 0.46f, h * 0.24f),
                        cornerRadius = r,
                        style = Stroke(width = stroke, cap = StrokeCap.Round),
                    )
                    drawRoundRect(
                        color = turquoise.copy(alpha = 0.55f),
                        topLeft = Offset(w * 0.38f, h * 0.38f),
                        size = Size(w * 0.46f, h * 0.24f),
                        cornerRadius = r,
                        style = Stroke(width = stroke, cap = StrokeCap.Round),
                    )
                }
            }

            WelcomeArt.Space -> {
                val r = w * 0.19f
                val centers = listOf(
                    Offset(w * 0.38f, h * 0.42f),
                    Offset(w * 0.62f, h * 0.42f),
                    Offset(w * 0.5f, h * 0.62f),
                )
                centers.forEachIndexed { index, center ->
                    drawCircle(
                        color = turquoise.copy(alpha = 0.22f + index * 0.16f),
                        radius = r,
                        center = center,
                    )
                }
                drawCircle(color = turquoise, radius = r * 0.34f, center = centers[2])
            }
        }
    }
}

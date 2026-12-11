package agency.oneorigin.intouch.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// Palette — "Midnight Iris"
private val Iris100 = Color(0xFFEDE9FF)
private val Iris200 = Color(0xFFD3C9FF)
private val Iris300 = Color(0xFFB4A6FF)
private val Iris400 = Color(0xFF9483FF)
private val Iris500 = Color(0xFF7A66F6)
private val Iris600 = Color(0xFF5E47D8)
private val Iris700 = Color(0xFF44309F)
private val Iris900 = Color(0xFF1D1349)

private val Amber200 = Color(0xFFFFE0AE)
private val Amber300 = Color(0xFFF8C97C)
private val Amber400 = Color(0xFFEFB45E)
private val Amber600 = Color(0xFFB87A22)

private val Mint300 = Color(0xFF8FE3C5)
private val Mint600 = Color(0xFF1F7A5E)

private val Rose300 = Color(0xFFFFA8A8)
private val Rose600 = Color(0xFFB3261E)

private val Ink000 = Color(0xFF06070C)
private val Ink050 = Color(0xFF0A0C13)
private val Ink100 = Color(0xFF0E111A)
private val Ink150 = Color(0xFF131724)
private val Ink200 = Color(0xFF191D2C)
private val Ink300 = Color(0xFF242A3C)
private val Ink500 = Color(0xFF6E7590)
private val Ink700 = Color(0xFFA9AFC4)
private val Ink900 = Color(0xFFEDEEF6)

@Immutable
data class InTouchColors(
    val bubbleOut: Color,
    val onBubbleOut: Color,
    val bubbleIn: Color,
    val onBubbleIn: Color,
    val success: Color,
    val successContainer: Color,
    val onSuccessContainer: Color,
    val warning: Color,
    val hairline: Color,
    val avatarPalette: List<Color>,
    val chatBackground: Color,
)

private val DarkExtended = InTouchColors(
    bubbleOut = Color(0xFF3B2E92),
    onBubbleOut = Color(0xFFF2EFFF),
    bubbleIn = Color(0xFF181C29),
    onBubbleIn = Color(0xFFE8EAF4),
    success = Mint300,
    successContainer = Color(0xFF0F3A2E),
    onSuccessContainer = Color(0xFFB9F3DE),
    warning = Amber300,
    hairline = Color(0xFF222739),
    avatarPalette = listOf(
        Color(0xFF7A66F6),
        Color(0xFF2F8F79),
        Color(0xFFB87A22),
        Color(0xFF9B4B8F),
        Color(0xFF3D74C9),
        Color(0xFFC25A4A),
    ),
    chatBackground = Ink050,
)

private val LightExtended = InTouchColors(
    bubbleOut = Color(0xFF5E47D8),
    onBubbleOut = Color(0xFFFDFCFF),
    bubbleIn = Color(0xFFFFFFFF),
    onBubbleIn = Color(0xFF181A22),
    success = Mint600,
    successContainer = Color(0xFFD8F6EA),
    onSuccessContainer = Color(0xFF0B4436),
    warning = Amber600,
    hairline = Color(0xFFE4E2EF),
    avatarPalette = listOf(
        Color(0xFF5E47D8),
        Color(0xFF1F7A5E),
        Color(0xFFB87A22),
        Color(0xFF8A3F80),
        Color(0xFF2F5EA8),
        Color(0xFFA8473A),
    ),
    chatBackground = Color(0xFFF6F4FD),
)

private val DarkScheme = darkColorScheme(
    primary = Iris300,
    onPrimary = Color(0xFF241A5C),
    primaryContainer = Color(0xFF3A2C86),
    onPrimaryContainer = Iris100,
    inversePrimary = Iris600,
    secondary = Amber300,
    onSecondary = Color(0xFF3A2700),
    secondaryContainer = Color(0xFF4A3214),
    onSecondaryContainer = Amber200,
    tertiary = Mint300,
    onTertiary = Color(0xFF00382A),
    tertiaryContainer = Color(0xFF11503E),
    onTertiaryContainer = Color(0xFFB9F3DE),
    background = Ink000,
    onBackground = Ink900,
    surface = Ink050,
    onSurface = Ink900,
    surfaceVariant = Ink150,
    onSurfaceVariant = Ink700,
    surfaceTint = Iris300,
    inverseSurface = Ink900,
    inverseOnSurface = Ink100,
    error = Rose300,
    onError = Color(0xFF3F0000),
    errorContainer = Color(0xFF5C1414),
    onErrorContainer = Color(0xFFFFDAD6),
    outline = Color(0xFF3B4257),
    outlineVariant = Color(0xFF232839),
    scrim = Color(0xFF000000),
    surfaceBright = Ink200,
    surfaceDim = Ink000,
    surfaceContainerLowest = Ink000,
    surfaceContainerLow = Ink050,
    surfaceContainer = Ink100,
    surfaceContainerHigh = Ink150,
    surfaceContainerHighest = Ink200,
)

private val LightScheme = lightColorScheme(
    primary = Iris600,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE8E2FF),
    onPrimaryContainer = Iris900,
    inversePrimary = Iris300,
    secondary = Amber600,
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFFFE8C6),
    onSecondaryContainer = Color(0xFF3A2700),
    tertiary = Mint600,
    onTertiary = Color.White,
    tertiaryContainer = Color(0xFFD8F6EA),
    onTertiaryContainer = Color(0xFF00382A),
    background = Color(0xFFFBFAFF),
    onBackground = Color(0xFF15161D),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF15161D),
    surfaceVariant = Color(0xFFF0EEF8),
    onSurfaceVariant = Color(0xFF575B6E),
    surfaceTint = Iris600,
    inverseSurface = Color(0xFF22242E),
    inverseOnSurface = Color(0xFFF3F1FA),
    error = Rose600,
    onError = Color.White,
    errorContainer = Color(0xFFFFDAD6),
    onErrorContainer = Color(0xFF410002),
    outline = Color(0xFF8A8F9F),
    outlineVariant = Color(0xFFE0DEEA),
    scrim = Color(0xFF000000),
    surfaceBright = Color.White,
    surfaceDim = Color(0xFFE9E7F2),
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = Color(0xFFF7F6FC),
    surfaceContainer = Color(0xFFF2F0FA),
    surfaceContainerHigh = Color(0xFFEDEAF7),
    surfaceContainerHighest = Color(0xFFE7E4F2),
)

private val InTouchTypography = Typography(
    displayLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 44.sp,
        lineHeight = 48.sp,
        letterSpacing = (-1.2).sp,
    ),
    displayMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 38.sp,
        lineHeight = 42.sp,
        letterSpacing = (-1.0).sp,
    ),
    displaySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 32.sp,
        lineHeight = 38.sp,
        letterSpacing = (-0.8).sp,
    ),
    headlineLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 30.sp,
        lineHeight = 36.sp,
        letterSpacing = (-0.6).sp,
    ),
    headlineMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 26.sp,
        lineHeight = 32.sp,
        letterSpacing = (-0.4).sp,
    ),
    headlineSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
        letterSpacing = (-0.2).sp,
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 20.sp,
        lineHeight = 26.sp,
        letterSpacing = (-0.2).sp,
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 22.sp,
        letterSpacing = 0.sp,
    ),
    titleSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        letterSpacing = 0.1.sp,
    ),
    bodyLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 16.sp,
        lineHeight = 24.sp,
        letterSpacing = 0.1.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 21.sp,
        letterSpacing = 0.15.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        lineHeight = 17.sp,
        letterSpacing = 0.2.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 14.sp,
        lineHeight = 18.sp,
        letterSpacing = 0.15.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        letterSpacing = 0.4.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 11.sp,
        lineHeight = 14.sp,
        letterSpacing = 0.6.sp,
    ),
)

private val InTouchShapes = Shapes(
    extraSmall = RoundedCornerShape(8.dp),
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(18.dp),
    large = RoundedCornerShape(26.dp),
    extraLarge = RoundedCornerShape(34.dp),
)

val LocalInTouchColors = staticCompositionLocalOf { DarkExtended }

@Composable
fun InTouchTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    val extended = if (darkTheme) DarkExtended else LightExtended
    CompositionLocalProvider(LocalInTouchColors provides extended) {
        MaterialTheme(
            colorScheme = if (darkTheme) DarkScheme else LightScheme,
            typography = InTouchTypography,
            shapes = InTouchShapes,
            content = content,
        )
    }
}

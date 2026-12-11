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

// Palette — "Lime Signal".
//
// Lime is the signature colour of InTouch: it carries identity, presence,
// primary actions, outgoing messages and Space energy. Iris, mint and amber
// remain as supporting notes so the interface stays legible and calm rather
// than monochrome.
private val Lime100 = Color(0xFFEFFBD2)
private val Lime200 = Color(0xFFDEF6A6)
private val Lime300 = Color(0xFFCBEF70)
private val Lime400 = Color(0xFFB4E82F)
private val Lime500 = Color(0xFF9FD31F)
private val Lime600 = Color(0xFF7CB013)
private val Lime700 = Color(0xFF557A0C)
private val Lime900 = Color(0xFF1F2E07)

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

private val Ink000 = Color(0xFF060805)
private val Ink050 = Color(0xFF0A0D08)
private val Ink100 = Color(0xFF0E120C)
private val Ink150 = Color(0xFF131811)
private val Ink200 = Color(0xFF1A2117)
private val Ink300 = Color(0xFF26301F)
private val Ink500 = Color(0xFF707C64)
private val Ink700 = Color(0xFFB0BCA2)
private val Ink900 = Color(0xFFEFF5E4)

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
    val lime: Color,
    val onLime: Color,
    val limeContainer: Color,
    val onLimeContainer: Color,
    val presenceActive: Color,
    val presenceAway: Color,
    val presenceFocus: Color,
    val presenceOffline: Color,
    val spacePalette: List<Color>,
)

private val DarkExtended = InTouchColors(
    bubbleOut = Lime400,
    onBubbleOut = Color(0xFF141A06),
    bubbleIn = Ink150,
    onBubbleIn = Ink900,
    success = Mint300,
    successContainer = Color(0xFF123A2C),
    onSuccessContainer = Color(0xFFB9F3DE),
    warning = Amber300,
    hairline = Color(0xFF242D1E),
    avatarPalette = listOf(
        Lime500,
        Color(0xFF2F8F79),
        Iris400,
        Color(0xFF3D74C9),
        Amber400,
        Color(0xFFC25A4A),
        Color(0xFF9B4B8F),
        Color(0xFF4F8B3A),
    ),
    chatBackground = Ink050,
    lime = Lime400,
    onLime = Color(0xFF141A06),
    limeContainer = Color(0xFF2B3D10),
    onLimeContainer = Lime100,
    presenceActive = Lime400,
    presenceAway = Amber300,
    presenceFocus = Iris300,
    presenceOffline = Color(0xFF5C6653),
    spacePalette = listOf(
        Lime400,
        Iris400,
        Color(0xFF57C7A5),
        Amber400,
        Color(0xFF6FA8FF),
        Color(0xFFFF8FA3),
    ),
)

private val LightExtended = InTouchColors(
    bubbleOut = Lime600,
    onBubbleOut = Color(0xFF101706),
    bubbleIn = Color(0xFFFFFFFF),
    onBubbleIn = Color(0xFF171B12),
    success = Mint600,
    successContainer = Color(0xFFD8F6EA),
    onSuccessContainer = Color(0xFF0B4436),
    warning = Amber600,
    hairline = Color(0xFFE3E9D7),
    avatarPalette = listOf(
        Lime600,
        Color(0xFF1F7A5E),
        Iris600,
        Color(0xFF2F5EA8),
        Amber600,
        Color(0xFFA8473A),
        Color(0xFF8A3F80),
        Color(0xFF3C7A28),
    ),
    chatBackground = Color(0xFFF5F9ED),
    lime = Lime600,
    onLime = Color(0xFF111A05),
    limeContainer = Color(0xFFE4F7BE),
    onLimeContainer = Lime900,
    presenceActive = Lime600,
    presenceAway = Amber600,
    presenceFocus = Iris600,
    presenceOffline = Color(0xFF8C9682),
    spacePalette = listOf(
        Lime600,
        Iris600,
        Color(0xFF1F7A5E),
        Amber600,
        Color(0xFF2F5EA8),
        Color(0xFFA8473A),
    ),
)

private val DarkScheme = darkColorScheme(
    primary = Lime400,
    onPrimary = Color(0xFF141A06),
    primaryContainer = Color(0xFF2B3D10),
    onPrimaryContainer = Lime100,
    inversePrimary = Lime600,
    secondary = Iris300,
    onSecondary = Color(0xFF241A5C),
    secondaryContainer = Color(0xFF3A2C86),
    onSecondaryContainer = Iris200,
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
    surfaceTint = Lime400,
    inverseSurface = Ink900,
    inverseOnSurface = Ink100,
    error = Rose300,
    onError = Color(0xFF3F0000),
    errorContainer = Color(0xFF5C1414),
    onErrorContainer = Color(0xFFFFDAD6),
    outline = Color(0xFF3C4A32),
    outlineVariant = Color(0xFF242D1E),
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
    primary = Lime700,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE4F7BE),
    onPrimaryContainer = Lime900,
    inversePrimary = Lime400,
    secondary = Iris600,
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFE8E2FF),
    onSecondaryContainer = Iris900,
    tertiary = Mint600,
    onTertiary = Color.White,
    tertiaryContainer = Color(0xFFD8F6EA),
    onTertiaryContainer = Color(0xFF00382A),
    background = Color(0xFFFAFDF4),
    onBackground = Color(0xFF151A10),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF151A10),
    surfaceVariant = Color(0xFFEFF4E6),
    onSurfaceVariant = Color(0xFF565F4C),
    surfaceTint = Lime700,
    inverseSurface = Color(0xFF22271D),
    inverseOnSurface = Color(0xFFF2F7EA),
    error = Rose600,
    onError = Color.White,
    errorContainer = Color(0xFFFFDAD6),
    onErrorContainer = Color(0xFF410002),
    outline = Color(0xFF87927B),
    outlineVariant = Color(0xFFDFE6D4),
    scrim = Color(0xFF000000),
    surfaceBright = Color.White,
    surfaceDim = Color(0xFFE8EDDE),
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = Color(0xFFF7FBEF),
    surfaceContainer = Color(0xFFF1F7E7),
    surfaceContainerHigh = Color(0xFFEBF2DF),
    surfaceContainerHighest = Color(0xFFE4ECD7),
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

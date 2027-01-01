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

// Palette — "Turquoise Tide".
//
// Turquoise is the signature colour of InTouch: it carries identity, presence,
// primary actions, outgoing messages and Space energy. Iris, mint and amber
// remain as supporting notes so the interface stays legible and calm rather
// than monochrome.
private val Turquoise100 = Color(0xFFD5FBF4)
private val Turquoise200 = Color(0xFFA7F3E7)
private val Turquoise300 = Color(0xFF6EE7D8)
private val Turquoise400 = Color(0xFF2DD4BF)
private val Turquoise500 = Color(0xFF14B8A6)
private val Turquoise600 = Color(0xFF0D9488)
private val Turquoise700 = Color(0xFF0F766E)
private val Turquoise900 = Color(0xFF0B3B35)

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

private val Ink000 = Color(0xFF030908)
private val Ink050 = Color(0xFF05110F)
private val Ink100 = Color(0xFF081713)
private val Ink150 = Color(0xFF0C211C)
private val Ink200 = Color(0xFF122E28)
private val Ink300 = Color(0xFF1B4038)
private val Ink500 = Color(0xFF5F7F77)
private val Ink700 = Color(0xFFA8C7BF)
private val Ink900 = Color(0xFFE6F7F2)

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
    val turquoise: Color,
    val onTurquoise: Color,
    val turquoiseContainer: Color,
    val onTurquoiseContainer: Color,
    val presenceActive: Color,
    val presenceAway: Color,
    val presenceFocus: Color,
    val presenceOffline: Color,
    val spacePalette: List<Color>,
)

private val DarkExtended = InTouchColors(
    bubbleOut = Turquoise400,
    onBubbleOut = Color(0xFF04211D),
    bubbleIn = Ink150,
    onBubbleIn = Ink900,
    success = Mint300,
    successContainer = Color(0xFF0E3A31),
    onSuccessContainer = Color(0xFFB9F3DE),
    warning = Amber300,
    hairline = Color(0xFF18352F),
    avatarPalette = listOf(
        Turquoise500,
        Color(0xFF0F766E),
        Iris400,
        Color(0xFF3D74C9),
        Amber400,
        Color(0xFFC25A4A),
        Color(0xFF9B4B8F),
        Color(0xFF2F7D5C),
    ),
    chatBackground = Ink050,
    turquoise = Turquoise400,
    onTurquoise = Color(0xFF04211D),
    turquoiseContainer = Color(0xFF0D3B35),
    onTurquoiseContainer = Turquoise100,
    presenceActive = Turquoise400,
    presenceAway = Amber300,
    presenceFocus = Iris300,
    presenceOffline = Color(0xFF58716B),
    spacePalette = listOf(
        Turquoise400,
        Iris400,
        Color(0xFF57C7A5),
        Amber400,
        Color(0xFF6FA8FF),
        Color(0xFFFF8FA3),
    ),
)

private val LightExtended = InTouchColors(
    bubbleOut = Turquoise700,
    onBubbleOut = Color(0xFFFFFFFF),
    bubbleIn = Color(0xFFFFFFFF),
    onBubbleIn = Color(0xFF0B1D19),
    success = Mint600,
    successContainer = Color(0xFFD8F6EA),
    onSuccessContainer = Color(0xFF0B4436),
    warning = Amber600,
    hairline = Color(0xFFD9EDE8),
    avatarPalette = listOf(
        Turquoise700,
        Color(0xFF1F7A5E),
        Iris600,
        Color(0xFF2F5EA8),
        Amber600,
        Color(0xFFA8473A),
        Color(0xFF8A3F80),
        Color(0xFF3C7A28),
    ),
    chatBackground = Color(0xFFF2FAF8),
    turquoise = Turquoise700,
    onTurquoise = Color(0xFFFFFFFF),
    turquoiseContainer = Color(0xFFCCFBF1),
    onTurquoiseContainer = Turquoise900,
    presenceActive = Turquoise600,
    presenceAway = Amber600,
    presenceFocus = Iris600,
    presenceOffline = Color(0xFF7A938C),
    spacePalette = listOf(
        Turquoise600,
        Iris600,
        Color(0xFF1F7A5E),
        Amber600,
        Color(0xFF2F5EA8),
        Color(0xFFA8473A),
    ),
)

private val DarkScheme = darkColorScheme(
    primary = Turquoise400,
    onPrimary = Color(0xFF03201C),
    primaryContainer = Color(0xFF0D3B35),
    onPrimaryContainer = Turquoise100,
    inversePrimary = Turquoise600,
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
    surfaceTint = Turquoise400,
    inverseSurface = Ink900,
    inverseOnSurface = Ink100,
    error = Rose300,
    onError = Color(0xFF3F0000),
    errorContainer = Color(0xFF5C1414),
    onErrorContainer = Color(0xFFFFDAD6),
    outline = Color(0xFF33564E),
    outlineVariant = Color(0xFF18352F),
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
    primary = Turquoise700,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFCCFBF1),
    onPrimaryContainer = Turquoise900,
    inversePrimary = Turquoise400,
    secondary = Iris600,
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFE8E2FF),
    onSecondaryContainer = Iris900,
    tertiary = Mint600,
    onTertiary = Color.White,
    tertiaryContainer = Color(0xFFD8F6EA),
    onTertiaryContainer = Color(0xFF00382A),
    background = Color(0xFFF9FEFC),
    onBackground = Color(0xFF0B1D19),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF0B1D19),
    surfaceVariant = Color(0xFFEAF6F3),
    onSurfaceVariant = Color(0xFF4B625C),
    surfaceTint = Turquoise700,
    inverseSurface = Color(0xFF1B2B27),
    inverseOnSurface = Color(0xFFEBF7F3),
    error = Rose600,
    onError = Color.White,
    errorContainer = Color(0xFFFFDAD6),
    onErrorContainer = Color(0xFF410002),
    outline = Color(0xFF7A938C),
    outlineVariant = Color(0xFFD5E8E3),
    scrim = Color(0xFF000000),
    surfaceBright = Color.White,
    surfaceDim = Color(0xFFE2EFEC),
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = Color(0xFFF4FCF9),
    surfaceContainer = Color(0xFFECF8F4),
    surfaceContainerHigh = Color(0xFFE6F3EF),
    surfaceContainerHighest = Color(0xFFDEEEE9),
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

package agency.oneorigin.intouch.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/**
 * The handful of glyphs InTouch needs that are not in `material-icons-core`.
 *
 * `material-icons-extended` ships several thousand unused vectors, which bloats
 * the APK and dominates debug dexing. These paths are the official Material
 * Symbols (rounded where available) at the standard 24dp grid.
 */
object InTouchIcons {
    val ContentCopy: ImageVector by lazy {
        glyph(
            "ContentCopy",
            "M15,20H5V7c0-0.55-0.45-1-1-1h0C3.45,6,3,6.45,3,7v13c0,1.1,0.9,2,2,2h10c0.55,0,1-0.45,1-1v0C16,20.45,15.55,20,15,20z" +
                "M20,16V4c0-1.1-0.9-2-2-2H9C7.9,2,7,2.9,7,4v12c0,1.1,0.9,2,2,2h9C19.1,18,20,17.1,20,16zM18,16H9V4h9V16z",
        )
    }

    val GroupAdd: ImageVector by lazy {
        glyph(
            "GroupAdd",
            "M22,9V8c0-0.55-0.45-1-1-1h0c-0.55,0-1,0.45-1,1v1h-1c-0.55,0-1,0.45-1,1v0c0,0.55,0.45,1,1,1h1v1c0,0.55,0.45,1,1,1h0" +
                "c0.55,0,1-0.45,1-1v-1h1c0.55,0,1-0.45,1-1v0c0-0.55-0.45-1-1-1H22z" +
                "M8,12c2.21,0,4-1.79,4-4s-1.79-4-4-4S4,5.79,4,8S5.79,12,8,12z" +
                "M8,13c-2.67,0-8,1.34-8,4v2c0,0.55,0.45,1,1,1h14c0.55,0,1-0.45,1-1v-2C16,14.34,10.67,13,8,13z" +
                "M12.51,4.05C13.43,5.11,14,6.49,14,8s-0.57,2.89-1.49,3.95C14.47,11.7,16,10.04,16,8S14.47,4.3,12.51,4.05z" +
                "M16.53,13.83C17.42,14.66,18,15.7,18,17v2c0,0.55-0.45,1-1,1h0c-0.55,0-1-0.45-1-1v-2c0-0.55-0.23-1.05-0.6-1.4C16,15.6,16.27,13.83,16.53,13.83z",
        )
    }

    val ChevronRight: ImageVector by lazy {
        glyph(
            "ChevronRight",
            "M9.29,6.71c-0.39,0.39-0.39,1.02,0,1.41L13.17,12l-3.88,3.88c-0.39,0.39-0.39,1.02,0,1.41c0.39,0.39,1.02,0.39,1.41,0l4.59-4.59c0.39-0.39,0.39-1.02,0-1.41L10.7,6.7C10.32,6.32,9.68,6.32,9.29,6.71z",
        )
    }

    val PriorityHigh: ImageVector by lazy {
        glyph("PriorityHigh", "M10,3h4v12h-4z", "M12,17a2,2 0 1,0 0.001,0z")
    }

    val Schedule: ImageVector by lazy {
        glyph(
            "Schedule",
            "M11.99,2C6.47,2,2,6.48,2,12s4.47,10,9.99,10C17.52,22,22,17.52,22,12S17.52,2,11.99,2zM12,20c-4.42,0-8-3.58-8-8s3.58-8,8-8s8,3.58,8,8S16.42,20,12,20z",
            "M12.5,7H11v6l5.25,3.15l0.75-1.23l-4.5-2.67z",
        )
    }

    val Sync: ImageVector by lazy {
        glyph(
            "Sync",
            "M12,4V2.21c0-0.45-0.54-0.67-0.85-0.35L8.35,4.65c-0.2,0.2-0.2,0.51,0,0.71l2.79,2.79c0.32,0.31,0.86,0.09,0.86-0.36V6c3.31,0,6,2.69,6,6c0,0.79-0.15,1.56-0.44,2.25c-0.15,0.36-0.04,0.77,0.23,1.04c0.51,0.51,1.37,0.33,1.64-0.34C19.8,14.04,20,13.04,20,12C20,7.58,16.42,4,12,4z",
            "M12,18c-3.31,0-6-2.69-6-6c0-0.79,0.15-1.56,0.44-2.25c0.15-0.36,0.04-0.77-0.23-1.04c-0.51-0.51-1.37-0.33-1.64,0.34C4.2,9.96,4,10.96,4,12c0,4.42,3.58,8,8,8v1.79c0,0.45,0.54,0.67,0.85,0.35l2.79-2.79c0.2-0.2,0.2-0.51,0-0.71l-2.79-2.79c-0.31-0.31-0.85-0.09-0.85,0.36V18z",
        )
    }

    val Chat: ImageVector by lazy {
        glyph(
            "Chat",
            "M20,2H4C2.9,2,2,2.9,2,4v18l4-4h14c1.1,0,2-0.9,2-2V4C22,2.9,21.1,2,20,2z" +
                "M6,9h12v2H6V9zM14,14H6v-2h8V14zM18,8H6V6h12V8z",
        )
    }

    val Shield: ImageVector by lazy {
        glyph(
            "Shield",
            "M12,1L3,5v6c0,5.55,3.84,10.74,9,12c5.16-1.26,9-6.45,9-12V5L12,1z",
            "M10.5,15.5l-3.5-3.5l1.41-1.41L10.5,12.67l5.09-5.09L17,9L10.5,15.5z",
        )
    }

    val Visibility: ImageVector by lazy {
        glyph(
            "Visibility",
            "M12,4C7,4,2.73,7.11,1,11.5C2.73,15.89,7,19,12,19s9.27-3.11,11-7.5C21.27,7.11,17,4,12,4zM12,16.5c-2.76,0-5-2.24-5-5s2.24-5,5-5s5,2.24,5,5S14.76,16.5,12,16.5z",
            "M12,8.5c-1.66,0-3,1.34-3,3s1.34,3,3,3s3-1.34,3-3S13.66,8.5,12,8.5z",
        )
    }

    val Attach: ImageVector by lazy {
        glyph(
            "Attach",
            "M16.5,6v11.5c0,2.21-1.79,4-4,4s-4-1.79-4-4V5c0-1.38,1.12-2.5,2.5-2.5s2.5,1.12,2.5,2.5v10.5" +
                "c0,0.55-0.45,1-1,1s-1-0.45-1-1V6H10v9.5c0,1.38,1.12,2.5,2.5,2.5s2.5-1.12,2.5-2.5V5" +
                "c0-2.21-1.79-4-4-4S7,2.79,7,5v12.5c0,3.04,2.46,5.5,5.5,5.5s5.5-2.46,5.5-5.5V6H16.5z",
        )
    }

    val VisibilityOff: ImageVector by lazy {
        glyph(
            "VisibilityOff",
            "M12,6.5c2.76,0,5,2.24,5,5c0,0.51-0.1,1-0.24,1.46l3.06,3.06c1.39-1.23,2.49-2.77,3.18-4.53C21.27,7.11,17,4,12,4c-1.27,0-2.49,0.2-3.64,0.57l2.17,2.17C10.99,6.6,11.49,6.5,12,6.5z",
            "M2.71,3.16c-0.39,0.39-0.39,1.02,0,1.41l1.97,1.97C3.06,7.83,1.77,9.53,1,11.5C2.73,15.89,7,19,12,19c1.52,0,2.97-0.3,4.31-0.82l2.72,2.72c0.39,0.39,1.02,0.39,1.41,0c0.39-0.39,0.39-1.02,0-1.41L4.13,3.16C3.74,2.77,3.1,2.77,2.71,3.16z" +
                "M12,16.5c-2.76,0-5-2.24-5-5c0-0.77,0.18-1.5,0.49-2.14l1.57,1.57c-0.03,0.18-0.06,0.37-0.06,0.57c0,1.66,1.34,3,3,3c0.2,0,0.38-0.03,0.57-0.07L14.14,16C13.49,16.32,12.77,16.5,12,16.5z" +
                "M14.97,11.17c-0.15-1.4-1.25-2.49-2.64-2.64L14.97,11.17z",
        )
    }

    val Search: ImageVector by lazy {
        glyph(
            "Search",
            "M15.5,14h-0.79l-0.28-0.27C15.41,12.59,16,11.11,16,9.5C16,5.91,13.09,3,9.5,3S3,5.91,3,9.5S5.91,16,9.5,16" +
                "c1.61,0,3.09-0.59,4.23-1.57l0.27,0.28v0.79l5,4.99L20.49,19L15.5,14z M9.5,14C7.01,14,5,11.99,5,9.5" +
                "S7.01,5,9.5,5S14,7.01,14,9.5S11.99,14,9.5,14z",
        )
    }

    val Reply: ImageVector by lazy {
        glyph(
            "Reply",
            "M10,9V5l-7,7l7,7v-4.1c5,0,8.5,1.6,11,5.1C20,15,16,10,10,9z",
        )
    }

    val Delete: ImageVector by lazy {
        glyph(
            "Delete",
            "M6,19c0,1.1,0.9,2,2,2h8c1.1,0,2-0.9,2-2V7H6V19z M19,4h-3.5l-1-1h-5l-1,1H5v2h14V4z",
        )
    }

    val Edit: ImageVector by lazy {
        glyph(
            "Edit",
            "M3,17.25V21h3.75L17.81,9.94l-3.75,-3.75L3,17.25z" +
                "M20.71,7.04c0.39,-0.39,0.39,-1.02,0,-1.41l-2.34,-2.34" +
                "c-0.39,-0.39,-1.02,-0.39,-1.41,0l-1.83,1.83l3.75,3.75L20.71,7.04z",
        )
    }

    val Forward: ImageVector by lazy {
        glyph(
            "Forward",
            "M12,8V4l8,8l-8,8v-4H4V8H12z",
        )
    }

    val ArrowDown: ImageVector by lazy {
        glyph(
            "ArrowDown",
            "M20,12l-1.41-1.41L13,16.17V4h-2v12.17l-5.58-5.59L4,12l8,8L20,12z",
        )
    }

    val Mood: ImageVector by lazy {
        glyph(
            "Mood",
            "M11.99,2C6.47,2,2,6.48,2,12s4.47,10,9.99,10C17.52,22,22,17.52,22,12S17.52,2,11.99,2z" +
                " M12,20c-4.42,0-8-3.58-8-8s3.58-8,8-8s8,3.58,8,8S16.42,20,12,20z" +
                " M15.5,11c0.83,0,1.5-0.67,1.5-1.5S16.33,8,15.5,8S14,8.67,14,9.5S14.67,11,15.5,11z" +
                " M8.5,11c0.83,0,1.5-0.67,1.5-1.5S9.33,8,8.5,8S7,8.67,7,9.5S7.67,11,8.5,11z" +
                " M12,17.5c2.33,0,4.31-1.46,5.11-3.5H6.89C7.69,16.04,9.67,17.5,12,17.5z",
        )
    }

    val MoreHoriz: ImageVector by lazy {
        glyph(
            "MoreHoriz",
            "M6,10c-1.1,0-2,0.9-2,2s0.9,2,2,2s2-0.9,2-2S7.1,10,6,10z" +
                " M18,10c-1.1,0-2,0.9-2,2s0.9,2,2,2s2-0.9,2-2S19.1,10,18,10z" +
                " M12,10c-1.1,0-2,0.9-2,2s0.9,2,2,2s2-0.9,2-2S13.1,10,12,10z",
        )
    }

    private fun glyph(name: String, vararg paths: String): ImageVector =
        ImageVector.Builder(
            name = name,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).apply {
            paths.forEach { data ->
                addPath(
                    pathData = addPathNodes(data),
                    fill = SolidColor(Color.Black),
                )
            }
        }.build()
}

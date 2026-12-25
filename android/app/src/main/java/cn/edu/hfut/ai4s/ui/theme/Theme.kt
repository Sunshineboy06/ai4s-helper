package cn.edu.hfut.ai4s.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Learning OS inspired calm sky & deep navy palette
val SkyCanvasTop = Color(0xFFDBE9F8)
val SkyCanvasMid = Color(0xFFF1F5FB)
val SkyCanvasEnd = Color(0xFFE0EAFA)
val DeepNavy = Color(0xFF13396A)
val BrandBlue = Color(0xFF2B7FFF)
val BrandBlueInk = Color(0xFF1A56B8)
val OkGreen = Color(0xFF1F7A5A)
val OkGreenWash = Color(0xFFE4F4ED)
val WarnAmber = Color(0xFFB2640C)
val DangerRed = Color(0xFFC0392B)
val DangerRedWash = Color(0xFFFBECEA)

private val LightColors = lightColorScheme(
    primary = DeepNavy,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE6F0FE),
    onPrimaryContainer = BrandBlueInk,
    secondary = BrandBlue,
    onSecondary = Color.White,
    background = SkyCanvasMid,
    onBackground = Color(0xFF1B2230),
    surface = Color(0xFFF9FBFE),
    onSurface = Color(0xFF1B2230),
    surfaceVariant = Color(0xFFE7EFF9),
    onSurfaceVariant = Color(0xFF46556B),
    outline = Color(0xFFD5E0EC),
    error = DangerRed
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFF5CA4FF),
    onPrimary = Color(0xFF0B1C36),
    primaryContainer = Color(0xFF182B47),
    onPrimaryContainer = Color(0xFF9BC7FF),
    secondary = Color(0xFF8EC1FF),
    onSecondary = Color(0xFF0E192B),
    background = Color(0xFF0D1116),
    onBackground = Color(0xFFEEF4FC),
    surface = Color(0xFF151C28),
    onSurface = Color(0xFFEEF4FC),
    surfaceVariant = Color(0xFF1E2838),
    onSurfaceVariant = Color(0xFFB4C4DC),
    outline = Color(0xFF2B3B54),
    error = Color(0xFFF37474)
)

@Composable
fun HfutAi4sTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit
) {
    MaterialTheme(
        colorScheme = if (darkTheme) DarkColors else LightColors,
        content = content
    )
}

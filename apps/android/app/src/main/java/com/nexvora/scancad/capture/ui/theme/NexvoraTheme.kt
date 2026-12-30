package com.nexvora.scancad.capture.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Shared Midnight Glassmorphism & Bento palette (matching companion reference tokens).
val NexvoraMidnight = Color(0xFF101923)
val NexvoraBlueGrey = Color(0xFF1C2B38)
val NexvoraGlassSurface = Color(0xFF293B4B)
val NexvoraLime = Color(0xFFC5F568)
val NexvoraTextPrimary = Color(0xFFE8EDF3)
val NexvoraTextSecondary = Color(0xFF9DAFBE)
val NexvoraWarnAmber = Color(0xFFF5B851)
val NexvoraErrorCoral = Color(0xFFEF6B6B)

private val NexvoraColorScheme = darkColorScheme(
    primary = NexvoraLime,
    onPrimary = NexvoraMidnight,
    secondary = NexvoraTextSecondary,
    onSecondary = NexvoraMidnight,
    background = NexvoraMidnight,
    onBackground = NexvoraTextPrimary,
    surface = NexvoraBlueGrey,
    onSurface = NexvoraTextPrimary,
    surfaceVariant = NexvoraGlassSurface,
    onSurfaceVariant = NexvoraTextSecondary,
    error = NexvoraErrorCoral,
    onError = NexvoraMidnight,
)

@Composable
fun NexvoraTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = NexvoraColorScheme,
        content = content,
    )
}

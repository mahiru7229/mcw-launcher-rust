package com.mcw.launcher.ui.theme

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import com.mcw.launcher.R

// Exact MCW PC Obsidian-Emerald palette (apps/desktop/src/theme.rs).
val McwCanvas = Color(0xFF111317)
val McwSurface = Color(0xFF181B21)
val McwElevated = Color(0xFF20242C)
val McwBorder = Color(0xFF2B303B)
val McwText = Color(0xFFE6E9EF)
val McwTextMuted = Color(0xFF8E96A6)
val McwAccent = Color(0xFF10B981)
val McwOnAccent = Color(0xFF091510)
val McwFocus = Color(0xFF34D399)
val McwWarning = Color(0xFFD97706)
val McwDanger = Color(0xFFDC2626)

val McwJetBrainsMono = FontFamily(Font(R.font.jetbrains_mono))

private val McwDarkColorScheme = darkColorScheme(
    primary = McwAccent,
    onPrimary = McwOnAccent,
    primaryContainer = Color(0xFF064E3B),
    onPrimaryContainer = Color(0xFFD1FAE5),
    secondary = McwElevated,
    onSecondary = McwText,
    secondaryContainer = Color(0xFF1E293B),
    onSecondaryContainer = McwText,
    background = McwCanvas,
    onBackground = McwText,
    surface = McwSurface,
    onSurface = McwText,
    surfaceVariant = McwElevated,
    onSurfaceVariant = McwTextMuted,
    surfaceContainerLowest = McwCanvas,
    surfaceContainerLow = McwSurface,
    surfaceContainer = McwSurface,
    surfaceContainerHigh = McwElevated,
    surfaceContainerHighest = Color(0xFF272C36),
    outline = McwBorder,
    outlineVariant = McwBorder,
    error = McwDanger,
    onError = Color.White,
)

@Composable
fun McwLauncherTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = McwDarkColorScheme,
        typography = Typography(),
        content = content,
    )
}

@Composable
fun McwCard(
    modifier: Modifier = Modifier,
    borderColor: Color = McwBorder,
    containerColor: Color = McwSurface,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(12.dp)
    if (onClick != null) {
        Surface(
            onClick = onClick,
            modifier = modifier.fillMaxWidth(),
            shape = shape,
            color = containerColor,
            border = BorderStroke(1.dp, borderColor),
        ) {
            Column(
                modifier = Modifier.padding(14.dp),
                content = content,
            )
        }
    } else {
        Surface(
            modifier = modifier.fillMaxWidth(),
            shape = shape,
            color = containerColor,
            border = BorderStroke(1.dp, borderColor),
        ) {
            Column(
                modifier = Modifier.padding(14.dp),
                content = content,
            )
        }
    }
}

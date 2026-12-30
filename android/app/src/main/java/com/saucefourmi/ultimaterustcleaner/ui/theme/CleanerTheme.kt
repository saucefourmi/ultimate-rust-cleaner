package com.saucefourmi.ultimaterustcleaner.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.unit.sp

@Immutable
data class CleanerPalette(
    val isDark: Boolean,
    val bg: Color,
    val surface: Color,
    val card: Color,
    val elevated: Color,
    val border: Color,
    val borderSubtle: Color,
    val text: Color,
    val textStrong: Color,
    val muted: Color,
    val subtle: Color,
    val accent: Color,
    val accentSoft: Color,
    val onAccent: Color,
    val selectionBg: Color,
    val safe: Color,
    val safeBg: Color,
    val review: Color,
    val reviewBg: Color,
    val caution: Color,
    val cautionBg: Color,
    val info: Color,
    val teal: Color,
    val plum: Color,
) {
    val chartColors: List<Color>
        get() = listOf(accent, safe, review, info, plum, teal, accentSoft, caution, subtle)
}

// Palette éditoriale Claude Code Dark — identique à la version Windows.
val ClaudeDarkPalette = CleanerPalette(
    isDark = true,
    bg = Color(0xFF181716),
    surface = Color(0xFF262421),
    card = Color(0xFF262421),
    elevated = Color(0xFF33302C),
    border = Color(0xFF59544C),
    borderSubtle = Color(0xFF35322D),
    text = Color(0xFFEDEAE3),
    textStrong = Color(0xFFF6F4EF),
    muted = Color(0xFF9E988C),
    subtle = Color(0xFF7C766B),
    accent = Color(0xFFD97757),
    accentSoft = Color(0xFFE89A7E),
    onAccent = Color(0xFF181716),
    selectionBg = Color(0xFF44322A),
    safe = Color(0xFF8EB88A),
    safeBg = Color(0xFF283326),
    review = Color(0xFFE2B872),
    reviewBg = Color(0xFF3A3121),
    caution = Color(0xFFE07A5F),
    cautionBg = Color(0xFF3D2620),
    info = Color(0xFF84A9C9),
    teal = Color(0xFF7EB5AD),
    plum = Color(0xFFC294B4),
)

// Variante claire Parchemin — identique à la version Windows.
val ParcheminLightPalette = CleanerPalette(
    isDark = false,
    bg = Color(0xFFF6F4EF),
    surface = Color(0xFFEDEAE3),
    card = Color(0xFFFAF8F4),
    elevated = Color(0xFFE8E4DC),
    border = Color(0xFFD1CABE),
    borderSubtle = Color(0xFFDFD9CE),
    text = Color(0xFF262421),
    textStrong = Color(0xFF181716),
    muted = Color(0xFF6E685E),
    subtle = Color(0xFF8F897E),
    accent = Color(0xFFC25E3E),
    accentSoft = Color(0xFFA84C30),
    onAccent = Color(0xFFF6F4EF),
    selectionBg = Color(0xFFF2DFD6),
    safe = Color(0xFF3B753A),
    safeBg = Color(0xFFE4F0E3),
    review = Color(0xFF9E6B1A),
    reviewBg = Color(0xFFF7ECD4),
    caution = Color(0xFFB84532),
    cautionBg = Color(0xFFF9E1DB),
    info = Color(0xFF456F94),
    teal = Color(0xFF3D7A72),
    plum = Color(0xFF875478),
)

val LocalCleanerPalette = staticCompositionLocalOf { ClaudeDarkPalette }

private val CleanerTypography = Typography(
    headlineSmall = TextStyle(
        fontWeight = FontWeight.SemiBold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
    ),
    titleLarge = TextStyle(
        fontWeight = FontWeight.SemiBold,
        fontSize = 19.sp,
        lineHeight = 24.sp,
    ),
    titleMedium = TextStyle(
        fontWeight = FontWeight.SemiBold,
        fontSize = 15.sp,
        lineHeight = 21.sp,
    ),
    bodyMedium = TextStyle(
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
    ),
    bodySmall = TextStyle(
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelMedium = TextStyle(
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontFamily = FontFamily.SansSerif,
    ),
)

@Composable
fun UltimateCleanerTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    val palette = if (darkTheme) ClaudeDarkPalette else ParcheminLightPalette
    val colorScheme = if (darkTheme) {
        darkColorScheme(
            primary = palette.accent,
            onPrimary = palette.onAccent,
            primaryContainer = palette.selectionBg,
            onPrimaryContainer = palette.accentSoft,
            secondary = palette.safe,
            onSecondary = palette.onAccent,
            secondaryContainer = palette.safeBg,
            onSecondaryContainer = palette.safe,
            tertiary = palette.review,
            tertiaryContainer = palette.reviewBg,
            background = palette.bg,
            onBackground = palette.text,
            surface = palette.card,
            onSurface = palette.text,
            surfaceVariant = palette.elevated,
            onSurfaceVariant = palette.muted,
            outline = palette.border,
            outlineVariant = palette.borderSubtle,
            error = palette.caution,
            errorContainer = palette.cautionBg,
            onError = palette.onAccent,
            onErrorContainer = palette.caution,
        )
    } else {
        lightColorScheme(
            primary = palette.accent,
            onPrimary = palette.onAccent,
            primaryContainer = palette.selectionBg,
            onPrimaryContainer = palette.accentSoft,
            secondary = palette.safe,
            onSecondary = palette.onAccent,
            secondaryContainer = palette.safeBg,
            onSecondaryContainer = palette.safe,
            tertiary = palette.review,
            tertiaryContainer = palette.reviewBg,
            background = palette.bg,
            onBackground = palette.text,
            surface = palette.card,
            onSurface = palette.text,
            surfaceVariant = palette.elevated,
            onSurfaceVariant = palette.muted,
            outline = palette.border,
            outlineVariant = palette.borderSubtle,
            error = palette.caution,
            errorContainer = palette.cautionBg,
            onError = palette.onAccent,
            onErrorContainer = palette.caution,
        )
    }

    CompositionLocalProvider(LocalCleanerPalette provides palette) {
        MaterialTheme(
            colorScheme = colorScheme,
            typography = CleanerTypography,
            content = content,
        )
    }
}

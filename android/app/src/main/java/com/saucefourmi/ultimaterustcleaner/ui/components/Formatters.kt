package com.saucefourmi.ultimaterustcleaner.ui.components

import java.util.Locale

fun formatBytes(bytes: Long): String {
    val units = arrayOf("o", "Ko", "Mo", "Go", "To")
    var value = bytes.coerceAtLeast(0L).toDouble()
    var i = 0
    while (value >= 1024.0 && i < units.lastIndex) {
        value /= 1024.0
        i++
    }
    return String.format(Locale.FRANCE, "%.1f %s", value, units[i])
}

fun formatBytesUnsigned(bytes: ULong): String = formatBytes(bytes.toLong())

fun shortenStoragePath(path: String, storageRoot: String): String {
    val normalizedRoot = storageRoot.trimEnd('/')
    if (path == normalizedRoot) return "Stockage interne"
    if (path.startsWith("$normalizedRoot/")) {
        return path.removePrefix("$normalizedRoot/")
    }
    return path
}

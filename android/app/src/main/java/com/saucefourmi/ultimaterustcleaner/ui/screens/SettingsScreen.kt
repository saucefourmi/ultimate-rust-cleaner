package com.saucefourmi.ultimaterustcleaner.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.saucefourmi.ultimaterustcleaner.ui.components.CleanerCard
import com.saucefourmi.ultimaterustcleaner.ui.components.StatusPill
import com.saucefourmi.ultimaterustcleaner.ui.components.formatBytesUnsigned
import com.saucefourmi.ultimaterustcleaner.ui.components.shortenStoragePath
import com.saucefourmi.ultimaterustcleaner.ui.theme.LocalCleanerPalette
import com.saucefourmi.ultimaterustcleaner.viewmodel.CleanerUiState
import uniffi.cleaner_android_ffi.FfiThemeMode

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(
    state: CleanerUiState,
    onSetTheme: (FfiThemeMode) -> Unit,
    onAddExcludedDir: () -> Unit,
    onRemoveExcludedDir: (String) -> Unit,
    onSetReminder: (Boolean, Int) -> Unit,
    onResetSnooze: () -> Unit,
    onClearHistory: () -> Unit,
    onOpenTrash: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val cfg = state.config

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Text(
                text = "Paramètres & Historique",
                style = MaterialTheme.typography.titleLarge,
                color = palette.textStrong,
            )
            Text(
                text = "Gérez le thème, les dossiers protégés, les rappels et votre historique local.",
                style = MaterialTheme.typography.bodySmall,
                color = palette.muted,
            )
        }

        // 1. Apparence
        item {
            CleanerCard {
                Text(
                    text = "Apparence",
                    style = MaterialTheme.typography.titleMedium,
                    color = palette.textStrong,
                )
                Spacer(modifier = Modifier.height(6.dp))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    val modes = listOf(
                        FfiThemeMode.DARK to "Sombre (Claude Code)",
                        FfiThemeMode.LIGHT to "Clair (Parchemin)",
                        FfiThemeMode.SYSTEM to "Système",
                    )
                    modes.forEach { (mode, label) ->
                        val selected = cfg?.theme == mode
                        FilterChip(
                            selected = selected,
                            onClick = { onSetTheme(mode) },
                            label = { Text(label) },
                            colors = FilterChipDefaults.filterChipColors(
                                selectedContainerColor = palette.selectionBg,
                                selectedLabelColor = palette.accentSoft,
                            ),
                        )
                    }
                }
            }
        }

        // 2. Corbeille locale
        item {
            CleanerCard {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Corbeille locale",
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.textStrong,
                        )
                        Text(
                            text = "${state.trashItems.size} élément(s) · ${formatBytesUnsigned(state.trashTotalBytes)}",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.muted,
                        )
                    }
                    OutlinedButton(onClick = onOpenTrash) {
                        Icon(Icons.Default.DeleteOutline, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Ouvrir")
                    }
                }
            }
        }

        // 3. Dossiers à ne jamais toucher
        item {
            CleanerCard {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Dossiers protégés",
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.textStrong,
                    )
                    StatusPill(text = "Actif", fg = palette.safe, bg = palette.safeBg)
                }
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Les dossiers système Android (/system, Android/data, Android/obb…) sont déjà protégés automatiquement. Ajoutez ici vos dossiers précieux.",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                )
                Spacer(modifier = Modifier.height(10.dp))
                Button(
                    onClick = onAddExcludedDir,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.accent,
                        contentColor = palette.onAccent,
                    ),
                ) {
                    Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Ajouter un dossier protégé")
                }
                Spacer(modifier = Modifier.height(8.dp))
                val dirs = cfg?.excludedDirs.orEmpty()
                if (dirs.isEmpty()) {
                    Text(
                        text = "Aucun dossier personnel ajouté pour le moment.",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.subtle,
                    )
                } else {
                    dirs.forEach { dir ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 2.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "• ${shortenStoragePath(dir, state.storageRoot)}",
                                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                                color = palette.text,
                                modifier = Modifier.weight(1f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            IconButton(onClick = { onRemoveExcludedDir(dir) }) {
                                Icon(
                                    Icons.Default.Close,
                                    contentDescription = "Retirer",
                                    tint = palette.caution,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                }
            }
        }

        // 4. Rappel de nettoyage programmé
        item {
            CleanerCard {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Rappel de nettoyage",
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.textStrong,
                        )
                        Text(
                            text = "Aucune suppression automatique",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.muted,
                        )
                    }
                    Switch(
                        checked = cfg?.reminderEnabled == true,
                        onCheckedChange = { enabled ->
                            onSetReminder(enabled, (cfg?.reminderIntervalDays ?: 14U).toInt())
                        },
                    )
                }
                if (cfg?.reminderEnabled == true) {
                    Spacer(modifier = Modifier.height(8.dp))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(7, 14, 30).forEach { days ->
                            val selected = cfg.reminderIntervalDays.toInt() == days
                            FilterChip(
                                selected = selected,
                                onClick = { onSetReminder(true, days) },
                                label = { Text("Tous les $days j") },
                                colors = FilterChipDefaults.filterChipColors(
                                    selectedContainerColor = palette.selectionBg,
                                    selectedLabelColor = palette.accentSoft,
                                ),
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.height(6.dp))
                Text(
                    text = "Dernier nettoyage : ${cfg?.lastCleanupDisplay ?: "Aucun"}",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                )
                cfg?.reminderSnoozedDisplay?.let { snoozeDate ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = "Reporté jusqu'au $snoozeDate",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.review,
                            modifier = Modifier.weight(1f),
                        )
                        TextButton(onClick = onResetSnooze) {
                            Text("Réinitialiser", color = palette.accent, fontSize = 12.sp)
                        }
                    }
                }
            }
        }

        // 5. Historique des actions
        item {
            CleanerCard {
                val history = cfg?.actionHistory.orEmpty()
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Historique (${history.size})",
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.textStrong,
                    )
                    if (history.isNotEmpty()) {
                        TextButton(onClick = onClearHistory) {
                            Text("Effacer", color = palette.caution)
                        }
                    }
                }
                if (history.isEmpty()) {
                    Text(
                        text = "Aucune action enregistrée pour le moment.",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.muted,
                    )
                } else {
                    history.take(50).forEachIndexed { idx, entry ->
                        if (idx > 0) {
                            HorizontalDivider(
                                color = palette.borderSubtle,
                                modifier = Modifier.padding(vertical = 8.dp),
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            StatusPill(
                                text = entry.action,
                                fg = palette.accentSoft,
                                bg = palette.selectionBg,
                            )
                            Text(
                                text = entry.timestamp,
                                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                                color = palette.subtle,
                            )
                        }
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = "${entry.processedCount} élément(s) · ${formatBytesUnsigned(entry.freedBytes)}" +
                                if (entry.errorCount > 0UL) " · ${entry.errorCount} échec(s)" else "",
                            style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.Medium),
                            color = palette.textStrong,
                        )
                        Text(
                            text = entry.details,
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.muted,
                        )
                    }
                }
            }
        }

        // Badge Hors ligne
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.Center,
            ) {
                StatusPill(
                    text = "UltimateRustCleaner Android · 100 % local & hors ligne",
                    fg = palette.safe,
                    bg = palette.safeBg,
                )
            }
        }
    }
}

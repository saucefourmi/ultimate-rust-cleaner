package com.saucefourmi.ultimaterustcleaner.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CleaningServices
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.FileCopy
import androidx.compose.material.icons.filled.FolderCopy
import androidx.compose.material.icons.filled.PhotoLibrary
import androidx.compose.material.icons.filled.PieChart
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.saucefourmi.ultimaterustcleaner.ui.components.CleanerCard
import com.saucefourmi.ultimaterustcleaner.ui.components.RiskBadge
import com.saucefourmi.ultimaterustcleaner.ui.components.formatBytes
import com.saucefourmi.ultimaterustcleaner.ui.components.formatBytesUnsigned
import com.saucefourmi.ultimaterustcleaner.ui.theme.LocalCleanerPalette
import com.saucefourmi.ultimaterustcleaner.viewmodel.CleanerUiState
import uniffi.cleaner_android_ffi.FfiReminderStatus
import uniffi.cleaner_android_ffi.FfiRiskLevel
import uniffi.cleaner_android_ffi.FfiTab

@Composable
fun DashboardScreen(
    state: CleanerUiState,
    onAnalyzeNow: () -> Unit,
    onOpenTab: (FfiTab) -> Unit,
    onOpenTrash: () -> Unit,
    onSnoozeReminder: () -> Unit,
    onExplainRisk: (FfiRiskLevel, String) -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val config = state.config
    val summary = state.dashboardSummary
    val lastAction = config?.actionHistory?.firstOrNull()
    val reminderStatus = config?.reminderStatus ?: FfiReminderStatus.NotDue

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // En-tête + bouton Analyser maintenant
        item {
            CleanerCard {
                Text(
                    text = "Bienvenue sur UltimateRustCleaner",
                    style = MaterialTheme.typography.titleLarge,
                    color = palette.textStrong,
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "100 % local sur votre téléphone : aucune donnée envoyée sur Internet, corbeille réversible par défaut.",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                )
                Spacer(modifier = Modifier.height(14.dp))
                Button(
                    onClick = onAnalyzeNow,
                    enabled = !state.isBusy,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp),
                    shape = RoundedCornerShape(12.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.accent,
                        contentColor = palette.onAccent,
                    ),
                ) {
                    Icon(Icons.Default.PlayArrow, contentDescription = null, modifier = Modifier.size(20.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Analyser maintenant", fontWeight = FontWeight.SemiBold)
                }
            }
        }

        // Bannière rappel si dû
        if (reminderStatus !is FfiReminderStatus.NotDue) {
            item {
                val message = when (reminderStatus) {
                    is FfiReminderStatus.DueNeverCleaned ->
                        "Rappel : aucun nettoyage enregistré depuis l'activation du rappel."
                    is FfiReminderStatus.DueAfterDays ->
                        "Rappel : votre dernier nettoyage remonte à ${reminderStatus.days} jour(s). Aucune suppression automatique."
                    is FfiReminderStatus.NotDue -> ""
                }
                CleanerCard(
                    backgroundColor = palette.reviewBg,
                    borderColor = palette.review,
                ) {
                    Text(
                        text = message,
                        style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
                        color = palette.textStrong,
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            onClick = onAnalyzeNow,
                            enabled = !state.isBusy,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = palette.accent,
                                contentColor = palette.onAccent,
                            ),
                        ) {
                            Text("Analyser", fontSize = 13.sp)
                        }
                        OutlinedButton(onClick = onSnoozeReminder) {
                            Text("Dans 3 jours", fontSize = 13.sp)
                        }
                    }
                }
            }
        }

        // Stockage du téléphone
        item {
            Text(
                text = "Espace de stockage",
                style = MaterialTheme.typography.titleMedium,
                color = palette.textStrong,
            )
        }
        items(state.storageVolumes.size) { index ->
            val vol = state.storageVolumes[index]
            val used = (vol.totalBytes - vol.availableBytes).coerceAtLeast(0L)
            val ratio = if (vol.totalBytes > 0L) (used.toFloat() / vol.totalBytes.toFloat()).coerceIn(0f, 1f) else 0f
            val barColor = when {
                ratio > 0.92f -> palette.caution
                ratio > 0.80f -> palette.review
                else -> palette.accent
            }
            CleanerCard {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = vol.name,
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.textStrong,
                    )
                    Text(
                        text = "${(ratio * 100f).toInt()} % utilisé",
                        style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.SemiBold),
                        color = barColor,
                    )
                }
                Spacer(modifier = Modifier.height(6.dp))
                LinearProgressIndicator(
                    progress = { ratio },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(10.dp)
                        .clip(RoundedCornerShape(99.dp)),
                    color = barColor,
                    trackColor = palette.elevated,
                )
                Spacer(modifier = Modifier.height(6.dp))
                Text(
                    text = "${formatBytes(vol.availableBytes)} libre(s) sur ${formatBytes(vol.totalBytes)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                )
            }
        }

        // Espace récupérable + Corbeille locale
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                CleanerCard(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Récupérable",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.muted,
                    )
                    Spacer(modifier = Modifier.height(4.dp))
                    if (summary != null) {
                        Text(
                            text = formatBytesUnsigned(summary.reclaimableBytes),
                            style = MaterialTheme.typography.headlineSmall,
                            color = palette.safe,
                        )
                        Text(
                            text = "${summary.reclaimableCount} élément(s) sûr(s)",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.muted,
                        )
                        Spacer(modifier = Modifier.height(8.dp))
                        OutlinedButton(
                            onClick = { onOpenTab(FfiTab.CLEAN) },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                        ) {
                            Text("Nettoyer", fontSize = 12.sp)
                        }
                    } else {
                        Text(
                            text = "—",
                            style = MaterialTheme.typography.headlineSmall,
                            color = palette.muted,
                        )
                        Text(
                            text = "Appuyez sur Analyser",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.subtle,
                        )
                    }
                }

                CleanerCard(
                    modifier = Modifier
                        .weight(1f)
                        .clickable { onOpenTrash() },
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            imageVector = Icons.Default.DeleteOutline,
                            contentDescription = null,
                            tint = palette.accent,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(modifier = Modifier.width(4.dp))
                        Text(
                            text = "Corbeille locale",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.muted,
                        )
                    }
                    Spacer(modifier = Modifier.height(4.dp))
                    Text(
                        text = formatBytesUnsigned(state.trashTotalBytes),
                        style = MaterialTheme.typography.headlineSmall,
                        color = if (state.trashItems.isEmpty()) palette.muted else palette.review,
                    )
                    Text(
                        text = "${state.trashItems.size} élément(s)",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.muted,
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    OutlinedButton(
                        onClick = onOpenTrash,
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                    ) {
                        Text("Gérer", fontSize = 12.sp)
                    }
                }
            }
        }

        // Dernière action
        item {
            CleanerCard {
                Text(
                    text = "Dernière action enregistrée",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                )
                Spacer(modifier = Modifier.height(4.dp))
                if (lastAction != null) {
                    Text(
                        text = lastAction.action,
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.textStrong,
                    )
                    Text(
                        text = "${lastAction.timestamp} — ${lastAction.processedCount} élément(s), ${formatBytesUnsigned(lastAction.freedBytes)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.muted,
                    )
                } else {
                    Text(
                        text = "Aucune action pour le moment",
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.muted,
                    )
                    Text(
                        text = "Toutes vos opérations seront journalisées localement.",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.subtle,
                    )
                }
            }
        }

        // Légende des risques (cliquables pour explication)
        item {
            CleanerCard {
                Text(
                    text = "Guide rapide des niveaux de risque",
                    style = MaterialTheme.typography.titleMedium,
                    color = palette.textStrong,
                )
                Spacer(modifier = Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    RiskBadge(
                        level = FfiRiskLevel.SAFE,
                        short = true,
                        onClick = {
                            onExplainRisk(
                                FfiRiskLevel.SAFE,
                                "Sans danger : fichiers temporaires, caches de miniatures, téléchargements incomplets ou copies exactes.",
                            )
                        },
                    )
                    RiskBadge(
                        level = FfiRiskLevel.REVIEW,
                        short = true,
                        onClick = {
                            onExplainRisk(
                                FfiRiskLevel.REVIEW,
                                "À vérifier avant de supprimer : photos similaires, vidéos, gros fichiers ou installateurs APK.",
                            )
                        },
                    )
                    RiskBadge(
                        level = FfiRiskLevel.CAUTION,
                        short = true,
                        onClick = {
                            onExplainRisk(
                                FfiRiskLevel.CAUTION,
                                "Prudence maximale : dossiers entiers, bases de données ou suppression définitive.",
                            )
                        },
                    )
                }
                Spacer(modifier = Modifier.height(6.dp))
                Text(
                    text = "Touchez un badge n'importe où dans l'application pour voir son explication.",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                )
            }
        }

        // Accès rapides
        item {
            Text(
                text = "Accès rapide",
                style = MaterialTheme.typography.titleMedium,
                color = palette.textStrong,
            )
        }
        item {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    QuickActionTile(
                        title = "Nettoyage",
                        subtitle = "Caches & temporaires",
                        icon = Icons.Default.CleaningServices,
                        risk = FfiRiskLevel.SAFE,
                        modifier = Modifier.weight(1f),
                        onClick = { onOpenTab(FfiTab.CLEAN) },
                    )
                    QuickActionTile(
                        title = "Doublons",
                        subtitle = "Hash blake3 exact",
                        icon = Icons.Default.FileCopy,
                        risk = FfiRiskLevel.REVIEW,
                        modifier = Modifier.weight(1f),
                        onClick = { onOpenTab(FfiTab.DUPLICATES) },
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    QuickActionTile(
                        title = "Photos similaires",
                        subtitle = "Comparaison locale",
                        icon = Icons.Default.PhotoLibrary,
                        risk = FfiRiskLevel.REVIEW,
                        modifier = Modifier.weight(1f),
                        onClick = { onOpenTab(FfiTab.SIMILAR_PHOTOS) },
                    )
                    QuickActionTile(
                        title = "Disque & Ranger",
                        subtitle = "Graphique & règles",
                        icon = Icons.Default.PieChart,
                        risk = FfiRiskLevel.SAFE,
                        modifier = Modifier.weight(1f),
                        onClick = { onOpenTab(FfiTab.DISK) },
                    )
                }
                QuickActionTile(
                    title = "Ranger un dossier automatiquement",
                    subtitle = "Simulation préalable & annulation persistante en 1 clic",
                    icon = Icons.Default.FolderCopy,
                    risk = FfiRiskLevel.SAFE,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = { onOpenTab(FfiTab.ORGANIZE) },
                )
            }
        }
    }
}

@Composable
private fun QuickActionTile(
    title: String,
    subtitle: String,
    icon: ImageVector,
    risk: FfiRiskLevel,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    CleanerCard(
        modifier = modifier.clickable(onClick = onClick),
        contentPadding = PaddingValues(14.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = palette.accent,
                modifier = Modifier.size(22.dp),
            )
            RiskBadge(level = risk, short = true)
        }
        Spacer(modifier = Modifier.height(8.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            color = palette.textStrong,
        )
        Text(
            text = subtitle,
            style = MaterialTheme.typography.bodySmall,
            color = palette.muted,
        )
    }
}

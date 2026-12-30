package com.saucefourmi.ultimaterustcleaner.ui.screens

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.saucefourmi.ultimaterustcleaner.ui.components.BeginnerTipCard
import com.saucefourmi.ultimaterustcleaner.ui.components.CleanerCard
import com.saucefourmi.ultimaterustcleaner.ui.components.FolderSelectorBar
import com.saucefourmi.ultimaterustcleaner.ui.components.RiskBadge
import com.saucefourmi.ultimaterustcleaner.ui.components.SkippedSummaryCard
import com.saucefourmi.ultimaterustcleaner.ui.theme.LocalCleanerPalette
import com.saucefourmi.ultimaterustcleaner.viewmodel.CleanerUiState
import com.saucefourmi.ultimaterustcleaner.viewmodel.ItemFilterMode
import com.saucefourmi.ultimaterustcleaner.viewmodel.ItemSortField
import com.saucefourmi.ultimaterustcleaner.viewmodel.RiskFilterMode
import uniffi.cleaner_android_ffi.FfiRiskLevel
import uniffi.cleaner_android_ffi.FfiTab

@Composable
fun CleanHubScreen(
    state: CleanerUiState,
    onSelectSubTab: (FfiTab) -> Unit,
    onPickFolder: () -> Unit,
    onUpdateMinMb: (Long) -> Unit,
    onUpdateDays: (Long) -> Unit,
    onAnalyze: () -> Unit,
    onOpenTrash: () -> Unit,
    onSearchChange: (String) -> Unit,
    onFilterChange: (ItemFilterMode) -> Unit,
    onRiskFilterChange: (RiskFilterMode) -> Unit,
    onSortFieldChange: (ItemSortField) -> Unit,
    onToggleSortDir: () -> Unit,
    onToggleItem: (String) -> Unit,
    onCheckSafeOnly: () -> Unit,
    onCheckAll: () -> Unit,
    onUncheckAll: () -> Unit,
    onTrashSelected: () -> Unit,
    onExportCsv: () -> Unit,
    onOpenExternalFile: (String) -> Unit,
    onExplainRisk: (FfiRiskLevel, String) -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val tab = state.cleanSubTab
    val cfg = state.config

    val (title, risk, tip) = when (tab) {
        FfiTab.CLEAN -> Triple(
            "Nettoyage rapide",
            FfiRiskLevel.SAFE,
            "Détecte les téléchargements incomplets, journaux, caches de miniatures (.thumbnails), fichiers temporaires et installateurs APK dans Téléchargements.",
        )
        FfiTab.BIG -> Triple(
            "Gros fichiers",
            FfiRiskLevel.REVIEW,
            "Rien n'est coché automatiquement : vérifiez chaque vidéo ou archive volumineuse avant de la mettre à la corbeille.",
        )
        FfiTab.OLD -> Triple(
            "Fichiers oubliés",
            FfiRiskLevel.REVIEW,
            "Repère les fichiers non modifiés depuis longtemps. En cas de doute, ne cochez pas.",
        )
        else -> Triple(
            "Éléments vides",
            FfiRiskLevel.REVIEW,
            "Repère les fichiers de 0 octet, dossiers vides et liens cassés.",
        )
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // Sélecteur de sous-onglets
        item(key = "clean_subtabs") {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val tabs = listOf(
                    FfiTab.CLEAN to "Rapide",
                    FfiTab.BIG to "Gros fichiers",
                    FfiTab.OLD to "Oubliés",
                    FfiTab.EMPTY to "Vides",
                )
                tabs.forEach { (sub, label) ->
                    FilterChip(
                        selected = tab == sub,
                        onClick = { onSelectSubTab(sub) },
                        enabled = !state.isBusy,
                        label = { Text(label) },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = palette.selectionBg,
                            selectedLabelColor = palette.accentSoft,
                        ),
                    )
                }
            }
        }

        // En-tête + conseil
        item(key = "clean_header") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleLarge,
                        color = palette.textStrong,
                    )
                    RiskBadge(
                        level = risk,
                        short = true,
                        onClick = { onExplainRisk(risk, tip) },
                    )
                }
                BeginnerTipCard(text = tip)
            }
        }

        // Contrôles d'analyse
        item(key = "clean_controls") {
            CleanerCard {
                if (tab != FfiTab.CLEAN) {
                    FolderSelectorBar(
                        currentFolder = state.currentFolder,
                        storageRoot = state.storageRoot,
                        enabled = !state.isBusy,
                        onPickFolder = onPickFolder,
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                }

                if (tab == FfiTab.BIG) {
                    val currentMb = cfg?.minMb?.toLong() ?: 100L
                    Text(
                        text = "Taille minimale : $currentMb Mo",
                        style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                        color = palette.textStrong,
                    )
                    Spacer(modifier = Modifier.height(6.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(25L, 50L, 100L, 250L, 500L, 1000L).forEach { mb ->
                            FilterChip(
                                selected = currentMb == mb,
                                onClick = { onUpdateMinMb(mb) },
                                enabled = !state.isBusy,
                                label = { Text(if (mb >= 1000L) "1 Go" else "$mb Mo", fontSize = 12.sp) },
                                colors = FilterChipDefaults.filterChipColors(
                                    selectedContainerColor = palette.selectionBg,
                                    selectedLabelColor = palette.accentSoft,
                                ),
                            )
                        }
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                }

                if (tab == FfiTab.OLD) {
                    val currentDays = cfg?.days?.toLong() ?: 365L
                    Text(
                        text = "Non modifiés depuis au moins : $currentDays jours",
                        style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                        color = palette.textStrong,
                    )
                    Spacer(modifier = Modifier.height(6.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(30L, 90L, 180L, 365L, 730L).forEach { d ->
                            FilterChip(
                                selected = currentDays == d,
                                onClick = { onUpdateDays(d) },
                                enabled = !state.isBusy,
                                label = { Text("$d j", fontSize = 12.sp) },
                                colors = FilterChipDefaults.filterChipColors(
                                    selectedContainerColor = palette.selectionBg,
                                    selectedLabelColor = palette.accentSoft,
                                ),
                            )
                        }
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Button(
                        onClick = onAnalyze,
                        enabled = !state.isBusy,
                        modifier = Modifier
                            .weight(1f)
                            .height(48.dp),
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = palette.accent,
                            contentColor = palette.onAccent,
                        ),
                    ) {
                        Icon(Icons.Default.Search, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Analyser", fontWeight = FontWeight.SemiBold)
                    }
                    if (tab == FfiTab.CLEAN) {
                        OutlinedButton(
                            onClick = onOpenTrash,
                            enabled = !state.isBusy,
                            modifier = Modifier.height(48.dp),
                            shape = RoundedCornerShape(12.dp),
                        ) {
                            Icon(Icons.Default.DeleteOutline, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(4.dp))
                            Text("Corbeille (${state.trashItems.size})", fontSize = 12.sp)
                        }
                    }
                }
            }
        }

        if (state.skipped.isNotEmpty()) {
            item(key = "clean_skipped") {
                SkippedSummaryCard(skipped = state.skipped, storageRoot = state.storageRoot)
            }
        }

        resultsSection(
            state = state,
            tab = tab,
            onSearchChange = onSearchChange,
            onFilterChange = onFilterChange,
            onRiskFilterChange = onRiskFilterChange,
            onSortFieldChange = onSortFieldChange,
            onToggleSortDir = onToggleSortDir,
            onToggleItem = onToggleItem,
            onCheckSafeOnly = onCheckSafeOnly,
            onCheckAll = onCheckAll,
            onUncheckAll = onUncheckAll,
            onTrashSelected = onTrashSelected,
            onExportCsv = onExportCsv,
            onOpenExternalFile = onOpenExternalFile,
            onExplainRisk = onExplainRisk,
        )
    }
}

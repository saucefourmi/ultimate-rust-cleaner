package com.saucefourmi.ultimaterustcleaner.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.OpenInNew
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.SwapVert
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.saucefourmi.ultimaterustcleaner.ui.components.CleanerCard
import com.saucefourmi.ultimaterustcleaner.ui.components.RiskBadge
import com.saucefourmi.ultimaterustcleaner.ui.components.StatusPill
import com.saucefourmi.ultimaterustcleaner.ui.components.formatBytesUnsigned
import com.saucefourmi.ultimaterustcleaner.ui.components.shortenStoragePath
import com.saucefourmi.ultimaterustcleaner.ui.theme.LocalCleanerPalette
import com.saucefourmi.ultimaterustcleaner.viewmodel.CleanerUiState
import com.saucefourmi.ultimaterustcleaner.viewmodel.ItemFilterMode
import com.saucefourmi.ultimaterustcleaner.viewmodel.ItemSortField
import com.saucefourmi.ultimaterustcleaner.viewmodel.RiskFilterMode
import uniffi.cleaner_android_ffi.FfiItem
import uniffi.cleaner_android_ffi.FfiRiskLevel
import uniffi.cleaner_android_ffi.FfiTab

fun filterAndSortItems(state: CleanerUiState): List<FfiItem> {
    val query = state.searchQuery.trim().lowercase()
    val filtered = state.items.filter { item ->
        val matchesChecked = when (state.filterMode) {
            ItemFilterMode.ALL -> true
            ItemFilterMode.CHECKED -> item.checked
            ItemFilterMode.UNCHECKED -> !item.checked
        }
        val matchesRisk = when (state.riskFilter) {
            RiskFilterMode.ALL -> true
            RiskFilterMode.SAFE -> item.riskLevel == FfiRiskLevel.SAFE
            RiskFilterMode.REVIEW -> item.riskLevel == FfiRiskLevel.REVIEW
            RiskFilterMode.CAUTION -> item.riskLevel == FfiRiskLevel.CAUTION
        }
        val matchesQuery = query.isEmpty() ||
            item.path.lowercase().contains(query) ||
            item.info.lowercase().contains(query)
        matchesChecked && matchesRisk && matchesQuery
    }

    val comparator = when (state.sortField) {
        ItemSortField.SIZE -> compareBy<FfiItem> { it.size }
        ItemSortField.RISK -> compareBy<FfiItem> {
            when (it.riskLevel) {
                FfiRiskLevel.SAFE -> 0
                FfiRiskLevel.REVIEW -> 1
                FfiRiskLevel.CAUTION -> 2
            }
        }.thenBy { it.size }
        ItemSortField.NAME -> compareBy<FfiItem> { it.fileName.lowercase() }
        ItemSortField.DATE -> compareBy<FfiItem> { it.modifiedTs ?: 0L }
    }
    return if (state.sortDesc) {
        filtered.sortedWith(comparator.reversed())
    } else {
        filtered.sortedWith(comparator)
    }
}

@OptIn(ExperimentalLayoutApi::class)
fun LazyListScope.resultsSection(
    state: CleanerUiState,
    tab: FfiTab,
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
    onOpenDiskFolder: ((String) -> Unit)? = null,
    onOpenExternalFile: (String) -> Unit,
    onExplainRisk: (FfiRiskLevel, String) -> Unit,
) {
    if (state.items.isEmpty()) {
        item(key = "empty_results") {
            val palette = LocalCleanerPalette.current
            CleanerCard {
                Text(
                    text = state.statusMessage.ifBlank { "Aucun résultat pour le moment. Appuyez sur « Analyser »." },
                    style = MaterialTheme.typography.bodyMedium,
                    color = palette.muted,
                )
            }
        }
        return
    }

    val safeCount = state.items.count { it.riskLevel == FfiRiskLevel.SAFE }
    val reviewCount = state.items.count { it.riskLevel == FfiRiskLevel.REVIEW }
    val cautionCount = state.items.count { it.riskLevel == FfiRiskLevel.CAUTION }
    val selectedCount = state.selectedItems.size
    val visibleItems = filterAndSortItems(state)

    // Barre sélection & actions rapides
    item(key = "selection_actions") {
        val palette = LocalCleanerPalette.current
        CleanerCard(contentPadding = PaddingValues(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                StatusPill(
                    text = "Sélection : $selectedCount · ${formatBytesUnsigned(state.selectedBytes)}",
                    fg = palette.accentSoft,
                    bg = palette.selectionBg,
                )
                IconButton(
                    onClick = onExportCsv,
                    enabled = !state.isBusy,
                ) {
                    Icon(
                        imageVector = Icons.Default.Share,
                        contentDescription = "Exporter en CSV",
                        tint = palette.accent,
                    )
                }
            }
            Spacer(modifier = Modifier.height(8.dp))
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (safeCount > 0) {
                    OutlinedButton(
                        onClick = onCheckSafeOnly,
                        enabled = !state.isBusy,
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                    ) {
                        Text("Cocher faciles ($safeCount)", fontSize = 12.sp, color = palette.safe)
                    }
                }
                if (tab != FfiTab.DUPLICATES && tab != FfiTab.SIMILAR_PHOTOS) {
                    OutlinedButton(
                        onClick = onCheckAll,
                        enabled = !state.isBusy,
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                    ) {
                        Text("Tout cocher", fontSize = 12.sp)
                    }
                }
                OutlinedButton(
                    onClick = onUncheckAll,
                    enabled = !state.isBusy && selectedCount > 0,
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                ) {
                    Text("Tout décocher", fontSize = 12.sp)
                }
            }
            Spacer(modifier = Modifier.height(10.dp))
            Button(
                onClick = onTrashSelected,
                enabled = !state.isBusy && selectedCount > 0,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp),
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = palette.accent,
                    contentColor = palette.onAccent,
                ),
            ) {
                Icon(Icons.Default.DeleteOutline, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(modifier = Modifier.width(6.dp))
                Text(
                    text = "Mettre à la corbeille ($selectedCount · ${formatBytesUnsigned(state.selectedBytes)})",
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }

    // Recherche, filtres et tri
    item(key = "filters_bar") {
        val palette = LocalCleanerPalette.current
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = state.searchQuery,
                onValueChange = onSearchChange,
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
                placeholder = { Text("Filtrer par nom, dossier ou info…") },
                leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                trailingIcon = {
                    if (state.searchQuery.isNotEmpty()) {
                        IconButton(onClick = { onSearchChange("") }) {
                            Icon(Icons.Default.Close, contentDescription = "Effacer")
                        }
                    }
                },
                shape = RoundedCornerShape(12.dp),
            )

            // Filtres de risque
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                val riskOptions = listOf(
                    RiskFilterMode.ALL to "Tous (${state.items.size})",
                    RiskFilterMode.SAFE to "Facile ($safeCount)",
                    RiskFilterMode.REVIEW to "Moyen ($reviewCount)",
                    RiskFilterMode.CAUTION to "Dangereux ($cautionCount)",
                )
                riskOptions.forEach { (mode, label) ->
                    FilterChip(
                        selected = state.riskFilter == mode,
                        onClick = { onRiskFilterChange(mode) },
                        label = { Text(label, fontSize = 12.sp) },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = palette.selectionBg,
                            selectedLabelColor = palette.accentSoft,
                        ),
                    )
                }
            }

            // Filtre cochés + tri
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ItemFilterMode.entries.forEach { mode ->
                    FilterChip(
                        selected = state.filterMode == mode,
                        onClick = { onFilterChange(mode) },
                        label = { Text(mode.label, fontSize = 12.sp) },
                    )
                }
                Spacer(modifier = Modifier.width(6.dp))
                ItemSortField.entries.forEach { field ->
                    val selected = state.sortField == field
                    FilterChip(
                        selected = selected,
                        onClick = {
                            if (selected) onToggleSortDir() else onSortFieldChange(field)
                        },
                        label = {
                            val dir = if (selected) if (state.sortDesc) " ↓" else " ↑" else ""
                            Text("${field.label}$dir", fontSize = 12.sp)
                        },
                        leadingIcon = if (selected) {
                            { Icon(Icons.Default.SwapVert, contentDescription = null, modifier = Modifier.size(14.dp)) }
                        } else {
                            null
                        },
                    )
                }
            }
        }
    }

    if (visibleItems.isEmpty()) {
        item(key = "no_filtered_match") {
            val palette = LocalCleanerPalette.current
            CleanerCard {
                Text(
                    text = "Aucun élément ne correspond à votre recherche ou filtre.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = palette.muted,
                )
            }
        }
    } else {
        items(visibleItems, key = { it.path }) { item ->
            ResultItemCard(
                item = item,
                tab = tab,
                storageRoot = state.storageRoot,
                enabled = !state.isBusy,
                onToggle = { onToggleItem(item.path) },
                onOpenDiskFolder = if (tab == FfiTab.DISK && item.info == "Dossier" && onOpenDiskFolder != null) {
                    { onOpenDiskFolder(item.path) }
                } else {
                    null
                },
                onOpenExternal = if (item.info != "Dossier") {
                    { onOpenExternalFile(item.path) }
                } else {
                    null
                },
                onExplainRisk = { onExplainRisk(item.riskLevel, item.riskReason) },
            )
        }
    }
}

@Composable
private fun ResultItemCard(
    item: FfiItem,
    tab: FfiTab,
    storageRoot: String,
    enabled: Boolean,
    onToggle: () -> Unit,
    onOpenDiskFolder: (() -> Unit)?,
    onOpenExternal: (() -> Unit)?,
    onExplainRisk: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    CleanerCard(
        modifier = Modifier.clickable(enabled = enabled, onClick = onToggle),
        borderColor = if (item.checked) palette.accent.copy(alpha = 0.7f) else palette.borderSubtle,
        contentPadding = PaddingValues(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Checkbox(
                checked = item.checked,
                onCheckedChange = { if (enabled) onToggle() },
                enabled = enabled,
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = item.fileName,
                    style = MaterialTheme.typography.titleMedium,
                    color = palette.textStrong,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = shortenStoragePath(item.parentDir, storageRoot),
                    style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                    color = palette.muted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                text = item.humanSize,
                style = MaterialTheme.typography.bodyMedium.copy(
                    fontFamily = FontFamily.Monospace,
                    fontWeight = FontWeight.SemiBold,
                ),
                color = palette.textStrong,
            )
        }
        Spacer(modifier = Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.weight(1f),
            ) {
                RiskBadge(level = item.riskLevel, short = true, onClick = onExplainRisk)
                val (infoFg, infoBg) = when {
                    item.info.contains("à garder") -> palette.safe to palette.safeBg
                    item.info.contains("copie") || item.info.contains("APK") -> palette.review to palette.reviewBg
                    else -> palette.text to palette.elevated
                }
                StatusPill(text = item.info, fg = infoFg, bg = infoBg, onClick = onExplainRisk)
                if (item.modifiedDisplay != "—") {
                    Text(
                        text = item.modifiedDisplay,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.subtle,
                    )
                }
            }
            if (onOpenDiskFolder != null) {
                OutlinedButton(
                    onClick = onOpenDiskFolder,
                    enabled = enabled,
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                ) {
                    Icon(Icons.Default.FolderOpen, contentDescription = null, modifier = Modifier.size(15.dp))
                    Spacer(modifier = Modifier.width(4.dp))
                    Text("Ouvrir", fontSize = 12.sp)
                }
            } else if (onOpenExternal != null && tab != FfiTab.EMPTY) {
                IconButton(onClick = onOpenExternal, enabled = enabled) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.OpenInNew,
                        contentDescription = "Ouvrir le fichier",
                        tint = palette.muted,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }
    }
}

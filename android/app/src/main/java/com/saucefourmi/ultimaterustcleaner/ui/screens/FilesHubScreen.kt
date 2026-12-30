package com.saucefourmi.ultimaterustcleaner.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.saucefourmi.ultimaterustcleaner.ui.components.BeginnerTipCard
import com.saucefourmi.ultimaterustcleaner.ui.components.CleanerCard
import com.saucefourmi.ultimaterustcleaner.ui.components.FolderSelectorBar
import com.saucefourmi.ultimaterustcleaner.ui.components.RiskBadge
import com.saucefourmi.ultimaterustcleaner.ui.components.SkippedSummaryCard
import com.saucefourmi.ultimaterustcleaner.ui.components.StatusPill
import com.saucefourmi.ultimaterustcleaner.ui.components.formatBytesUnsigned
import com.saucefourmi.ultimaterustcleaner.ui.components.shortenStoragePath
import com.saucefourmi.ultimaterustcleaner.ui.theme.LocalCleanerPalette
import com.saucefourmi.ultimaterustcleaner.viewmodel.CleanerUiState
import com.saucefourmi.ultimaterustcleaner.viewmodel.ItemFilterMode
import com.saucefourmi.ultimaterustcleaner.viewmodel.ItemSortField
import com.saucefourmi.ultimaterustcleaner.viewmodel.RiskFilterMode
import uniffi.cleaner_android_ffi.FfiCustomRule
import uniffi.cleaner_android_ffi.FfiItem
import uniffi.cleaner_android_ffi.FfiRiskLevel
import uniffi.cleaner_android_ffi.FfiTab
import java.util.Locale

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FilesHubScreen(
    state: CleanerUiState,
    onSelectSubTab: (FfiTab) -> Unit,
    onPickFolder: () -> Unit,
    onAnalyze: () -> Unit,
    onNavigateDiskFolder: (String) -> Unit,
    onNavigateParent: () -> Unit,
    onUpdateByMonth: (Boolean) -> Unit,
    onUpsertRule: (FfiCustomRule) -> Unit,
    onDeleteRule: (ULong) -> Unit,
    onToggleRule: (ULong, Boolean) -> Unit,
    onApplyOrganize: () -> Unit,
    onUndoLastOrganize: () -> Unit,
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
    val tab = state.filesSubTab
    val cfg = state.config
    var showAddRuleSheet by remember { mutableStateOf(false) }

    val tip = if (tab == FfiTab.DISK) {
        "Visualisez ce qui prend le plus de place. Touchez un segment ou un dossier pour descendre dedans au lieu de supprimer un dossier entier."
    } else {
        "Ne supprime aucun fichier : simulez d'abord le classement par catégorie ou règles personnalisées, puis annulez en 1 clic si besoin."
    }

    if (showAddRuleSheet) {
        AddCustomRuleSheet(
            onDismiss = { showAddRuleSheet = false },
            onSave = { rule ->
                onUpsertRule(rule)
                showAddRuleSheet = false
            },
        )
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(key = "files_subtabs") {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(
                    FfiTab.DISK to "Analyse du disque",
                    FfiTab.ORGANIZE to "Rangement",
                ).forEach { (sub, label) ->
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

        item(key = "files_header") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (tab == FfiTab.DISK) "Analyse du disque" else "Rangement automatique",
                        style = MaterialTheme.typography.titleLarge,
                        color = palette.textStrong,
                    )
                    RiskBadge(
                        level = FfiRiskLevel.SAFE,
                        short = true,
                        onClick = { onExplainRisk(FfiRiskLevel.SAFE, tip) },
                    )
                }
                BeginnerTipCard(text = tip)
            }
        }

        if (tab == FfiTab.DISK) {
            item(key = "disk_controls") {
                CleanerCard {
                    FolderSelectorBar(
                        currentFolder = state.currentFolder,
                        storageRoot = state.storageRoot,
                        enabled = !state.isBusy,
                        onPickFolder = onPickFolder,
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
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
                        val canGoUp = state.currentFolder.length > state.storageRoot.length
                        OutlinedButton(
                            onClick = onNavigateParent,
                            enabled = !state.isBusy && canGoUp,
                            modifier = Modifier.height(48.dp),
                            shape = RoundedCornerShape(12.dp),
                        ) {
                            Icon(Icons.Default.ArrowUpward, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(4.dp))
                            Text("Parent", fontSize = 13.sp)
                        }
                    }
                }
            }

            // Fil d'Ariane + Graphique disque interactif
            if (state.items.isNotEmpty()) {
                item(key = "disk_chart") {
                    DiskBreakdownCard(
                        currentFolder = state.currentFolder,
                        storageRoot = state.storageRoot,
                        items = state.items,
                        enabled = !state.isBusy,
                        onOpenFolder = onNavigateDiskFolder,
                    )
                }
            }

            if (state.skipped.isNotEmpty()) {
                item(key = "disk_skipped") {
                    SkippedSummaryCard(skipped = state.skipped, storageRoot = state.storageRoot)
                }
            }

            resultsSection(
                state = state,
                tab = FfiTab.DISK,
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
                onOpenDiskFolder = onNavigateDiskFolder,
                onOpenExternalFile = onOpenExternalFile,
                onExplainRisk = onExplainRisk,
            )
        } else {
            // === RANGEMENT ===
            item(key = "org_controls") {
                val lastUndo = cfg?.undoBatches?.firstOrNull()
                CleanerCard {
                    FolderSelectorBar(
                        currentFolder = state.currentFolder,
                        storageRoot = state.storageRoot,
                        enabled = !state.isBusy,
                        onPickFolder = onPickFolder,
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Trier aussi par mois (AAAA-MM)",
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.textStrong,
                        )
                        Switch(
                            checked = cfg?.byMonth == true,
                            onCheckedChange = onUpdateByMonth,
                            enabled = !state.isBusy,
                        )
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                    Button(
                        onClick = onAnalyze,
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
                        Icon(Icons.Default.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Simuler le rangement", fontWeight = FontWeight.SemiBold)
                    }
                    if (lastUndo != null) {
                        Spacer(modifier = Modifier.height(8.dp))
                        OutlinedButton(
                            onClick = onUndoLastOrganize,
                            enabled = !state.isBusy,
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(46.dp),
                            shape = RoundedCornerShape(12.dp),
                        ) {
                            Icon(Icons.AutoMirrored.Filled.Undo, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(6.dp))
                            Text(
                                text = "Annuler le dernier (${lastUndo.timestamp} · ${lastUndo.moveCount} fich.)",
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }

            // Règles personnalisées
            item(key = "org_rules") {
                val rules = cfg?.customRules.orEmpty()
                CleanerCard {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Règles personnalisées (${rules.size})",
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.textStrong,
                        )
                        OutlinedButton(
                            onClick = { showAddRuleSheet = true },
                            enabled = !state.isBusy,
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                        ) {
                            Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(modifier = Modifier.width(4.dp))
                            Text("Ajouter", fontSize = 12.sp)
                        }
                    }
                    Spacer(modifier = Modifier.height(4.dp))
                    Text(
                        text = "Testées de haut en bas avant le classement par catégorie par défaut.",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.muted,
                    )
                    if (rules.isNotEmpty()) {
                        Spacer(modifier = Modifier.height(8.dp))
                        rules.forEachIndexed { idx, rule ->
                            if (idx > 0) {
                                HorizontalDivider(color = palette.borderSubtle, modifier = Modifier.padding(vertical = 6.dp))
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Checkbox(
                                    checked = rule.enabled,
                                    onCheckedChange = { onToggleRule(rule.id, it) },
                                    enabled = !state.isBusy,
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = rule.name,
                                        style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
                                        color = palette.textStrong,
                                    )
                                    FlowRow(
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        verticalArrangement = Arrangement.spacedBy(4.dp),
                                    ) {
                                        if (rule.extensions.isNotEmpty()) {
                                            StatusPill(
                                                text = "ext: ${rule.extensions.joinToString(", ")}",
                                                fg = palette.accentSoft,
                                                bg = palette.selectionBg,
                                            )
                                        }
                                        if (rule.nameContains.isNotBlank()) {
                                            StatusPill(
                                                text = "«${rule.nameContains}»",
                                                fg = palette.review,
                                                bg = palette.reviewBg,
                                            )
                                        }
                                        val monthTxt = if (rule.byMonth) " (mois)" else ""
                                        StatusPill(
                                            text = "→ ${rule.targetFolder}$monthTxt",
                                            fg = palette.safe,
                                            bg = palette.safeBg,
                                        )
                                    }
                                }
                                IconButton(
                                    onClick = { onDeleteRule(rule.id) },
                                    enabled = !state.isBusy,
                                ) {
                                    Icon(Icons.Default.Delete, contentDescription = "Supprimer", tint = palette.caution)
                                }
                            }
                        }
                    }
                }
            }

            if (state.skipped.isNotEmpty()) {
                item(key = "org_skipped") {
                    SkippedSummaryCard(skipped = state.skipped, storageRoot = state.storageRoot)
                }
            }

            if (state.items.isEmpty()) {
                item(key = "org_empty") {
                    CleanerCard {
                        Text(
                            text = "Aucun aperçu pour le moment. Appuyez sur « Simuler le rangement » pour vérifier chaque déplacement avant validation.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.muted,
                        )
                    }
                }
            } else {
                val selectedCount = state.selectedItems.size
                item(key = "org_sim_bar") {
                    CleanerCard(contentPadding = PaddingValues(14.dp)) {
                        StatusPill(
                            text = "Simulation : $selectedCount fichier(s) à déplacer · ${formatBytesUnsigned(state.selectedBytes)}",
                            fg = palette.safe,
                            bg = palette.safeBg,
                        )
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = "Aucun fichier n'a encore été déplacé.",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.muted,
                        )
                        Spacer(modifier = Modifier.height(8.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedButton(
                                onClick = onCheckAll,
                                enabled = !state.isBusy,
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                            ) {
                                Text("Tout cocher", fontSize = 12.sp)
                            }
                            OutlinedButton(
                                onClick = onUncheckAll,
                                enabled = !state.isBusy,
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                            ) {
                                Text("Tout décocher", fontSize = 12.sp)
                            }
                        }
                        Spacer(modifier = Modifier.height(10.dp))
                        Button(
                            onClick = onApplyOrganize,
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
                            Text("Appliquer le rangement ($selectedCount)", fontWeight = FontWeight.SemiBold)
                        }
                    }
                }

                items(state.items, key = { it.path }) { item ->
                    val relTarget = item.targetPreview
                        ?.removePrefix(state.currentFolder.trimEnd('/') + "/")
                        ?: item.info
                    CleanerCard(
                        modifier = Modifier.clickable(enabled = !state.isBusy) { onToggleItem(item.path) },
                        borderColor = if (item.checked) palette.safe.copy(alpha = 0.7f) else palette.borderSubtle,
                        contentPadding = PaddingValues(12.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Checkbox(
                                checked = item.checked,
                                onCheckedChange = { onToggleItem(item.path) },
                                enabled = !state.isBusy,
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = item.fileName,
                                    style = MaterialTheme.typography.titleMedium,
                                    color = palette.textStrong,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Icon(
                                        imageVector = Icons.AutoMirrored.Filled.ArrowForward,
                                        contentDescription = null,
                                        tint = palette.accent,
                                        modifier = Modifier.size(14.dp),
                                    )
                                    Spacer(modifier = Modifier.width(4.dp))
                                    StatusPill(
                                        text = relTarget,
                                        fg = palette.safe,
                                        bg = palette.safeBg,
                                    )
                                }
                            }
                            Text(
                                text = item.humanSize,
                                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                                color = palette.muted,
                            )
                        }
                    }
                }
            }
        }
    }
}

private data class DiskSegment(
    val name: String,
    val size: ULong,
    val isDir: Boolean,
    val path: String?,
    val color: Color,
)

@Composable
private fun DiskBreakdownCard(
    currentFolder: String,
    storageRoot: String,
    items: List<FfiItem>,
    enabled: Boolean,
    onOpenFolder: (String) -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val sorted = remember(items) { items.sortedByDescending { it.size } }
    val totalBytes = remember(sorted) { sorted.fold(0UL) { acc, i -> acc + i.size } }
    if (totalBytes == 0UL) return

    val colors = palette.chartColors
    val topCount = minOf(8, sorted.size)
    val segments = buildList {
        var topSum = 0UL
        for (i in 0 until topCount) {
            val item = sorted[i]
            topSum += item.size
            val isDir = item.info == "Dossier"
            add(
                DiskSegment(
                    name = item.fileName,
                    size = item.size,
                    isDir = isDir,
                    path = if (isDir) item.path else null,
                    color = colors[i],
                ),
            )
        }
        if (sorted.size > topCount && totalBytes > topSum) {
            add(
                DiskSegment(
                    name = "Autres (${sorted.size - topCount})",
                    size = totalBytes - topSum,
                    isDir = false,
                    path = null,
                    color = colors[8],
                ),
            )
        }
    }

    // Fil d'Ariane cliquable
    val crumbs = remember(currentFolder, storageRoot) {
        val list = mutableListOf<Pair<String, String>>()
        val rootNorm = storageRoot.trimEnd('/')
        list.add("Stockage" to rootNorm)
        if (currentFolder.startsWith("$rootNorm/")) {
            val rel = currentFolder.removePrefix("$rootNorm/")
            var acc = rootNorm
            rel.split('/').filter { it.isNotEmpty() }.forEach { part ->
                acc = "$acc/$part"
                list.add(part to acc)
            }
        }
        list
    }

    CleanerCard {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            crumbs.forEachIndexed { idx, (label, path) ->
                if (idx > 0) {
                    Text(" › ", color = palette.subtle, fontSize = 13.sp)
                }
                val isLast = idx == crumbs.lastIndex
                Text(
                    text = label,
                    color = if (isLast) palette.accent else palette.text,
                    fontWeight = if (isLast) FontWeight.SemiBold else FontWeight.Normal,
                    fontSize = 13.sp,
                    modifier = if (!isLast && enabled) {
                        Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .clickable { onOpenFolder(path) }
                            .padding(horizontal = 4.dp, vertical = 2.dp)
                    } else {
                        Modifier.padding(horizontal = 4.dp, vertical = 2.dp)
                    },
                )
            }
        }

        Spacer(modifier = Modifier.height(10.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Répartition de l'espace",
                style = MaterialTheme.typography.titleMedium,
                color = palette.textStrong,
            )
            Text(
                text = "Total : ${formatBytesUnsigned(totalBytes)}",
                style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
                color = palette.accent,
            )
        }

        Spacer(modifier = Modifier.height(8.dp))

        // Barre empilée proportionnelle tactile
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(26.dp)
                .clip(RoundedCornerShape(9.dp))
                .background(palette.bg),
        ) {
            val totalFloat = totalBytes.toDouble().coerceAtLeast(1.0)
            segments.forEach { seg ->
                val weight = (seg.size.toDouble() / totalFloat).toFloat()
                if (weight > 0.008f) {
                    Box(
                        modifier = Modifier
                            .weight(weight)
                            .fillMaxHeight()
                            .background(seg.color)
                            .let { mod ->
                                if (seg.path != null && enabled) {
                                    mod.clickable { onOpenFolder(seg.path) }
                                } else {
                                    mod
                                }
                            },
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(12.dp))

        // Légende proportionnelle tactile
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val totalFloat = totalBytes.toDouble().coerceAtLeast(1.0)
            segments.forEach { seg ->
                val ratio = (seg.size.toDouble() / totalFloat).toFloat().coerceIn(0f, 1f)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .let { mod ->
                            if (seg.path != null && enabled) {
                                mod.clickable { onOpenFolder(seg.path) }
                            } else {
                                mod
                            }
                        }
                        .padding(vertical = 2.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(10.dp)
                                .clip(RoundedCornerShape(3.dp))
                                .background(seg.color),
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = if (seg.isDir) "${seg.name}/" else seg.name,
                            style = MaterialTheme.typography.bodySmall.copy(
                                fontWeight = if (seg.isDir) FontWeight.SemiBold else FontWeight.Normal,
                            ),
                            color = if (seg.isDir) palette.accentSoft else palette.text,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = "${formatBytesUnsigned(seg.size)} (${String.format(Locale.FRANCE, "%.1f", ratio * 100f)}%)",
                            style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                            color = palette.muted,
                        )
                    }
                    Spacer(modifier = Modifier.height(3.dp))
                    LinearProgressIndicator(
                        progress = { ratio },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(5.dp)
                            .clip(RoundedCornerShape(99.dp)),
                        color = seg.color,
                        trackColor = palette.elevated,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AddCustomRuleSheet(
    onDismiss: () -> Unit,
    onSave: (FfiCustomRule) -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var name by remember { mutableStateOf("") }
    var extensions by remember { mutableStateOf("") }
    var contains by remember { mutableStateOf("") }
    var target by remember { mutableStateOf("") }
    var byMonth by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = palette.card,
        contentColor = palette.text,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = "Nouvelle règle de rangement",
                style = MaterialTheme.typography.titleLarge,
                color = palette.textStrong,
            )
            OutlinedTextField(
                value = name,
                onValueChange = { name = it },
                label = { Text("Nom de la règle") },
                placeholder = { Text("Ex : Factures") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = extensions,
                onValueChange = { extensions = it },
                label = { Text("Extensions (séparées par des virgules)") },
                placeholder = { Text("Ex : pdf, docx") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = contains,
                onValueChange = { contains = it },
                label = { Text("Mot-clé dans le nom (optionnel)") },
                placeholder = { Text("Ex : facture") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = target,
                onValueChange = { target = it },
                label = { Text("Sous-dossier cible") },
                placeholder = { Text("Ex : Documents/Factures") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Classer aussi par mois (AAAA-MM)", color = palette.textStrong)
                Switch(checked = byMonth, onCheckedChange = { byMonth = it })
            }
            error?.let {
                Text(it, color = palette.caution, style = MaterialTheme.typography.bodySmall)
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                OutlinedButton(
                    onClick = onDismiss,
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp),
                ) {
                    Text("Annuler")
                }
                Button(
                    onClick = {
                        val exts = extensions
                            .split(',', ';', ' ')
                            .map { it.trim().trimStart('.').lowercase() }
                            .filter { it.isNotEmpty() }
                        val needle = contains.trim()
                        val dest = target.trim()
                        when {
                            exts.isEmpty() && needle.isEmpty() ->
                                error = "Indiquez au moins une extension ou un mot-clé."
                            dest.isEmpty() ->
                                error = "Indiquez un sous-dossier cible."
                            else -> onSave(
                                FfiCustomRule(
                                    id = 0UL,
                                    name = name.trim().ifEmpty { dest },
                                    enabled = true,
                                    extensions = exts,
                                    nameContains = needle,
                                    targetFolder = dest,
                                    byMonth = byMonth,
                                ),
                            )
                        }
                    },
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.accent,
                        contentColor = palette.onAccent,
                    ),
                ) {
                    Text("Enregistrer", fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

package com.saucefourmi.ultimaterustcleaner.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.ZoomIn
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import coil.compose.AsyncImage
import coil.request.ImageRequest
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
import uniffi.cleaner_android_ffi.FfiItem
import uniffi.cleaner_android_ffi.FfiRiskLevel
import uniffi.cleaner_android_ffi.FfiTab
import java.io.File
import kotlin.math.roundToInt

@Composable
fun MediaHubScreen(
    state: CleanerUiState,
    onSelectSubTab: (FfiTab) -> Unit,
    onPickFolder: () -> Unit,
    onUpdateSimilarityThreshold: (Int) -> Unit,
    onAnalyze: () -> Unit,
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
    onPreviewPhoto: (FfiItem) -> Unit,
    onExplainRisk: (FfiRiskLevel, String) -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val tab = state.mediaSubTab
    val threshold = (state.config?.similarThreshold ?: 8U).toInt()

    val tip = if (tab == FfiTab.DUPLICATES) {
        "Analyse en 3 étapes (taille, hash partiel puis hash complet blake3). Au moins 1 exemplaire par groupe reste obligatoirement conservé."
    } else {
        "Détection 100 % locale de photos visuellement proches. Touchez une photo pour zoomer ; la meilleure résolution est conservée par défaut."
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // Sous-onglets Médias
        item(key = "media_subtabs") {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(
                    FfiTab.DUPLICATES to "Doublons exacts",
                    FfiTab.SIMILAR_PHOTOS to "Photos similaires",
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

        item(key = "media_header") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (tab == FfiTab.DUPLICATES) "Doublons exacts" else "Photos similaires",
                        style = MaterialTheme.typography.titleLarge,
                        color = palette.textStrong,
                    )
                    RiskBadge(
                        level = FfiRiskLevel.REVIEW,
                        short = true,
                        onClick = { onExplainRisk(FfiRiskLevel.REVIEW, tip) },
                    )
                }
                BeginnerTipCard(text = tip)
            }
        }

        item(key = "media_controls") {
            CleanerCard {
                FolderSelectorBar(
                    currentFolder = state.currentFolder,
                    storageRoot = state.storageRoot,
                    enabled = !state.isBusy,
                    onPickFolder = onPickFolder,
                )
                if (tab == FfiTab.SIMILAR_PHOTOS) {
                    Spacer(modifier = Modifier.height(10.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Sensibilité visuelle (diff. max)",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.muted,
                        )
                        Text(
                            text = "$threshold / 20",
                            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
                            color = palette.accent,
                        )
                    }
                    Slider(
                        value = threshold.toFloat(),
                        onValueChange = { onUpdateSimilarityThreshold(it.roundToInt()) },
                        valueRange = 0f..20f,
                        steps = 19,
                        enabled = !state.isBusy,
                        colors = SliderDefaults.colors(
                            thumbColor = palette.accent,
                            activeTrackColor = palette.accent,
                        ),
                    )
                    Text(
                        text = "0 = quasi identiques · 8 = équilibré · 15+ = très tolérant",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.subtle,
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
                    Icon(Icons.Default.Search, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Analyser", fontWeight = FontWeight.SemiBold)
                }
            }
        }

        if (state.skipped.isNotEmpty()) {
            item(key = "media_skipped") {
                SkippedSummaryCard(skipped = state.skipped, storageRoot = state.storageRoot)
            }
        }

        if (tab == FfiTab.DUPLICATES) {
            resultsSection(
                state = state,
                tab = FfiTab.DUPLICATES,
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
        } else {
            // Vue comparateur de photos similaires par groupe
            if (state.items.isEmpty()) {
                item(key = "similar_empty") {
                    CleanerCard {
                        Text(
                            text = state.statusMessage.ifBlank {
                                "Aucune photo similaire affichée. Choisissez par exemple DCIM ou Pictures puis appuyez sur « Analyser »."
                            },
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.muted,
                        )
                    }
                }
            } else {
                val selectedCount = state.selectedItems.size
                item(key = "similar_action_bar") {
                    CleanerCard(contentPadding = PaddingValues(14.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            StatusPill(
                                text = "Sélection : $selectedCount photo(s) · ${formatBytesUnsigned(state.selectedBytes)}",
                                fg = palette.accentSoft,
                                bg = palette.selectionBg,
                            )
                            IconButton(onClick = onExportCsv, enabled = !state.isBusy) {
                                Icon(Icons.Default.Share, contentDescription = "Exporter CSV", tint = palette.accent)
                            }
                        }
                        Spacer(modifier = Modifier.height(8.dp))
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
                                text = "Mettre $selectedCount photo(s) à la corbeille",
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }

                val groups = state.items.groupBy { it.groupId ?: 0U }.toList()
                items(groups, key = { (gid, _) -> "group_$gid" }) { (gid, groupItems) ->
                    val checkedInGroup = groupItems.count { it.checked }
                    CleanerCard(contentPadding = PaddingValues(14.dp)) {
                        Text(
                            text = "Groupe $gid — ${groupItems.size} photos",
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.textStrong,
                        )
                        Text(
                            text = "Faites défiler pour comparer · au moins 1 photo reste protégée",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.muted,
                        )
                        Spacer(modifier = Modifier.height(10.dp))
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            items(groupItems, key = { it.path }) { photo ->
                                val isLastSurvivor = !photo.checked && checkedInGroup + 1 >= groupItems.size
                                SimilarPhotoCard(
                                    item = photo,
                                    isLastSurvivor = isLastSurvivor,
                                    enabled = !state.isBusy,
                                    onToggle = { onToggleItem(photo.path) },
                                    onPreview = { onPreviewPhoto(photo) },
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SimilarPhotoCard(
    item: FfiItem,
    isLastSurvivor: Boolean,
    enabled: Boolean,
    onToggle: () -> Unit,
    onPreview: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val context = LocalContext.current
    val borderColor = if (item.checked) palette.review else palette.safe

    Surface(
        modifier = Modifier.width(196.dp),
        shape = RoundedCornerShape(14.dp),
        color = palette.bg,
        border = BorderStroke(1.5.dp, borderColor),
    ) {
        Column(modifier = Modifier.padding(10.dp)) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(145.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(palette.elevated)
                    .clickable(onClick = onPreview),
            ) {
                AsyncImage(
                    model = ImageRequest.Builder(context)
                        .data(File(item.path))
                        .crossfade(true)
                        .size(420)
                        .build(),
                    contentDescription = item.fileName,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
                Surface(
                    shape = RoundedCornerShape(99.dp),
                    color = Color.Black.copy(alpha = 0.55f),
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(6.dp),
                ) {
                    Icon(
                        imageVector = Icons.Default.ZoomIn,
                        contentDescription = "Zoomer",
                        tint = Color.White,
                        modifier = Modifier
                            .padding(4.dp)
                            .size(16.dp),
                    )
                }
            }
            Spacer(modifier = Modifier.height(8.dp))
            if (item.checked) {
                val dist = item.similarityDistance ?: 0U
                StatusPill(
                    text = "À supprimer (diff. $dist)",
                    fg = palette.review,
                    bg = palette.reviewBg,
                )
            } else {
                StatusPill(
                    text = "À conserver",
                    fg = palette.safe,
                    bg = palette.safeBg,
                )
            }
            Spacer(modifier = Modifier.height(4.dp))
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(enabled = enabled && !isLastSurvivor, onClick = onToggle),
            ) {
                Checkbox(
                    checked = item.checked,
                    onCheckedChange = { onToggle() },
                    enabled = enabled && !isLastSurvivor,
                )
                Text(
                    text = if (isLastSurvivor) "Protégée" else "Corbeille",
                    style = MaterialTheme.typography.bodySmall,
                    color = if (isLastSurvivor) palette.subtle else palette.text,
                )
            }
            val dims = if (item.width != null && item.height != null) {
                "${item.width}×${item.height} px · ${item.humanSize}"
            } else {
                item.humanSize
            }
            Text(
                text = dims,
                style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.Medium),
                color = palette.textStrong,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = item.modifiedDisplay,
                style = MaterialTheme.typography.bodySmall,
                color = palette.muted,
            )
            Text(
                text = item.fileName,
                style = MaterialTheme.typography.bodySmall,
                color = palette.subtle,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
fun FullScreenPhotoDialog(
    item: FfiItem,
    storageRoot: String,
    onDismiss: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val context = LocalContext.current
    var scale by remember(item.path) { mutableFloatStateOf(1f) }
    var offset by remember(item.path) { mutableStateOf(Offset.Zero) }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.94f)),
        ) {
            AsyncImage(
                model = ImageRequest.Builder(context)
                    .data(File(item.path))
                    .crossfade(true)
                    .build(),
                contentDescription = item.fileName,
                contentScale = ContentScale.Fit,
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(item.path) {
                        detectTransformGestures { _, pan, zoom, _ ->
                            val newScale = (scale * zoom).coerceIn(1f, 5f)
                            scale = newScale
                            offset = if (newScale > 1f) offset + pan else Offset.Zero
                        }
                    }
                    .graphicsLayer(
                        scaleX = scale,
                        scaleY = scale,
                        translationX = offset.x,
                        translationY = offset.y,
                    ),
            )

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .align(Alignment.TopCenter)
                    .background(Color.Black.copy(alpha = 0.55f))
                    .padding(horizontal = 12.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = item.fileName,
                        color = Color.White,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val dims = if (item.width != null && item.height != null) {
                        "${item.width}×${item.height} px · ${item.humanSize}"
                    } else {
                        item.humanSize
                    }
                    Text(
                        text = "$dims · ${shortenStoragePath(item.parentDir, storageRoot)}",
                        color = palette.muted,
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Default.Close, contentDescription = "Fermer", tint = Color.White)
                }
            }
        }
    }
}

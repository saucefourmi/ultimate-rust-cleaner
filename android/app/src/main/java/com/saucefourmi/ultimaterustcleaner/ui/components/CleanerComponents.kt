package com.saucefourmi.ultimaterustcleaner.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Warning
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
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import com.saucefourmi.ultimaterustcleaner.platform.AndroidPlatform
import com.saucefourmi.ultimaterustcleaner.ui.theme.CleanerPalette
import com.saucefourmi.ultimaterustcleaner.ui.theme.LocalCleanerPalette
import com.saucefourmi.ultimaterustcleaner.viewmodel.FolderPickerTarget
import com.saucefourmi.ultimaterustcleaner.viewmodel.PendingActionConfirm
import uniffi.cleaner_android_ffi.FfiActionKind
import uniffi.cleaner_android_ffi.FfiDirectoryEntry
import uniffi.cleaner_android_ffi.FfiRiskLevel
import uniffi.cleaner_android_ffi.FfiSkippedEntry
import java.io.File

@Composable
fun CleanerCard(
    modifier: Modifier = Modifier,
    borderColor: Color? = null,
    backgroundColor: Color? = null,
    contentPadding: PaddingValues = PaddingValues(16.dp),
    content: @Composable ColumnScope.() -> Unit,
) {
    val palette = LocalCleanerPalette.current
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        color = backgroundColor ?: palette.card,
        border = BorderStroke(1.dp, borderColor ?: palette.borderSubtle),
    ) {
        Column(modifier = Modifier.padding(contentPadding), content = content)
    }
}

@Composable
fun StatusPill(
    text: String,
    fg: Color,
    bg: Color,
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
) {
    val clickMod = if (onClick != null) modifier.clickable(onClick = onClick) else modifier
    Surface(
        modifier = clickMod,
        shape = RoundedCornerShape(99.dp),
        color = bg,
    ) {
        Text(
            text = text,
            color = fg,
            fontSize = 11.5.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
        )
    }
}

fun riskColors(level: FfiRiskLevel, palette: CleanerPalette): Pair<Color, Color> = when (level) {
    FfiRiskLevel.SAFE -> palette.safe to palette.safeBg
    FfiRiskLevel.REVIEW -> palette.review to palette.reviewBg
    FfiRiskLevel.CAUTION -> palette.caution to palette.cautionBg
}

fun riskLabel(level: FfiRiskLevel): String = when (level) {
    FfiRiskLevel.SAFE -> "Facile · Sûr"
    FfiRiskLevel.REVIEW -> "Moyen · À vérifier"
    FfiRiskLevel.CAUTION -> "Dangereux"
}

fun riskShortLabel(level: FfiRiskLevel): String = when (level) {
    FfiRiskLevel.SAFE -> "Facile"
    FfiRiskLevel.REVIEW -> "Moyen"
    FfiRiskLevel.CAUTION -> "Dangereux"
}

@Composable
fun RiskBadge(
    level: FfiRiskLevel,
    short: Boolean = false,
    onClick: (() -> Unit)? = null,
) {
    val palette = LocalCleanerPalette.current
    val (fg, bg) = riskColors(level, palette)
    StatusPill(
        text = if (short) riskShortLabel(level) else riskLabel(level),
        fg = fg,
        bg = bg,
        onClick = onClick,
    )
}

@Composable
fun BeginnerTipCard(
    text: String,
    isCaution: Boolean = false,
) {
    val palette = LocalCleanerPalette.current
    CleanerCard(
        backgroundColor = if (isCaution) palette.cautionBg else palette.card,
        borderColor = if (isCaution) palette.caution else palette.borderSubtle,
        contentPadding = PaddingValues(12.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            Icon(
                imageVector = if (isCaution) Icons.Default.Warning else Icons.Default.Info,
                contentDescription = null,
                tint = if (isCaution) palette.caution else palette.accent,
                modifier = Modifier
                    .padding(top = 1.dp)
                    .size(18.dp),
            )
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                text = text,
                style = MaterialTheme.typography.bodySmall,
                color = palette.text,
            )
        }
    }
}

@Composable
fun FolderSelectorBar(
    currentFolder: String,
    storageRoot: String,
    enabled: Boolean,
    onPickFolder: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .clickable(enabled = enabled, onClick = onPickFolder),
        shape = RoundedCornerShape(12.dp),
        color = palette.elevated,
        border = BorderStroke(1.dp, palette.borderSubtle),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = Icons.Default.FolderOpen,
                contentDescription = null,
                tint = palette.accent,
                modifier = Modifier.size(20.dp),
            )
            Spacer(modifier = Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Dossier analysé",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                )
                Text(
                    text = shortenStoragePath(currentFolder, storageRoot),
                    style = MaterialTheme.typography.bodyMedium.copy(
                        fontWeight = FontWeight.Medium,
                        fontFamily = FontFamily.Monospace,
                    ),
                    color = palette.textStrong,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                text = "Changer",
                color = palette.accentSoft,
                fontWeight = FontWeight.SemiBold,
                fontSize = 13.sp,
            )
        }
    }
}

@Composable
fun BusyProgressBanner(
    stage: String,
    scanned: Long,
    fraction: Float?,
    onCancel: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp),
        shape = RoundedCornerShape(14.dp),
        color = palette.surface,
        border = BorderStroke(1.dp, palette.accent.copy(alpha = 0.6f)),
    ) {
        Column(modifier = Modifier.padding(12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = stage.ifBlank { "Analyse en cours…" },
                        style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
                        color = palette.textStrong,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "$scanned élément(s) parcouru(s)",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.muted,
                    )
                }
                Spacer(modifier = Modifier.width(8.dp))
                OutlinedButton(
                    onClick = onCancel,
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                ) {
                    Text("Annuler", fontSize = 12.sp)
                }
            }
            Spacer(modifier = Modifier.height(8.dp))
            if (fraction != null && fraction in 0f..1f) {
                LinearProgressIndicator(
                    progress = { fraction },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(6.dp)
                        .clip(RoundedCornerShape(99.dp)),
                    color = palette.accent,
                    trackColor = palette.elevated,
                )
            } else {
                LinearProgressIndicator(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(6.dp)
                        .clip(RoundedCornerShape(99.dp)),
                    color = palette.accent,
                    trackColor = palette.elevated,
                )
            }
        }
    }
}

@Composable
fun SkippedSummaryCard(
    skipped: List<FfiSkippedEntry>,
    storageRoot: String,
) {
    if (skipped.isEmpty()) return
    val palette = LocalCleanerPalette.current
    var expanded by remember { mutableStateOf(false) }

    CleanerCard(
        backgroundColor = palette.reviewBg,
        borderColor = palette.review.copy(alpha = 0.6f),
        contentPadding = PaddingValues(12.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { expanded = !expanded },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "Bilan : ${skipped.size} élément(s) ignoré(s) ou en échec",
                color = palette.review,
                fontWeight = FontWeight.SemiBold,
                fontSize = 13.sp,
            )
            Text(
                text = if (expanded) "Masquer" else "Détails",
                color = palette.textStrong,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
            )
        }
        if (expanded) {
            Spacer(modifier = Modifier.height(8.dp))
            skipped.take(30).forEach { entry ->
                Text(
                    text = "• ${shortenStoragePath(entry.path, storageRoot)} — ${entry.reason}",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.text,
                    modifier = Modifier.padding(vertical = 2.dp),
                )
            }
            if (skipped.size > 30) {
                Text(
                    text = "… et ${skipped.size - 30} autre(s).",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ActionConfirmationSheet(
    pending: PendingActionConfirm,
    storageRoot: String,
    trashCount: Int,
    trashTotalBytes: ULong,
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    var irreversibleAck by remember(pending) { mutableStateOf(false) }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    val count = pending.items.size
    val totalBytes = pending.items.fold(0UL) { acc, item -> acc + item.size }
    val cautionCount = if (pending.action == FfiActionKind.ORGANIZE || pending.action == FfiActionKind.EMPTY_BIN) {
        0
    } else {
        pending.items.count { it.riskLevel == FfiRiskLevel.CAUTION }
    }

    val title = when {
        pending.singleTrashItemName != null ->
            "Supprimer DÉFINITIVEMENT ${pending.singleTrashItemName} ?"
        pending.action == FfiActionKind.EMPTY_BIN ->
            "Vider DÉFINITIVEMENT la corbeille ($trashCount élément(s), ${formatBytesUnsigned(trashTotalBytes)}) ?"
        pending.action == FfiActionKind.ORGANIZE ->
            "Déplacer $count fichier(s) (${formatBytesUnsigned(totalBytes)}) ?"
        pending.action == FfiActionKind.PERMANENT_DELETE ->
            "Supprimer DÉFINITIVEMENT $count élément(s) (${formatBytesUnsigned(totalBytes)}) ?"
        else ->
            "Mettre $count élément(s) (${formatBytesUnsigned(totalBytes)}) à la corbeille ?"
    }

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
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = "Aperçu et confirmation",
                style = MaterialTheme.typography.bodySmall,
                color = palette.muted,
            )
            Text(
                text = title,
                style = MaterialTheme.typography.titleLarge,
                color = palette.textStrong,
            )

            if (pending.isIrreversible) {
                StatusPill(
                    text = "Action IRRÉVERSIBLE — aucune récupération possible",
                    fg = palette.caution,
                    bg = palette.cautionBg,
                )
            } else if (pending.action == FfiActionKind.ORGANIZE) {
                StatusPill(
                    text = "Sécurité : simple déplacement, annulable en 1 clic",
                    fg = palette.safe,
                    bg = palette.safeBg,
                )
            } else {
                StatusPill(
                    text = "Sécurité : envoyé dans la corbeille de l'app (restaurable)",
                    fg = palette.safe,
                    bg = palette.safeBg,
                )
                if (cautionCount > 0) {
                    StatusPill(
                        text = "$cautionCount élément(s) « Dangereux » dans la sélection",
                        fg = palette.caution,
                        bg = palette.cautionBg,
                    )
                }
            }

            if (pending.items.isNotEmpty()) {
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = palette.bg,
                    border = BorderStroke(1.dp, palette.borderSubtle),
                ) {
                    LazyColumn(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 220.dp)
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        items(pending.items.take(80)) { item ->
                            val line = if (pending.action == FfiActionKind.ORGANIZE && item.targetPreview != null) {
                                "• ${item.fileName} → ${shortenStoragePath(item.targetPreview!!, storageRoot)}"
                            } else {
                                "• [${riskShortLabel(item.riskLevel)}] ${shortenStoragePath(item.path, storageRoot)} (${item.humanSize})"
                            }
                            Text(
                                text = line,
                                style = MaterialTheme.typography.bodySmall,
                                color = palette.text,
                            )
                        }
                        if (pending.items.size > 80) {
                            item {
                                Text(
                                    text = "… et ${pending.items.size - 80} autre(s) élément(s).",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = palette.muted,
                                )
                            }
                        }
                    }
                }
            }

            if (pending.isIrreversible) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .clickable { irreversibleAck = !irreversibleAck }
                        .padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(
                        checked = irreversibleAck,
                        onCheckedChange = { irreversibleAck = it },
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = "Je comprends que cette suppression est définitive et irréversible.",
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.textStrong,
                    )
                }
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
                val canConfirm = !pending.isIrreversible || irreversibleAck
                Button(
                    onClick = onConfirm,
                    enabled = canConfirm,
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (pending.isIrreversible) palette.caution else palette.accent,
                        contentColor = palette.onAccent,
                    ),
                ) {
                    Text(
                        text = if (pending.isIrreversible) "Supprimer" else "Confirmer",
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FolderPickerSheet(
    target: FolderPickerTarget,
    currentPath: String,
    storageRoot: String,
    subdirs: List<FfiDirectoryEntry>,
    onBrowse: (String) -> Unit,
    onConfirm: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val quickFolders = remember { AndroidPlatform.quickAccessFolders() }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = palette.card,
        contentColor = palette.text,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = when (target) {
                    FolderPickerTarget.SCAN_FOLDER -> "Choisir un dossier à analyser"
                    FolderPickerTarget.EXCLUDED_DIR -> "Choisir un dossier à protéger"
                },
                style = MaterialTheme.typography.titleLarge,
                color = palette.textStrong,
            )

            // Raccourcis rapides Android (DCIM, Download, WhatsApp…)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                quickFolders.forEach { (label, file) ->
                    val selected = currentPath == file.absolutePath
                    FilterChip(
                        selected = selected,
                        onClick = { onBrowse(file.absolutePath) },
                        label = { Text(label, fontSize = 12.sp) },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = palette.selectionBg,
                            selectedLabelColor = palette.accentSoft,
                        ),
                    )
                }
            }

            // Barre de navigation courante
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val canGoUp = currentPath != storageRoot && currentPath.length > storageRoot.length
                IconButton(
                    onClick = {
                        val parent = File(currentPath).parentFile
                        if (parent != null && parent.absolutePath.length >= storageRoot.length) {
                            onBrowse(parent.absolutePath)
                        } else {
                            onBrowse(storageRoot)
                        }
                    },
                    enabled = canGoUp,
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                        contentDescription = "Dossier parent",
                        tint = if (canGoUp) palette.accent else palette.subtle,
                    )
                }
                Text(
                    text = shortenStoragePath(currentPath, storageRoot),
                    style = MaterialTheme.typography.bodyMedium.copy(
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.Medium,
                    ),
                    color = palette.textStrong,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
            }

            HorizontalDivider(color = palette.borderSubtle)

            if (subdirs.isEmpty()) {
                Text(
                    text = "Aucun sous-dossier accessible ici.",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                    modifier = Modifier.padding(vertical = 16.dp),
                )
            } else {
                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 280.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    items(subdirs, key = { it.path }) { entry ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .clickable { onBrowse(entry.path) }
                                .padding(horizontal = 10.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(
                                imageVector = Icons.Default.Folder,
                                contentDescription = null,
                                tint = palette.accent,
                                modifier = Modifier.size(22.dp),
                            )
                            Spacer(modifier = Modifier.width(12.dp))
                            Text(
                                text = entry.name,
                                style = MaterialTheme.typography.bodyMedium,
                                color = palette.textStrong,
                                modifier = Modifier.weight(1f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = "${entry.childCount}",
                                style = MaterialTheme.typography.bodySmall,
                                color = palette.muted,
                            )
                        }
                    }
                }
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
                    onClick = { onConfirm(currentPath) },
                    modifier = Modifier
                        .weight(1.4f)
                        .height(48.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.accent,
                        contentColor = palette.onAccent,
                    ),
                ) {
                    Icon(Icons.Default.Check, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Sélectionner ce dossier", fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RiskExplanationSheet(
    level: FfiRiskLevel,
    reason: String,
    onDismiss: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = palette.card,
        contentColor = palette.text,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                RiskBadge(level = level)
                Spacer(modifier = Modifier.weight(1f))
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Default.Close, contentDescription = "Fermer", tint = palette.muted)
                }
            }
            Text(
                text = reason,
                style = MaterialTheme.typography.bodyMedium,
                color = palette.textStrong,
            )
            TextButton(
                onClick = onDismiss,
                modifier = Modifier.align(Alignment.End),
            ) {
                Text("Compris", color = palette.accent)
            }
        }
    }
}

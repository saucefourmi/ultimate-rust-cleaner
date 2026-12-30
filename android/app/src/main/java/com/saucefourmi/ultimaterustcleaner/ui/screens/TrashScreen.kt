package com.saucefourmi.ultimaterustcleaner.ui.screens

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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.DeleteForever
import androidx.compose.material.icons.filled.Restore
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.saucefourmi.ultimaterustcleaner.ui.components.BeginnerTipCard
import com.saucefourmi.ultimaterustcleaner.ui.components.CleanerCard
import com.saucefourmi.ultimaterustcleaner.ui.components.StatusPill
import com.saucefourmi.ultimaterustcleaner.ui.components.formatBytesUnsigned
import com.saucefourmi.ultimaterustcleaner.ui.components.shortenStoragePath
import com.saucefourmi.ultimaterustcleaner.ui.theme.LocalCleanerPalette
import com.saucefourmi.ultimaterustcleaner.viewmodel.CleanerUiState
import uniffi.cleaner_android_ffi.FfiTrashedItem

@Composable
fun TrashScreen(
    state: CleanerUiState,
    onBack: () -> Unit,
    onRestore: (String) -> Unit,
    onDeletePermanently: (FfiTrashedItem) -> Unit,
    onEmptyAll: () -> Unit,
) {
    val palette = LocalCleanerPalette.current

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Retour",
                    tint = palette.textStrong,
                )
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Corbeille locale",
                    style = MaterialTheme.typography.titleLarge,
                    color = palette.textStrong,
                )
                Text(
                    text = "${state.trashItems.size} élément(s) · ${formatBytesUnsigned(state.trashTotalBytes)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.muted,
                )
            }
            if (state.trashItems.isNotEmpty()) {
                Button(
                    onClick = onEmptyAll,
                    enabled = !state.isBusy,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.caution,
                        contentColor = palette.onAccent,
                    ),
                    shape = RoundedCornerShape(10.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                ) {
                    Icon(Icons.Default.DeleteForever, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(modifier = Modifier.width(4.dp))
                    Text("Vider", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item {
                BeginnerTipCard(
                    text = "Les fichiers mis à la corbeille sont isolés dans .UltimateCleanerTrash (masqués de la galerie). Restaurez-les en 1 clic ou videz la corbeille pour libérer définitivement l'espace.",
                )
            }

            if (state.trashItems.isEmpty()) {
                item {
                    CleanerCard {
                        Text(
                            text = "La corbeille est vide.",
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.textStrong,
                        )
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = "Tous les fichiers que vous nettoyez apparaîtront ici avant toute suppression définitive.",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.muted,
                        )
                    }
                }
            } else {
                items(state.trashItems, key = { it.id }) { item ->
                    CleanerCard(contentPadding = PaddingValues(14.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = item.name,
                                style = MaterialTheme.typography.titleMedium,
                                color = palette.textStrong,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            StatusPill(
                                text = item.humanSize,
                                fg = palette.accentSoft,
                                bg = palette.selectionBg,
                            )
                        }
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = shortenStoragePath(item.originalPath, state.storageRoot),
                            style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                            color = palette.muted,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "Mis à la corbeille le ${item.trashedAtDisplay}",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.subtle,
                        )
                        Spacer(modifier = Modifier.height(10.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Button(
                                onClick = { onRestore(item.id) },
                                enabled = !state.isBusy,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = palette.safeBg,
                                    contentColor = palette.safe,
                                ),
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                            ) {
                                Icon(Icons.Default.Restore, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Restaurer", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            }
                            OutlinedButton(
                                onClick = { onDeletePermanently(item) },
                                enabled = !state.isBusy,
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                            ) {
                                Text("Supprimer", fontSize = 13.sp, color = palette.caution)
                            }
                        }
                    }
                }
            }
        }
    }
}

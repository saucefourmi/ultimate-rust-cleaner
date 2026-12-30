package com.saucefourmi.ultimaterustcleaner.ui.screens

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Security
import androidx.compose.material.icons.filled.Storage
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.saucefourmi.ultimaterustcleaner.R
import com.saucefourmi.ultimaterustcleaner.platform.AndroidPlatform
import com.saucefourmi.ultimaterustcleaner.ui.components.CleanerCard
import com.saucefourmi.ultimaterustcleaner.ui.components.StatusPill
import com.saucefourmi.ultimaterustcleaner.ui.theme.LocalCleanerPalette

@Composable
fun PermissionGateScreen(
    onRefreshPermission: () -> Unit,
) {
    val palette = LocalCleanerPalette.current
    val context = LocalContext.current

    val legacyPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestMultiplePermissions(),
    ) {
        onRefreshPermission()
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Spacer(modifier = Modifier.height(12.dp))
        Image(
            painter = painterResource(id = R.drawable.app_logo),
            contentDescription = "UltimateRustCleaner",
            modifier = Modifier.size(72.dp),
        )
        Text(
            text = "UltimateRustCleaner",
            style = MaterialTheme.typography.headlineSmall,
            color = palette.textStrong,
        )
        StatusPill(
            text = "100 % hors ligne · Aucune permission Internet",
            fg = palette.safe,
            bg = palette.safeBg,
        )

        CleanerCard {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    imageVector = Icons.Default.Storage,
                    contentDescription = null,
                    tint = palette.accent,
                    modifier = Modifier.size(22.dp),
                )
                Spacer(modifier = Modifier.width(10.dp))
                Text(
                    text = "Accès au stockage requis",
                    style = MaterialTheme.typography.titleMedium,
                    color = palette.textStrong,
                )
            }
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = "Pour analyser vos dossiers (Téléchargements, Photos, Documents, WhatsApp…), repérer les doublons et ranger vos fichiers localement, Android demande d'activer « Accès à tous les fichiers ».",
                style = MaterialTheme.typography.bodyMedium,
                color = palette.muted,
            )
        }

        CleanerCard {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    imageVector = Icons.Default.Security,
                    contentDescription = null,
                    tint = palette.safe,
                    modifier = Modifier.size(22.dp),
                )
                Spacer(modifier = Modifier.width(10.dp))
                Text(
                    text = "Sécurité garantie",
                    style = MaterialTheme.typography.titleMedium,
                    color = palette.textStrong,
                )
            }
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = "• Aucune suppression sans aperçu et confirmation.\n" +
                    "• Corbeille locale intégrée : restaurez en 1 clic.\n" +
                    "• Dossiers système et vos exclusions toujours protégés.\n" +
                    "• Zéro connexion réseau, zéro suivi, zéro publicité.",
                style = MaterialTheme.typography.bodySmall,
                color = palette.text,
            )
        }

        Button(
            onClick = {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    AndroidPlatform.openAllFilesPermissionSettings(context)
                } else {
                    legacyPermissionLauncher.launch(
                        arrayOf(
                            Manifest.permission.READ_EXTERNAL_STORAGE,
                            Manifest.permission.WRITE_EXTERNAL_STORAGE,
                        ),
                    )
                }
            },
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp),
            shape = RoundedCornerShape(14.dp),
            colors = ButtonDefaults.buttonColors(
                containerColor = palette.accent,
                contentColor = palette.onAccent,
            ),
        ) {
            Icon(Icons.Default.Lock, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                text = "Autoriser l'accès aux fichiers",
                fontWeight = FontWeight.SemiBold,
            )
        }

        OutlinedButton(
            onClick = onRefreshPermission,
            modifier = Modifier
                .fillMaxWidth()
                .height(48.dp),
            shape = RoundedCornerShape(14.dp),
        ) {
            Text("J'ai activé l'autorisation, vérifier")
        }
    }
}

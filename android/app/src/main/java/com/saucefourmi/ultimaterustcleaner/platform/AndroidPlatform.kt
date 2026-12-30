package com.saucefourmi.ultimaterustcleaner.platform

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.StatFs
import android.provider.Settings
import android.webkit.MimeTypeMap
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import java.io.File

data class StorageVolumeStats(
    val name: String,
    val mount: String,
    val totalBytes: Long,
    val availableBytes: Long,
)

object AndroidPlatform {

    fun primaryStorageRoot(): File = Environment.getExternalStorageDirectory()

    fun hasFullStoragePermission(context: Context): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            val read = ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.READ_EXTERNAL_STORAGE,
            ) == PackageManager.PERMISSION_GRANTED
            val write = if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.Q) {
                ContextCompat.checkSelfPermission(
                    context,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE,
                ) == PackageManager.PERMISSION_GRANTED
            } else {
                true
            }
            read && write
        }
    }

    fun openAllFilesPermissionSettings(context: Context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val specific = Intent(
                Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                Uri.parse("package:${context.packageName}"),
            ).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            try {
                context.startActivity(specific)
            } catch (_: Exception) {
                val fallback = Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                context.startActivity(fallback)
            }
        } else {
            val appSettings = Intent(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                Uri.parse("package:${context.packageName}"),
            ).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(appSettings)
        }
    }

    fun listStorageVolumes(context: Context): List<StorageVolumeStats> {
        val result = mutableListOf<StorageVolumeStats>()
        val primary = primaryStorageRoot()
        statFor(primary, "Stockage interne")?.let { result.add(it) }

        // Détecte une éventuelle carte SD externe si montée.
        val externalDirs = context.getExternalFilesDirs(null)
        externalDirs.drop(1).forEachIndexed { idx, dir ->
            if (dir != null) {
                val path = dir.absolutePath
                val androidMarker = path.indexOf("/Android/")
                if (androidMarker > 0) {
                    val sdRoot = File(path.substring(0, androidMarker))
                    if (sdRoot.exists() && sdRoot.absolutePath != primary.absolutePath) {
                        statFor(sdRoot, "Carte SD ${idx + 1}")?.let { result.add(it) }
                    }
                }
            }
        }
        return result
    }

    private fun statFor(dir: File, label: String): StorageVolumeStats? {
        return try {
            val stat = StatFs(dir.absolutePath)
            StorageVolumeStats(
                name = label,
                mount = dir.absolutePath,
                totalBytes = stat.totalBytes,
                availableBytes = stat.availableBytes,
            )
        } catch (_: Exception) {
            null
        }
    }

    fun notifyMediaScanner(context: Context, paths: List<String>) {
        if (paths.isEmpty()) return
        try {
            MediaScannerConnection.scanFile(context, paths.toTypedArray(), null, null)
        } catch (_: Exception) {
            // Best-effort refresh for Gallery / MediaStore.
        }
    }

    fun openFileExternally(context: Context, path: String): Result<Unit> {
        return runCatching {
            val file = File(path)
            if (!file.exists()) {
                error("Fichier introuvable")
            }
            val uri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                file,
            )
            val ext = file.extension.lowercase()
            val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "*/*"
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, mime)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(Intent.createChooser(intent, "Ouvrir avec"))
        }
    }

    fun shareFile(context: Context, path: String, mimeType: String, title: String): Result<Unit> {
        return runCatching {
            val file = File(path)
            if (!file.exists()) {
                error("Fichier à partager introuvable")
            }
            val uri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                file,
            )
            val intent = Intent(Intent.ACTION_SEND).apply {
                type = mimeType
                putExtra(Intent.EXTRA_STREAM, uri)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            val chooser = Intent.createChooser(intent, title).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(chooser)
        }
    }

    fun quickAccessFolders(): List<Pair<String, File>> {
        val root = primaryStorageRoot()
        val candidates = listOf(
            "Stockage interne" to root,
            "Téléchargements" to File(root, "Download"),
            "Photos (DCIM)" to File(root, "DCIM"),
            "Images" to File(root, "Pictures"),
            "Documents" to File(root, "Documents"),
            "Vidéos" to File(root, "Movies"),
            "Musique" to File(root, "Music"),
            "WhatsApp" to File(root, "Android/media/com.whatsapp/WhatsApp/Media"),
        )
        return candidates.filter { it.second.exists() && it.second.isDirectory }
    }
}

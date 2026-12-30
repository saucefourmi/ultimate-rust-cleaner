package com.saucefourmi.ultimaterustcleaner.platform

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import com.saucefourmi.ultimaterustcleaner.MainActivity

class ScanForegroundService : Service() {

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        ensureChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> {
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_CANCEL_REQUEST -> {
                onCancelRequested?.invoke()
                return START_NOT_STICKY
            }
        }

        val stage = intent?.getStringExtra(EXTRA_STAGE) ?: "Analyse en cours…"
        val scanned = intent?.getLongExtra(EXTRA_SCANNED, 0L) ?: 0L
        val fraction = intent?.getFloatExtra(EXTRA_FRACTION, -1f) ?: -1f
        val notification = buildNotification(stage, scanned, fraction)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
        return START_NOT_STICKY
    }

    private fun ensureChannel() {
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (manager.getNotificationChannel(CHANNEL_ID) == null) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Analyses de stockage",
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = "Affiche la progression pendant les analyses locales de fichiers."
                setShowBadge(false)
            }
            manager.createNotificationChannel(channel)
        }
    }

    private fun buildNotification(stage: String, scanned: Long, fraction: Float): Notification {
        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val cancelIntent = PendingIntent.getService(
            this,
            1,
            Intent(this, ScanForegroundService::class.java).apply {
                action = ACTION_CANCEL_REQUEST
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_menu_search)
            .setContentTitle("UltimateRustCleaner")
            .setContentText("$stage ($scanned parcouru(s))")
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(openIntent)
            .addAction(0, "Annuler", cancelIntent)

        if (fraction in 0f..1f) {
            builder.setProgress(100, (fraction * 100f).toInt(), false)
        } else {
            builder.setProgress(0, 0, true)
        }
        return builder.build()
    }

    companion object {
        private const val CHANNEL_ID = "urc_scan_channel"
        private const val NOTIFICATION_ID = 4102
        private const val ACTION_STOP = "com.saucefourmi.ultimaterustcleaner.STOP_SCAN"
        private const val ACTION_CANCEL_REQUEST = "com.saucefourmi.ultimaterustcleaner.CANCEL_SCAN"
        private const val EXTRA_STAGE = "stage"
        private const val EXTRA_SCANNED = "scanned"
        private const val EXTRA_FRACTION = "fraction"

        @Volatile
        var onCancelRequested: (() -> Unit)? = null

        fun startOrUpdate(context: Context, stage: String, scanned: Long, fraction: Float?) {
            val intent = Intent(context, ScanForegroundService::class.java).apply {
                putExtra(EXTRA_STAGE, stage)
                putExtra(EXTRA_SCANNED, scanned)
                putExtra(EXTRA_FRACTION, fraction ?: -1f)
            }
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    context.startForegroundService(intent)
                } else {
                    context.startService(intent)
                }
            } catch (_: Exception) {
                // Certains appareils restreignent le démarrage en arrière-plan ; l'analyse continue en app.
            }
        }

        fun stop(context: Context) {
            val intent = Intent(context, ScanForegroundService::class.java).apply {
                action = ACTION_STOP
            }
            try {
                context.startService(intent)
            } catch (_: Exception) {
                context.stopService(Intent(context, ScanForegroundService::class.java))
            }
        }
    }
}

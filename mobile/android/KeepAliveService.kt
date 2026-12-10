package com.pppolf.termpulse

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

/**
 * Optional Android Foreground Service keeping active SSH TCP sockets alive while
 * TermPulse is backgrounded or the screen is locked (P5-3 / AC-10).
 */
class KeepAliveService : Service() {
    companion object {
        const val CHANNEL_ID = "termpulse_ssh_keepalive"
        const val NOTIFICATION_ID = 41021
        const val ACTION_START = "com.pppolf.termpulse.action.START_KEEPALIVE"
        const val ACTION_STOP = "com.pppolf.termpulse.action.STOP_KEEPALIVE"
        const val EXTRA_SESSION_COUNT = "session_count"

        fun start(context: Context, sessionCount: Int = 1): Boolean {
            val intent = Intent(context, KeepAliveService::class.java).apply {
                action = ACTION_START
                putExtra(EXTRA_SESSION_COUNT, sessionCount.coerceAtLeast(1))
            }
            return try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    context.startForegroundService(intent)
                } else {
                    context.startService(intent)
                }
                true
            } catch (_: Exception) {
                // Guard against Android 12+ ForegroundServiceStartNotAllowedException
                // or OEM background restriction exceptions.
                false
            }
        }

        fun stop(context: Context) {
            try {
                // Use stopService instead of startService(ACTION_STOP) so stopping from
                // background on Android 8+ never throws IllegalStateException.
                context.stopService(Intent(context, KeepAliveService::class.java))
            } catch (_: Exception) {
                // Ignore if service is already stopped
            }
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return START_NOT_STICKY
        }

        val sessionCount = intent?.getIntExtra(EXTRA_SESSION_COUNT, 1) ?: 1
        ensureNotificationChannel()
        val notification = buildNotification(sessionCount)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
        // Do not respawn an empty notification if the OS kills the app process and sockets.
        return START_NOT_STICKY
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        // Android 15 (API 35) enforces a time limit on dataSync foreground services;
        // stop cleanly instead of letting the system throw RemoteServiceException.
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf(startId)
    }

    override fun onDestroy() {
        stopForeground(STOP_FOREGROUND_REMOVE)
        super.onDestroy()
    }

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return
        }
        val manager = getSystemService(NotificationManager::class.java) ?: return
        if (manager.getNotificationChannel(CHANNEL_ID) != null) {
            return
        }
        val channel = NotificationChannel(
            CHANNEL_ID,
            "SSH 会话后台保活",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "保持 TermPulse 活动 SSH 连接在锁屏或后台期间不被系统过早回收"
            setShowBadge(false)
        }
        manager.createNotificationChannel(channel)
    }

    private fun buildNotification(sessionCount: Int): Notification {
        val openIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val openPending = PendingIntent.getActivity(
            this,
            0,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val stopIntent = Intent(this, KeepAliveService::class.java).apply {
            action = ACTION_STOP
        }
        val stopPending = PendingIntent.getService(
            this,
            1,
            stopIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, CHANNEL_ID)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }

        val summary = if (sessionCount > 1) {
            "正在保持 $sessionCount 个活动 SSH 会话连接"
        } else {
            "正在保持活动 SSH 会话连接"
        }

        return builder
            .setContentTitle("TermPulse SSH 保活运行中")
            .setContentText(summary)
            .setSmallIcon(R.drawable.ic_stat_termpulse)
            .setOngoing(true)
            .setContentIntent(openPending)
            .addAction(
                Notification.Action.Builder(null, "停止保活", stopPending).build(),
            )
            .build()
    }
}

package cn.edu.hfut.ai4s.proxy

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
import androidx.core.app.ServiceCompat
import cn.edu.hfut.ai4s.MainActivity
import cn.edu.hfut.ai4s.R
import cn.edu.hfut.ai4s.data.AppConstants
import cn.edu.hfut.ai4s.data.SecureStore

class ProxyForegroundService : Service() {
    private val server = LocalProxyServer()

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            server.stop()
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return START_NOT_STICKY
        }

        val store = SecureStore(this)
        ProxyRuntime.upstreamUrl = store.upstreamUrl
        ProxyRuntime.fallbackApiKey = store.apiKey
        if (ProxyRuntime.cookieHeader.isBlank() && store.webVpnCookieHeader.isNotBlank()) {
            ProxyRuntime.cookieHeader = store.webVpnCookieHeader
        }
        ProxyRuntime.onCookieRefreshed = { refreshed ->
            store.webVpnCookieHeader = refreshed
        }

        val port = intent?.getIntExtra(EXTRA_PORT, store.preferredPort) ?: store.preferredPort
        ensureChannel()
        val fgsType = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
        } else {
            0
        }
        ServiceCompat.startForeground(
            this,
            NOTIFICATION_ID,
            buildNotification(port, starting = true),
            fgsType
        )

        val result = server.start(port)
        result.onSuccess { activePort ->
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            nm.notify(NOTIFICATION_ID, buildNotification(activePort, starting = false))
        }.onFailure {
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }

        return START_STICKY
    }

    override fun onDestroy() {
        server.stop()
        super.onDestroy()
    }

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "AI4S 本地代理服务",
                NotificationManager.IMPORTANCE_LOW
            ).apply {
                description = "保持本机 127.0.0.1 代理在后台运行，供其他 AI 客户端连接合工大 AI4S"
            }
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            nm.createNotificationChannel(channel)
        }
    }

    private fun buildNotification(port: Int, starting: Boolean): Notification {
        val openIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val openPending = PendingIntent.getActivity(
            this,
            0,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val stopIntent = Intent(this, ProxyForegroundService::class.java).apply {
            action = ACTION_STOP
        }
        val stopPending = PendingIntent.getService(
            this,
            1,
            stopIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val content = if (starting) {
            "正在启动本机代理服务…"
        } else {
            "运行中 · http://127.0.0.1:$port/v1（供 Chatbox 等客户端连接）"
        }

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_ai4s_logo)
            .setContentTitle(AppConstants.APP_NAME)
            .setContentText(content)
            .setOngoing(true)
            .setContentIntent(openPending)
            .addAction(0, "停止代理", stopPending)
            .build()
    }

    companion object {
        private const val CHANNEL_ID = "hfut_ai4s_proxy_channel"
        private const val NOTIFICATION_ID = 8787
        const val ACTION_START = "cn.edu.hfut.ai4s.action.START_PROXY"
        const val ACTION_STOP = "cn.edu.hfut.ai4s.action.STOP_PROXY"
        const val EXTRA_PORT = "extra_port"

        fun start(context: Context, port: Int) {
            val intent = Intent(context, ProxyForegroundService::class.java).apply {
                action = ACTION_START
                putExtra(EXTRA_PORT, port)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }

        fun stop(context: Context) {
            val intent = Intent(context, ProxyForegroundService::class.java).apply {
                action = ACTION_STOP
            }
            context.startService(intent)
        }
    }
}

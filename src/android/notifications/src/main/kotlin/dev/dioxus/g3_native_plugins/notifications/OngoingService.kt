package dev.dioxus.g3_native_plugins.notifications

import android.annotation.TargetApi
import android.app.Service
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import org.json.JSONObject

/**
 * Keeps the app running while its ongoing notification is up, so a button
 * that does not open the app is acted on at once.
 *
 * Without it, Android freezes a background app's process within seconds:
 * [ActionReceiver] still records the press, but nothing in Rust reads it
 * until the user comes back, which is too late for a button like "Mute".
 * A foreground service is the supported way to stay unfrozen, and its
 * notification is the one the user taps.
 *
 * The class ships with every app that has notifications, but only the
 * `notifications_foreground` module's manifest (the `foreground-service`
 * feature) declares it, with its type and permissions; without that, starting
 * it fails and the plugin says so.
 */
class OngoingService : Service() {
    companion object {
        const val EXTRA_NOTIFICATION = "g3_native_plugins.notification.service"

        /** The id of the notification the running service shows, if any. */
        @Volatile var currentId: Int? = null
            private set
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val notification = intent?.getStringExtra(EXTRA_NOTIFICATION)
            ?.let { runCatching { JSONObject(it) }.getOrNull() }
        if (notification == null) {
            // Only a restart by the system arrives without one, and this
            // service is not sticky; nothing asked for it, so it ends.
            stopSelf()
            return START_NOT_STICKY
        }
        val id = notification.getInt("id")
        val previous = currentId
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            // Android 14 wants the type named here as well. It is read back
            // from the manifest rather than written in, so an app that
            // overrides the declared type needs nothing changed here.
            startForeground(id, NotificationPoster.build(this, notification, true), declaredType())
        } else {
            startForeground(id, NotificationPoster.build(this, notification, true))
        }
        if (previous != null && previous != id) NotificationPoster.manager(this).cancel(previous)
        currentId = id
        return START_NOT_STICKY
    }

    @TargetApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
    private fun declaredType(): Int = try {
        packageManager.getServiceInfo(
            ComponentName(this, OngoingService::class.java),
            PackageManager.ComponentInfoFlags.of(0),
        ).foregroundServiceType
    } catch (_: Exception) {
        // The service is running, so it is declared; this is the default
        // the foreground-service module declares it with.
        ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
    }

    override fun onDestroy() {
        currentId?.let { NotificationPoster.manager(this).cancel(it) }
        currentId = null
        super.onDestroy()
    }

    /** Swiping the app away ends what the notification was keeping alive. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        stopSelf()
        super.onTaskRemoved(rootIntent)
    }

    override fun onBind(intent: Intent?): IBinder? = null
}

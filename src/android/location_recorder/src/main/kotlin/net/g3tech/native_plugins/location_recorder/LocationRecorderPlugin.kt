package net.g3tech.native_plugins.location_recorder

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import java.util.concurrent.atomic.AtomicInteger
import org.json.JSONObject

/**
 * What Rust calls: permissions, start, stop and status. The recording itself
 * is [RecorderService], which runs with or without the app open.
 */
class LocationRecorderPlugin(private val activity: Activity) {
    companion object {
        private const val PLUGIN = "location_recorder"
        private val requestKeys = AtomicInteger()

        /** Bound to Rust by the crate's Android bridge when it loads this class. */
        @JvmStatic external fun notifyRust(plugin: String, kind: String)

        /** Wake whatever in Rust waits on `kind`; nothing before Rust is loaded. */
        internal fun notify(kind: String) {
            try {
                notifyRust(PLUGIN, kind)
            } catch (_: UnsatisfiedLinkError) {
            }
        }
    }

    // ---- Permissions ----

    private fun stateOf(permission: String): String = when {
        activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED -> "granted"
        activity.shouldShowRequestPermissionRationale(permission) -> "prompt-with-rationale"
        else -> "prompt"
    }

    private fun batteryUnrestricted(): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M) return true
        val power = activity.getSystemService(Context.POWER_SERVICE) as PowerManager
        return power.isIgnoringBatteryOptimizations(activity.packageName)
    }

    fun checkPermissionsFromRust(): String = JSONObject()
        .put("location", stateOf(Manifest.permission.ACCESS_FINE_LOCATION))
        .put(
            "backgroundLocation",
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                stateOf(Manifest.permission.ACCESS_BACKGROUND_LOCATION)
            } else {
                stateOf(Manifest.permission.ACCESS_FINE_LOCATION)
            },
        )
        .put(
            "notifications",
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                stateOf(Manifest.permission.POST_NOTIFICATIONS)
            } else {
                "granted"
            },
        )
        .put("batteryUnrestricted", batteryUnrestricted())
        .toString()

    /**
     * Ask for one permission: `location`, `backgroundLocation`,
     * `notifications` or `batteryUnrestricted`. Android asks for background
     * location on a settings page, and only once precise location is granted.
     * Notifies `permissions` when the user is back, whatever they chose.
     */
    fun requestPermissionFromRust(which: String) {
        activity.runOnUiThread {
            val component = activity as? ComponentActivity
            if (component == null) {
                notify("permissions")
                return@runOnUiThread
            }
            if (which == "batteryUnrestricted") {
                if (batteryUnrestricted()) {
                    notify("permissions")
                    return@runOnUiThread
                }
                var launcher: ActivityResultLauncher<Intent>? = null
                launcher = component.activityResultRegistry.register(
                    "g3.location_recorder.battery.${requestKeys.incrementAndGet()}",
                    ActivityResultContracts.StartActivityForResult(),
                ) {
                    launcher?.unregister()
                    notify("permissions")
                }
                @Suppress("BatteryLife")
                val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS)
                    .setData(Uri.parse("package:${activity.packageName}"))
                launcher.launch(intent)
                return@runOnUiThread
            }
            val permission = when (which) {
                "location" -> Manifest.permission.ACCESS_FINE_LOCATION
                "backgroundLocation" -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    Manifest.permission.ACCESS_BACKGROUND_LOCATION
                } else {
                    null
                }
                "notifications" -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    Manifest.permission.POST_NOTIFICATIONS
                } else {
                    null
                }
                else -> null
            }
            if (permission == null ||
                activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
            ) {
                notify("permissions")
                return@runOnUiThread
            }
            var launcher: ActivityResultLauncher<String>? = null
            launcher = component.activityResultRegistry.register(
                "g3.location_recorder.permission.${requestKeys.incrementAndGet()}",
                ActivityResultContracts.RequestPermission(),
            ) {
                launcher?.unregister()
                notify("permissions")
            }
            launcher.launch(permission)
        }
    }

    // ---- Recording ----

    /** Save the config, turn recording on, and start the service. */
    fun startFromRust(configJson: String) {
        RecorderConfig.save(activity, configJson)
        RecorderStatus.error = null
        // A running service takes the new config and starts over.
        RecorderService.start(activity, RecorderService.ACTION_START)
    }

    /** Turn recording off: the service stops and stays stopped after a reboot. */
    fun stopFromRust() {
        RecorderConfig.disable(activity)
        RecorderService.stop(activity)
    }

    fun statusFromRust(): String {
        val status = RecorderStatus.json()
        status.put("enabled", RecorderConfig.enabled(activity))
        if (RecorderStatus.state == RecorderStatus.OFF) {
            val database = RecorderConfig.load(activity).database
            status.put("database", database)
            status.put("points", RecorderStore.countIn(database))
        }
        return status.toString()
    }
}

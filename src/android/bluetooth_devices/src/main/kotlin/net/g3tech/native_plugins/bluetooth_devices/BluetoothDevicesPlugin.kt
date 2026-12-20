package net.g3tech.native_plugins.bluetooth_devices

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.bluetooth.BluetoothManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import java.util.concurrent.atomic.AtomicInteger
import org.json.JSONArray
import org.json.JSONObject

/**
 * The phone's paired Bluetooth devices, for an app to let the user pick one
 * (a car), and the permission that reading them needs on Android 12+.
 */
class BluetoothDevicesPlugin(private val activity: Activity) {
    companion object {
        private const val PLUGIN = "bluetooth_devices"
        private val requestKeys = AtomicInteger()

        /** Bound to Rust by the crate's Android bridge when it loads this class. */
        @JvmStatic external fun notifyRust(plugin: String, kind: String)

        private fun notify(kind: String) {
            try {
                notifyRust(PLUGIN, kind)
            } catch (_: UnsatisfiedLinkError) {
            }
        }
    }

    private fun needsPermission(): Boolean = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S

    fun checkPermissionFromRust(): String = when {
        !needsPermission() -> "granted"
        activity.checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) ==
            PackageManager.PERMISSION_GRANTED -> "granted"
        activity.shouldShowRequestPermissionRationale(Manifest.permission.BLUETOOTH_CONNECT) ->
            "prompt-with-rationale"
        else -> "prompt"
    }

    @SuppressLint("InlinedApi")
    fun requestPermissionFromRust() {
        activity.runOnUiThread {
            val component = activity as? ComponentActivity
            if (component == null || checkPermissionFromRust() == "granted") {
                notify("permission")
                return@runOnUiThread
            }
            var launcher: ActivityResultLauncher<String>? = null
            launcher = component.activityResultRegistry.register(
                "g3.bluetooth_devices.permission.${requestKeys.incrementAndGet()}",
                ActivityResultContracts.RequestPermission(),
            ) {
                launcher?.unregister()
                notify("permission")
            }
            launcher.launch(Manifest.permission.BLUETOOTH_CONNECT)
        }
    }

    /** `[{"address","name"}]`, or an `{"error"}` object. */
    @SuppressLint("MissingPermission")
    fun bondedDevicesFromRust(): String {
        if (checkPermissionFromRust() != "granted") {
            return JSONObject().put("error", "Bluetooth permission has not been granted.").toString()
        }
        val adapter = (activity.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager)?.adapter
            ?: return JSONObject().put("error", "This device has no Bluetooth.").toString()
        val devices = JSONArray()
        try {
            for (device in adapter.bondedDevices.orEmpty()) {
                devices.put(
                    JSONObject()
                        .put("address", device.address.uppercase())
                        .put("name", device.name ?: JSONObject.NULL),
                )
            }
        } catch (error: SecurityException) {
            return JSONObject().put("error", "Bluetooth permission was revoked: ${error.message}").toString()
        }
        return devices.toString()
    }
}

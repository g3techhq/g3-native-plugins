package dev.dioxus.g3_native_plugins.camera_microphone

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import java.util.concurrent.atomic.AtomicInteger
import org.json.JSONObject

/**
 * The permission state around `getUserMedia`, not a capture API of its own.
 *
 * Capture itself already works: wry's `WebChromeClient` handles the WebView's
 * `onPermissionRequest` and asks Android for `CAMERA` and `RECORD_AUDIO` when
 * the page calls `getUserMedia`. Nothing here touches that client, because
 * replacing it would take wry's file chooser and JS dialogs with it.
 *
 * What this adds is what the page cannot reach: reading the state before
 * capture is attempted, prompting at a moment the app chooses rather than
 * mid-stream, and opening the Settings page — the only way back once the user
 * has refused twice and Android stops showing the dialog at all.
 *
 * A request tells Rust when the user has answered (`notify`, see the crate's
 * `docs/callbacks.md`), and Rust reads the state afresh then.
 *
 * The permissions themselves are declared by the Dioxus CLI from
 * `[permissions]` in `Dioxus.toml`. Without the manifest entry Android refuses
 * immediately and no prompt is ever shown.
 */
class CameraMicrophonePlugin(private val activity: Activity) {
    companion object {
        private const val PLUGIN = "camera_microphone"
        private const val REQUEST_CAMERA = 7401
        private const val REQUEST_MICROPHONE = 7402
        private const val PREFERENCES = "g3_native_plugins.camera_microphone"
        private val requestKeys = AtomicInteger()

        /** Bound to Rust by the crate's Android bridge when it loads this class. */
        @JvmStatic external fun notifyRust(plugin: String, kind: String)

        /** Wake whatever in Rust waits on `kind`; nothing before Rust is loaded. */
        private fun notify(kind: String) {
            try {
                notifyRust(PLUGIN, kind)
            } catch (_: UnsatisfiedLinkError) {
            }
        }
    }

    private val preferences =
        activity.applicationContext.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)

    private fun stateOf(permission: String): String = when {
        activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED -> "granted"
        // Android raises this only after a refusal, so it doubles as "asked and
        // declined once, and asking again will still show the dialog".
        activity.shouldShowRequestPermissionRationale(permission) -> "prompt-with-rationale"
        else -> "prompt"
    }

    /**
     * Android cannot distinguish "never asked" from "refused for good": both
     * report denied with no rationale wanted. The two are told apart by
     * remembering that the user answered a request, so a second look after a
     * refusal reports denied rather than inviting a prompt that will not
     * appear. Kept across launches, since a refusal is.
     *
     * Only an answer counts. Recording the ask as it is made reported denied
     * for as long as the dialog was open, so a request in flight reports
     * prompt instead, and the record waits for the result.
     */
    private val inFlight = mutableSetOf<String>()

    private fun askedKey(permission: String) = "asked.$permission"

    private fun reportedState(permission: String): String {
        val state = stateOf(permission)
        if (state != "prompt") return state
        if (synchronized(inFlight) { permission in inFlight }) return "prompt"
        return if (preferences.getBoolean(askedKey(permission), false)) "denied" else state
    }

    fun checkPermissionsFromRust(): String = JSONObject()
        .put("camera", reportedState(Manifest.permission.CAMERA))
        .put("microphone", reportedState(Manifest.permission.RECORD_AUDIO))
        .toString()

    fun requestCameraFromRust() {
        request(Manifest.permission.CAMERA, REQUEST_CAMERA)
    }

    fun requestMicrophoneFromRust() {
        // MODIFY_AUDIO_SETTINGS goes with it, matching what wry asks for when
        // the page requests audio capture, so the two paths agree.
        request(Manifest.permission.RECORD_AUDIO, REQUEST_MICROPHONE)
    }

    private fun request(permission: String, code: Int) {
        val owner = activity as? ComponentActivity
        // Marked before the post, so a check straight after this call already
        // sees the request rather than the last answer. Already asking: that
        // request's answer notifies, and wakes this one's waiter too.
        if (owner != null && !synchronized(inFlight) { inFlight.add(permission) }) return
        // Every way a request ends goes through here, so Rust always hears of
        // it, after the state it will read is in place.
        val settle = {
            synchronized(inFlight) { inFlight.remove(permission) }
            notify("permissions")
        }
        activity.runOnUiThread {
            if (activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) {
                settle()
                return@runOnUiThread
            }
            val permissions = if (permission == Manifest.permission.RECORD_AUDIO) {
                arrayOf(permission, Manifest.permission.MODIFY_AUDIO_SETTINGS)
            } else {
                arrayOf(permission)
            }
            if (owner == null) {
                // Without the result registry the answer lands on
                // onRequestPermissionsResult, which a library cannot override,
                // so the ask is recorded now and Rust reads the state as it is.
                activity.requestPermissions(permissions, code)
                preferences.edit().putBoolean(askedKey(permission), true).apply()
                notify("permissions")
                return@runOnUiThread
            }
            // The registry is how a library hears the answer without owning
            // the Activity. A key per request, unregistered once it answers;
            // a request cut off by recreation never answers, so its Rust
            // future waits on, and the rebuilt plugin starts with nothing in
            // flight.
            val key = "g3_native_plugins.camera_microphone.${requestKeys.incrementAndGet()}"
            lateinit var launcher: ActivityResultLauncher<Array<String>>
            launcher = owner.activityResultRegistry.register(
                key,
                ActivityResultContracts.RequestMultiplePermissions(),
            ) { results ->
                // An empty answer is a dialog dismissed without a choice,
                // which Android does not count as a refusal either.
                if (results.isNotEmpty()) {
                    preferences.edit().putBoolean(askedKey(permission), true).apply()
                }
                settle()
                launcher.unregister()
            }
            try {
                launcher.launch(permissions)
            } catch (_: Exception) {
                // Thrown on the main thread, so it is caught here or it ends
                // the app; nothing was asked, so nothing stays in flight.
                settle()
                launcher.unregister()
            }
        }
    }

    fun openSettingsFromRust() {
        activity.runOnUiThread {
            val intent = Intent(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                Uri.fromParts("package", activity.packageName, null),
            ).apply { addFlags(Intent.FLAG_ACTIVITY_NEW_TASK) }
            try {
                activity.startActivity(intent)
            } catch (_: Exception) {
                // A device with no settings activity to open is not something
                // the app can do anything about.
            }
        }
    }

    /** No-op: Android has no audio session to rearrange for capture. */
    fun setCapturingFromRust(capturing: Boolean) = Unit
}

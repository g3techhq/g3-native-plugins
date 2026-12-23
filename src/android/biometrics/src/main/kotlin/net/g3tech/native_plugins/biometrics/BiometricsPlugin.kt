package net.g3tech.native_plugins.biometrics

import android.annotation.SuppressLint
import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.content.pm.PackageManager
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.util.Log
import org.json.JSONObject

/**
 * The system's BiometricPrompt, from the framework rather than androidx, whose
 * version needs a FragmentActivity.
 *
 * Every answer is one of the words `src/biometrics/mod.rs` reads. It waits
 * under the request's id, outside the instance: Android can replace the
 * Activity, and this object with it, behind the prompt.
 */
@SuppressLint("MissingPermission", "NewApi")
class BiometricsPlugin(private val activity: Activity) {
    companion object {
        private const val PLUGIN = "biometrics"
        private const val TAG = "BiometricsPlugin"
        private val results = HashMap<String, String>()

        /** Bound to Rust by the crate's Android bridge when it loads this class. */
        @JvmStatic external fun notifyRust(plugin: String, kind: String)

        private fun store(id: String, result: String) {
            synchronized(results) { results[id] = result }
            try {
                notifyRust(PLUGIN, "result")
            } catch (_: UnsatisfiedLinkError) {
            }
        }
    }

    private fun hasScreenLock(): Boolean =
        (activity.getSystemService(Context.KEYGUARD_SERVICE) as? KeyguardManager)?.isDeviceSecure == true

    /** `verified` when the prompt could be answered now, else why not. */
    fun availabilityFromRust(biometricsOnly: String): String {
        val only = biometricsOnly == "true"
        val sdk = Build.VERSION.SDK_INT
        if (sdk < Build.VERSION_CODES.P) return "unavailable"
        if (sdk == Build.VERSION_CODES.P) {
            // No BiometricManager yet, nor a PIN in the prompt; the prompt
            // itself reports what is missing.
            val sensor = activity.packageManager.hasSystemFeature(PackageManager.FEATURE_FINGERPRINT)
            return if (sensor) "verified" else "unavailable"
        }
        if (!only && hasScreenLock()) return "verified"
        val manager = activity.getSystemService(BiometricManager::class.java) ?: return "unavailable"
        val status = if (sdk >= Build.VERSION_CODES.R) {
            manager.canAuthenticate(Authenticators.BIOMETRIC_WEAK)
        } else {
            @Suppress("DEPRECATION")
            manager.canAuthenticate()
        }
        return when (status) {
            BiometricManager.BIOMETRIC_SUCCESS -> "verified"
            BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED -> "not_enrolled"
            // Without a sensor a PIN would still do, so the lock is what is missing.
            else -> if (only) "unavailable" else "not_enrolled"
        }
    }

    fun authenticateFromRust(requestJson: String) {
        val request = JSONObject(requestJson)
        val id = request.getString("id")
        activity.runOnUiThread {
            try {
                show(id, request.getString("reason"), request.getBoolean("biometricsOnly"))
            } catch (error: Exception) {
                Log.w(TAG, "could not show the prompt", error)
                store(id, "error:${error.message.orEmpty()}")
            }
        }
    }

    fun takeResultFromRust(id: String): String? = synchronized(results) { results.remove(id) }

    private fun show(id: String, reason: String, only: Boolean) {
        val sdk = Build.VERSION.SDK_INT
        val executor = activity.mainExecutor
        val builder = BiometricPrompt.Builder(activity).setTitle(reason)
        val takesPin = !only && sdk >= Build.VERSION_CODES.Q
        if (takesPin && sdk >= Build.VERSION_CODES.R) {
            builder.setAllowedAuthenticators(Authenticators.BIOMETRIC_WEAK or Authenticators.DEVICE_CREDENTIAL)
        } else if (takesPin) {
            @Suppress("DEPRECATION")
            builder.setDeviceCredentialAllowed(true)
        } else {
            // A prompt without the PIN must have a button to leave by.
            builder.setNegativeButton(activity.getString(android.R.string.cancel), executor) { _, _ ->
                store(id, "cancelled")
            }
        }
        builder.build().authenticate(
            CancellationSignal(),
            executor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    store(id, "verified")
                }

                // One finger that did not match (onAuthenticationFailed) is not
                // the end: the prompt stays up for another try.
                override fun onAuthenticationError(code: Int, message: CharSequence?) {
                    store(id, describe(code, message))
                }
            },
        )
    }

    private fun describe(code: Int, message: CharSequence?): String = when (code) {
        BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED,
        BiometricPrompt.BIOMETRIC_ERROR_CANCELED,
        BiometricPrompt.BIOMETRIC_ERROR_TIMEOUT,
        -> "cancelled"
        BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT,
        BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT_PERMANENT,
        -> "locked_out"
        BiometricPrompt.BIOMETRIC_ERROR_NO_BIOMETRICS,
        BiometricPrompt.BIOMETRIC_ERROR_NO_DEVICE_CREDENTIAL,
        -> "not_enrolled"
        BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT,
        BiometricPrompt.BIOMETRIC_ERROR_HW_UNAVAILABLE,
        -> "unavailable"
        else -> "error:${message ?: ""}"
    }
}

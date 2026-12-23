package net.g3tech.native_plugins.haptics

import android.app.Activity
import android.content.Context
import android.os.Build
import android.os.Vibrator
import android.view.HapticFeedbackConstants

/**
 * The system's own haptic for each kind Rust names. They go through a View, so
 * the user's touch-feedback setting applies and no permission is needed.
 */
class HapticsPlugin(private val activity: Activity) {
    fun playHapticFromRust(kind: String) {
        val constant = when (kind) {
            "light" -> HapticFeedbackConstants.CLOCK_TICK
            "medium" -> HapticFeedbackConstants.VIRTUAL_KEY
            "heavy" -> HapticFeedbackConstants.CONTEXT_CLICK
            "selection" ->
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    HapticFeedbackConstants.SEGMENT_TICK
                } else {
                    HapticFeedbackConstants.CLOCK_TICK
                }
            "long-press" -> HapticFeedbackConstants.LONG_PRESS
            "success" ->
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    HapticFeedbackConstants.CONFIRM
                } else {
                    HapticFeedbackConstants.VIRTUAL_KEY
                }
            "warning", "error" ->
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    HapticFeedbackConstants.REJECT
                } else {
                    HapticFeedbackConstants.LONG_PRESS
                }
            else -> return
        }
        activity.runOnUiThread { activity.window.decorView.performHapticFeedback(constant) }
    }

    /** "true" or "false": whether the device has a vibrator at all. */
    @Suppress("DEPRECATION")
    fun supportsHapticsFromRust(): String {
        val vibrator = activity.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
        return (vibrator?.hasVibrator() == true).toString()
    }
}

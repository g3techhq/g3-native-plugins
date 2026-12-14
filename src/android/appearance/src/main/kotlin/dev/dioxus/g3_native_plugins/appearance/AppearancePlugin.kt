package dev.dioxus.g3_native_plugins.appearance

import android.app.Activity
import android.content.ComponentCallbacks
import android.content.res.Configuration
import android.content.res.Resources
import android.os.Build
import android.view.View
import android.view.WindowInsetsController
import java.util.concurrent.atomic.AtomicBoolean

class AppearancePlugin(private val activity: Activity) {
    companion object {
        private const val PLUGIN = "appearance"
        private val watching = AtomicBoolean(false)
        @Volatile private var lastNight = 0

        /** Bound to Rust by the crate's Android bridge when it loads this class. */
        @JvmStatic external fun notifyRust(plugin: String, kind: String)

        private fun notify(kind: String) {
            try {
                notifyRust(PLUGIN, kind)
            } catch (_: UnsatisfiedLinkError) {
            }
        }

        private fun systemNight(): Int =
            Resources.getSystem().configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
    }

    init {
        // Tell Rust when the system switches between light and dark, so a
        // reader such as a hosted app's host hears of it without asking
        // again and again. Once per process, on the Application, which
        // outlives the Activities this plugin is rebuilt for.
        if (watching.compareAndSet(false, true)) {
            lastNight = systemNight()
            activity.application.registerComponentCallbacks(object : ComponentCallbacks {
                override fun onConfigurationChanged(newConfig: Configuration) {
                    val night = newConfig.uiMode and Configuration.UI_MODE_NIGHT_MASK
                    if (night != lastNight) {
                        lastNight = night
                        notify("dark")
                    }
                }

                @Deprecated("Required by the interface; nothing to free here.")
                override fun onLowMemory() {}
            })
        }
    }

    /// The system's night mode. Read from the system's own configuration, not
    /// the Activity's: the Activity theme is what the WebView reports, and
    /// AppCompat may override the Activity's `uiMode` to match it.
    fun isDarkFromRust(): String =
        (systemNight() == Configuration.UI_MODE_NIGHT_YES).toString()

    /// Dark status- and navigation-bar icons (for a light page) or light ones
    /// (for a dark page). Android 15 draws the app edge to edge, so the page
    /// is what sits behind the bars, and the icon color follows the Activity
    /// theme rather than the page unless it is set here.
    fun setDarkBarIconsFromRust(dark: Boolean) {
        activity.runOnUiThread {
            val window = activity.window
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                    WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
                window.insetsController?.setSystemBarsAppearance(if (dark) mask else 0, mask)
            } else {
                val decor = window.decorView
                var flags = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    flags = flags or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
                }
                @Suppress("DEPRECATION")
                decor.systemUiVisibility = if (dark) {
                    decor.systemUiVisibility or flags
                } else {
                    decor.systemUiVisibility and flags.inv()
                }
            }
        }
    }
}

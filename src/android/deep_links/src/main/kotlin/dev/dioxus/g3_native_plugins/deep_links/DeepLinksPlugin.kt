package dev.dioxus.g3_native_plugins.deep_links

import android.app.Activity
import android.content.Intent
import androidx.activity.ComponentActivity
import java.lang.ref.WeakReference
import java.util.ArrayDeque

/**
 * Collects the URLs an App Link or custom scheme launches the app with, and
 * the text shared to it, for an app that declares an `ACTION_SEND` filter.
 *
 * Android delivers a link as an `ACTION_VIEW` Intent, in one of two ways
 * depending on whether the app was already running: as the Activity's launch
 * Intent on a cold start, or through `onNewIntent` on a warm one. Neither
 * reaches the WebView, and `onNewIntent` is a lifecycle method a library cannot
 * override from outside, so both are picked up here instead — the launch Intent
 * directly, warm links through `ComponentActivity`'s new-intent listener.
 *
 * Links are queued rather than pushed. A link can arrive before the app has
 * rendered anything that could receive it, and unlike a Back press it is a
 * value that must not be dropped, so the link waits here and Rust is told it
 * is queued (`notify`, see the crate's `docs/callbacks.md`); Rust takes it
 * when it is ready. Nothing here is thrown away for want of a listener.
 *
 * The queue is static: a link belongs to the app, not to whichever instance of
 * this plugin happened to exist when it arrived. That lets the host call
 * [prepareFromRust] early, before its plugin provider exists, without the
 * result being stranded on a discarded instance.
 *
 * For warm links to arrive at all, the host Activity needs a launch mode that
 * reuses the existing instance — `singleTask` or `singleTop`. Under the default
 * `standard` mode Android starts a second Activity instead of calling
 * `onNewIntent`, and this plugin sees the link as that Activity's launch Intent.
 */
class DeepLinksPlugin(private val activity: Activity) {
    companion object {
        private const val PLUGIN = "deep_links"
        private val pending = ArrayDeque<String>()
        // The Activity the new-intent listener is on. Android can recreate
        // the Activity while the process lives, and Rust prepares the plugin
        // again for the new one; a listener left on the old Activity would
        // never hear another Intent.
        private var listenerOwner = WeakReference<Activity>(null)

        // Marks the Intent itself rather than the process: a later Activity
        // in the same process brings a launch Intent of its own that must be
        // read, while a recreated one keeps the same Intent and must not be.
        private const val EXTRA_CONSUMED = "dev.dioxus.g3_native_plugins.deep_links.CONSUMED"

        private fun enqueue(intent: Intent?) {
            if (intent == null || intent.getBooleanExtra(EXTRA_CONSUMED, false)) return
            intent.putExtra(EXTRA_CONSUMED, true)
            val link = when (intent.action) {
                Intent.ACTION_VIEW -> intent.dataString
                // Share hands over text, not a URL, and often a sentence
                // around the link. It is queued as it came; the app finds
                // the link in it. Only apps that declare a SEND filter get
                // here at all.
                Intent.ACTION_SEND -> intent.getStringExtra(Intent.EXTRA_TEXT)
                else -> null
            } ?: return
            synchronized(pending) { pending.addLast(link) }
            notify("link")
        }

        /** Bound to Rust by the crate's Android bridge when it loads this class. */
        @JvmStatic external fun notifyRust(plugin: String, kind: String)

        /** Wake whatever in Rust waits on `kind`; nothing before Rust is loaded. */
        private fun notify(kind: String) {
            try {
                notifyRust(PLUGIN, kind)
            } catch (_: UnsatisfiedLinkError) {
            }
        }

        private fun take(): String? = synchronized(pending) { pending.pollFirst() }
    }

    fun prepareFromRust() {
        // Intent state and listener registration belong on Android's main
        // thread. Rust/Dioxus effects execute on a native worker thread.
        activity.runOnUiThread {
            val launch = activity.intent
            // Opening from Recents replays the Intent the task was first
            // started with, including after process death, when the mark
            // above is gone with the process. That link was handled already.
            if (launch != null &&
                (launch.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0
            ) {
                enqueue(activity.intent)
            }
            val owner = activity as? ComponentActivity ?: return@runOnUiThread
            if (listenerOwner.get() === activity) return@runOnUiThread
            owner.addOnNewIntentListener { intent -> enqueue(intent) }
            listenerOwner = WeakReference(activity)
        }
    }

    /** The oldest link not yet handed to Rust, or null when the queue is empty. */
    fun takeLinkFromRust(): String? = take()
}

package dev.dioxus.g3_native_plugins.push_notifications

import android.app.Activity
import android.content.Context
import android.content.Intent
import androidx.activity.ComponentActivity
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import java.lang.ref.WeakReference
import org.json.JSONObject

/**
 * Remote push through Firebase Cloud Messaging.
 *
 * Firebase is normally configured by the `google-services` Gradle plugin
 * reading `google-services.json` into resources at build time. A Dioxus app's
 * Gradle project is generated, so that step is not available to it; instead
 * the four values FCM needs are passed in at run time and Firebase is
 * initialized from them. An app that does manage to include the resources is
 * detected and used as is.
 *
 * A tap on a notification FCM displayed opens the launcher Activity with the
 * message's data as Intent extras — the launch Intent on a cold start, a new
 * Intent on a warm one — read here the same way the deep-links plugin reads
 * its links.
 *
 * Events land in [PushStore]'s persisted queue, and Rust is told each time
 * one is stored ([notify], see the crate's `docs/callbacks.md`).
 *
 * Commands answer null, or a JSON object carrying `error`.
 */
class PushNotificationsPlugin(private val activity: Activity) {
    companion object {
        // The Activity the new-intent listener is on. Android can recreate
        // the Activity while the process lives, and Rust prepares the plugin
        // again for the new one; a listener left on the old Activity would
        // never hear another Intent.
        private var listenerOwner = WeakReference<Activity>(null)
        private const val MESSAGE_ID = "google.message_id"
        private const val PLUGIN = "push_notifications"

        /** Bound to Rust by the crate's Android bridge when it loads this class. */
        @JvmStatic external fun notifyRust(plugin: String, kind: String)

        /**
         * Wake whatever in Rust waits on `kind`. [PushMessagingService] calls
         * it too, and FCM can start that in a process whose Rust library is
         * not loaded: then it does nothing, and the stored event waits.
         */
        internal fun notify(kind: String) {
            try {
                notifyRust(PLUGIN, kind)
            } catch (_: UnsatisfiedLinkError) {
            }
        }
    }

    private val context: Context = activity.applicationContext

    // Named errorJson, not error: kotlin.error() throws, and a member named
    // the same would be a very quiet trap for whoever edits this next.
    private fun errorJson(message: String): String =
        JSONObject().put("error", message).toString()

    fun prepareFromRust() {
        activity.runOnUiThread {
            // consume() strips the message id off the Intent, so a recreated
            // Activity reading the same Intent finds nothing and a new
            // Activity in the same process still gets its own. Opening from
            // Recents replays the task's first Intent with its extras intact,
            // even after process death; that tap was reported when it happened.
            val launch = activity.intent
            if (launch != null &&
                (launch.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0
            ) {
                consume(launch)
            }
            val owner = activity as? ComponentActivity ?: return@runOnUiThread
            if (listenerOwner.get() === activity) return@runOnUiThread
            owner.addOnNewIntentListener { intent -> consume(intent) }
            listenerOwner = WeakReference(activity)
        }
    }

    /**
     * FCM mixes its own bookkeeping into the extras beside the message data.
     * Only the data is the sender's, so the rest is left out.
     */
    private fun consume(intent: Intent?) {
        val extras = intent?.extras ?: return
        if (extras.getString(MESSAGE_ID) == null) return
        val data = JSONObject()
        for (key in extras.keySet()) {
            if (key.startsWith("google.") || key.startsWith("gcm.") ||
                key == "from" || key == "collapse_key"
            ) {
                continue
            }
            // Bundle.get is deprecated for typed getters, but FCM's extras are
            // an open set of keys whose types are not known in advance.
            @Suppress("DEPRECATION")
            val value = extras.get(key)
            if (value is String) data.put(key, value)
        }
        val messageId = extras.getString(MESSAGE_ID)
        intent.removeExtra(MESSAGE_ID)
        PushStore.push(
            context,
            JSONObject()
                .put("type", "opened")
                .put("actionId", "tap")
                .put("messageId", messageId)
                .put("data", data),
        )
    }

    private fun ensureFirebase(configJson: String) {
        val firebase = JSONObject(configJson).optJSONObject("firebase")
        // Kept for PushMessagingService, which FCM can start in a fresh
        // process that never runs this plugin and so has no FirebaseApp.
        if (firebase != null) PushStore.saveFirebase(context, firebase)
        if (FirebaseApp.getApps(context).isNotEmpty()) return
        if (firebase == null) {
            throw IllegalStateException(
                "Firebase is not configured: pass FirebaseOptions to register()",
            )
        }
        val options = PushStore.firebaseOptions(firebase)
        FirebaseApp.initializeApp(context, options)
    }

    /**
     * Start FCM and ask for this install's token. The answer, the token or
     * FCM's failure, is stored for [takeRegistrationFromRust] and Rust told
     * (`token`). A new or changed token is also queued as a `token` event, and
     * a failure as a `registrationFailed` one. A failure to start answers
     * here instead, and nothing is stored.
     */
    fun registerFromRust(configJson: String): String? = try {
        PushStore.startRegistration()
        ensureFirebase(configJson)
        val messaging = FirebaseMessaging.getInstance()
        messaging.isAutoInitEnabled = true
        messaging.token.addOnCompleteListener { task ->
            val token = if (task.isSuccessful) task.result else null
            if (token != null) {
                PushStore.saveToken(context, token)
                PushStore.finishRegistration(JSONObject().put("token", token))
            } else {
                val error = task.exception?.message ?: "FCM returned no token"
                PushStore.push(
                    context,
                    JSONObject().put("type", "registrationFailed").put("error", error),
                )
                PushStore.finishRegistration(JSONObject().put("error", error))
            }
        }
        null
    } catch (failure: Exception) {
        errorJson("Could not register for push: ${failure.message ?: failure.javaClass.simpleName}")
    }

    fun takeRegistrationFromRust(): String? = PushStore.takeRegistration()

    /** Invalidate the token, so the server can no longer reach this install. */
    fun unregisterFromRust(): String? = try {
        if (FirebaseApp.getApps(context).isNotEmpty()) {
            val messaging = FirebaseMessaging.getInstance()
            messaging.isAutoInitEnabled = false
            messaging.deleteToken()
        }
        PushStore.saveToken(context, null)
        null
    } catch (failure: Exception) {
        errorJson("Could not unregister from push: ${failure.message}")
    }

    fun tokenFromRust(): String? = PushStore.token(context)

    fun takeEventFromRust(): String? = PushStore.take(context)
}

package dev.dioxus.g3_native_plugins.push_notifications

import android.content.Context
import com.google.firebase.FirebaseApp
import com.google.firebase.FirebaseOptions
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import org.json.JSONArray
import org.json.JSONObject

internal object PushStore {
    const val PREFERENCES = "g3_native_plugins.push_notifications"
    private const val EVENTS = "events"
    private const val TOKEN = "token"
    private const val FIREBASE = "firebase"
    private const val LIMIT = 50

    /**
     * The answer to the register() in flight: `{"token": …}` or `{"error": …}`.
     * In memory, unlike the queue: only a process running the plugin
     * registers, and it waits for this answer itself.
     */
    private var registration: String? = null

    /**
     * Persisted rather than held in memory: FCM starts the app's process just
     * to run [PushMessagingService], and a message delivered to a process that
     * is gone before the app opens would otherwise be lost with it. Rust is
     * told after the store, which does nothing in a process without it.
     */
    fun push(context: Context, event: JSONObject) {
        store(context, event)
        PushNotificationsPlugin.notify("event")
    }

    @Synchronized
    private fun store(context: Context, event: JSONObject) {
        val preferences = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
        val queue = JSONArray(preferences.getString(EVENTS, "[]"))
        queue.put(event)
        while (queue.length() > LIMIT) queue.remove(0)
        preferences.edit().putString(EVENTS, queue.toString()).commit()
    }

    /** Before a registration starts, so an earlier answer is not taken for its. */
    @Synchronized
    fun startRegistration() {
        registration = null
    }

    /** Store the registration's answer, success or failure, and tell Rust. */
    fun finishRegistration(answer: JSONObject) {
        synchronized(this) { registration = answer.toString() }
        PushNotificationsPlugin.notify("token")
    }

    @Synchronized
    fun takeRegistration(): String? {
        val taken = registration
        registration = null
        return taken
    }

    @Synchronized
    fun take(context: Context): String? {
        val preferences = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
        val queue = JSONArray(preferences.getString(EVENTS, "[]"))
        if (queue.length() == 0) return null
        val first = queue.getJSONObject(0)
        queue.remove(0)
        preferences.edit().putString(EVENTS, queue.toString()).commit()
        return first.toString()
    }

    fun token(context: Context): String? =
        context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE).getString(TOKEN, null)

    /** Store a token and announce it, but only when it actually changed. */
    fun saveToken(context: Context, token: String?) {
        val preferences = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
        if (preferences.getString(TOKEN, null) == token) return
        preferences.edit().putString(TOKEN, token).commit()
        if (token != null) push(context, JSONObject().put("type", "token").put("token", token))
    }

    fun saveFirebase(context: Context, firebase: JSONObject) {
        context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
            .edit().putString(FIREBASE, firebase.toString()).commit()
    }

    fun firebaseOptions(firebase: JSONObject): FirebaseOptions = FirebaseOptions.Builder()
        .setApplicationId(firebase.getString("applicationId"))
        .setApiKey(firebase.getString("apiKey"))
        .setProjectId(firebase.getString("projectId"))
        .setGcmSenderId(firebase.getString("senderId"))
        .build()

    /**
     * Initialize Firebase from the options the last register() was given, for
     * a process FCM started on its own. Without resources from the
     * google-services plugin nothing else would, and FCM's own code in the
     * service expects a default FirebaseApp.
     */
    fun ensureFirebase(context: Context) {
        if (FirebaseApp.getApps(context).isNotEmpty()) return
        val saved = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
            .getString(FIREBASE, null) ?: return
        try {
            FirebaseApp.initializeApp(context, firebaseOptions(JSONObject(saved)))
        } catch (_: Exception) {
            // A racing initialization already made the app, or the saved
            // values are unreadable; either way there is nothing better to do.
        }
    }
}

/**
 * Where FCM hands over what it does not display itself: every data message,
 * and notification messages that arrive while the app is in the foreground.
 * A notification message that arrives in the background is displayed by FCM
 * and reaches the app only if tapped, as an Intent the plugin reads.
 */
class PushMessagingService : FirebaseMessagingService() {
    override fun onCreate() {
        // Before super, so FCM's own setup in the service finds Firebase.
        PushStore.ensureFirebase(applicationContext)
        super.onCreate()
    }

    override fun onNewToken(token: String) {
        PushStore.saveToken(applicationContext, token)
    }

    override fun onMessageReceived(message: RemoteMessage) {
        val data = JSONObject()
        for ((key, value) in message.data) data.put(key, value)
        val notification = message.notification
        PushStore.push(
            applicationContext,
            JSONObject()
                .put("type", "message")
                .put("messageId", message.messageId ?: JSONObject.NULL)
                .put("title", notification?.title ?: JSONObject.NULL)
                .put("body", notification?.body ?: JSONObject.NULL)
                .put("data", data),
        )
    }
}

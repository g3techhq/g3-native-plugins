package net.g3tech.native_plugins.location_recorder

import android.content.Context
import android.content.SharedPreferences
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/**
 * What the app asked the recorder to do, kept in SharedPreferences so the
 * service can start again with it after a reboot or a restart by the system,
 * when no Rust is running to ask.
 *
 * The JSON is the Rust side's `RecorderConfig`, field for field (camelCase).
 */
internal class RecorderConfig(json: JSONObject, context: Context) {
    val database: String = json.optString("database").ifEmpty {
        File(context.filesDir, "location-recorder.db").absolutePath
    }
    val movingIntervalMs: Long = json.optLong("movingIntervalMs", 5_000L).coerceAtLeast(1_000L)
    val boostIntervalMs: Long = json.optLong("boostIntervalMs", 2_000L).coerceAtLeast(1_000L)
    val boostForMs: Long = json.optLong("boostForMs", 60_000L).coerceAtLeast(0L)
    val stillRadiusM: Double = json.optDouble("stillRadiusM", 75.0)
    val stillAfterMs: Long = json.optLong("stillAfterMs", 300_000L).coerceAtLeast(30_000L)
    val departRadiusM: Double = json.optDouble("departRadiusM", 150.0)
    val safetyCheckMs: Long = json.optLong("safetyCheckMs", 1_200_000L).coerceAtLeast(60_000L)
    val safetyFixTimeoutMs: Long = json.optLong("safetyFixTimeoutMs", 60_000L).coerceAtLeast(5_000L)
    val maxAccuracyM: Double = json.optDouble("maxAccuracyM", 50.0)
    val triggerDevices: Set<String> = json.optJSONArray("triggerDevices").strings()
        .map { it.uppercase() }.toSet()
    val notificationTitle: String = json.optString("notificationTitle").ifEmpty { "Recording trips" }
    val channelName: String = json.optString("channelName").ifEmpty { "Trip recording" }

    companion object {
        private const val PREFS = "g3_native_plugins.location_recorder"
        private const val KEY_CONFIG = "config"
        private const val KEY_ENABLED = "enabled"

        fun prefs(context: Context): SharedPreferences =
            context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

        fun save(context: Context, json: String) {
            prefs(context).edit().putString(KEY_CONFIG, json).putBoolean(KEY_ENABLED, true).apply()
        }

        fun disable(context: Context) {
            prefs(context).edit().putBoolean(KEY_ENABLED, false).apply()
        }

        fun enabled(context: Context): Boolean = prefs(context).getBoolean(KEY_ENABLED, false)

        /** The saved config, or the defaults when the app never started it. */
        fun load(context: Context): RecorderConfig {
            val saved = prefs(context).getString(KEY_CONFIG, null)
            val json = saved?.let { runCatching { JSONObject(it) }.getOrNull() } ?: JSONObject()
            return RecorderConfig(json, context)
        }

        private fun JSONArray?.strings(): List<String> {
            if (this == null) return emptyList()
            return (0 until length()).mapNotNull { optString(it).takeIf(String::isNotEmpty) }
        }
    }
}

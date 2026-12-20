package net.g3tech.native_plugins.location_recorder

import org.json.JSONObject

/**
 * What the running service is doing, for the plugin to report. In memory:
 * the service and the plugin share the app's process. The service updates
 * it and then notifies Rust (`docs/callbacks.md`).
 */
internal object RecorderStatus {
    const val OFF = "off"
    const val MOVING = "moving"
    const val STILL = "still"

    @Volatile var state: String = OFF
    @Volatile var sinceMs: Long? = null
    @Volatile var points: Long = 0L
    @Volatile var database: String? = null
    @Volatile var error: String? = null
    @Volatile var lastFix: JSONObject? = null

    fun json(): JSONObject = JSONObject()
        .put("state", state)
        .put("since", sinceMs ?: JSONObject.NULL)
        .put("points", points)
        .put("database", database ?: JSONObject.NULL)
        .put("error", error ?: JSONObject.NULL)
        .put("lastFix", lastFix ?: JSONObject.NULL)
}

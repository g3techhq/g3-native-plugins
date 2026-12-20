package net.g3tech.native_plugins.location_recorder

import android.location.Location
import org.json.JSONObject

/**
 * The sampling state machine: when to run the GPS. Still, the GPS is off and
 * the significant-motion sensor, a car connecting, a passive fix far away or
 * the periodic safety check wakes it. Moving, it samples every few seconds
 * until the fixes settle inside a small circle, or stop coming (indoors).
 *
 * Plain logic over [Io], so it holds no Android objects. Every call arrives
 * on the service's one handler thread.
 */
internal class Tracker(
    private val config: RecorderConfig,
    private val store: RecorderStore,
    private val io: Io,
) {
    interface Io {
        fun now(): Long
        fun startGps(intervalMs: Long)
        fun stopGps()
        fun armMotion()
        fun disarmMotion()
        fun scheduleTick(delayMs: Long)
        fun safetyFix()
        fun boostUntil(timeMs: Long)
        fun changed()
    }

    var state = RecorderStatus.OFF
        private set
    private var since = 0L
    private val window = ArrayDeque<Location>()
    private var stayLat = 0.0
    private var stayLon = 0.0
    private var lastFixAt = 0L
    private var boostEnds = 0L
    private var points = store.pointCount()

    fun begin() {
        store.event(io.now(), "service_start")
        RecorderStatus.points = points
        RecorderStatus.database = config.database
        moving("start")
    }

    fun end() {
        io.stopGps()
        io.disarmMotion()
        store.event(io.now(), "service_stop")
        state = RecorderStatus.OFF
        RecorderStatus.state = state
        RecorderStatus.sinceMs = null
        io.changed()
    }

    /** A fix from any source; [provider] is what the row records. */
    fun fix(location: Location, provider: String) {
        store.point(location, provider)
        points += 1
        RecorderStatus.points = points
        RecorderStatus.lastFix = JSONObject()
            .put("timestamp", location.time)
            .put("latitude", location.latitude)
            .put("longitude", location.longitude)
            .put("accuracy", if (location.hasAccuracy()) location.accuracy.toDouble() else JSONObject.NULL)
            .put("provider", provider)
        val accurate = !location.hasAccuracy() || location.accuracy <= config.maxAccuracyM
        when (state) {
            RecorderStatus.MOVING -> if (accurate) movingFix(location)
            RecorderStatus.STILL -> if (accurate && distance(location, stayLat, stayLon) > config.departRadiusM) {
                moving("far_fix")
            }
        }
        io.changed()
    }

    private fun movingFix(location: Location) {
        val now = io.now()
        lastFixAt = now
        window.addLast(location)
        while (window.size > 1 && location.time - window.first().time > config.stillAfterMs) {
            window.removeFirst()
        }
        val span = location.time - window.first().time
        if (span < config.stillAfterMs - 2 * config.movingIntervalMs) return
        val lat = window.sumOf { it.latitude } / window.size
        val lon = window.sumOf { it.longitude } / window.size
        if (window.all { distance(it, lat, lon) <= config.stillRadiusM }) still(lat, lon, "settled")
        else io.scheduleTick(config.stillAfterMs)
    }

    /** The alarm: a safety check while still, a "fixes stopped" check while moving. */
    fun tick() {
        when (state) {
            RecorderStatus.STILL -> {
                store.event(io.now(), "safety_check")
                io.safetyFix()
                io.scheduleTick(config.safetyCheckMs)
            }
            RecorderStatus.MOVING -> {
                val quiet = io.now() - lastFixAt
                if (quiet >= config.stillAfterMs) {
                    // No fix for minutes: indoors, most likely. Settle where
                    // the last fix was; a later fix far away starts moving.
                    val last = window.lastOrNull()
                    if (last != null) still(last.latitude, last.longitude, "fixes_stopped")
                    else io.scheduleTick(config.stillAfterMs)
                } else {
                    io.scheduleTick(config.stillAfterMs - quiet)
                }
            }
        }
    }

    fun motion() {
        store.event(io.now(), "motion")
        if (state == RecorderStatus.STILL) moving("motion") else io.armMotion()
    }

    fun device(address: String, name: String?, connected: Boolean, debug: Boolean) {
        val detail = JSONObject().put("address", address).put("name", name ?: JSONObject.NULL)
        if (debug) detail.put("debug", true)
        store.event(io.now(), if (connected) "device_connected" else "device_disconnected", detail.toString())
        if (connected) {
            boostEnds = io.now() + config.boostForMs
            if (state == RecorderStatus.STILL) moving("device") else {
                io.startGps(config.boostIntervalMs)
                io.boostUntil(boostEnds)
            }
        }
        io.changed()
    }

    /** The boost after a car connected has run out. */
    fun boostOver() {
        if (state == RecorderStatus.MOVING && io.now() >= boostEnds) io.startGps(config.movingIntervalMs)
    }

    private fun moving(reason: String) {
        val now = io.now()
        state = RecorderStatus.MOVING
        since = now
        lastFixAt = now
        window.clear()
        store.event(now, "state_moving", reason)
        io.disarmMotion()
        if (now < boostEnds) {
            io.startGps(config.boostIntervalMs)
            io.boostUntil(boostEnds)
        } else {
            io.startGps(config.movingIntervalMs)
        }
        io.scheduleTick(config.stillAfterMs)
        publish()
    }

    private fun still(lat: Double, lon: Double, reason: String) {
        val now = io.now()
        state = RecorderStatus.STILL
        since = now
        stayLat = lat
        stayLon = lon
        window.clear()
        store.event(now, "state_still", reason)
        io.stopGps()
        io.armMotion()
        io.scheduleTick(config.safetyCheckMs)
        publish()
    }

    private fun publish() {
        RecorderStatus.state = state
        RecorderStatus.sinceMs = since
        io.changed()
    }

    private fun distance(location: Location, lat: Double, lon: Double): Float {
        val result = FloatArray(1)
        Location.distanceBetween(location.latitude, location.longitude, lat, lon, result)
        return result[0]
    }
}

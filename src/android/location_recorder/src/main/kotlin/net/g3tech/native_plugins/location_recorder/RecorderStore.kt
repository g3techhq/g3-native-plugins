package net.g3tech.native_plugins.location_recorder

import android.content.ContentValues
import android.database.sqlite.SQLiteDatabase
import android.location.Location
import java.io.File

/**
 * The raw rows, in one SQLite file the app reads with its own SQLite (the
 * Rust side documents this schema as `location_recorder::SCHEMA`; keep the
 * two in step). Write-ahead logging, so the app can read while the service
 * writes.
 *
 * The recorder only appends. What the rows mean (stays, trips, places) is
 * the app's business, in tables of its own in the same file or another.
 */
internal class RecorderStore(path: String) {
    private val db: SQLiteDatabase

    init {
        File(path).parentFile?.mkdirs()
        db = SQLiteDatabase.openDatabase(
            path,
            null,
            SQLiteDatabase.OPEN_READWRITE or SQLiteDatabase.CREATE_IF_NECESSARY or
                SQLiteDatabase.ENABLE_WRITE_AHEAD_LOGGING,
        )
        create(db)
    }

    fun point(location: Location, provider: String) {
        val row = ContentValues()
        row.put("t_ms", location.time)
        row.put("lat", location.latitude)
        row.put("lon", location.longitude)
        if (location.hasAccuracy()) row.put("accuracy_m", location.accuracy.toDouble())
        if (location.hasSpeed()) row.put("speed_mps", location.speed.toDouble())
        if (location.hasBearing()) row.put("bearing", location.bearing.toDouble())
        if (location.hasAltitude()) row.put("altitude_m", location.altitude)
        row.put("provider", provider)
        db.insert("point", null, row)
    }

    fun event(timeMs: Long, kind: String, detail: String? = null) {
        val row = ContentValues()
        row.put("t_ms", timeMs)
        row.put("kind", kind)
        if (detail != null) row.put("detail", detail)
        db.insert("event", null, row)
    }

    fun pointCount(): Long = count(db)

    fun close() = db.close()

    companion object {
        const val SCHEMA_VERSION = 1

        private fun create(db: SQLiteDatabase) {
            db.execSQL(
                "CREATE TABLE IF NOT EXISTS point (" +
                    "id INTEGER PRIMARY KEY, " +
                    "t_ms INTEGER NOT NULL, " +
                    "lat REAL NOT NULL, " +
                    "lon REAL NOT NULL, " +
                    "accuracy_m REAL, " +
                    "speed_mps REAL, " +
                    "bearing REAL, " +
                    "altitude_m REAL, " +
                    "provider TEXT NOT NULL)",
            )
            db.execSQL("CREATE INDEX IF NOT EXISTS point_t_ms ON point (t_ms)")
            db.execSQL(
                "CREATE TABLE IF NOT EXISTS event (" +
                    "id INTEGER PRIMARY KEY, " +
                    "t_ms INTEGER NOT NULL, " +
                    "kind TEXT NOT NULL, " +
                    "detail TEXT)",
            )
            db.execSQL("CREATE INDEX IF NOT EXISTS event_t_ms ON event (t_ms)")
            if (db.version < SCHEMA_VERSION) db.version = SCHEMA_VERSION
        }

        private fun count(db: SQLiteDatabase): Long =
            db.rawQuery("SELECT COUNT(*) FROM point", null).use { cursor ->
                if (cursor.moveToFirst()) cursor.getLong(0) else 0L
            }

        /** Points in an existing file, for the status of a stopped recorder. */
        fun countIn(path: String): Long {
            if (!File(path).exists()) return 0L
            return try {
                val db = SQLiteDatabase.openDatabase(
                    path,
                    null,
                    SQLiteDatabase.OPEN_READONLY or SQLiteDatabase.ENABLE_WRITE_AHEAD_LOGGING,
                )
                try { count(db) } finally { db.close() }
            } catch (_: Exception) {
                0L
            }
        }
    }
}

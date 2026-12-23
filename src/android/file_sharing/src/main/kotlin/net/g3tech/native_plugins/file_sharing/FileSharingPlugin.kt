package net.g3tech.native_plugins.file_sharing

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.system.ErrnoException
import android.system.OsConstants
import android.util.Log
import org.json.JSONObject
import java.io.File

/**
 * Hands one file to the person: the system share sheet, or "save to files".
 *
 * Rust puts the file in [directory] and starts a request with an id of its
 * own; the answer waits under that id until Rust takes it.
 */
class FileSharingPlugin(private val activity: Activity) {
    /** Where Rust puts files to hand over: the only folder the provider serves. */
    fun directoryFromRust(): String = File(activity.cacheDir, DIRECTORY).absolutePath

    fun startFromRust(requestJson: String) {
        val request = JSONObject(requestJson)
        activity.runOnUiThread {
            try {
                activity.startActivity(
                    Intent(activity, FileSharingActivity::class.java).apply {
                        for (key in FileSharingActivity.EXTRAS) putExtra(key, request.getString(key))
                    },
                )
            } catch (error: RuntimeException) {
                store(request.getString("id"), failed(error))
            }
        }
    }

    fun takeResultFromRust(id: String): String? = synchronized(results) { results.remove(id) }

    companion object {
        private const val PLUGIN = "file_sharing"
        internal const val DIRECTORY = "g3-shared-files"

        /** Answers Rust has not taken yet, by request id: `src/file_sharing/mod.rs` reads them. */
        private val results = HashMap<String, String>()

        internal const val SHARED = "shared"
        internal const val SAVED = "saved"
        internal const val CANCELLED = "cancelled"

        /** The reasons Rust has words for; the log has the rest. */
        internal fun failed(error: Throwable): String {
            Log.w("FileSharingPlugin", "The file was not handed over", error)
            val full = generateSequence(error) { it.cause }
                .any { it is ErrnoException && it.errno == OsConstants.ENOSPC }
            return when {
                error is ActivityNotFoundException -> "error:no_app"
                full -> "error:no_space"
                else -> "error:failed"
            }
        }

        /** Store a request's answer, then wake Rust. The first answer counts. */
        internal fun store(id: String, result: String) {
            synchronized(results) { results.getOrPut(id) { result } }
            notify("result")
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
    }
}

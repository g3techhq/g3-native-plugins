package net.g3tech.native_plugins.file_sharing

import android.app.Activity
import android.app.PendingIntent
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException
import kotlin.concurrent.thread

/**
 * An empty, see-through Activity that opens the share sheet or the save dialog
 * and stores the answer. Android restores it, request and all, if a rotation
 * or low memory takes it away while the sheet is up.
 */
class FileSharingActivity : Activity() {
    private val id get() = intent.getStringExtra("id").orEmpty()
    private val name get() = intent.getStringExtra("name").orEmpty()
    private val mime get() = intent.getStringExtra("mime").orEmpty()
    private val file get() = File(intent.getStringExtra("path").orEmpty())
    private var answered = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Rebuilt with its sheet still up: the answer comes to this one.
        if (savedInstanceState != null) return
        try {
            val saving = intent.getStringExtra("action") == "save"
            startActivityForResult(if (saving) saveDialog() else shareSheet(), if (saving) SAVE else SHARE)
        } catch (error: RuntimeException) {
            answer(FileSharingPlugin.failed(error))
        }
    }

    private fun shareSheet(): Intent {
        val uri = FileProvider.getUriForFile(this, "$packageName.g3_shared_files", file, name)
        val send = Intent(Intent.ACTION_SEND).apply {
            type = mime
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_TITLE, name)
            // The sheet's preview, and what carries the permission to read.
            clipData = ClipData.newRawUri(name, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chosen = PendingIntent.getBroadcast(
            this,
            id.hashCode(),
            Intent(this, ShareChosenReceiver::class.java).putExtra("id", id),
            PendingIntent.FLAG_ONE_SHOT or PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return Intent.createChooser(send, null, chosen.intentSender)
    }

    private fun saveDialog() = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        type = documentType(name, mime)
        putExtra(Intent.EXTRA_TITLE, name)
    }

    @Deprecated("The plain Activity's way; this one has no result registry")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        val target = data?.data
        when {
            requestCode == SHARE -> {
                // The sheet closes with the same result whether an app was
                // picked or not, and its broadcast can come a moment later.
                val id = id
                answered = true
                finish()
                Handler(Looper.getMainLooper()).postDelayed({
                    if (!takeChosen(id)) FileSharingPlugin.store(id, FileSharingPlugin.CANCELLED)
                }, CHOSEN_GRACE_MS)
            }
            resultCode != RESULT_OK || target == null -> answer(FileSharingPlugin.CANCELLED)
            else -> {
                val (app, id, file) = Triple(applicationContext, id, file)
                answered = true
                finish()
                thread(name = "g3-save-file") { FileSharingPlugin.store(id, copy(app, file, target)) }
            }
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        // Closed without an answer (its task was swiped away): whoever waits
        // must still hear.
        if (isFinishing && !answered) FileSharingPlugin.store(id, FileSharingPlugin.CANCELLED)
    }

    private fun answer(result: String) {
        answered = true
        FileSharingPlugin.store(id, result)
        finish()
    }

    companion object {
        internal val EXTRAS = listOf("id", "action", "path", "name", "mime")
        private const val SHARE = 1
        private const val SAVE = 2
        private const val CHOSEN_GRACE_MS = 700L

        /** Requests whose sheet has said an app was picked. */
        private val chosen = HashSet<String>()

        internal fun chosen(id: String) {
            synchronized(chosen) { chosen.add(id) }
        }

        private fun takeChosen(id: String) = synchronized(chosen) { chosen.remove(id) }

        /** Write `file` into the document the person made, or remove that document. */
        private fun copy(app: Context, file: File, target: Uri): String = try {
            // "wt": an existing document picked again must not keep its old tail.
            val out = app.contentResolver.openOutputStream(target, "wt") ?: throw IOException("not writable")
            out.use { file.inputStream().use { input -> input.copyTo(it, 64 * 1024) } }
            FileSharingPlugin.SAVED
        } catch (error: Exception) {
            // Half a file is worse than none.
            try {
                DocumentsContract.deleteDocument(app.contentResolver, target)
            } catch (_: Exception) {
            }
            FileSharingPlugin.failed(error)
        }

        /**
         * The type to make the document with. Android adds an extension of its
         * own when the type and the name disagree ("song.musicxml.xml"), so
         * the name's own type wins, and a name Android does not know is saved
         * as plain bytes.
         */
        private fun documentType(name: String, mime: String): String {
            val types = MimeTypeMap.getSingleton()
            val extension = name.substringAfterLast('.', "").lowercase()
            val known = types.getMimeTypeFromExtension(extension)
            return when {
                known != null -> known
                types.getExtensionFromMimeType(mime) == null -> mime
                else -> "application/octet-stream"
            }
        }
    }
}

package net.g3tech.native_plugins.file_sharing

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** Told by the share sheet that an app was picked, which its result does not say. */
class ShareChosenReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getStringExtra("id") ?: return
        FileSharingActivity.chosen(id)
        FileSharingPlugin.store(id, FileSharingPlugin.SHARED)
    }
}

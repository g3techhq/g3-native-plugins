package net.g3tech.native_plugins.location_recorder

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** Starts the recorder again after a reboot or an app update, if it was on. */
class RecorderBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED -> {
                if (RecorderConfig.enabled(context)) {
                    RecorderService.start(context, RecorderService.ACTION_START)
                }
            }
        }
    }
}

/**
 * The service's timer: the safety check while still, and the "no fix for a
 * while" check while moving. An alarm rather than a Handler, because a
 * Handler's clock stops while the device sleeps.
 */
class RecorderAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        // The service is running (it set the alarm), so the app counts as
        // foreground and may deliver to it.
        if (RecorderConfig.enabled(context)) {
            RecorderService.start(context, RecorderService.ACTION_TICK)
        }
    }
}

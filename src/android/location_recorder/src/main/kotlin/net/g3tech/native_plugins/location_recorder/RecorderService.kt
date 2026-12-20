package net.g3tech.native_plugins.location_recorder

import android.Manifest
import android.annotation.SuppressLint
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.bluetooth.BluetoothDevice
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.hardware.Sensor
import android.hardware.SensorManager
import android.hardware.TriggerEvent
import android.hardware.TriggerEventListener
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import java.text.DateFormat
import java.util.Date

/**
 * The always-on recorder: a foreground service of type `location`, so it
 * keeps receiving fixes with the app closed and the screen off. It records
 * fixes and events to [RecorderStore] and leaves their meaning to the app.
 *
 * Only the `gps` and `passive` providers: on a phone with Google services the
 * `network` provider sends Wi-Fi and cell scans to Google, which a private
 * recorder must not cause. Passive fixes are whatever other apps already
 * asked for, at no cost.
 */
class RecorderService : Service() {
    companion object {
        const val ACTION_START = "net.g3tech.native_plugins.location_recorder.START"
        const val ACTION_TICK = "net.g3tech.native_plugins.location_recorder.TICK"
        private const val NOTIFICATION_ID = 0x6E37
        private const val CHANNEL = "g3_location_recorder"
        private const val ALARM_REQUEST = 0x6E37

        fun start(context: Context, action: String) {
            val intent = Intent(context, RecorderService::class.java).setAction(action)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(intent)
            else context.startService(intent)
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, RecorderService::class.java))
        }
    }

    private lateinit var thread: HandlerThread
    private lateinit var handler: Handler
    private var tracker: Tracker? = null
    private var store: RecorderStore? = null
    private var config: RecorderConfig? = null
    private var gpsListener: LocationListener? = null
    private var safetyListener: LocationListener? = null
    private var passiveListener: LocationListener? = null
    private var motionListener: TriggerEventListener? = null
    private var deviceReceiver: BroadcastReceiver? = null
    private var wakeLock: PowerManager.WakeLock? = null
    /** When the newest GPS fix this service asked for was taken. */
    private var lastOwnFixMs = 0L
    private val locations by lazy { getSystemService(Context.LOCATION_SERVICE) as LocationManager }
    private val sensors by lazy { getSystemService(Context.SENSOR_SERVICE) as SensorManager }
    private val alarms by lazy { getSystemService(Context.ALARM_SERVICE) as AlarmManager }

    override fun onCreate() {
        super.onCreate()
        thread = HandlerThread("g3-location-recorder").also { it.start() }
        handler = Handler(thread.looper)
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // A restart by the system arrives with no intent; it counts as a start.
        val action = intent?.action ?: ACTION_START
        if (!RecorderConfig.enabled(this)) {
            stopSelf()
            return START_NOT_STICKY
        }
        if (!foreground()) return START_NOT_STICKY
        handler.post {
            when {
                tracker == null -> begin()
                action == ACTION_TICK -> tracker?.tick()
                // Started again with a new config.
                else -> { teardown(); begin() }
            }
        }
        return START_STICKY
    }

    /** Become a foreground service within Android's five seconds, or stop. */
    private fun foreground(): Boolean {
        val config = RecorderConfig.load(this).also { config = it }
        return try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(NOTIFICATION_ID, notification(config, null), ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION)
            } else {
                startForeground(NOTIFICATION_ID, notification(config, null))
            }
            true
        } catch (error: Exception) {
            // Android refuses a location service without the location
            // permission, or one started from the background without
            // "Allow all the time".
            RecorderStatus.error = "Could not start recording: ${error.message}"
            RecorderStatus.state = RecorderStatus.OFF
            LocationRecorderPlugin.notify("status")
            stopSelf()
            false
        }
    }

    private fun begin() {
        val config = config ?: return
        val store = try {
            RecorderStore(config.database)
        } catch (error: Exception) {
            RecorderStatus.error = "Could not open ${config.database}: ${error.message}"
            LocationRecorderPlugin.notify("status")
            stopSelf()
            return
        }
        this.store = store
        RecorderStatus.error = null
        val tracker = Tracker(config, store, Io(config))
        this.tracker = tracker
        listenPassive(tracker)
        listenDevices(tracker, config)
        tracker.begin()
    }

    override fun onDestroy() {
        handler.post {
            teardown()
            thread.quitSafely()
        }
        super.onDestroy()
    }

    /** Undo [begin]. On the handler thread. */
    private fun teardown() {
        tracker?.end()
        passiveListener?.let { locations.removeUpdates(it) }
        passiveListener = null
        safetyListener?.let { locations.removeUpdates(it) }
        safetyListener = null
        deviceReceiver?.let { runCatching { unregisterReceiver(it) } }
        deviceReceiver = null
        alarms.cancel(alarmIntent())
        wakeLock?.takeIf { it.isHeld }?.release()
        store?.close()
        tracker = null
        store = null
    }

    // ---- What the tracker asks for ----

    private inner class Io(private val config: RecorderConfig) : Tracker.Io {
        override fun now(): Long = System.currentTimeMillis()

        @SuppressLint("MissingPermission")
        override fun startGps(intervalMs: Long) {
            gpsListener?.let { locations.removeUpdates(it) }
            val listener = LocationListener { location ->
                lastOwnFixMs = location.time
                tracker?.fix(location, LocationManager.GPS_PROVIDER)
            }
            gpsListener = listener
            try {
                locations.requestLocationUpdates(LocationManager.GPS_PROVIDER, intervalMs, 0f, listener, thread.looper)
            } catch (error: Exception) {
                RecorderStatus.error = "GPS unavailable: ${error.message}"
            }
        }

        override fun stopGps() {
            gpsListener?.let { locations.removeUpdates(it) }
            gpsListener = null
        }

        override fun armMotion() {
            val sensor = sensors.getDefaultSensor(Sensor.TYPE_SIGNIFICANT_MOTION) ?: return
            motionListener?.let { sensors.cancelTriggerSensor(it, sensor) }
            val listener = object : TriggerEventListener() {
                override fun onTrigger(event: TriggerEvent?) {
                    handler.post { motionListener = null; tracker?.motion() }
                }
            }
            motionListener = listener
            sensors.requestTriggerSensor(listener, sensor)
        }

        override fun disarmMotion() {
            val sensor = sensors.getDefaultSensor(Sensor.TYPE_SIGNIFICANT_MOTION) ?: return
            motionListener?.let { sensors.cancelTriggerSensor(it, sensor) }
            motionListener = null
        }

        override fun scheduleTick(delayMs: Long) {
            val at = SystemClock.elapsedRealtime() + delayMs
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                alarms.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, alarmIntent())
            } else {
                alarms.set(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, alarmIntent())
            }
        }

        @SuppressLint("MissingPermission", "WakelockTimeout")
        override fun safetyFix() {
            if (safetyListener != null) return
            val lock = (getSystemService(Context.POWER_SERVICE) as PowerManager)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "g3:location-recorder-check")
            lock.acquire(config.safetyFixTimeoutMs + 5_000L)
            wakeLock = lock
            val done = Runnable {
                safetyListener?.let { locations.removeUpdates(it) }
                safetyListener = null
                if (lock.isHeld) lock.release()
            }
            val listener = LocationListener { location ->
                handler.removeCallbacks(done)
                done.run()
                lastOwnFixMs = location.time
                tracker?.fix(location, LocationManager.GPS_PROVIDER)
            }
            safetyListener = listener
            try {
                locations.requestLocationUpdates(LocationManager.GPS_PROVIDER, 1_000L, 0f, listener, thread.looper)
                handler.postDelayed(done, config.safetyFixTimeoutMs)
            } catch (_: Exception) {
                done.run()
            }
        }

        override fun boostUntil(timeMs: Long) {
            handler.postDelayed({ tracker?.boostOver() }, (timeMs - now()).coerceAtLeast(0L) + 100L)
        }

        override fun changed() {
            val state = tracker?.state ?: RecorderStatus.OFF
            // Stopping: the service takes its notification with it.
            if (state != RecorderStatus.OFF) {
                (getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager)
                    .notify(NOTIFICATION_ID, notification(config, state))
            }
            LocationRecorderPlugin.notify("status")
        }
    }

    // ---- Sources besides the GPS ----

    @SuppressLint("MissingPermission")
    private fun listenPassive(tracker: Tracker) {
        val listener = LocationListener { location ->
            // While this service runs the GPS, its own fixes come through
            // here too, some relabelled `fused` by Google's location
            // service, and the last one arrives again just after the GPS
            // stops: only other apps' fixes, while the GPS is off, count.
            val gpsOn = gpsListener != null || safetyListener != null
            val echo = kotlin.math.abs(location.time - lastOwnFixMs) <= 2_000L
            if (!gpsOn && !echo) tracker.fix(location, LocationManager.PASSIVE_PROVIDER + ":" + location.provider)
        }
        passiveListener = listener
        runCatching {
            locations.requestLocationUpdates(LocationManager.PASSIVE_PROVIDER, 0L, 0f, listener, thread.looper)
        }
    }

    /**
     * Bluetooth connections of the devices the app named (the car), and in a
     * debuggable build a broadcast that fakes one, since an emulator has no
     * Bluetooth: `adb shell am broadcast -a <package>.LOCATION_RECORDER_DEBUG_DEVICE
     * --es address AA:BB:CC:DD:EE:FF --ez connected true`.
     */
    @SuppressLint("MissingPermission")
    private fun listenDevices(tracker: Tracker, config: RecorderConfig) {
        val debugAction = "$packageName.LOCATION_RECORDER_DEBUG_DEVICE"
        val debuggable = applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0
        val bluetooth = Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
            checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED
        if (config.triggerDevices.isEmpty() && !debuggable) return
        val filter = IntentFilter()
        if (bluetooth && config.triggerDevices.isNotEmpty()) {
            filter.addAction(BluetoothDevice.ACTION_ACL_CONNECTED)
            filter.addAction(BluetoothDevice.ACTION_ACL_DISCONNECTED)
        }
        if (debuggable) filter.addAction(debugAction)
        if (filter.countActions() == 0) return
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                if (intent.action == debugAction) {
                    val address = intent.getStringExtra("address")?.uppercase() ?: return
                    val connected = intent.getBooleanExtra("connected", true)
                    tracker.device(address, intent.getStringExtra("name"), connected, true)
                    return
                }
                @Suppress("DEPRECATION")
                val device = intent.getParcelableExtra<BluetoothDevice>(BluetoothDevice.EXTRA_DEVICE) ?: return
                val address = device.address.uppercase()
                if (address !in config.triggerDevices) return
                val name = runCatching { device.name }.getOrNull()
                tracker.device(address, name, intent.action == BluetoothDevice.ACTION_ACL_CONNECTED, false)
            }
        }
        deviceReceiver = receiver
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            // Exported only for the debug broadcast, which adb sends.
            val exported = if (debuggable) Context.RECEIVER_EXPORTED else Context.RECEIVER_NOT_EXPORTED
            registerReceiver(receiver, filter, null, handler, exported)
        } else {
            registerReceiver(receiver, filter, null, handler)
        }
    }

    // ---- Notification and alarm ----

    private fun alarmIntent(): PendingIntent = PendingIntent.getBroadcast(
        this,
        ALARM_REQUEST,
        Intent(this, RecorderAlarmReceiver::class.java),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )

    private fun notification(config: RecorderConfig, state: String?): Notification {
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL, config.channelName, NotificationManager.IMPORTANCE_LOW)
                    .apply { setShowBadge(false) },
            )
        }
        val since = RecorderStatus.sinceMs?.let { DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(it)) }
        val text = when (state) {
            RecorderStatus.MOVING -> "Moving since $since"
            RecorderStatus.STILL -> "Still since $since"
            else -> "Starting"
        }
        val launch = packageManager.getLaunchIntentForPackage(packageName)?.let {
            PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_IMMUTABLE)
        }
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, CHANNEL)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }
        return builder
            .setSmallIcon(applicationInfo.icon)
            .setContentTitle(config.notificationTitle)
            .setContentText(text)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(launch)
            .build()
    }
}

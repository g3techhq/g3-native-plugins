package net.g3tech.native_plugins.media

import android.app.Activity
import android.app.Application
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.PictureInPictureParams
import android.app.RemoteAction
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.Rect
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.Drawable
import android.graphics.drawable.Icon
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Rational
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.webkit.WebView
import androidx.activity.ComponentActivity
import java.net.HttpURLConnection
import java.net.URL
import org.json.JSONObject

class MediaPlugin(private val activity: Activity) {
    companion object {
        private const val ACTION_PIP_COMMAND =
            "net.g3tech.native_plugins.media.PIP_COMMAND"
        private const val EXTRA_COMMAND = "command"
        private const val COMMAND_REWIND = "rewind"
        private const val COMMAND_TOGGLE = "toggle"
        private const val COMMAND_FORWARD = "forward"
        private const val COMMAND_PLAY = "play"
        private const val COMMAND_PAUSE = "pause"
        private const val COMMAND_SEEK = "seek"
        private const val ARTWORK_MAX_PX = 512

        /// How long a paused player keeps its foreground service: twice
        /// Media3's default, for a longer break. Dropping it at once left a
        /// paused app cached, then frozen: a headset's Play reached a process
        /// that could not answer, and a resume from the background was refused
        /// a new foreground start, so playback died with the screen off once
        /// its buffer ran out.
        private const val PAUSED_FOREGROUND_MS = 20 * 60 * 1000L

        /// Read by the WebView that the Gateway3B fork's `dx` generates: while
        /// it is "true", the WebView ignores its Activity pausing it. A WebView
        /// from another `dx` pauses as before, and playback still resumes
        /// through `scheduleWebPlaybackResume`, with the gap that leaves.
        private const val KEEP_WEBVIEW_RUNNING = "dioxus.webview.keep_running"

        /// Reads what the system media controls show straight from the player,
        /// so position and duration are the element's own rather than a copy
        /// that drifts. Title, artist and artwork come from the data
        /// attributes of the element marked `data-g3-media` (see the README).
        /// `channel` and `thumbnail` are read too, as older names for them.
        private const val PLAYER_STATE_SCRIPT =
            "(() => { const v=document.querySelector('[data-g3-media] video, video[data-g3-media]');" +
                "if(!v)return null;const s=document.querySelector('[data-g3-media]');" +
                "const d=(s&&s.dataset)||{};let art='';" +
                "const a=d.artwork||d.thumbnail;try{if(a)art=new URL(a,location.href).href;}catch(e){}" +
                "return {position:v.currentTime||0," +
                "duration:Number.isFinite(v.duration)?v.duration:0," +
                "rate:v.playbackRate||1,title:d.title||'',artist:d.artist||d.channel||'',artwork:art};})()"

        /// Android shrinks the whole Activity into the picture-in-picture
        /// window, and the WebView with it: without this the window showed
        /// the entire page scaled down. While `<html data-android-pip>` is
        /// set, only the marked player is drawn, filling the window on black,
        /// with its video centered in it; the video's own controls give way to
        /// the window's actions. Everything inside the marked element stays
        /// visible (an iframe, artwork, captions), and whatever the page hides
        /// with `display: none` stays hidden. A page overrides the rest only
        /// with `!important` rules of higher specificity.
        private const val PIP_STYLE_CSS =
            "html[data-android-pip],html[data-android-pip] body{background:#000!important;overflow:hidden!important}" +
                "html[data-android-pip] body *{visibility:hidden!important}" +
                "html[data-android-pip] *:has([data-g3-media]),html[data-android-pip] [data-g3-media] *:has(video){" +
                "transform:none!important;filter:none!important;contain:none!important;will-change:auto!important}" +
                "html[data-android-pip] [data-g3-media],html[data-android-pip] [data-g3-media] *{visibility:visible!important}" +
                "html[data-android-pip] [data-g3-media],html[data-android-pip] [data-g3-media] video{" +
                "position:fixed!important;inset:0!important;width:100vw!important;height:100vh!important;" +
                "max-width:none!important;max-height:none!important;margin:0!important;border-radius:0!important;" +
                "background-color:#000!important;transform:none!important}" +
                "html[data-android-pip] [data-g3-media]{z-index:2147483647!important}" +
                "html[data-android-pip] [data-g3-media] video,html[data-android-pip] video[data-g3-media]{object-fit:contain!important}" +
                "html[data-android-pip] video::-webkit-media-controls{display:none!important}"

        /// Where the marked player's video sits, in CSS pixels, with the
        /// viewport width to scale them to the WebView's own pixels.
        private const val PLAYER_RECT_SCRIPT =
            "(() => { const v=document.querySelector('[data-g3-media] video, video[data-g3-media]');" +
                "if(!v)return null;const r=v.getBoundingClientRect();" +
                "return {x:r.left,y:r.top,w:r.width,h:r.height,vw:window.innerWidth};})()"

        private const val PIP_STYLE_SCRIPT =
            "(() => { if(document.getElementById('g3-media-pip-style'))return;" +
                "const s=document.createElement('style');s.id='g3-media-pip-style';" +
                "s.textContent='$PIP_STYLE_CSS';(document.head||document.documentElement).prepend(s);})();"
    }

    private var commandReceiver: BroadcastReceiver? = null
    private var mediaSession: MediaSession? = null
    private var serviceForeground = false
    private var artworkUrl = ""
    private var artwork: Bitmap? = null
    private var pipListenerRegistered = false
    private var pipWidth = 16
    private var pipHeight = 9
    private var isPlaying = true
    private var playbackActive = false
    private var playbackTitle = ""
    private var lifecycleCallbacks: Application.ActivityLifecycleCallbacks? = null
    private var pendingWebPlaybackResume: Runnable? = null
    private val mainHandler = Handler(Looper.getMainLooper())
    private var pendingDetach: Runnable? = null
    /// The notification last shown, for leaving foreground after a pause.
    private var lastNotification: Notification? = null
    // The plugin is prepared from a running app, so it starts out resumed.
    private var activityResumed = true

    private fun findWebView(view: View): WebView? {
        if (view is WebView) return view
        if (view is ViewGroup) {
            for (index in 0 until view.childCount) {
                findWebView(view.getChildAt(index))?.let { return it }
            }
        }
        return null
    }

    /// What the page was last told, so a resume can correct a stale state.
    private var pipDomActive = false

    /// Brings the page in line with the Activity. The event goes out only on
    /// a real change: a page's handler (one may recover playback) must
    /// run once per edge, though the mode listener, a resume and every `prepare`
    /// (a hosted app's host calls it before each media call) all land here.
    /// The attribute and stylesheet are set again regardless, for a page that
    /// reloaded meanwhile.
    private fun syncPictureInPictureDomState(
        active: Boolean = Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            activity.isInPictureInPictureMode,
    ) {
        setPictureInPictureDomState(active, announce = active != pipDomActive)
    }

    /// Picture-in-picture pauses the Activity but keeps it on screen, and wry
    /// pauses its WebView with the Activity. With nothing playing to keep it
    /// running, the paused WebView stopped drawing: the window kept the full
    /// page as it was, though the page had been told to show only the video.
    /// Posted, so it lands after wry's own pause whichever comes first.
    /// Playback has its own resume (`scheduleWebPlaybackResume`), and a second
    /// one would reset Chromium's audio clock.
    private fun keepWebViewDrawingInPictureInPicture() {
        val root = activity.window.decorView
        root.post {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O || !activity.isInPictureInPictureMode) {
                return@post
            }
            if (playbackActive) return@post
            findWebView(root)?.let { webView ->
                webView.onResume()
                webView.resumeTimers()
                webViewResumedForPictureInPicture = true
            }
        }
    }

    /// Set while the WebView runs only because picture-in-picture resumed it.
    private var webViewResumedForPictureInPicture = false

    /// The window was closed, not expanded, so the Activity stopped: pause
    /// the WebView again, as wry would have, unless playback carries on in
    /// the background. Not on leaving picture-in-picture itself: that comes
    /// before an expanding Activity resumes, and pausing there dropped a
    /// paused video's picture, leaving it black.
    private fun pauseWebViewAfterPictureInPicture() {
        if (!webViewResumedForPictureInPicture) return
        webViewResumedForPictureInPicture = false
        if (playbackActive) return
        findWebView(activity.window.decorView)?.onPause()
    }

    /// The window background while the WebView is hidden, to put back.
    private var savedWindowBackground: Drawable? = null
    private var pipRevealPending = false

    /// Back to full screen, the window grows before the WebView has drawn a
    /// frame at the new size: its last one, the small video, sat in the top
    /// left of a white page (the theme's window and the WebView's own
    /// background) until the page popped in. Show black instead, then fade
    /// the page in once it has drawn.
    private fun coverWebViewUntilRedrawn(webView: WebView) {
        if (!pipRevealPending) {
            savedWindowBackground = activity.window.decorView.background
            activity.window.setBackgroundDrawable(ColorDrawable(Color.BLACK))
        }
        pipRevealPending = true
        webView.animate().cancel()
        webView.alpha = 0f
    }

    private fun revealWebView() {
        if (!pipRevealPending) return
        pipRevealPending = false
        val restoreBackground = Runnable {
            if (!pipRevealPending) {
                activity.window.setBackgroundDrawable(savedWindowBackground)
                savedWindowBackground = null
            }
        }
        val webView = findWebView(activity.window.decorView)
        if (webView == null) {
            restoreBackground.run()
            return
        }
        webView.animate().alpha(1f).setDuration(150).withEndAction(restoreBackground).start()
    }

    private fun setPictureInPictureDomState(active: Boolean, announce: Boolean) {
        val leaving = pipDomActive && !active
        pipDomActive = active
        val state = if (active) "true" else "false"
        val stateUpdate = if (active) {
            "document.documentElement.dataset.androidPip='true';"
        } else {
            "delete document.documentElement.dataset.androidPip;"
        }
        val event = if (announce) {
            "window.dispatchEvent(new CustomEvent('g3mediapictureinpicturechange'," +
                "{detail:{active:$state}}))"
        } else {
            ""
        }
        val script = PIP_STYLE_SCRIPT + stateUpdate + event
        val webView = findWebView(activity.window.decorView) ?: return
        if (!leaving) {
            webView.evaluateJavascript(script, null)
            return
        }
        coverWebViewUntilRedrawn(webView)
        webView.evaluateJavascript(script) {
            // Called once a frame with the page as it is now has been drawn.
            webView.postVisualStateCallback(
                SystemClock.uptimeMillis(),
                object : WebView.VisualStateCallback() {
                    override fun onComplete(requestId: Long) = revealWebView()
                },
            )
        }
    }

    /// Tells the page whether the Activity is in the background. While media
    /// plays the WebView is kept running and visible, so the page cannot
    /// tell for itself: a OnePlus with the screen off or on its home screen
    /// left it both visible and focused. `html[data-g3-app-background]`
    /// is set from the Activity's pause until its resume.
    private fun markPageBackground(background: Boolean) {
        val script = if (background) {
            "document.documentElement.dataset.g3AppBackground='true'"
        } else {
            "delete document.documentElement.dataset.g3AppBackground"
        }
        findWebView(activity.window.decorView)?.evaluateJavascript(script, null)
    }

    private fun notifyWebPlaybackResume() {
        findWebView(activity.window.decorView)?.evaluateJavascript(
            "window.dispatchEvent(new Event('g3mediaplaybackresume'))",
            null,
        )
    }

    /// wry pauses its WebView with the Activity, on an app switch and with the
    /// screen turned off alike, and Chromium pauses the page's video as soon
    /// as its WebView is paused. Resuming it straight after cut the audio out
    /// for a few hundred milliseconds each time. While media plays, the
    /// WebView keeps running instead, as it did before wry paused it.
    private fun keepWebViewRunning(keep: Boolean) {
        if (keep) {
            System.setProperty(KEEP_WEBVIEW_RUNNING, "true")
        } else {
            System.clearProperty(KEEP_WEBVIEW_RUNNING)
        }
    }

    private fun scheduleWebPlaybackResume() {
        val root = activity.window.decorView
        pendingWebPlaybackResume?.let(root::removeCallbacks)
        val resume = Runnable {
            pendingWebPlaybackResume = null
            if (!playbackActive) return@Runnable
            // The host pauses its WebView with the Activity. Resume it only at
            // that real lifecycle boundary; doing this for every HTML play
            // event repeatedly reset Chromium's audio clock and timers.
            findWebView(root)?.let { webView ->
                webView.onResume()
                webView.resumeTimers()
            }
            notifyWebPlaybackResume()
        }
        pendingWebPlaybackResume = resume
        root.post(resume)
    }

    /// Switching to another app hides the window, and Chromium pauses any
    /// video with an audio track once its WebView reports a hidden window.
    /// Turning the screen off leaves the window visible, which is why only the
    /// app switch stopped playback. While playback is active, hand the WebView
    /// a visible window straight back so the video keeps its audio running.
    /// A dismissed PiP window also hides it, and that one should stop.
    private val windowVisibilityListener =
        ViewTreeObserver.OnWindowVisibilityChangeListener { visibility ->
            if (visibility == View.VISIBLE || !playbackActive) return@OnWindowVisibilityChangeListener
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && activity.isInPictureInPictureMode) {
                return@OnWindowVisibilityChangeListener
            }
            findWebView(activity.window.decorView)?.dispatchWindowVisibilityChanged(View.VISIBLE)
        }
    private var windowVisibilityObserver: ViewTreeObserver? = null

    private fun ensureWindowVisibilityListener() {
        val observer = activity.window.decorView.viewTreeObserver
        if (observer === windowVisibilityObserver && observer.isAlive) return
        // Some Android 11 builds (a Galaxy Tab A, for one) lack the method and
        // crashed the app on the first playback. Without it background audio
        // stops with the window, as it would without this listener.
        try {
            observer.addOnWindowVisibilityChangeListener(windowVisibilityListener)
        } catch (missing: NoSuchMethodError) {
            return
        }
        windowVisibilityObserver = observer
    }

    /// Once playback stops in the background, give the WebView the window's
    /// real visibility so the page stops rendering and its timers slow down.
    private fun restoreWebViewWindowVisibility() {
        val root = activity.window.decorView
        if (root.windowVisibility == View.VISIBLE) return
        findWebView(root)?.dispatchWindowVisibilityChanged(root.windowVisibility)
    }

    private fun ensureActivityLifecycleCallbacks() {
        if (lifecycleCallbacks != null) return
        val callbacks = object : Application.ActivityLifecycleCallbacks {
            override fun onActivityPaused(paused: Activity) {
                if (paused !== activity) return
                activityResumed = false
                markPageBackground(true)
                if (playbackActive) scheduleWebPlaybackResume()
                keepWebViewDrawingInPictureInPicture()
            }

            override fun onActivityStopped(stopped: Activity) {
                if (stopped === activity && playbackActive) scheduleWebPlaybackResume()
                if (stopped === activity) pauseWebViewAfterPictureInPicture()
            }

            override fun onActivityResumed(resumed: Activity) {
                if (resumed === activity) {
                    activityResumed = true
                    markPageBackground(false)
                    webViewResumedForPictureInPicture = false
                }
                // Back from picture-in-picture to full screen. The mode
                // listener normally said so already; if the page missed it,
                // it must not go on showing only the video.
                if (resumed === activity && pipDomActive) {
                    activity.window.decorView.post { syncPictureInPictureDomState() }
                }
                // A closed window paused the WebView, and its draw callback
                // waits for it. Never leave the page hidden for long.
                if (resumed === activity && pipRevealPending) {
                    activity.window.decorView.postDelayed({ revealWebView() }, 700)
                }
                if (resumed === activity && playbackActive) {
                    activity.window.decorView.post { notifyWebPlaybackResume() }
                }
            }

            override fun onActivityDestroyed(destroyed: Activity) {
                if (destroyed !== activity) return
                pendingWebPlaybackResume?.let(activity.window.decorView::removeCallbacks)
                pendingWebPlaybackResume = null
                releasePlayback()
                windowVisibilityObserver?.takeIf { it.isAlive }
                    ?.removeOnWindowVisibilityChangeListener(windowVisibilityListener)
                windowVisibilityObserver = null
                activity.application.unregisterActivityLifecycleCallbacks(this)
                lifecycleCallbacks = null
            }

            override fun onActivityCreated(created: Activity, state: Bundle?) = Unit
            override fun onActivityStarted(started: Activity) = Unit
            override fun onActivitySaveInstanceState(activity: Activity, state: Bundle) = Unit
        }
        activity.application.registerActivityLifecycleCallbacks(callbacks)
        lifecycleCallbacks = callbacks
    }

    private fun commandPendingIntent(command: String, requestCode: Int): PendingIntent {
        val intent = Intent(ACTION_PIP_COMMAND).apply {
            setPackage(activity.packageName)
            putExtra(EXTRA_COMMAND, command)
        }
        return PendingIntent.getBroadcast(
            activity,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    private fun pipActions(): List<RemoteAction> = listOf(
        RemoteAction(
            Icon.createWithResource(activity, android.R.drawable.ic_media_rew),
            "Back 10 seconds",
            "Back 10 seconds",
            commandPendingIntent(COMMAND_REWIND, 7101),
        ),
        RemoteAction(
            Icon.createWithResource(
                activity,
                if (isPlaying) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play,
            ),
            if (isPlaying) "Pause" else "Play",
            if (isPlaying) "Pause" else "Play",
            commandPendingIntent(COMMAND_TOGGLE, 7102),
        ),
        RemoteAction(
            Icon.createWithResource(activity, android.R.drawable.ic_media_ff),
            "Forward 10 seconds",
            "Forward 10 seconds",
            commandPendingIntent(COMMAND_FORWARD, 7103),
        ),
    )

    private fun buildPictureInPictureParams(sourceRectHint: Rect? = null): PictureInPictureParams {
        val builder = PictureInPictureParams.Builder()
            .setAspectRatio(Rational(pipWidth.coerceAtLeast(1), pipHeight.coerceAtLeast(1)))
            .setActions(pipActions())
        sourceRectHint?.let(builder::setSourceRectHint)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            builder.setSeamlessResizeEnabled(true)
        }
        return builder.build()
    }

    private fun updatePictureInPictureParams() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        activity.setPictureInPictureParams(buildPictureInPictureParams())
    }

    private fun runPlaybackCommand(command: String, positionMs: Long = 0L) {
        val root = activity.window.decorView
        val webView = findWebView(root) ?: return
        if (command == COMMAND_PLAY || command == COMMAND_TOGGLE) {
            // Pausing in the background gave the WebView its hidden window back,
            // and Chromium will not start a video in a hidden page. A headset or
            // the system controls asking to play have to show it first.
            if (root.windowVisibility != View.VISIBLE) {
                webView.dispatchWindowVisibilityChanged(View.VISIBLE)
            }
            // The host paused the WebView and its timers with the Activity.
            // Waiting for the page's own play event to resume them (through
            // `setPlaybackActiveFromRust`) asked a paused page to report that
            // it had started.
            if (!activityResumed) {
                webView.onResume()
                webView.resumeTimers()
            }
        }
        val script = when (command) {
            COMMAND_PLAY ->
                "(() => { const v=document.querySelector('[data-g3-media] video, video[data-g3-media]');" +
                    "if(!v)return 'missing';v.__g3PlaybackIntent=true;" +
                    "v.play().catch(()=>{});return 'playing';})()"
            COMMAND_PAUSE ->
                "(() => { const v=document.querySelector('[data-g3-media] video, video[data-g3-media]');" +
                    "if(!v)return 'missing';v.__g3PlaybackIntent=false;v.pause();return 'paused';})()"
            COMMAND_SEEK ->
                "(() => { const v=document.querySelector('[data-g3-media] video, video[data-g3-media]');" +
                    "if(!v)return 'missing';v.currentTime=${positionMs / 1000.0};return 'sought';})()"
            COMMAND_REWIND ->
                "(() => { const v=document.querySelector('[data-g3-media] video, video[data-g3-media]');" +
                    "if(!v)return 'missing';v.currentTime=Math.max(0,v.currentTime-10);return 'rewound';})()"
            COMMAND_FORWARD ->
                "(() => { const v=document.querySelector('[data-g3-media] video, video[data-g3-media]');" +
                    "if(!v)return 'missing';const end=Number.isFinite(v.duration)?v.duration:v.currentTime+10;" +
                    "v.currentTime=Math.min(end,v.currentTime+10);return 'forwarded';})()"
            COMMAND_TOGGLE ->
                "(() => { const v=document.querySelector('[data-g3-media] video, video[data-g3-media]');" +
                    "if(!v)return 'missing';if(v.paused){v.__g3PlaybackIntent=true;" +
                    "v.play().catch(()=>{});return 'playing';}" +
                    "v.__g3PlaybackIntent=false;v.pause();return 'paused';})()"
            else -> return
        }
        webView.evaluateJavascript(script) { result ->
            val playing = when (result?.trim('"')) {
                "playing" -> true
                "paused" -> false
                else -> return@evaluateJavascript
            }
            isPlaying = playing
            // The session's state decides whether the next headset press
            // means Play or Pause. It used to follow only the page's reports,
            // and pausing an element the browser had already paused reports
            // nothing: the session stayed "playing", every press asked for
            // Pause again, and the headset could no longer start the video.
            if (playing != playbackActive) {
                applyPlaybackActive(playing, "")
            } else {
                updatePictureInPictureParams()
            }
        }
    }

    private fun keyEventOf(intent: Intent): KeyEvent? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT, KeyEvent::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT)
        }

    private fun ensureMediaSession(): MediaSession {
        mediaSession?.let { return it }
        // The session is what the system media controls and a headset's
        // buttons talk to. Without one, Android hands a Play/Pause press to
        // whichever other app last had a session.
        val session = MediaSession(activity, "G3NativeMedia")
        session.setCallback(object : MediaSession.Callback() {
            override fun onPlay() = runPlaybackCommand(COMMAND_PLAY)
            override fun onPause() = runPlaybackCommand(COMMAND_PAUSE)
            override fun onStop() = runPlaybackCommand(COMMAND_PAUSE)
            override fun onSeekTo(pos: Long) = runPlaybackCommand(COMMAND_SEEK, pos)
            override fun onFastForward() = runPlaybackCommand(COMMAND_FORWARD)
            override fun onRewind() = runPlaybackCommand(COMMAND_REWIND)

            // A headset's single button is Play/Pause, which the platform
            // turns into Play or Pause from the session's last state. Ask the
            // element instead: it knows whether it is paused, the session
            // only knows what it was last told.
            override fun onMediaButtonEvent(mediaButtonIntent: Intent): Boolean {
                val event = keyEventOf(mediaButtonIntent)
                    ?: return super.onMediaButtonEvent(mediaButtonIntent)
                if (event.keyCode != KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE &&
                    event.keyCode != KeyEvent.KEYCODE_HEADSETHOOK
                ) {
                    return super.onMediaButtonEvent(mediaButtonIntent)
                }
                if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                    runPlaybackCommand(COMMAND_TOGGLE)
                }
                return true
            }
        })
        session.setSessionActivity(launchPendingIntent())
        mediaSession = session
        return session
    }

    private fun launchPendingIntent(): PendingIntent? {
        val launch = activity.packageManager.getLaunchIntentForPackage(activity.packageName)
            ?: return null
        return PendingIntent.getActivity(
            activity,
            0,
            launch,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    /// Reads the player and republishes the session, the notification and the
    /// foreground service to match it. Called for every play, pause, seek and
    /// rate change, which are rare enough that re-reading is cheaper than
    /// tracking.
    ///
    /// Playback counts from when the page claims it, which can be before there
    /// is a player to read: a video still being looked up. It is published as
    /// loading. Waiting for the player meant that leaving the app meanwhile
    /// left a process Android saw no media in, which it may freeze, and which
    /// it refuses a foreground service once it is in the background.
    private fun publishPlaybackState() {
        val webView = findWebView(activity.window.decorView) ?: return
        webView.evaluateJavascript(PLAYER_STATE_SCRIPT) { result ->
            val session = mediaSession ?: return@evaluateJavascript
            val player = result?.takeIf { it != "null" }
                ?.let { runCatching { JSONObject(it) }.getOrNull() }
            val playing = playbackActive
            if (player == null) {
                // Given up before there was a player: controls for it could
                // not play anything.
                if (!playing) {
                    releasePlayback()
                    return@evaluateJavascript
                }
                // The last video's picture is not this one's.
                artworkUrl = ""
                artwork = null
            }
            val state = player ?: JSONObject()
            val title = state.optString("title").ifBlank { playbackTitle }
            val artist = state.optString("artist")
            loadArtwork(state.optString("artwork"))

            val metadata = MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
                .putLong(
                    MediaMetadata.METADATA_KEY_DURATION,
                    (state.optDouble("duration", 0.0) * 1000).toLong(),
                )
            artwork?.let { metadata.putBitmap(MediaMetadata.METADATA_KEY_ART, it) }
            session.setMetadata(metadata.build())

            val actions = PlaybackState.ACTION_PLAY_PAUSE or
                PlaybackState.ACTION_SEEK_TO or
                PlaybackState.ACTION_FAST_FORWARD or
                PlaybackState.ACTION_REWIND or
                PlaybackState.ACTION_STOP or
                if (playing) PlaybackState.ACTION_PAUSE else PlaybackState.ACTION_PLAY
            session.setPlaybackState(
                PlaybackState.Builder()
                    .setActions(actions)
                    .setState(
                        when {
                            player == null -> PlaybackState.STATE_BUFFERING
                            playing -> PlaybackState.STATE_PLAYING
                            else -> PlaybackState.STATE_PAUSED
                        },
                        (state.optDouble("position", 0.0) * 1000).toLong(),
                        if (playing) state.optDouble("rate", 1.0).toFloat() else 0f,
                        SystemClock.elapsedRealtime(),
                    )
                    .build(),
            )
            session.isActive = true
            postPlaybackNotification(session, title, artist, playing)
        }
    }

    private fun loadArtwork(url: String) {
        if (url.isBlank() || url == artworkUrl) return
        artworkUrl = url
        artwork = null
        Thread {
            val bitmap = runCatching {
                val connection = URL(url).openConnection() as HttpURLConnection
                connection.connectTimeout = 5000
                connection.readTimeout = 5000
                connection.inputStream.use(BitmapFactory::decodeStream)
            }.getOrNull()?.let(::scaleArtwork) ?: return@Thread
            activity.runOnUiThread {
                // Only if the video has not changed while this was loading.
                if (artworkUrl != url || mediaSession == null) return@runOnUiThread
                artwork = bitmap
                publishPlaybackState()
            }
        }.start()
    }

    /// Metadata and notifications cross a binder, and a full-size thumbnail
    /// can blow its transaction limit.
    private fun scaleArtwork(bitmap: Bitmap): Bitmap {
        val largest = maxOf(bitmap.width, bitmap.height)
        if (largest <= ARTWORK_MAX_PX) return bitmap
        val scale = ARTWORK_MAX_PX.toFloat() / largest
        return Bitmap.createScaledBitmap(
            bitmap,
            (bitmap.width * scale).toInt().coerceAtLeast(1),
            (bitmap.height * scale).toInt().coerceAtLeast(1),
            true,
        )
    }

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val channel = NotificationChannel(
            PlaybackService.CHANNEL_ID,
            "Video playback",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Keeps video audio playing while the app is in the background"
            setShowBadge(false)
        }
        val manager = activity.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(channel)
        // The channel's id before it was renamed; otherwise the settings list
        // the same channel twice on devices that had the old one.
        manager.deleteNotificationChannel(PlaybackService.LEGACY_CHANNEL_ID)
    }

    private fun notificationAction(icon: Int, title: String, command: String, requestCode: Int) =
        Notification.Action.Builder(
            Icon.createWithResource(activity, icon),
            title,
            commandPendingIntent(command, requestCode),
        ).build()

    private fun postPlaybackNotification(
        session: MediaSession,
        title: String,
        artist: String,
        playing: Boolean,
    ) {
        ensureNotificationChannel()
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(activity, PlaybackService.CHANNEL_ID)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(activity)
        }
        // Android 13 and later draw these controls from the session itself;
        // the actions are for older releases, which read them off the
        // notification.
        val notification = builder
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(title.ifBlank { "Playing video" })
            .setContentText(artist)
            .setLargeIcon(artwork)
            .setContentIntent(launchPendingIntent())
            .setOngoing(playing)
            .setOnlyAlertOnce(true)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setCategory(Notification.CATEGORY_TRANSPORT)
            .addAction(notificationAction(android.R.drawable.ic_media_rew, "Back 10 seconds", COMMAND_REWIND, 7201))
            .addAction(
                if (playing) {
                    notificationAction(android.R.drawable.ic_media_pause, "Pause", COMMAND_PAUSE, 7202)
                } else {
                    notificationAction(android.R.drawable.ic_media_play, "Play", COMMAND_PLAY, 7203)
                },
            )
            .addAction(notificationAction(android.R.drawable.ic_media_ff, "Forward 10 seconds", COMMAND_FORWARD, 7204))
            .setStyle(
                Notification.MediaStyle()
                    .setMediaSession(session.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2),
            )
            .build()

        lastNotification = notification
        val intent = Intent(activity, PlaybackService::class.java)
            .putExtra(PlaybackService.EXTRA_NOTIFICATION, notification)
            .putExtra(PlaybackService.EXTRA_PLAYING, playing)
        val notifications = activity.getSystemService(NotificationManager::class.java)
        if (playing) cancelPendingDetach() else if (serviceForeground) scheduleDetach()
        when {
            playing && !serviceForeground -> {
                // Starting an already-running foreground service and forcing
                // the WebView lifecycle on every duplicate `play` event causes
                // audible clock resets, so only the first play starts it and
                // later ones just update the notification.
                serviceForeground = try {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                        activity.startForegroundService(intent)
                    } else {
                        activity.startService(intent)
                    }
                    true
                } catch (error: IllegalStateException) {
                    // Android 12 refuses a foreground start from the background
                    // unless an exemption applies. The session still works;
                    // only the process's protection from being killed is lost.
                    notifications.notify(PlaybackService.NOTIFICATION_ID, notification)
                    false
                }
            }
            serviceForeground -> {
                // Update intent without restarting foreground playback. The
                // paused notification stays available, but its locks release
                // immediately instead of lasting through the pause grace.
                activity.startService(intent.setAction(PlaybackService.ACTION_UPDATE_PLAYBACK))
            }
            else -> notifications.notify(PlaybackService.NOTIFICATION_ID, notification)
        }
    }

    private fun cancelPendingDetach() {
        pendingDetach?.let(mainHandler::removeCallbacks)
        pendingDetach = null
    }

    private fun scheduleDetach() {
        if (pendingDetach != null) return
        val detach = Runnable {
            pendingDetach = null
            if (!playbackActive && serviceForeground) detachForeground()
        }
        pendingDetach = detach
        mainHandler.postDelayed(detach, PAUSED_FOREGROUND_MS)
    }

    /// Paused long enough: keep the controls on screen so Play is one tap
    /// away, but let go of the foreground service.
    private fun detachForeground() {
        val notification = lastNotification ?: return
        val intent = Intent(activity, PlaybackService::class.java)
            .putExtra(PlaybackService.EXTRA_NOTIFICATION, notification)
            .setAction(PlaybackService.ACTION_DETACH)
        try {
            activity.startService(intent)
            serviceForeground = false
        } catch (error: IllegalStateException) {
            // Still foreground, then; the next play only updates it.
        }
    }

    private fun releasePlayback() {
        cancelPendingDetach()
        lastNotification = null
        playbackActive = false
        keepWebViewRunning(false)
        playbackTitle = ""
        if (serviceForeground) {
            activity.stopService(Intent(activity, PlaybackService::class.java))
            serviceForeground = false
        }
        activity.getSystemService(NotificationManager::class.java)
            .cancel(PlaybackService.NOTIFICATION_ID)
        mediaSession?.let {
            it.isActive = false
            it.release()
        }
        mediaSession = null
        artworkUrl = ""
        artwork = null
    }

    private fun ensurePictureInPictureCallbacks() {
        if (commandReceiver == null) {
            val receiver = object : BroadcastReceiver() {
                override fun onReceive(context: Context?, intent: Intent?) {
                    runPlaybackCommand(intent?.getStringExtra(EXTRA_COMMAND).orEmpty())
                }
            }
            val filter = IntentFilter(ACTION_PIP_COMMAND)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                activity.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
            } else {
                @Suppress("DEPRECATION")
                activity.registerReceiver(receiver, filter)
            }
            commandReceiver = receiver
        }

        if (!pipListenerRegistered) {
            val owner = activity as? ComponentActivity
            owner?.addOnPictureInPictureModeChangedListener { info ->
                activity.runOnUiThread {
                    if (info.isInPictureInPictureMode) keepWebViewDrawingInPictureInPicture()
                    syncPictureInPictureDomState(info.isInPictureInPictureMode)
                    if (info.isInPictureInPictureMode) updatePictureInPictureParams()
                }
            }
            pipListenerRegistered = owner != null
        }
    }

    fun prepareFromRust() {
        activity.runOnUiThread {
            val root = activity.window.decorView
            root.setOnApplyWindowInsetsListener { view, insets ->
                val top = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    insets.getInsets(WindowInsets.Type.statusBars()).top
                } else {
                    @Suppress("DEPRECATION")
                    insets.systemWindowInsetTop
                }
                val cssTop = (top / activity.resources.displayMetrics.density).toInt()
                findWebView(view)?.evaluateJavascript(
                    "document.documentElement.dataset.androidApp='true';" +
                        "document.documentElement.style.setProperty('--android-status-bar-inset', '${cssTop}px')",
                    null,
                )
                insets
            }
            root.requestApplyInsets()
            findWebView(root)?.settings?.mediaPlaybackRequiresUserGesture = false
            ensurePictureInPictureCallbacks()
            ensureActivityLifecycleCallbacks()
            ensureWindowVisibilityListener()
            syncPictureInPictureDomState()
        }
    }

    fun enterPictureInPictureFromRust(width: Int, height: Int) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        activity.runOnUiThread {
            pipWidth = width.coerceAtLeast(1)
            pipHeight = height.coerceAtLeast(1)
            ensurePictureInPictureCallbacks()
            val webView = findWebView(activity.window.decorView)
            if (webView == null) {
                activity.enterPictureInPictureMode(buildPictureInPictureParams())
                return@runOnUiThread
            }
            webView.evaluateJavascript(PLAYER_RECT_SCRIPT) { result ->
                activity.enterPictureInPictureMode(
                    buildPictureInPictureParams(playerSourceRectHint(webView, result)),
                )
            }
        }
    }

    /// Without a hint Android has no picture to grow the window from, and
    /// showed the app's icon on a white card until the page had drawn. The
    /// hint is the player's video where it sits, in window pixels, narrowed
    /// to the requested aspect ratio the way `object-fit: contain` shows it.
    /// (A rectangle of the bare dimensions, `0,0 - 16,9`, named a speck in the
    /// top left instead.) None when the page has no marked player.
    private fun playerSourceRectHint(webView: WebView, result: String?): Rect? {
        val rect = result?.takeIf { it != "null" }
            ?.let { runCatching { JSONObject(it) }.getOrNull() }
            ?: return null
        val viewportWidth = rect.optDouble("vw", 0.0)
        if (viewportWidth <= 0.0 || webView.width <= 0) return null
        val scale = webView.width / viewportWidth
        val origin = IntArray(2)
        webView.getLocationInWindow(origin)
        val left = origin[0] + rect.optDouble("x") * scale
        val top = origin[1] + rect.optDouble("y") * scale
        var width = rect.optDouble("w") * scale
        var height = rect.optDouble("h") * scale
        if (width < 1.0 || height < 1.0) return null
        val ratio = pipWidth.toDouble() / pipHeight
        val fitted = if (width / height > ratio) {
            val narrowed = height * ratio
            val inset = (width - narrowed) / 2
            width = narrowed
            Rect((left + inset).toInt(), top.toInt(), (left + inset + width).toInt(), (top + height).toInt())
        } else {
            val shortened = width / ratio
            val inset = (height - shortened) / 2
            height = shortened
            Rect(left.toInt(), (top + inset).toInt(), (left + width).toInt(), (top + inset + height).toInt())
        }
        val visible = Rect(origin[0], origin[1], origin[0] + webView.width, origin[1] + webView.height)
        return fitted.takeIf { it.intersect(visible) && !it.isEmpty }
    }

    /// What the app asks for when nothing else does: its manifest's
    /// orientation, such as an app that keeps phones in portrait, except on a
    /// screen 600dp or wider, where dx's MainActivity lets it rotate. A plain
    /// "unspecified" here turned a portrait-only phone app sideways after
    /// leaving a landscape video.
    private fun appOrientation(): Int {
        if (activity.resources.configuration.smallestScreenWidthDp >= 600) {
            return ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
        return try {
            activity.packageManager.getActivityInfo(activity.componentName, 0).screenOrientation
        } catch (error: Exception) {
            ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
    }

    fun setOrientationFromRust(orientation: String) {
        activity.runOnUiThread {
            activity.requestedOrientation = when (orientation) {
                "landscape" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                "portrait" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
                else -> appOrientation()
            }
            // Turning sideways for a video comes just before or after the bars
            // hide; cover the turn the same way.
            if (orientation == "landscape") coverResizeInBlack(true)
            else if (!systemBarsWanted) coverResizeInBlack(false)
            // Turning the window re-delivers the insets with the bars back on,
            // which left the status bar over a wide video that had hidden it
            // just before rotating. Hide them again once the turn has settled;
            // an edge swipe's transient bars are not touched.
            if (systemBarsWanted) {
                val root = activity.window.decorView
                for (delay in longArrayOf(250L, 700L)) {
                    root.postDelayed({
                        if (systemBarsWanted) applySystemBarsHidden(true)
                    }, delay)
                }
            }
        }
    }

    /// A WebView's `requestFullscreen()` only fills the WebView: the status and
    /// navigation bars belong to the window, so fullscreen playback has to hide
    /// them here. A swipe from the edge shows them transiently, as in other
    /// video players.
    fun setSystemBarsHiddenFromRust(hidden: Boolean) {
        activity.runOnUiThread {
            systemBarsWanted = hidden
            coverResizeInBlack(hidden)
            applySystemBarsHidden(hidden)
        }
    }

    private var systemBarsWanted = false

    /// The window background fullscreen replaced, to put back.
    private var fullscreenSavedBackground: Drawable? = null
    private var fullscreenCovered = false
    private val uncoverFullscreen = Runnable {
        if (systemBarsWanted || !fullscreenCovered) return@Runnable
        fullscreenCovered = false
        findWebView(activity.window.decorView)?.setBackgroundColor(Color.WHITE)
        if (!pipRevealPending && fullscreenSavedBackground != null) {
            activity.window.setBackgroundDrawable(fullscreenSavedBackground)
        }
        fullscreenSavedBackground = null
    }

    /// Going fullscreen hides the bars and often turns the window, and both
    /// grow the WebView before it has drawn a frame at the new size. The new
    /// strip showed the WebView's own background and the theme's window, both
    /// white, for a frame or two: a white flash around a video, in a dark app.
    /// Both are black while fullscreen lasts, and for a moment after it ends,
    /// while the window turns back. White is the WebView's default; no g3 app
    /// sets its own.
    private fun coverResizeInBlack(fullscreen: Boolean) {
        val root = activity.window.decorView
        root.removeCallbacks(uncoverFullscreen)
        if (!fullscreen) {
            root.postDelayed(uncoverFullscreen, 900)
            return
        }
        if (fullscreenCovered) return
        fullscreenCovered = true
        if (!pipRevealPending) {
            fullscreenSavedBackground = root.background
            activity.window.setBackgroundDrawable(ColorDrawable(Color.BLACK))
        }
        findWebView(root)?.setBackgroundColor(Color.BLACK)
    }

    private fun applySystemBarsHidden(hidden: Boolean) {
        run {
            val window = activity.window
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val controller = window.insetsController ?: return
                if (hidden) {
                    controller.systemBarsBehavior =
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                    controller.hide(WindowInsets.Type.systemBars())
                } else {
                    controller.show(WindowInsets.Type.systemBars())
                }
            } else {
                @Suppress("DEPRECATION")
                val immersiveFlags = View.SYSTEM_UI_FLAG_FULLSCREEN or
                    View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                @Suppress("DEPRECATION")
                window.decorView.systemUiVisibility = if (hidden) {
                    window.decorView.systemUiVisibility or immersiveFlags
                } else {
                    window.decorView.systemUiVisibility and immersiveFlags.inv()
                }
            }
        }
    }

    /// Playing or paused. Pausing keeps the media session and its controls,
    /// so the system player and a headset can resume; `clearPlaybackFromRust`
    /// is what removes them.
    fun setPlaybackActiveFromRust(active: Boolean, title: String) {
        activity.runOnUiThread { applyPlaybackActive(active, title) }
    }

    private fun applyPlaybackActive(active: Boolean, title: String) {
        val wasActive = playbackActive
        playbackActive = active
        keepWebViewRunning(active)
        if (title.isNotBlank()) playbackTitle = title
        isPlaying = active
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && activity.isInPictureInPictureMode) {
            updatePictureInPictureParams()
        }
        if (active) {
            ensureWindowVisibilityListener()
            ensureMediaSession()
            // The screen went off while the video was still loading, so the
            // host paused the WebView and its timers before there was any
            // playback to keep alive. Nothing resumed them, and the page's
            // streaming ran only in bursts: the video played what it had,
            // stalled, and stuttered until the screen came back on.
            if (!wasActive && !activityResumed) {
                val root = activity.window.decorView
                if (root.windowVisibility != View.VISIBLE) {
                    findWebView(root)?.dispatchWindowVisibilityChanged(View.VISIBLE)
                }
                scheduleWebPlaybackResume()
            }
        } else if (wasActive) {
            pendingWebPlaybackResume?.let(activity.window.decorView::removeCallbacks)
            pendingWebPlaybackResume = null
            restoreWebViewWindowVisibility()
        }
        // A pause before anything ever played has no controls to update.
        if (mediaSession != null) publishPlaybackState()
    }

    /// The player went away: drop the session, its notification and the
    /// foreground service.
    fun clearPlaybackFromRust() {
        activity.runOnUiThread {
            val wasActive = playbackActive
            releasePlayback()
            isPlaying = false
            if (wasActive) {
                pendingWebPlaybackResume?.let(activity.window.decorView::removeCallbacks)
                pendingWebPlaybackResume = null
                restoreWebViewWindowVisibility()
            }
        }
    }
}

use super::production_source;

#[test]
fn ios_media_plugin_owns_background_audio_and_lock_screen_controls() {
    let source = production_source(include_str!("../media.rs"));
    let swift = include_str!("../ios/Sources/MediaPlugin.swift");
    assert!(source.contains("#[manganis::ffi(\"src/ios\")]"));
    assert!(source.contains("#[derive(Debug, Clone, Copy, Default)]\npub struct Media;"));
    assert!(source.contains("crate::native::Shared<MediaHandle>"));
    assert!(
        source.contains(
            "pub fn setPlaybackActiveFromRust(this: &MediaPlugin, playbackJson: String);",
        ),
    );
    assert!(swift.contains("AVAudioSession.sharedInstance().setCategory(.playback"));
    assert!(swift.contains("MPNowPlayingInfoCenter"));
    assert!(swift.contains("MPRemoteCommandCenter.shared()"));
    assert!(swift.contains("beginReceivingRemoteControlEvents"));
    assert!(swift.contains("notifyOthersOnDeactivation"));
    assert!(swift.contains("webkitSetPresentationMode"));
    assert!(swift.contains("requestGeometryUpdate"));
    // A rotation while WebKit opens or closes full screen breaks the layout.
    assert!(swift.contains("self.afterFullscreenChange {"));
    // Same duplicate-event guard as Android, for the same audible reason.
    assert!(swift.contains("if !wasActive || titleChanged"));
    assert!(swift.contains("__g3PlaybackIntent"));
    // The player is whatever the page marks, never one app's element.
    assert!(swift.contains("[data-g3-media] video, video[data-g3-media]"));
    assert!(!swift.to_lowercase().contains("tawny"));
    // WebKit's own Now Playing entry wins on the lock screen, so the
    // metadata goes through the page's Media Session, from the same data
    // attributes Android reads.
    assert!(swift.contains("self.publishMediaSession(title: title)"));
    assert!(swift.contains("navigator.mediaSession.metadata = new MediaMetadata"));
    assert!(swift.contains("d.title ||"));
    assert!(swift.contains("artist: d.artist || d.channel || ''"));
    assert!(swift.contains("const a = d.artwork || d.thumbnail"));
    for action in ["'play'", "'pause'", "'seekbackward'", "'seekforward'"] {
        assert!(swift.contains(&format!("on({action},")), "{action} handler");
    }
    // Picture-in-picture: an error string when the device has none, and
    // the outcome as the same page event Android and a browser send.
    assert!(source.contains("dimensionsJson: String,\n    ) -> Option<String>;"));
    assert!(source.contains("Some(error) => Err(error),"));
    assert!(swift.contains(
        "public func enterPictureInPictureFromRust(_ dimensionsJson: String) -> String? {",
    ));
    assert!(swift.contains("AVPictureInPictureController.isPictureInPictureSupported()"));
    assert!(swift.contains("document.addEventListener('webkitpresentationmodechanged'"));
    assert!(swift.contains("new CustomEvent('g3mediapictureinpicturechange'"));
    assert!(swift.contains("detail: { active: now }"));
    assert!(swift.contains("Self.pictureInPictureEventsScript,"));
}

#[test]
fn android_media_plugin_owns_mobile_playback_capabilities() {
    let rust = include_str!("../media.rs");
    let kotlin = include_str!(
        "../android/media/src/main/kotlin/net/g3tech/native_plugins/media/MediaPlugin.kt",
    );
    let service = include_str!(
        "../android/media/src/main/kotlin/net/g3tech/native_plugins/media/PlaybackService.kt",
    );
    let manifest = include_str!("../android/media/src/main/AndroidManifest.xml");
    assert!(rust.contains("crate::android_bridge::AndroidPlugin"));
    assert!(rust.contains("keep_unit(\"prepareFromRust\")"));
    assert!(rust.contains("enter_picture_in_picture"));
    assert!(rust.contains("set_orientation"));
    assert!(rust.contains("set_system_bars_hidden"));
    assert!(rust.contains("set_playback_active"));
    assert!(kotlin.contains("fun setSystemBarsHiddenFromRust(hidden: Boolean)"));
    assert!(kotlin.contains("enterPictureInPictureMode"));
    assert!(kotlin.contains("setActions(pipActions())"));
    assert!(kotlin.contains("COMMAND_REWIND"));
    assert!(kotlin.contains("COMMAND_FORWARD"));
    assert!(kotlin.contains("dataset.androidPip"));
    assert!(kotlin.contains("g3mediapictureinpicturechange"));
    // Picture-in-picture shows only the marked player's video, by a
    // stylesheet keyed to the attribute, not by the app's own CSS.
    assert!(kotlin.contains("g3-media-pip-style"));
    assert!(
        kotlin.contains("html[data-android-pip] [data-g3-media] *{visibility:visible!important}")
    );
    assert!(kotlin.contains("html[data-android-pip] video[data-g3-media]"));
    assert!(kotlin.contains("PIP_STYLE_SCRIPT + stateUpdate + event"));
    // Apps key CSS on the exact value (Tawny: `[data-android-pip="true"]`).
    assert!(kotlin.contains("dataset.androidPip='true'"));
    assert!(kotlin.contains("delete document.documentElement.dataset.androidPip"));
    // Once per edge: Tawny recovers playback on every event, and a hosted
    // host calls `prepare` before each media call.
    assert!(kotlin.contains("announce = active != pipDomActive"));
    // A paused WebView does not redraw, so the window kept the full page.
    assert!(kotlin.contains("fun keepWebViewDrawingInPictureInPicture()"));
    // Back to full screen: black, not a stale frame on white, until drawn.
    assert!(kotlin.contains("postVisualStateCallback"));
    assert!(kotlin.contains("syncPictureInPictureDomState()"));
    assert!(kotlin.contains("g3mediaplaybackresume"));
    // The page cannot see the Activity go to the background while playback
    // keeps its WebView visible; apps read this attribute instead.
    assert!(kotlin.contains("dataset.g3AppBackground='true'"));
    assert!(kotlin.contains("delete document.documentElement.dataset.g3AppBackground"));
    assert!(kotlin.contains("[data-g3-media] video, video[data-g3-media]"));
    assert!(!kotlin.to_lowercase().contains("tawny"));
    assert!(kotlin.contains("Application.ActivityLifecycleCallbacks"));
    assert!(kotlin.contains("playing && !serviceForeground"));
    // A claim made before the page has a player still gets its service and
    // session, as loading; one given up before then loses both.
    assert!(kotlin.contains("player == null -> PlaybackState.STATE_BUFFERING"));
    assert!(kotlin.contains("if (!playing) {\n                    releasePlayback()"));
    assert!(rust.contains("clear_playback"));
    assert!(kotlin.contains("fun clearPlaybackFromRust()"));
    assert!(kotlin.contains("MediaSession(activity"));
    assert!(kotlin.contains("setMediaSession(session.sessionToken)"));
    assert!(kotlin.contains("OnWindowVisibilityChangeListener"));
    assert!(service.contains("STOP_FOREGROUND_DETACH"));
    assert!(manifest.contains("android.permission.WAKE_LOCK"));
    assert!(kotlin.contains("putExtra(PlaybackService.EXTRA_PLAYING, playing)"));
    assert!(kotlin.contains("PlaybackService.ACTION_UPDATE_PLAYBACK"));
    assert!(service.contains("getBooleanExtra(EXTRA_PLAYING, false)"));
    assert!(service.contains("PowerManager.PARTIAL_WAKE_LOCK"));
    assert!(service.contains("WifiManager.WIFI_MODE_FULL_HIGH_PERF"));
    assert!(service.contains("override fun onDestroy()"));
    assert!(manifest.contains("android:launchMode=\"singleTask\""));
    // The hint is the player's video on the page, never bare dimensions.
    assert!(kotlin.contains("sourceRectHint?.let(builder::setSourceRectHint)"));
    assert!(kotlin.contains("playerSourceRectHint(webView, result)"));
    assert!(kotlin.contains("SCREEN_ORIENTATION_SENSOR_LANDSCAPE"));
    assert!(kotlin.contains("--android-status-bar-inset"));
    assert!(service.contains("startForeground"));
    assert!(manifest.contains("android:supportsPictureInPicture=\"true\""));
    assert!(manifest.contains("foregroundServiceType=\"mediaPlayback\""));
}

/// Desktop reaches its page through the app's runner, Dioxus or not.
#[cfg(all(desktop, feature = "media"))]
#[test]
fn desktop_media_runs_its_script_through_the_page_runner() {
    use std::sync::{Arc, Mutex};

    let media = crate::Media::new();
    let scripts = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = Arc::clone(&scripts);
    media.set_page_runner(move |script| {
        seen.lock().expect("not poisoned").push(script.to_string());
        Ok(())
    });

    media.prepare().expect("the runner answers Ok");
    media
        .set_playback_active(true, "Episode 4")
        .expect("the runner answers Ok");

    let scripts = scripts.lock().expect("not poisoned");
    assert_eq!(scripts.len(), 2);
    assert!(scripts[0].contains("window.__g3media"));
    assert!(scripts[0].ends_with(r#"["prepare"]({});"#));
    assert!(scripts[1].contains("Episode 4"));

    media.set_page_runner(|_| Err("the page is gone".to_string()));
    assert_eq!(media.prepare(), Err("the page is gone".to_string()));
}

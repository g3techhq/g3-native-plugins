#[cfg(target_os = "android")]
#[manganis::ffi("src/android/media")]
unsafe extern "Kotlin" {
    pub type MediaPlugin;
}

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type MediaPlugin;

    pub fn prepareFromRust(this: &MediaPlugin);

    pub fn enterPictureInPictureFromRust(this: &MediaPlugin, dimensionsJson: String);

    pub fn setOrientationFromRust(this: &MediaPlugin, orientation: String);

    pub fn setPlaybackActiveFromRust(this: &MediaPlugin, playbackJson: String);
}

#[cfg(target_os = "android")]
const MEDIA_PLUGIN_CLASS: &str = "dev.dioxus.g3_native_plugins.media.MediaPlugin";

/// Playback that survives leaving the app, and the controls that go with it.
///
/// A `<video>` inside a WebView is only allowed to keep running while the app
/// is frontmost. Android needs a foreground service to hold it, iOS needs a
/// playback audio session; neither platform shows lock-screen controls unless
/// the app publishes metadata for them. This plugin does that per platform and
/// routes the resulting controls back into the same player element, so one call
/// site drives both.
///
/// On iOS, WebKit still pauses an inline `<video>` with sound as the app leaves
/// the foreground; only picture-in-picture keeps it playing. The lock screen
/// shows WebKit's own Now Playing entry, which the plugin fills through the
/// page's Media Session from the player's `data-*` attributes.
///
/// The web and desktop builds are inert, so callers need no cfg of their own.
/// In a hosted page, every call goes to the host's media session.
///
/// The controls reach the page as events on the player, not Rust, so nothing
/// here waits on the native side. Every handle drives the one native plugin
/// of the process.
#[derive(Debug, Clone, Copy, Default)]
pub struct Media;

#[cfg(target_os = "android")]
type MediaHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type MediaHandle = MediaPlugin;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<MediaHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static MediaHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return MediaHandle::new(MEDIA_PLUGIN_CLASS);

        #[cfg(target_os = "ios")]
        {
            MediaPlugin::new().map_err(|error| format!("Failed to create MediaPlugin: {error:?}"))
        }
    })
}

impl Media {
    /// A handle on the process-wide plugin, which is made on first use.
    /// Public so code outside a component (a `#[host]` function in a hosted
    /// app) can hold one; in components, use [`crate::NativePlugins`].
    pub const fn new() -> Self {
        Self
    }

    /// Initializes the media session: Android's session and listeners, the
    /// iOS audio session and remote-command handlers.
    pub fn prepare(&self) -> Result<(), String> {
        // Kept on Android: the Kotlin plugin releases its session and
        // listeners when its Activity is destroyed, so a recreated Activity
        // needs them again. Playback state is not replayed; the page reports
        // it afresh.
        #[cfg(target_os = "android")]
        return plugin()?
            .keep_unit("prepareFromRust")
            .map_err(|error| format!("Failed to prepare media plugin: {error}"));

        #[cfg(target_os = "ios")]
        {
            prepareFromRust(plugin()?)?;
            Ok(())
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            crate::forward_to_host!("media", "prepare", {});
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            Ok(())
        }
    }

    /// Requests picture-in-picture using the supplied source dimensions.
    ///
    /// iOS accepts the dimensions for a call site shared with Android and
    /// ignores them: AVKit sizes the picture-in-picture window from the video
    /// track rather than from a caller-supplied aspect hint.
    pub fn enter_picture_in_picture(&self, width: i32, height: i32) -> Result<(), String> {
        #[cfg(target_os = "android")]
        return plugin()?
            .call_unit_int_int("enterPictureInPictureFromRust", width, height)
            .map_err(|error| format!("Failed to enter picture-in-picture: {error}"));

        #[cfg(target_os = "ios")]
        {
            let dimensions = serde_json::to_string(&serde_json::json!({
                "width": width,
                "height": height,
            }))
            .map_err(|error| format!("Failed to encode picture-in-picture dimensions: {error}"))?;
            enterPictureInPictureFromRust(plugin()?, dimensions)?;
            Ok(())
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = (width, height);
            crate::forward_to_host!("media", "enter_picture_in_picture", { "width": width, "height": height });
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            Ok(())
        }
    }

    /// Requests a device orientation such as `portrait` or `landscape`. Anything
    /// else, such as `unspecified`, returns to the app's own: on Android, its
    /// manifest's lock on a phone and free rotation on a tablet.
    pub fn set_orientation(&self, orientation: impl Into<String>) -> Result<(), String> {
        let orientation: String = orientation.into();

        #[cfg(target_os = "android")]
        return plugin()?
            .call_unit_str("setOrientationFromRust", &orientation)
            .map_err(|error| format!("Failed to set orientation: {error}"));

        #[cfg(target_os = "ios")]
        {
            setOrientationFromRust(plugin()?, orientation)?;
            Ok(())
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = &orientation;
            crate::forward_to_host!("media", "set_orientation", { "orientation": orientation });
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            Ok(())
        }
    }

    /// Hides or restores the status and navigation bars, for fullscreen
    /// playback. A WebView's own fullscreen stops at the WebView's bounds.
    /// A no-op on iOS, where WebKit's fullscreen presentation already covers
    /// the status bar.
    pub fn set_system_bars_hidden(&self, hidden: bool) -> Result<(), String> {
        #[cfg(target_os = "android")]
        return plugin()?
            .call_unit_bool("setSystemBarsHiddenFromRust", hidden)
            .map_err(|error| format!("Failed to update system bars: {error}"));

        #[cfg(target_os = "ios")]
        {
            let _ = hidden;
            Ok(())
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = hidden;
            crate::forward_to_host!("media", "set_system_bars_hidden", { "hidden": hidden });
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            Ok(())
        }
    }

    /// Publishes or clears an active background-playback session.
    pub fn set_playback_active(
        &self,
        active: bool,
        title: impl Into<String>,
    ) -> Result<(), String> {
        let title: String = title.into();

        #[cfg(target_os = "android")]
        return plugin()?
            .call_unit_bool_str("setPlaybackActiveFromRust", active, &title)
            .map_err(|error| format!("Failed to update background playback: {error}"));

        #[cfg(target_os = "ios")]
        {
            let playback = serde_json::to_string(&serde_json::json!({
                "active": active,
                "title": title,
            }))
            .map_err(|error| format!("Failed to encode playback state: {error}"))?;
            setPlaybackActiveFromRust(plugin()?, playback)?;
            Ok(())
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = (active, &title);
            crate::forward_to_host!("media", "set_playback_active", { "active": active, "title": title });
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            Ok(())
        }
    }

    /// Removes the media session and its controls once the player is gone.
    /// An inactive [`Media::set_playback_active`] only pauses them on
    /// Android, so the system player and a headset can still resume playback;
    /// iOS already releases its session on an inactive update.
    pub fn clear_playback(&self) -> Result<(), String> {
        #[cfg(target_os = "android")]
        return plugin()?
            .call_unit("clearPlaybackFromRust")
            .map_err(|error| format!("Failed to clear background playback: {error}"));

        #[cfg(target_os = "ios")]
        return self.set_playback_active(false, String::new());

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            crate::forward_to_host!("media", "clear_playback", {});
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            Ok(())
        }
    }
}

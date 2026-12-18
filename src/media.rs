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

    /// An error when the device has no picture-in-picture, nothing once the
    /// request is made.
    pub fn enterPictureInPictureFromRust(
        this: &MediaPlugin,
        dimensionsJson: String,
    ) -> Option<String>;

    pub fn setOrientationFromRust(this: &MediaPlugin, orientation: String);

    pub fn setPlaybackActiveFromRust(this: &MediaPlugin, playbackJson: String);
}

#[cfg(target_os = "android")]
const MEDIA_PLUGIN_CLASS: &str = "net.g3tech.native_plugins.media.MediaPlugin";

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
/// In a browser, and in a desktop app's WebView, the same calls use the Media
/// Session API (the system's media controls, filled from the same `data-*`
/// attributes), picture-in-picture, Screen Orientation and the Fullscreen API,
/// and the page gets the same `g3mediapictureinpicturechange` event. On
/// desktop the calls reach the page through the app's page runner (see
/// [`set_page_runner`](Self::set_page_runner)). A hosted page sends every
/// call to its host's media session on Android and iOS, and runs them itself
/// under a desktop host, whose page they are; neither needs a runner.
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
    /// A handle on the process-wide plugin, which is made on first use. Make
    /// one wherever it is needed (a component, a handler, `main`, a `#[host]`
    /// function): every handle reaches the same plugin.
    pub const fn new() -> Self {
        Self
    }

    /// Whether the calls reach the system's media controls: everywhere, through
    /// the page's Media Session in a browser and in a desktop app's WebView.
    /// On desktop the page is reached through a page runner; see
    /// [`set_page_runner`](Self::set_page_runner).
    pub const fn is_supported(&self) -> bool {
        true
    }

    /// Desktop only: how the calls reach the page. A desktop app's player is
    /// a `<video>` in its WebView, whose Media Session drives the desktop's
    /// media controls, so each call is a line of JavaScript run in that page.
    /// Desktop Rust has no handle on the app's WebView (Windows' WebView2
    /// cannot be found from its window), so the app hands one over, once:
    ///
    /// ```rust,ignore
    /// // A Dioxus app, in `main`: Media is called from components and handlers,
    /// // which is where `eval` finds the page.
    /// Media::new().set_page_runner(|script| {
    ///     dioxus::document::eval(script);
    ///     Ok(())
    /// });
    /// ```
    ///
    /// Anything else passes wry's `WebView::evaluate_script`, or a message to
    /// the thread that owns the WebView. Until one is set, desktop calls
    /// answer `Err`. Setting it again replaces it. Inert on other targets,
    /// whose native side finds the page itself, and not needed in a hosted
    /// app, whose page runs Media itself under a desktop host.
    pub fn set_page_runner(&self, runner: impl Fn(&str) -> Result<(), String> + Send + 'static) {
        #[cfg(desktop)]
        desktop::set_runner(Box::new(runner));
        #[cfg(not(desktop))]
        drop(runner);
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
            crate::forward_to_host!(unless runs_in_page(); "media", "prepare", {});
            #[cfg(any(target_arch = "wasm32", desktop))]
            return page_call("prepare", serde_json::json!({}));
            #[allow(
                unreachable_code,
                reason = "The page and desktop have already returned."
            )]
            Ok(())
        }
    }

    /// Requests picture-in-picture using the supplied source dimensions.
    ///
    /// `Ok` means the request was made, not that the window is up: the
    /// system decides afterwards and can still refuse. The page learns the
    /// outcome from `window`'s `g3mediapictureinpicturechange` event
    /// (`detail.active`), which Android, iOS and a browser all send as
    /// picture-in-picture starts and ends. `Err` where it cannot be asked: a
    /// device without picture-in-picture, or a page with no marked player in a
    /// browser.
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
            match enterPictureInPictureFromRust(plugin()?, dimensions)? {
                Some(error) => Err(error),
                None => Ok(()),
            }
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = (width, height);
            crate::forward_to_host!(unless runs_in_page(); "media", "enter_picture_in_picture", { "width": width, "height": height });
            #[cfg(any(target_arch = "wasm32", desktop))]
            return page_call("pip", serde_json::json!({}));
            #[allow(
                unreachable_code,
                reason = "The page and desktop have already returned."
            )]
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
            crate::forward_to_host!(unless runs_in_page(); "media", "set_orientation", { "orientation": orientation });
            #[cfg(any(target_arch = "wasm32", desktop))]
            return page_call(
                "orientation",
                serde_json::json!({ "orientation": orientation }),
            );
            #[allow(
                unreachable_code,
                reason = "The page and desktop have already returned."
            )]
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
            crate::forward_to_host!(unless runs_in_page(); "media", "set_system_bars_hidden", { "hidden": hidden });
            #[cfg(any(target_arch = "wasm32", desktop))]
            return page_call("bars", serde_json::json!({ "hidden": hidden }));
            #[allow(
                unreachable_code,
                reason = "The page and desktop have already returned."
            )]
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
            crate::forward_to_host!(unless runs_in_page(); "media", "set_playback_active", { "active": active, "title": title });
            #[cfg(any(target_arch = "wasm32", desktop))]
            return page_call(
                "playback",
                serde_json::json!({ "active": active, "title": title }),
            );
            #[allow(
                unreachable_code,
                reason = "The page and desktop have already returned."
            )]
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
            crate::forward_to_host!(unless runs_in_page(); "media", "clear_playback", {});
            #[cfg(any(target_arch = "wasm32", desktop))]
            return page_call("clear", serde_json::json!({}));
            #[allow(
                unreachable_code,
                reason = "The page and desktop have already returned."
            )]
            Ok(())
        }
    }
}

/// Whether a hosted page runs its media calls itself rather than sending them
/// to its host. A desktop host says so: its media controls are the page's own
/// Media Session, and the page is the WebView the host cannot reach.
#[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
fn runs_in_page() -> bool {
    crate::hosted::page::value("media.in_page") == Some(serde_json::Value::Bool(true))
}

/// `window.__g3media`, the page side of the browser and desktop builds: the
/// player is found the way the native plugins find it, and the system's media
/// controls drive it the same way. A function body that returns the object.
#[cfg(any(target_arch = "wasm32", desktop))]
const PAGE_SCRIPT: &str = r#"
      if (window.__g3media) return window.__g3media;
      const player = () => document.querySelector('[data-g3-media] video, video[data-g3-media]');
      const marker = () => document.querySelector('[data-g3-media]');
      const session = () => ('mediaSession' in navigator ? navigator.mediaSession : null);
      const intend = (playing) => { const video = player(); if (video) video.__g3PlaybackIntent = playing; return video; };
      for (const kind of ['enterpictureinpicture', 'leavepictureinpicture']) {
        document.addEventListener(kind, () => {
          window.dispatchEvent(new CustomEvent('g3mediapictureinpicturechange',
            { detail: { active: kind === 'enterpictureinpicture' } }));
        }, true);
      }
      const handlers = {
        play: () => intend(true)?.play(),
        pause: () => intend(false)?.pause(),
        stop: () => intend(false)?.pause(),
        seekbackward: (details) => { const video = player(); if (video) video.currentTime = Math.max(0, video.currentTime - (details.seekOffset || 10)); },
        seekforward: (details) => { const video = player(); if (video) video.currentTime += details.seekOffset || 10; },
      };
      const media = {
        prepare() {
          const s = session();
          if (!s) return;
          for (const [action, handler] of Object.entries(handlers)) {
            try { s.setActionHandler(action, handler); } catch (_) {}
          }
        },
        playback({ active, title }) {
          const s = session();
          if (!s) return;
          media.prepare();
          const data = marker()?.dataset || {};
          if (active) {
            s.metadata = new MediaMetadata({
              title: data.title || title || document.title,
              artist: data.artist || '',
              artwork: data.artwork ? [{ src: data.artwork }] : [],
            });
          }
          s.playbackState = active ? 'playing' : 'paused';
        },
        clear() {
          const s = session();
          if (!s) return;
          s.metadata = null;
          s.playbackState = 'none';
        },
        pip() {
          const video = player();
          if (!video) throw new Error('no data-g3-media video on the page');
          if (!document.pictureInPictureEnabled || !video.requestPictureInPicture) {
            throw new Error('this browser has no picture-in-picture');
          }
          // Settles later; a refusal (no user gesture) is only logged.
          video.requestPictureInPicture().catch((error) => console.warn('picture-in-picture:', error));
        },
        orientation({ orientation }) {
          const screenOrientation = screen.orientation;
          if (!screenOrientation) return;
          if (orientation === 'portrait' || orientation === 'landscape') {
            // Browsers lock only in fullscreen, and say so by rejecting.
            screenOrientation.lock?.(orientation).catch(() => {});
          } else {
            screenOrientation.unlock?.();
          }
        },
        bars({ hidden }) {
          if (hidden && !document.fullscreenElement) {
            document.documentElement.requestFullscreen?.().catch(() => {});
          } else if (!hidden && document.fullscreenElement) {
            document.exitFullscreen?.().catch(() => {});
          }
        },
      };
      window.__g3media = media;
      return media;
    "#;

#[cfg(target_arch = "wasm32")]
use web::call as page_call;

#[cfg(desktop)]
use desktop::call as page_call;

/// The browser's media APIs, behind one script installed on first use.
#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::JsCast;

    /// Runs one of the script's functions with `args`.
    pub(super) fn call(method: &str, args: serde_json::Value) -> Result<(), String> {
        let media = crate::web::run("", super::PAGE_SCRIPT, &[])?;
        let function = js_sys::Reflect::get(&media, &method.into())
            .map_err(|_| format!("The media script has no {method}"))?;
        let function: js_sys::Function = function
            .dyn_into()
            .map_err(|_| format!("The media script's {method} is not a function"))?;
        let args = js_sys::JSON::parse(&args.to_string())
            .map_err(|_| "Failed to encode the media call".to_string())?;
        function
            .call1(&media, &args)
            .map(|_| ())
            .map_err(|error| crate::web::describe(&format!("Media {method} failed"), &error))
    }
}

/// A desktop app's page runs in the system WebView (WebView2, WKWebView,
/// WebKitGTK), whose Media Session already reaches the desktop's media
/// controls, so desktop runs the browser's script inside the page, through
/// the app's page runner.
#[cfg(desktop)]
mod desktop {
    use std::sync::Mutex;

    type Runner = Box<dyn Fn(&str) -> Result<(), String> + Send>;

    /// The app's page runner, from [`super::Media::set_page_runner`].
    static RUNNER: Mutex<Option<Runner>> = Mutex::new(None);

    pub(super) fn set_runner(runner: Runner) {
        *RUNNER
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(runner);
    }

    /// The JavaScript that installs the page script, once, and calls one of
    /// its functions with `args`.
    pub(super) fn script(method: &str, args: &serde_json::Value) -> String {
        let method = serde_json::Value::String(method.to_string());
        format!("(() => {{ {} }})()[{method}]({args});", super::PAGE_SCRIPT)
    }

    /// Runs one of the page script's functions with `args` in the app's
    /// page, through the app's runner.
    pub(super) fn call(method: &str, args: serde_json::Value) -> Result<(), String> {
        let script = script(method, &args);
        if let Some(runner) = RUNNER
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            return runner(&script);
        }
        Err(format!(
            "Media {method} has no page to reach on desktop: hand it one with \
             `Media::set_page_runner`"
        ))
    }
}

use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_os = "android")]
#[manganis::ffi("src/android/back_button")]
unsafe extern "Kotlin" {
    pub type BackButtonPlugin;
}

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type BackButtonPlugin;

    pub fn setInterceptingFromRust(this: &BackButtonPlugin, intercepting: bool);

    pub fn fallThroughFromRust(this: &BackButtonPlugin);
}

#[cfg(target_os = "android")]
const BACK_BUTTON_PLUGIN_CLASS: &str = "dev.dioxus.g3_native_plugins.back_button.BackButtonPlugin";

/// DOM event dispatched on `window` for an intercepted system-back request.
///
/// The event is cancelable so higher-priority UI such as a dialog or sheet can
/// claim it with `Event::preventDefault` before a router integration handles
/// it. [`g3-route-transitions`](https://docs.rs/g3-route-transitions) uses this
/// contract for its optional native-back integration.
pub const NATIVE_BACK_EVENT: &str = "g3nativeback";

/// The system back gesture, routed into the app's own history.
///
/// "Back" here is the event, not the button that produced it. Android raises it
/// from the system back gesture or a hardware key; iOS raises it from the swipe
/// in from the left screen edge. Neither reaches a web app hosted in a WebView
/// on its own — Android delivers back to the Activity rather than the WebView,
/// so the app exits on the first press however it is written, and iOS gives the
/// edge swipe meaning only inside a `UINavigationController`, which a bare
/// WebView is not. Intercepting dispatches a `g3nativeback` event on `window`
/// instead, for the app to act on.
///
/// It is an event rather than a direct `history.back()` because the Rust binary
/// runs outside the WebView here and the router keeps its history there — the
/// WebView's own history is not the app's, so going back on it navigates
/// nothing. The event crosses back over the same bridge the app already uses to
/// talk to the page, and it acts on the history it really has.
///
/// `g3nativeback` is a cancelable event. UI layers that need first refusal
/// (dialogs, sheets, fullscreen players) can call `preventDefault()` before a
/// router integration handles the request.
///
/// Interception is off until asked for. Only the app knows whether there is
/// anywhere to go back to, and a permanently enabled handler would leave the
/// user unable to leave on Android and would swallow edge swipes on iOS.
///
/// On the web the browser owns back, and desktop has no equivalent gesture, so
/// both are no-ops and callers need no cfg of their own.
///
/// The press reaches the page as an event, not Rust, so nothing here waits on
/// the native side. There is one Back per process: every handle drives the
/// same native plugin and shares whether it intercepts.
#[derive(Debug, Clone, Copy, Default)]
pub struct BackButton;

#[cfg(target_os = "android")]
type BackButtonHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type BackButtonHandle = BackButtonPlugin;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<BackButtonHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static BackButtonHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return BackButtonHandle::new(BACK_BUTTON_PLUGIN_CLASS);

        #[cfg(target_os = "ios")]
        {
            BackButtonPlugin::new()
                .map_err(|error| format!("Failed to create BackButtonPlugin: {error:?}"))
        }
    })
}

/// Whether Back is taken, as last asked for. Off until asked: see
/// [`BackButton`].
static INTERCEPTING: AtomicBool = AtomicBool::new(false);

impl BackButton {
    /// A handle on the process-wide system-back plugin, unprepared and not
    /// intercepting until asked.
    ///
    /// Most apps obtain this through [`crate::NativePluginsProvider`]. The
    /// public constructor also lets integration crates own the plugin when an
    /// app does not otherwise need a native-plugin provider.
    pub const fn new() -> Self {
        Self
    }

    /// Whether there is a system Back to take over: Android, iOS, and a hosted
    /// page. A browser and desktop own Back themselves; there the calls do
    /// nothing.
    pub const fn is_supported(&self) -> bool {
        cfg!(any(
            target_os = "android",
            target_os = "ios",
            all(feature = "hosted-page", target_arch = "wasm32")
        ))
    }

    /// Initializes the native bridge without enabling interception. A no-op
    /// where nothing raises the event.
    pub fn prepare(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        plugin()?;
        Ok(())
    }

    /// Whether the system back press is taken by the app.
    ///
    /// - **Android**: call with `false` wherever back should leave the app, so
    ///   the press keeps its usual meaning at the root of the navigation stack.
    /// - **iOS**: call with `false` wherever back should mean nothing, so an
    ///   edge swipe at the root keeps its usual inert behavior rather than
    ///   being consumed by a recognizer with nowhere to go.
    /// - **Web and desktop**: recorded but inert: the browser owns back on the
    ///   web, and desktop has no system back gesture to take. In a hosted page
    ///   the host's Back plugin takes it, and sends Back into the page as on
    ///   Android. Only a change is sent: route hooks call this after every
    ///   render.
    pub fn set_intercepting(&self, intercepting: bool) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            if INTERCEPTING.load(Ordering::SeqCst) == intercepting {
                return Ok(());
            }
            // Kept on Android, so a recreated Activity gets its own callback
            // in the same state: the old one went with the old Activity.
            #[cfg(target_os = "android")]
            plugin()?
                .keep_unit_bool("setInterceptingFromRust", intercepting)
                .map_err(|error| format!("Failed to update Back interception: {error}"))?;
            #[cfg(target_os = "ios")]
            setInterceptingFromRust(plugin()?, intercepting)?;
            INTERCEPTING.store(intercepting, Ordering::SeqCst);
            Ok(())
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            INTERCEPTING.store(intercepting, Ordering::SeqCst);
            #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
            {
                use std::sync::atomic::AtomicU8;
                // 0 off, 1 on, anything else not sent yet. One page, one Back.
                static SENT: AtomicU8 = AtomicU8::new(u8::MAX);
                if SENT.swap(u8::from(intercepting), Ordering::Relaxed) != u8::from(intercepting) {
                    crate::forward_to_host!("back_button", "set_intercepting", { "intercepting": intercepting });
                }
            }
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            Ok(())
        }
    }

    /// Pass one intercepted press back to the platform.
    ///
    /// - **Android**: hands the press to the next Back handler. Integration
    ///   crates use this as a race-safe fallback when a callback was enabled
    ///   for transient UI but neither that UI nor router history handles the
    ///   press. The native callback is disabled only for the redispatch, so it
    ///   cannot recursively receive its own event.
    /// - **iOS**: there is no such default — an edge swipe with nowhere to go
    ///   is inert, and an app may not exit itself — so the gesture is dropped.
    ///   The call stays available so integration crates need no cfg of their
    ///   own.
    /// - **Web and desktop**: a no-op, except in a hosted page, where the host
    ///   lets the press through.
    pub fn fall_through(&self) -> Result<(), String> {
        #[cfg(target_os = "android")]
        return plugin()?
            .call_unit("fallThroughFromRust")
            .map_err(|error| format!("Failed to pass Back to Android: {error}"));

        #[cfg(target_os = "ios")]
        {
            fallThroughFromRust(plugin()?)?;
            Ok(())
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            crate::forward_to_host!("back_button", "fall_through", {});
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            Ok(())
        }
    }

    /// Returns whether system-back interception is enabled.
    pub fn is_intercepting(&self) -> bool {
        INTERCEPTING.load(Ordering::SeqCst)
    }
}

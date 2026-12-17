//! The system bars' insets, for pages drawn edge to edge, and hiding the bars.
//!
//! Android 15 draws every app edge to edge: the status bar, a camera cutout
//! and the gesture or button bar sit over the page. CSS has
//! `env(safe-area-inset-*)` for exactly this, but Android WebViews before
//! Chrome's edge-to-edge support report all four as 0, so a header slides
//! under the status bar and a tab bar under the gesture handle. This reads
//! the insets from the window and publishes them as `--g3-safe-area-top`,
//! `-right`, `-bottom` and `-left` on the root element, which g3-ui prefers
//! over `env()`. iOS's WKWebView and browsers already report `env()`
//! correctly, so there this is inert and the variables stay unset: read them
//! as `var(--g3-safe-area-top, env(safe-area-inset-top))`.
//!
//! Call [`SafeArea::start`] once the page has rendered, from an effect. In a
//! Dioxus app `NativePluginsProvider` does that
//! for you, so enabling the feature needs no code. A hosted page forwards both calls
//! to its host, whose WebView is the one with the insets.

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. Android calls go through [`crate::android_bridge`].
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/safe_area")]
unsafe extern "Kotlin" {
    pub type SafeAreaPlugin;
}

#[cfg(target_os = "android")]
const SAFE_AREA_CLASS: &str = "net.g3tech.native_plugins.safe_area.SafeAreaPlugin";

/// Publishes system-bar insets to the page, and hides or shows the bars.
#[derive(Debug, Clone, Copy, Default)]
pub struct SafeArea;

#[cfg(target_os = "android")]
static PLUGIN: crate::native::Shared<crate::android_bridge::AndroidPlugin> =
    crate::native::Shared::new();

#[cfg(target_os = "android")]
fn plugin() -> Result<&'static crate::android_bridge::AndroidPlugin, String> {
    PLUGIN.get(|| crate::android_bridge::AndroidPlugin::new(SAFE_AREA_CLASS))
}

impl SafeArea {
    /// A handle on the process-wide plugin, which is made on first use. Make
    /// one wherever it is needed (a component, a handler, `main`, a `#[host]`
    /// function): every handle reaches the same plugin.
    pub const fn new() -> Self {
        Self
    }

    /// Whether the plugin has anything to do: Android only, whose WebView reports
    /// `env(safe-area-inset-*)` as 0. iOS and browsers report `env()`
    /// correctly, so there nothing is needed and the calls do nothing.
    pub const fn is_supported(&self) -> bool {
        cfg!(target_os = "android")
    }

    /// Starts publishing the insets, now and whenever they change (rotation,
    /// a cutout, the bars hidden or shown). Safe to call again: the page gets
    /// the current values, which is what a reloaded page needs.
    pub fn start(&self) -> Result<(), String> {
        crate::forward_to_host!("safe_area", "start", {});

        #[cfg(target_os = "android")]
        {
            plugin()?.keep_unit("startFromRust")
        }

        #[cfg(not(target_os = "android"))]
        #[allow(unreachable_code, reason = "A hosted page has already returned.")]
        Ok(())
    }

    /// Hides the status and navigation bars (`true`) or shows them. Hidden, a
    /// swipe from the edge shows them for a moment, and the published insets
    /// drop to 0, so the page fills the screen. Inert outside Android.
    pub fn set_bars_hidden(&self, hidden: bool) -> Result<(), String> {
        crate::forward_to_host!("safe_area", "set_bars_hidden", { "hidden": hidden });

        #[cfg(target_os = "android")]
        {
            plugin()?.keep_unit_bool("setBarsHiddenFromRust", hidden)
        }

        #[cfg(not(target_os = "android"))]
        #[allow(unreachable_code, reason = "A hosted page has already returned.")]
        {
            let _ = hidden;
            Ok(())
        }
    }
}

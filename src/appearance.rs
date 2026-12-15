//! The system's light or dark setting, where the web view cannot see it, and
//! the system-bar icon color that has to match the page.
//!
//! An Android WebView does not report the system theme to the page. From
//! target SDK 33 its `prefers-color-scheme` follows the app's own theme
//! instead (`isLightTheme`), and the Activity `dx` generates uses a light
//! AppCompat theme, so the page is told "light" whatever the phone is set to.
//! Asking the system directly is the way round it. Browsers and iOS's
//! WKWebView already report the real setting, so there this answers `None`
//! and leaves the page to its own media query.
//!
//! The manifest `dx` generates lists `uiMode` among the Activity's
//! `configChanges`, so switching the system theme does not restart the app:
//! a value read at startup goes stale. Await
//! [`dark_changed`](SystemAppearance::dark_changed) to follow it.

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. Android calls go through [`crate::android_bridge`] so
/// they resolve the class through the app's loader on Dioxus worker threads.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/appearance")]
unsafe extern "Kotlin" {
    pub type AppearancePlugin;
}

#[cfg(target_os = "android")]
const APPEARANCE_CLASS: &str = "dev.dioxus.g3_native_plugins.appearance.AppearancePlugin";

/// Reads whether the system is set to dark mode, and colors the system-bar
/// icons to match the page.
///
/// ```rust,ignore
/// let appearance = use_context::<NativePlugins>().appearance;
/// if let Some(dark) = appearance.dark() {
///     // e.g. set `color-scheme: dark` or `light` on the root element
/// }
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemAppearance;

#[cfg(target_os = "android")]
static PLUGIN: crate::native::Shared<crate::android_bridge::AndroidPlugin> =
    crate::native::Shared::new();

#[cfg(target_os = "android")]
fn plugin() -> Result<&'static crate::android_bridge::AndroidPlugin, String> {
    PLUGIN.get(|| crate::android_bridge::AndroidPlugin::new(APPEARANCE_CLASS))
}

impl SystemAppearance {
    /// A handle on the process-wide plugin, which is made on first use. Public
    /// so code outside a component (a `#[host]` function in a hosted app) can
    /// hold one; in components, use [`crate::NativePlugins`].
    pub const fn new() -> Self {
        Self
    }

    /// Whether the system is in dark mode, where the web view misreports it.
    ///
    /// `None` means the page's own `prefers-color-scheme` is already right:
    /// on the web and on Apple platforms, and on Android if the system could
    /// not be asked.
    pub fn dark(&self) -> Option<bool> {
        #[cfg(target_os = "android")]
        {
            let answer = plugin().ok()?.call_string("isDarkFromRust").ok()??;
            Some(answer == "true")
        }

        // The host asks Android, as above, and tells the page.
        #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
        return crate::hosted::page::value("appearance.dark").and_then(|dark| dark.as_bool());

        #[cfg(not(target_os = "android"))]
        #[allow(unreachable_code, reason = "A hosted page has already returned.")]
        None
    }

    /// Waits until the system switches between light and dark, then answers
    /// the new setting as [`dark`](Self::dark) would. Await it in a loop to
    /// follow the theme:
    ///
    /// ```rust,ignore
    /// while let Some(dark) = appearance.dark_changed().await {
    ///     // set `color-scheme`, then `set_dark_bar_icons(!dark)`
    /// }
    /// ```
    ///
    /// Android only. Elsewhere it never resolves: where [`dark`](Self::dark)
    /// answers `None`, the page's own `prefers-color-scheme` already changes
    /// with the system.
    pub async fn dark_changed(&self) -> Option<bool> {
        #[cfg(target_os = "android")]
        {
            // Taken before the plugin exists, whose Kotlin starts watching
            // the system configuration as it is made.
            let mut changed = crate::notify::listen("appearance", "dark");
            if plugin().is_ok() {
                changed.changed().await;
                return self.dark();
            }
        }
        std::future::pending().await
    }

    /// Makes the status- and navigation-bar icons dark (`true`, for a light
    /// page) or light (`false`, for a dark page).
    ///
    /// On Android 15 the app is drawn edge to edge: the page sits behind the
    /// system bars, but their icons follow the Activity's theme, so a light
    /// page under the light theme `dx` generates can end up with white icons
    /// on it. Call this with the scheme the page actually draws, and again
    /// whenever it changes. Inert elsewhere: iOS picks the status-bar style
    /// from the interface style the web view already follows, and a browser
    /// has no bars to color.
    pub fn set_dark_bar_icons(&self, dark: bool) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            plugin()
                .map_err(|_| "The appearance plugin is unavailable".to_string())?
                .keep_unit_bool("setDarkBarIconsFromRust", dark)
        }

        #[cfg(not(target_os = "android"))]
        {
            crate::forward_to_host!("appearance", "set_dark_bar_icons", { "dark": dark });
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            {
                let _ = dark;
                Ok(())
            }
        }
    }
}

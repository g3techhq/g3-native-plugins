//! The system's light or dark setting, where the web view cannot see it, and
//! the system-bar icon color that has to match the page.
//!
//! An Android WebView does not report the system theme to the page. From
//! target SDK 33 its `prefers-color-scheme` follows the app's own theme
//! instead (`isLightTheme`), and the Activity `dx` generates uses a light
//! AppCompat theme, so the page is told "light" whatever the phone is set to.
//! Asking the system directly is the way round it. Browsers and iOS's
//! WKWebView already report the real setting to the page; this answers the
//! same thing there, so an app asks one way everywhere.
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

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type AppearancePlugin;

    /// `"true"` or `"false"`, or nothing before there is a scene to ask.
    pub fn isDarkFromRust(this: &AppearancePlugin) -> Option<String>;

    /// Hands Swift the function `RustNotify` calls when the setting flips.
    pub fn setNotifyFromRust(this: &AppearancePlugin, address: u64);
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

#[cfg(target_os = "ios")]
static PLUGIN: crate::native::Shared<AppearancePlugin> = crate::native::Shared::new();

/// Made on first use; Swift starts watching the interface style as it is made.
#[cfg(target_os = "ios")]
fn plugin() -> Result<&'static AppearancePlugin, String> {
    PLUGIN.get(|| {
        let created = AppearancePlugin::new()
            .map_err(|error| format!("Failed to create AppearancePlugin: {error:?}"))?;
        setNotifyFromRust(&created, crate::notify::swift_address())?;
        Ok(created)
    })
}

impl SystemAppearance {
    /// A handle on the process-wide plugin, which is made on first use. Public
    /// so code outside a component (a `#[host]` function in a hosted app) can
    /// hold one; in components, use [`crate::NativePlugins`].
    pub const fn new() -> Self {
        Self
    }

    /// Whether [`dark`](Self::dark) answers here: everywhere.
    pub const fn is_supported(&self) -> bool {
        true
    }

    /// Whether the system is in dark mode.
    ///
    /// Asked of the system on Android (whose WebView misreports it), iOS (the
    /// foreground scene's interface style), Windows, macOS and Linux (GNOME's
    /// `color-scheme`), and of `prefers-color-scheme` in a browser. `None`
    /// where the system did not answer.
    pub fn dark(&self) -> Option<bool> {
        #[cfg(target_os = "android")]
        {
            let answer = plugin().ok()?.call_string("isDarkFromRust").ok()??;
            Some(answer == "true")
        }

        // The host asks Android, as above, and tells the page.
        #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
        return crate::hosted::page::value("appearance.dark").and_then(|dark| dark.as_bool());

        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        return web::dark();

        #[cfg(desktop)]
        return desktop::dark();

        #[cfg(target_os = "ios")]
        {
            let answer = isDarkFromRust(plugin().ok()?).ok()??;
            Some(answer == "true")
        }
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
    /// Answers on Android, iOS, Windows, macOS, Linux with `gsettings`
    /// (GNOME and most GTK desktops), a hosted page and a browser. Where the
    /// system cannot say (a Linux desktop without `gsettings`) it never
    /// resolves.
    pub async fn dark_changed(&self) -> Option<bool> {
        #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
        {
            // The host's event stream wakes this when its value changes.
            crate::notify::listen("appearance", "dark").changed().await;
            return self.dark();
        }

        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        return web::dark_changed().await;

        #[cfg(desktop)]
        {
            let mut changed = crate::notify::listen("appearance", "dark");
            if desktop::watch() {
                changed.changed().await;
                return self.dark();
            }
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            // Taken before the plugin exists, whose Kotlin or Swift starts
            // watching the system setting as it is made.
            let mut changed = crate::notify::listen("appearance", "dark");
            if plugin().is_ok() {
                changed.changed().await;
                return self.dark();
            }
        }
        #[allow(unreachable_code, reason = "The targets that answer have returned.")]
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

/// `prefers-color-scheme`, which a browser reports correctly.
#[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
mod web {
    const DARK: &str = "return window.matchMedia('(prefers-color-scheme: dark)')";

    pub(super) fn dark() -> Option<bool> {
        let query = crate::web::run("", DARK, &[]).ok()?;
        js_sys::Reflect::get(&query, &"matches".into())
            .ok()?
            .as_bool()
    }

    pub(super) async fn dark_changed() -> Option<bool> {
        let changed = crate::web::settle(
            "",
            "return new Promise((resolve) => {
               window.matchMedia('(prefers-color-scheme: dark)')
                 .addEventListener('change', (event) => resolve(event.matches), { once: true });
             });",
            &[],
        )
        .await;
        match changed {
            Ok(matches) => matches.as_bool(),
            // A query that cannot settle never will.
            Err(_) => std::future::pending().await,
        }
    }
}

/// The desktop's own setting.
#[cfg(desktop)]
mod desktop {
    #[cfg(windows)]
    const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

    /// `AppsUseLightTheme` is 0 when apps are dark.
    #[cfg(windows)]
    pub(super) fn dark() -> Option<bool> {
        use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
        use windows::core::HSTRING;

        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: the buffer is a u32 and `size` says so; the strings outlive
        // the call.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(PERSONALIZE),
                &HSTRING::from("AppsUseLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&raw mut size),
            )
        };
        status.is_ok().then_some(value == 0)
    }

    /// One thread for the life of the process, waiting on the registry key
    /// and waking `("appearance", "dark")` when the setting flips. `false` if
    /// it could not start.
    #[cfg(windows)]
    pub(super) fn watch() -> bool {
        use std::sync::OnceLock;

        static WATCHING: OnceLock<bool> = OnceLock::new();
        *WATCHING.get_or_init(|| {
            std::thread::Builder::new()
                .name("g3-appearance".into())
                .spawn(|| {
                    use windows::Win32::System::Registry::{
                        HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET,
                        RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW,
                    };
                    use windows::core::HSTRING;

                    let mut key = HKEY::default();
                    // SAFETY: `key` receives the opened handle, closed below.
                    let opened = unsafe {
                        RegOpenKeyExW(
                            HKEY_CURRENT_USER,
                            &HSTRING::from(PERSONALIZE),
                            None,
                            KEY_NOTIFY,
                            &raw mut key,
                        )
                    };
                    if opened.is_err() {
                        return;
                    }
                    let mut last = dark();
                    loop {
                        // SAFETY: `key` is open; a synchronous wait blocks this
                        // thread only, until a value under the key changes.
                        let waited = unsafe {
                            RegNotifyChangeKeyValue(
                                key,
                                false,
                                REG_NOTIFY_CHANGE_LAST_SET,
                                None,
                                false,
                            )
                        };
                        if waited.is_err() {
                            break;
                        }
                        let now = dark();
                        if now != last {
                            last = now;
                            crate::notify::wake("appearance", "dark");
                        }
                    }
                    // SAFETY: opened above, not used after.
                    unsafe {
                        let _ = RegCloseKey(key);
                    }
                })
                .is_ok()
        })
    }

    /// `AppleInterfaceStyle` is `Dark` in dark mode and missing in light.
    #[cfg(target_os = "macos")]
    pub(super) fn dark() -> Option<bool> {
        let output = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
            .ok()?;
        Some(output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == "Dark")
    }

    /// Wakes `("appearance", "dark")` on the distributed notification macOS
    /// posts when the appearance changes, delivered on the main queue the
    /// app's run loop serves. `false` if it could not register.
    #[cfg(target_os = "macos")]
    pub(super) fn watch() -> bool {
        use std::sync::OnceLock;

        static WATCHING: OnceLock<bool> = OnceLock::new();
        *WATCHING.get_or_init(|| {
            use block2::RcBlock;
            use objc2_foundation::{
                NSDistributedNotificationCenter, NSNotification, NSOperationQueue, NSString,
            };

            let center = NSDistributedNotificationCenter::defaultCenter();
            let name = NSString::from_str("AppleInterfaceThemeChangedNotification");
            let block = RcBlock::new(|_: std::ptr::NonNull<NSNotification>| {
                crate::notify::wake("appearance", "dark");
            });
            // SAFETY: the block only wakes a waiter, from whichever thread
            // the main queue runs it on.
            let observer = unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(&name),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                )
            };
            // The centre holds the observer for the life of the process.
            std::mem::forget(observer);
            true
        })
    }

    /// GNOME's `color-scheme` (`'prefer-dark'`), which the freedesktop
    /// settings portal also reports from.
    #[cfg(not(any(windows, target_os = "macos")))]
    pub(super) fn dark() -> Option<bool> {
        let output = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "color-scheme"])
            .output()
            .ok()
            .filter(|output| output.status.success())?;
        Some(String::from_utf8_lossy(&output.stdout).contains("prefer-dark"))
    }

    /// One `gsettings monitor` for the life of the process, which prints a
    /// line each time `color-scheme` changes; a thread blocks on its output
    /// and wakes `("appearance", "dark")`. `false` without `gsettings`.
    #[cfg(not(any(windows, target_os = "macos")))]
    pub(super) fn watch() -> bool {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        use std::sync::OnceLock;

        static WATCHING: OnceLock<bool> = OnceLock::new();
        *WATCHING.get_or_init(|| {
            let Ok(mut monitor) = Command::new("gsettings")
                .args(["monitor", "org.gnome.desktop.interface", "color-scheme"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            else {
                return false;
            };
            let Some(output) = monitor.stdout.take() else {
                return false;
            };
            std::thread::Builder::new()
                .name("g3-appearance".into())
                .spawn(move || {
                    for line in BufReader::new(output).lines() {
                        if line.is_err() {
                            break;
                        }
                        crate::notify::wake("appearance", "dark");
                    }
                    // The monitor ended (the session went away): reap it.
                    let _ = monitor.wait();
                })
                .is_ok()
        })
    }
}

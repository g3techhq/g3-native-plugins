/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. Android calls go through [`crate::android_bridge`] so
/// they resolve the class through the app's loader on Dioxus worker threads.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/external_url")]
unsafe extern "Kotlin" {
    pub type ExternalUrlPlugin;
}

#[cfg(target_os = "android")]
const EXTERNAL_URL_CLASS: &str = "dev.dioxus.g3_native_plugins.external_url.ExternalUrlPlugin";

#[cfg(target_os = "android")]
type ExternalUrlHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type ExternalUrlHandle = ExternalUrlPlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type ExternalUrlPlugin;

    pub fn openExternalUrlFromRust(this: &ExternalUrlPlugin, url: String);
}

/// Opens a URL outside the app: the system's browser, or whatever app handles
/// the scheme.
///
/// ```rust,ignore
/// let external_url = use_context::<NativePlugins>().external_url;
/// external_url.open("https://example.com")?;
/// ```
///
/// Android and iOS hand the URL to the system. Windows, macOS and Linux hand it
/// to the desktop's own handler (`url.dll`, `open`, `xdg-open`). A browser opens
/// it in a new tab, leaving the app where it was, and a hosted page asks its
/// host to open it. Opening answers at once: the system takes the URL and the
/// app does not hear what became of it.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExternalUrl;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<ExternalUrlHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static ExternalUrlHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return ExternalUrlHandle::new(EXTERNAL_URL_CLASS);

        #[cfg(target_os = "ios")]
        ExternalUrlPlugin::new()
            .map_err(|error| format!("Failed to create ExternalUrlPlugin: {error:?}"))
    })
}

impl ExternalUrl {
    /// A handle on the process-wide plugin, which is made on first use. Public
    /// so code outside a component (a `#[host]` function in a hosted app) can
    /// hold one; in components, use [`crate::NativePlugins`].
    pub const fn new() -> Self {
        Self
    }

    /// Whether URLs open here: everywhere.
    pub const fn is_supported(&self) -> bool {
        cfg!(any(
            target_arch = "wasm32",
            target_os = "android",
            target_os = "ios",
            desktop
        ))
    }

    /// Construct the native plugin ahead of the first [`Self::open`]. In a
    /// browser, checks there is a window to open from.
    pub fn prepare(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        plugin()?;

        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        web_sys::window().ok_or_else(|| "Window is not available".to_string())?;
        Ok(())
    }

    /// Opens `url` outside the app.
    pub fn open(&self, url: &str) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit_str("openExternalUrlFromRust", url)?;
            #[cfg(target_os = "ios")]
            openExternalUrlFromRust(plugin, url.to_string())?;
            Ok(())
        }

        #[cfg(desktop)]
        {
            desktop::open(url)
        }

        #[cfg(target_arch = "wasm32")]
        {
            crate::forward_to_host!("external_url", "open", { "url": url });
            // A new tab rather than `location.assign`, which would navigate
            // the app itself away. `noopener` keeps the opened page from
            // reaching back into the app through `window.opener`; with it,
            // browsers return no window, so a `None` here is not a failure.
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            let window = web_sys::window().ok_or_else(|| "Window is not available".to_string())?;
            window
                .open_with_url_and_target_and_features(url, "_blank", "noopener")
                .map(|_| ())
                .map_err(|_| "Unable to open external URL".to_string())
        }
    }
}

/// The desktop's own handler for a URL, as the updater opens its store links.
#[cfg(desktop)]
mod desktop {
    use std::process::Command;

    pub(super) fn open(url: &str) -> Result<(), String> {
        check(url)?;
        opener()
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Failed to open the URL: {error}"))
    }

    /// Windows' `url.dll` handler takes the URL as one argument, with none of
    /// the command-line parsing `cmd /c start` would apply to an `&` in it.
    #[cfg(windows)]
    fn opener() -> Command {
        let mut command = Command::new("rundll32.exe");
        command.arg("url.dll,FileProtocolHandler");
        command
    }

    #[cfg(not(windows))]
    fn opener() -> Command {
        Command::new(if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        })
    }

    /// Only a URL with a scheme, and not `file:`. Every handler here also
    /// opens a bare path, and `url.dll` runs an executable it is pointed at,
    /// so a string that is not a URL must not reach it. A scheme also means
    /// the argument cannot start with `-` and be read as an option.
    pub(super) fn check(url: &str) -> Result<(), String> {
        let scheme = url
            .split_once(':')
            .map(|(scheme, _)| scheme)
            .filter(|scheme| {
                scheme.starts_with(|first: char| first.is_ascii_alphabetic())
                    && scheme.chars().all(|character| {
                        character.is_ascii_alphanumeric() || "+-.".contains(character)
                    })
            })
            .ok_or_else(|| format!("Not a URL: {url}"))?;
        // One letter is a Windows drive (`C:\...`), not a scheme.
        if scheme.len() == 1 || scheme.eq_ignore_ascii_case("file") {
            return Err(format!("Refusing to open a local file: {url}"));
        }
        Ok(())
    }
}

#[cfg(all(test, desktop))]
mod tests {
    #[test]
    fn desktop_opens_urls_but_not_paths() {
        for url in [
            "https://example.com/a?b=1&c=2",
            "mailto:someone@example.com",
            "tel:+15555550100",
        ] {
            assert!(super::desktop::check(url).is_ok(), "{url}");
        }
        for not_a_url in [
            "C:\\Windows\\System32\\calc.exe",
            "file:///etc/passwd",
            "FILE:///c:/x.exe",
            "/usr/bin/xterm",
            "-a Terminal",
            "example.com",
            "",
        ] {
            assert!(super::desktop::check(not_a_url).is_err(), "{not_a_url}");
        }
    }
}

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

#[cfg(any(target_os = "android", target_os = "ios"))]
/// Opens URLs using the native platform browser.
pub struct ExternalUrl {
    plugin: Option<ExternalUrlHandle>,
}

#[cfg(target_arch = "wasm32")]
/// Browser external-navigation support.
pub struct ExternalUrl;

#[cfg(desktop)]
/// An inert external-URL facade used by desktop builds.
pub struct ExternalUrl;

#[cfg(any(target_os = "android", target_os = "ios"))]
impl ExternalUrl {
    /// A handle that opens the platform plugin on first use. Public so code
    /// outside a component (a `#[host]` function in a hosted app) can hold one;
    /// in components, use [`crate::NativePlugins`].
    pub fn new() -> Self {
        Self { plugin: None }
    }

    fn get_plugin(&mut self) -> Result<&ExternalUrlHandle, String> {
        if self.plugin.is_none() {
            #[cfg(target_os = "android")]
            let created = ExternalUrlHandle::new(EXTERNAL_URL_CLASS)?;

            #[cfg(target_os = "ios")]
            let created = ExternalUrlPlugin::new()
                .map_err(|error| format!("Failed to create ExternalUrlPlugin: {error:?}"))?;
            self.plugin = Some(created);
        }
        Ok(self.plugin.as_ref().unwrap())
    }

    /// Initializes the native URL-opening bridge.
    pub fn prepare(&mut self) -> Result<(), String> {
        self.get_plugin()?;
        Ok(())
    }

    /// Opens `url` outside the app.
    pub fn open(&mut self, url: &str) -> Result<(), String> {
        let plugin = self.get_plugin()?;

        #[cfg(target_os = "android")]
        plugin.call_unit_str("openExternalUrlFromRust", url)?;

        #[cfg(target_os = "ios")]
        openExternalUrlFromRust(plugin, url.to_string())?;
        Ok(())
    }
}

#[cfg(desktop)]
impl ExternalUrl {
    /// A handle that opens the platform plugin on first use. Public so code
    /// outside a component (a `#[host]` function in a hosted app) can hold one;
    /// in components, use [`crate::NativePlugins`].
    pub fn new() -> Self {
        Self
    }

    /// No-op preparation for desktop builds.
    pub fn prepare(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// No-op URL request for desktop builds.
    pub fn open(&mut self, _url: &str) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
impl ExternalUrl {
    /// A handle that opens the platform plugin on first use. Public so code
    /// outside a component (a `#[host]` function in a hosted app) can hold one;
    /// in components, use [`crate::NativePlugins`].
    pub fn new() -> Self {
        Self
    }

    /// Verify that a browser window is available.
    pub fn prepare(&mut self) -> Result<(), String> {
        web_sys::window()
            .ok_or_else(|| "Window is not available".to_string())
            .map(|_| ())
    }

    /// Navigate the browser to an external URL. A hosted page asks the host
    /// to open it in the system's browser.
    pub fn open(&mut self, url: &str) -> Result<(), String> {
        crate::forward_to_host!("external_url", "open", { "url": url });
        #[allow(unreachable_code, reason = "A hosted page has already returned.")]
        let window = web_sys::window().ok_or_else(|| "Window is not available".to_string())?;
        window
            .location()
            .assign(url)
            .map_err(|_| "Unable to open external URL".to_string())
    }
}

impl Default for ExternalUrl {
    fn default() -> Self {
        Self::new()
    }
}

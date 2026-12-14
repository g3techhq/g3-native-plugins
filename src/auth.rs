/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. The calls go through [`crate::android_bridge`] instead,
/// because the macro's own bindings resolve classes against the calling
/// thread's loader and Dioxus does not call from a thread that has one.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/auth")]
unsafe extern "Kotlin" {
    pub type AuthPlugin;
}

#[cfg(target_os = "android")]
const AUTH_CLASS: &str = "dev.dioxus.g3_native_plugins.auth.AuthPlugin";

#[cfg(target_os = "android")]
type AuthHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type AuthHandle = AuthPlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
#[allow(
    missing_docs,
    reason = "These native FFI declarations mirror the platform bridge rather than the Rust API."
)]
unsafe extern "Swift" {
    /// Native Apple authentication bridge.
    pub type AuthPlugin;

    /// Starts Sign in with Apple without blocking the caller.
    pub fn startAppleAuthFromRust(this: &AuthPlugin, requestJson: String) -> Option<String>;

    /// Starts Google sign-in in an `ASWebAuthenticationSession` without
    /// blocking the caller.
    pub fn startGoogleAuthFromRust(this: &AuthPlugin, requestJson: String) -> Option<String>;

    /// Returns and clears the completed authentication result, if any.
    pub fn getPendingResult(this: &AuthPlugin) -> Option<String>;

    /// Returns and clears why the last sign-in failed, if it failed rather
    /// than being cancelled.
    pub fn getPendingError(this: &AuthPlugin) -> Option<String>;

    /// Returns the current native authentication state.
    pub fn getAuthState(this: &AuthPlugin) -> Option<String>;
}

/// The JSON the Swift Google flow reads: the iOS client id, and the nonce when
/// there is one.
#[cfg(any(target_os = "ios", test))]
fn google_request_json(client_id: &str, nonce: Option<&str>) -> String {
    match nonce {
        Some(nonce) => serde_json::json!({ "client_id": client_id, "nonce": nonce }),
        None => serde_json::json!({ "client_id": client_id }),
    }
    .to_string()
}

/// Whether `client_id` is an OAuth client's (`<id>.apps.googleusercontent.com`),
/// whose reversed form is the redirect Google allows an iOS client. The Swift
/// flow checks the same and ends without a token otherwise.
#[cfg(any(target_os = "ios", test))]
fn is_oauth_client_id(client_id: &str) -> bool {
    client_id
        .strip_suffix(".apps.googleusercontent.com")
        .is_some_and(|prefix| {
            !prefix.is_empty()
                && prefix
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

#[cfg(any(target_os = "android", target_os = "ios"))]
/// Native sign-in state and operations for Android and Apple platforms.
pub struct Auth {
    plugin: Option<AuthHandle>,
}

#[cfg(desktop)]
/// An inert authentication facade for desktop builds.
pub struct Auth;

/// The web build's: inert in a browser, where g3-auth runs the web flows; in
/// a hosted page, its host's native sign-in. Starts go to the host, and the
/// result comes back once over the host's event stream.
#[cfg(target_arch = "wasm32")]
pub struct Auth {
    /// When this page last started a sign-in, and whether the host has said
    /// it is waiting since: until it does, the attempt is still starting.
    #[cfg_attr(not(feature = "hosted-page"), allow(dead_code))]
    started: Option<(f64, bool)>,
}

#[cfg(target_arch = "wasm32")]
impl Auth {
    /// A handle that opens the platform plugin on first use. Public so code
    /// outside a component (a `#[host]` function in a hosted app) can hold one;
    /// in components, use [`crate::NativePlugins`].
    pub fn new() -> Self {
        Self { started: None }
    }

    #[cfg_attr(not(feature = "hosted-page"), allow(dead_code))]
    fn begin(&mut self) {
        self.started = Some((js_sys::Date::now(), false));
    }

    /// Google sign-in through the host, with the client id for its platform
    /// (`dioxus::hosted::platform()` says which). Inert in a browser.
    pub fn start_google_auth(&mut self, client_id: &str) -> Result<(), String> {
        #[cfg(feature = "hosted-page")]
        self.begin();
        crate::forward_to_host!("auth", "start_google_auth", { "client_id": client_id });
        #[allow(unreachable_code, reason = "A hosted page has already returned.")]
        {
            let _ = client_id;
            Ok(())
        }
    }

    /// [`Self::start_google_auth`], binding the ID token to `nonce`.
    pub fn start_google_auth_with_nonce(
        &mut self,
        client_id: &str,
        nonce: &str,
    ) -> Result<(), String> {
        #[cfg(feature = "hosted-page")]
        self.begin();
        crate::forward_to_host!("auth", "start_google_auth_with_nonce", { "client_id": client_id, "nonce": nonce });
        #[allow(unreachable_code, reason = "A hosted page has already returned.")]
        {
            let _ = (client_id, nonce);
            Ok(())
        }
    }

    /// Sign in with Apple on an iOS host. Inert in a browser.
    pub fn start_apple_auth(&mut self, state: &str, nonce: &str) -> Result<(), String> {
        #[cfg(feature = "hosted-page")]
        self.begin();
        crate::forward_to_host!("auth", "start_apple_auth", { "state": state, "nonce": nonce });
        #[allow(unreachable_code, reason = "A hosted page has already returned.")]
        {
            let _ = (state, nonce);
            Ok(())
        }
    }

    /// Sign in with Apple through a Custom Tab on an Android host. Inert in a
    /// browser.
    pub fn start_apple_auth_in_browser(
        &mut self,
        start_url: &str,
        return_url: &str,
    ) -> Result<(), String> {
        #[cfg(feature = "hosted-page")]
        self.begin();
        crate::forward_to_host!("auth", "start_apple_auth_in_browser", { "start_url": start_url, "return_url": return_url });
        #[allow(unreachable_code, reason = "A hosted page has already returned.")]
        {
            let _ = (start_url, return_url);
            Ok(())
        }
    }

    /// The credential the host's sign-in returned, once.
    pub fn poll_auth_result(&mut self) -> Result<Option<String>, String> {
        #[cfg(feature = "hosted-page")]
        if let Some(result) = crate::hosted::page::take_auth_result() {
            self.started = None;
            return result.map(Some);
        }
        Ok(None)
    }

    /// True from a start until the host's sign-in ends. The host takes a
    /// moment to report that it is waiting, so a start counts as waiting for
    /// a few seconds even before it does.
    pub fn is_auth_awaiting(&mut self) -> bool {
        #[cfg(feature = "hosted-page")]
        {
            let Some((at, seen)) = self.started else {
                return false;
            };
            if crate::hosted::page::has_auth_result() {
                return true;
            }
            let host =
                crate::hosted::page::value("auth.awaiting").and_then(|v| v.as_bool()) == Some(true);
            if host {
                self.started = Some((at, true));
                return true;
            }
            if !seen && js_sys::Date::now() - at < 3000.0 {
                return true;
            }
            self.started = None;
        }
        false
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
impl Auth {
    /// A handle that opens the platform plugin on first use. Public so code
    /// outside a component (a `#[host]` function in a hosted app) can hold one;
    /// in components, use [`crate::NativePlugins`].
    pub fn new() -> Self {
        Self { plugin: None }
    }

    fn get_plugin(&mut self) -> Result<&AuthHandle, String> {
        if self.plugin.is_none() {
            #[cfg(target_os = "android")]
            let created = AuthHandle::new(AUTH_CLASS)?;

            #[cfg(target_os = "ios")]
            let created = AuthPlugin::new()
                .map_err(|error| format!("Failed to create AuthPlugin: {error:?}"))?;
            self.plugin = Some(created);
        }
        Ok(self.plugin.as_ref().unwrap())
    }

    /// Start Google Sign-In against the caller's own Google Cloud project.
    ///
    /// `server_client_id` is the **web** client id from that project's
    /// credentials page — the one ending `.apps.googleusercontent.com`, not the
    /// Android client id. Credential Manager checks it against an Android
    /// client registered in the same project for this app's package name and
    /// signing certificate, so an id from someone else's project cannot work
    /// however well formed it is. That is why it is a parameter: a library
    /// carrying its own would only ever authenticate the app it was written
    /// for.
    ///
    /// This returns as soon as the system sign-in UI has been requested. Poll
    /// [`poll_auth_result`](Auth::poll_auth_result) until it returns a token, or
    /// until [`is_auth_awaiting`](Auth::is_auth_awaiting) becomes false when the
    /// user cancels or the platform refuses the request.
    ///
    /// A wrong or unregistered id fails the same way a missing account does,
    /// with no credential and no explanation, so check the registration first
    /// when the flow ends without a token.
    #[cfg(target_os = "android")]
    pub fn start_google_auth(&mut self, server_client_id: &str) -> Result<(), String> {
        if server_client_id.trim().is_empty() {
            return Err("A Google server client id is required for sign-in".to_string());
        }
        let plugin = self.get_plugin()?;
        plugin.call_unit_str("startGoogleAuthFromRust", server_client_id)
    }

    /// Starts Google sign-in like [`start_google_auth`](Auth::start_google_auth),
    /// binding the ID token to `nonce`: Credential Manager puts it in the
    /// token's `nonce` claim, so the server can accept the token once, for the
    /// sign-in it issued the nonce for, and refuse a replayed one.
    ///
    /// Pass the nonce exactly as the server will compare it. An empty nonce is
    /// an error; to sign in without one, call `start_google_auth`.
    ///
    /// On iOS the same call runs Google's browser flow with the **iOS** client
    /// id; desktop does nothing and returns `Ok(())`.
    #[cfg(target_os = "android")]
    pub fn start_google_auth_with_nonce(
        &mut self,
        server_client_id: &str,
        nonce: &str,
    ) -> Result<(), String> {
        if server_client_id.trim().is_empty() {
            return Err("A Google server client id is required for sign-in".to_string());
        }
        if nonce.trim().is_empty() {
            return Err("A Google sign-in nonce must not be empty".to_string());
        }
        let plugin = self.get_plugin()?;
        plugin.call_unit_str_str("startGoogleAuthWithNonceFromRust", server_client_id, nonce)
    }

    /// Start Google sign-in in the system's authentication browser
    /// (`ASWebAuthenticationSession`), never the app's WebView, where Google
    /// refuses OAuth.
    ///
    /// `ios_client_id` is the **iOS** OAuth client id from the caller's Google
    /// Cloud project (`<id>.apps.googleusercontent.com`, created for the app's
    /// bundle id), not the web one Android takes: Google redirects an iOS
    /// client only to its reversed id, `com.googleusercontent.apps.<id>`, which
    /// the session catches without the app declaring the scheme. The flow is
    /// Google's authorization code with PKCE, exchanged on the device for an ID
    /// token whose audience is the iOS client, so the server must accept that
    /// audience beside the web one.
    ///
    /// Poll [`poll_auth_result`](Auth::poll_auth_result) for the ID token, as
    /// on Android.
    #[cfg(target_os = "ios")]
    pub fn start_google_auth(&mut self, ios_client_id: &str) -> Result<(), String> {
        self.start_google_auth_ios(ios_client_id, None)
    }

    /// Starts Google sign-in like [`start_google_auth`](Auth::start_google_auth),
    /// with `nonce` in the authorization request: Google signs it, as given,
    /// into the ID token's `nonce` claim, so the server can accept the token
    /// once. An empty nonce is an error.
    #[cfg(target_os = "ios")]
    pub fn start_google_auth_with_nonce(
        &mut self,
        ios_client_id: &str,
        nonce: &str,
    ) -> Result<(), String> {
        if nonce.trim().is_empty() {
            return Err("A Google sign-in nonce must not be empty".to_string());
        }
        self.start_google_auth_ios(ios_client_id, Some(nonce))
    }

    #[cfg(target_os = "ios")]
    fn start_google_auth_ios(
        &mut self,
        client_id: &str,
        nonce: Option<&str>,
    ) -> Result<(), String> {
        let client_id = client_id.trim();
        if !is_oauth_client_id(client_id) {
            return Err(
                "Google sign-in on iOS needs the iOS OAuth client id (<id>.apps.googleusercontent.com)"
                    .to_string(),
            );
        }
        let request = google_request_json(client_id, nonce);
        let plugin = self.get_plugin()?;
        _ = startGoogleAuthFromRust(plugin, request)?;
        Ok(())
    }

    /// Start Sign in with Apple on Android, where there is no Apple account
    /// to ask: Apple's web sign-in opens in a Custom Tab at `start_url`, and
    /// the server sends the app back with an App Link starting with
    /// `return_url`.
    ///
    /// The attempt ends when the app is in front again. [`poll_auth_result`]
    /// then gives the whole returning link (the server's one-time code is in
    /// its query), or `None` when the user came back any other way: closing
    /// the tab, Back, or a link that never reached the app because Android has
    /// not verified the App Link.
    ///
    /// `return_url` is the link without a query, such as
    /// `https://example.com/open`. The app must claim it (`[deep_links]` in
    /// `Dioxus.toml`, and an `assetlinks.json` Android verifies), and the
    /// Activity must reuse its instance for links, as `dx`'s `singleTask` does.
    /// The plain link stays the app's own; only a link to that path with a
    /// query ends the attempt.
    ///
    /// [`poll_auth_result`]: Auth::poll_auth_result
    #[cfg(target_os = "android")]
    pub fn start_apple_auth_in_browser(
        &mut self,
        start_url: &str,
        return_url: &str,
    ) -> Result<(), String> {
        if !(start_url.starts_with("https://") || start_url.starts_with("http://")) {
            return Err("Sign in with Apple needs an http(s) start URL".to_string());
        }
        if !return_url.contains("://") || return_url.contains('?') {
            return Err(
                "Sign in with Apple needs an absolute return URL without a query".to_string(),
            );
        }
        let plugin = self.get_plugin()?;
        plugin.call_unit_str_str("startAppleAuthFromRust", start_url, return_url)
    }

    /// Starts Apple Sign-In with a fresh state and nonce issued by the server.
    #[cfg(target_os = "ios")]
    pub fn start_apple_auth(&mut self, state: &str, nonce: &str) -> Result<(), String> {
        if state.trim().is_empty() || nonce.trim().is_empty() {
            return Err("Apple sign-in requires a non-empty state and nonce".to_string());
        }
        let request = serde_json::json!({ "state": state, "nonce": nonce }).to_string();
        let plugin = self.get_plugin()?;
        _ = startAppleAuthFromRust(plugin, request)?;
        Ok(())
    }

    /// Poll for the native sign-in result.
    ///
    /// Returns `Ok(None)` while awaiting, or the platform credential when one
    /// arrives. Google sign-in, on either platform, returns an ID token. Apple
    /// on iOS returns a JSON object containing `identity_token` and, on the
    /// first authorization, any email and display name Apple supplied; Apple on
    /// Android returns the App Link the server sent the app back with.
    ///
    /// A sign-in that failed (a missing entitlement, a failed token exchange)
    /// is an `Err` with the platform's reason, once. One the user cancelled
    /// ends with no result and no error.
    pub fn poll_auth_result(&mut self) -> Result<Option<String>, String> {
        let plugin = self.get_plugin()?;

        #[cfg(target_os = "android")]
        {
            if let Some(error) = plugin.call_string("getPendingError")? {
                return Err(error);
            }
            plugin.call_string("getPendingResult")
        }

        #[cfg(target_os = "ios")]
        {
            if let Some(error) = getPendingError(plugin)? {
                return Err(error);
            }
            Ok(getPendingResult(plugin)?)
        }
    }

    /// Returns true while waiting for native sign-in to complete.
    pub fn is_auth_awaiting(&mut self) -> bool {
        let Ok(plugin) = self.get_plugin() else {
            return false;
        };

        #[cfg(target_os = "android")]
        let state = plugin.call_string("getAuthState").ok().flatten();

        #[cfg(target_os = "ios")]
        let state = getAuthState(plugin).ok().flatten();
        state.as_deref() == Some("awaiting")
    }
}

#[cfg(desktop)]
impl Auth {
    /// A handle that opens the platform plugin on first use. Public so code
    /// outside a component (a `#[host]` function in a hosted app) can hold one;
    /// in components, use [`crate::NativePlugins`].
    pub fn new() -> Self {
        Self
    }

    /// No-op Apple sign-in request for desktop builds.
    pub fn start_apple_auth(&mut self, _state: &str, _nonce: &str) -> Result<(), String> {
        Ok(())
    }

    /// Inert: desktop has no native Google sign-in.
    pub fn start_google_auth(&mut self, _client_id: &str) -> Result<(), String> {
        Ok(())
    }

    /// Inert: desktop has no native Google sign-in.
    pub fn start_google_auth_with_nonce(
        &mut self,
        _server_client_id: &str,
        _nonce: &str,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Inert: desktop has no Custom Tab flow.
    pub fn start_apple_auth_in_browser(
        &mut self,
        _start_url: &str,
        _return_url: &str,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Returns no result because desktop authentication is not implemented.
    pub fn poll_auth_result(&mut self) -> Result<Option<String>, String> {
        Ok(None)
    }

    /// Returns false because desktop authentication never enters a waiting state.
    pub fn is_auth_awaiting(&mut self) -> bool {
        false
    }
}

impl Default for Auth {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{google_request_json, is_oauth_client_id};

    #[test]
    fn the_swift_google_request_carries_the_client_id_and_an_optional_nonce() {
        let with: serde_json::Value = serde_json::from_str(&google_request_json(
            "1-a.apps.googleusercontent.com",
            Some("n"),
        ))
        .unwrap();
        assert_eq!(with["client_id"], "1-a.apps.googleusercontent.com");
        assert_eq!(with["nonce"], "n");
        let without: serde_json::Value =
            serde_json::from_str(&google_request_json("1-a.apps.googleusercontent.com", None))
                .unwrap();
        assert!(without.get("nonce").is_none());
    }

    #[test]
    fn only_an_oauth_client_id_has_a_reversed_redirect_scheme() {
        assert!(is_oauth_client_id(
            "933886490343-abc123.apps.googleusercontent.com"
        ));
        for bad in [
            "",
            ".apps.googleusercontent.com",
            "933886490343-abc123",
            "a b.apps.googleusercontent.com",
            "a/b.apps.googleusercontent.com",
            "933886490343-abc123.apps.googleusercontent.com.evil",
        ] {
            assert!(!is_oauth_client_id(bad), "{bad}");
        }
    }
}

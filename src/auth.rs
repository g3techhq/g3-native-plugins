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

    /// Starts Sign in with Apple without blocking the caller. Settling stores
    /// the outcome and notifies `("auth", "result")`.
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

    /// Hands Swift the function `RustNotify` calls when an attempt settles.
    pub fn setNotifyFromRust(this: &AuthPlugin, address: u64);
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

/// Google sign-in and Sign in with Apple, with the platform's own UI.
///
/// Each sign-in is an `async fn` that ends when the attempt does: the native
/// side tells Rust when it has settled (`docs/callbacks.md`), so nothing polls
/// and nothing blocks a Dioxus thread while the user decides.
///
/// - `Ok(Some(credential))`: signed in. Google, on either platform, gives the
///   ID token. Apple on iOS gives a JSON object with `identity_token`,
///   `authorization_code`, the returned `state` and, on the first
///   authorization, any `email` and `display_name` Apple supplied. Apple on
///   Android gives the App Link the server sent the app back with.
/// - `Ok(None)`: the user backed out.
/// - `Err`: the attempt failed (a missing entitlement, a refused token
///   exchange, an unregistered client id), with the platform's reason; or the
///   flow does not exist on this platform.
///
/// ```rust,ignore
/// let auth = use_context::<NativePlugins>().auth;
/// spawn(async move {
///     match auth.sign_in_with_google(GOOGLE_CLIENT_ID).await {
///         Ok(Some(id_token)) => { /* send it to the server */ }
///         Ok(None) => { /* the user cancelled */ }
///         Err(error) => { /* show it */ }
///     }
/// });
/// ```
///
/// Every target has all four functions, so call sites build everywhere. A flow
/// a platform does not have answers `Err` at once saying so: the native Apple
/// sheet is iOS only, the browser-tab Apple flow Android only. Desktop and a
/// plain browser have none (in a browser, g3-auth runs the web flows). A
/// hosted page forwards each call to its host and gets the host's answer.
///
/// One attempt at a time: starting another while one is open replaces it, and
/// of the two calls one gets the newer attempt's outcome while the other ends
/// with `Ok(None)`.
#[cfg(any(
    target_os = "android",
    target_os = "ios",
    desktop,
    target_arch = "wasm32"
))]
#[derive(Debug, Clone, Copy, Default)]
pub struct Auth;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<AuthHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static AuthHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return AuthHandle::new(AUTH_CLASS);

        #[cfg(target_os = "ios")]
        {
            let created = AuthPlugin::new()
                .map_err(|error| format!("Failed to create AuthPlugin: {error:?}"))?;
            setNotifyFromRust(&created, crate::notify::swift_address())?;
            Ok(created)
        }
    })
}

#[cfg(any(
    target_os = "android",
    target_os = "ios",
    desktop,
    target_arch = "wasm32"
))]
impl Auth {
    /// A handle on the process-wide plugin, which is made on first use. Public
    /// so code outside a component (a `#[host]` function in a hosted app) can
    /// hold one; in components, use [`crate::NativePlugins`].
    pub const fn new() -> Self {
        Self
    }

    /// Whether a sign-in flow exists here: Android, iOS, and a hosted page (through
    /// its host). Desktop and a plain browser have none yet; there every
    /// sign-in answers `Err`.
    pub const fn is_supported(&self) -> bool {
        cfg!(any(
            target_os = "android",
            target_os = "ios",
            all(feature = "hosted-page", target_arch = "wasm32")
        ))
    }

    /// Construct the native plugin without starting a sign-in, so the first
    /// sign-in opens at once. Nothing to do on the targets without one.
    pub fn prepare(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        plugin()?;
        Ok(())
    }

    /// Google sign-in against the caller's own Google Cloud project. Pass a
    /// [`GoogleClientIds`] with both ids and the plugin picks the right one
    /// for the platform, or a single `&str` id as before.
    ///
    /// On Android the id used is the **web** client id from that project's
    /// credentials page (ending `.apps.googleusercontent.com`), not the Android
    /// one: Credential Manager checks it against an Android client registered
    /// in the same project for this app's package and signing certificate, so
    /// an id from someone else's project cannot work however well formed it
    /// is. That is why it is a parameter: a library carrying its own would only
    /// ever authenticate the app it was written for. A wrong or unregistered
    /// id fails like a missing account, with an error that says nothing about
    /// the id, so check the registration first when sign-in fails.
    ///
    /// On iOS it is the **iOS** OAuth client id from the same project, created
    /// for the app's bundle id. Google refuses OAuth in the app's WebView, so
    /// the flow runs in the system's authentication browser
    /// (`ASWebAuthenticationSession`): Google's authorization code with PKCE,
    /// redirected to the reversed client id, which the session catches without
    /// the app declaring the scheme, and exchanged on the device for an ID
    /// token whose audience is the iOS client. The server must accept that
    /// audience beside the web one.
    pub async fn sign_in_with_google(
        &self,
        client: impl Into<GoogleClientIds>,
    ) -> Result<Option<String>, String> {
        google(&client.into(), None).await
    }

    /// [`sign_in_with_google`](Auth::sign_in_with_google), binding the ID token
    /// to `nonce`: Credential Manager on Android, and Google's authorization
    /// endpoint on iOS, write it as given into the token's `nonce` claim, so
    /// the server can accept the token once, for the sign-in it issued the
    /// nonce for, and refuse a replayed one. An empty nonce is an error.
    pub async fn sign_in_with_google_nonce(
        &self,
        client: impl Into<GoogleClientIds>,
        nonce: &str,
    ) -> Result<Option<String>, String> {
        if nonce.trim().is_empty() {
            return Err("A Google sign-in nonce must not be empty".to_string());
        }
        google(&client.into(), Some(nonce)).await
    }

    /// Sign in with Apple through the system sheet, with a fresh `state` and
    /// `nonce` the server issued and stored. iOS only: Android has no Apple
    /// account to ask, and answers `Err` pointing to
    /// [`sign_in_with_apple_in_browser`](Auth::sign_in_with_apple_in_browser).
    pub async fn sign_in_with_apple(
        &self,
        state: &str,
        nonce: &str,
    ) -> Result<Option<String>, String> {
        #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
        return on_host(
            "start_apple_auth",
            serde_json::json!({ "state": state, "nonce": nonce }),
        )
        .await;

        #[cfg(target_os = "ios")]
        {
            if state.trim().is_empty() || nonce.trim().is_empty() {
                return Err("Apple sign-in requires a non-empty state and nonce".to_string());
            }
            let request = serde_json::json!({ "state": state, "nonce": nonce }).to_string();
            sign_in(move |plugin| {
                _ = startAppleAuthFromRust(plugin, request)?;
                Ok(())
            })
            .await
        }

        #[cfg(target_os = "android")]
        {
            let _ = (state, nonce);
            Err("The Sign in with Apple sheet is iOS only; on Android, use sign_in_with_apple_in_browser".to_string())
        }

        #[cfg(not(any(
            target_os = "android",
            target_os = "ios",
            all(feature = "hosted-page", target_arch = "wasm32")
        )))]
        {
            let _ = (state, nonce);
            Err(unavailable("Sign in with Apple"))
        }
    }

    /// Sign in with Apple on Android: Apple's web sign-in opens in a Custom Tab
    /// at `start_url`, and the server sends the app back with an App Link
    /// starting with `return_url`.
    ///
    /// The attempt ends when the app is in front again: with the whole
    /// returning link (the server's one-time code is in its query), or with
    /// `Ok(None)` when the user came back any other way (closing the tab,
    /// Back, or a link that never reached the app because Android has not
    /// verified the App Link), or when Android recreated the Activity
    /// meanwhile.
    ///
    /// `return_url` is the link without a query, such as
    /// `https://example.com/open`. The app must claim it (`[deep_links]` in
    /// `Dioxus.toml`, and an `assetlinks.json` Android verifies), and the
    /// Activity must reuse its instance for links, as `dx`'s `singleTask` does.
    /// The plain link stays the app's own; only a link to that path with a
    /// query ends the attempt.
    ///
    /// Android only: iOS answers `Err` pointing to
    /// [`sign_in_with_apple`](Auth::sign_in_with_apple).
    pub async fn sign_in_with_apple_in_browser(
        &self,
        start_url: &str,
        return_url: &str,
    ) -> Result<Option<String>, String> {
        #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
        return on_host(
            "start_apple_auth_in_browser",
            serde_json::json!({ "start_url": start_url, "return_url": return_url }),
        )
        .await;

        #[cfg(target_os = "android")]
        {
            if !(start_url.starts_with("https://") || start_url.starts_with("http://")) {
                return Err("Sign in with Apple needs an http(s) start URL".to_string());
            }
            if !return_url.contains("://") || return_url.contains('?') {
                return Err(
                    "Sign in with Apple needs an absolute return URL without a query".to_string(),
                );
            }
            sign_in(|plugin| {
                plugin.call_unit_str_str("startAppleAuthFromRust", start_url, return_url)
            })
            .await
        }

        #[cfg(target_os = "ios")]
        {
            let _ = (start_url, return_url);
            Err("Sign in with Apple in a browser tab is for Android; on iOS, use sign_in_with_apple".to_string())
        }

        #[cfg(not(any(
            target_os = "android",
            target_os = "ios",
            all(feature = "hosted-page", target_arch = "wasm32")
        )))]
        {
            let _ = (start_url, return_url);
            Err(unavailable("Sign in with Apple"))
        }
    }
}

/// Both Google sign-ins; `nonce` is already checked non-empty.
#[cfg(any(
    target_os = "android",
    target_os = "ios",
    desktop,
    target_arch = "wasm32"
))]
async fn google(client: &GoogleClientIds, nonce: Option<&str>) -> Result<Option<String>, String> {
    // The host knows which platform it is, so it gets both ids and picks.
    #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
    return match nonce {
        Some(nonce) => {
            on_host(
                "start_google_auth_with_nonce",
                serde_json::json!({ "client_id": client.web, "ios_client_id": client.ios, "nonce": nonce }),
            )
            .await
        }
        None => {
            on_host(
                "start_google_auth",
                serde_json::json!({ "client_id": client.web, "ios_client_id": client.ios }),
            )
            .await
        }
    };

    #[cfg(not(all(feature = "hosted-page", target_arch = "wasm32")))]
    #[allow(unused_variables, reason = "Read only by the targets that sign in.")]
    let client_id = client.for_this_platform();

    #[cfg(target_os = "android")]
    {
        if client_id.trim().is_empty() {
            return Err("A Google server client id is required for sign-in".to_string());
        }
        sign_in(|plugin| match nonce {
            Some(nonce) => {
                plugin.call_unit_str_str("startGoogleAuthWithNonceFromRust", client_id, nonce)
            }
            None => plugin.call_unit_str("startGoogleAuthFromRust", client_id),
        })
        .await
    }

    #[cfg(target_os = "ios")]
    {
        let client_id = client_id.trim();
        if !is_oauth_client_id(client_id) {
            return Err(
                "Google sign-in on iOS needs the iOS OAuth client id (<id>.apps.googleusercontent.com)"
                    .to_string(),
            );
        }
        let request = google_request_json(client_id, nonce);
        sign_in(move |plugin| {
            _ = startGoogleAuthFromRust(plugin, request)?;
            Ok(())
        })
        .await
    }

    #[cfg(not(any(
        target_os = "android",
        target_os = "ios",
        all(feature = "hosted-page", target_arch = "wasm32")
    )))]
    {
        let _ = (client_id, nonce);
        Err(unavailable("Google sign-in"))
    }
}

/// Why a flow fails at once on desktop and in a browser.
#[cfg(all(
    any(desktop, target_arch = "wasm32"),
    not(all(feature = "hosted-page", target_arch = "wasm32"))
))]
fn unavailable(flow: &str) -> String {
    format!(
        "{flow} is not available here: desktop has no native sign-in, and in a browser g3-auth runs the web flows"
    )
}

/// The Google OAuth client ids of one Google Cloud project, so one call signs
/// in on every platform: Android and the web use the **web** client id, iOS
/// its own **iOS** client id.
///
/// ```rust,ignore
/// let ids = GoogleClientIds::new(GOOGLE_WEB_CLIENT_ID).ios(GOOGLE_IOS_CLIENT_ID);
/// let outcome = auth.sign_in_with_google(&ids).await;
/// ```
///
/// A plain `&str` converts to ids with only the web one, as every earlier
/// release took it; on iOS that id is then used as the iOS one.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GoogleClientIds {
    /// The web client id (`<id>.apps.googleusercontent.com`): what Android's
    /// Credential Manager and the browser's Google sign-in ask for.
    pub web: String,
    /// The iOS client id, created for the app's bundle id.
    pub ios: Option<String>,
}

impl GoogleClientIds {
    /// Ids with the web client id; add the iOS one with [`ios`](Self::ios).
    pub fn new(web: impl Into<String>) -> Self {
        Self {
            web: web.into(),
            ios: None,
        }
    }

    /// The iOS client id.
    #[must_use]
    pub fn ios(mut self, ios: impl Into<String>) -> Self {
        self.ios = Some(ios.into());
        self
    }

    /// The id this platform signs in with.
    pub fn for_this_platform(&self) -> &str {
        if cfg!(target_os = "ios") {
            self.ios.as_deref().unwrap_or(&self.web)
        } else {
            &self.web
        }
    }
}

impl From<&str> for GoogleClientIds {
    fn from(web: &str) -> Self {
        Self::new(web)
    }
}

impl From<String> for GoogleClientIds {
    fn from(web: String) -> Self {
        Self::new(web)
    }
}

impl From<&String> for GoogleClientIds {
    fn from(web: &String) -> Self {
        Self::new(web.as_str())
    }
}

impl From<&GoogleClientIds> for GoogleClientIds {
    fn from(ids: &GoogleClientIds) -> Self {
        ids.clone()
    }
}

/// Start an attempt with `start` (which resets the native slots), then wait
/// for it to settle.
#[cfg(any(target_os = "android", target_os = "ios"))]
async fn sign_in(
    start: impl FnOnce(&'static AuthHandle) -> Result<(), String>,
) -> Result<Option<String>, String> {
    let plugin = plugin()?;
    crate::notify::request("auth", "result", || start(plugin), || take_outcome(plugin)).await?
}

/// The settled attempt's outcome, once: `Ok(None)` while it is still open.
///
/// The state is read first: the native side stores the result and goes idle
/// together, under one lock, so an idle state read before an empty result
/// means the attempt ended without one (a cancel). Read the other way round, a
/// result stored between the two reads would look like a cancel.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn take_outcome(plugin: &AuthHandle) -> Result<Option<Result<Option<String>, String>>, String> {
    #[cfg(target_os = "android")]
    let (state, error, result) = (
        plugin.call_string("getAuthState")?,
        plugin.call_string("getPendingError")?,
        plugin.call_string("getPendingResult")?,
    );
    #[cfg(target_os = "ios")]
    let (state, error, result) = (
        getAuthState(plugin)?,
        getPendingError(plugin)?,
        getPendingResult(plugin)?,
    );
    if let Some(error) = error {
        return Ok(Some(Err(error)));
    }
    if let Some(credential) = result {
        return Ok(Some(Ok(Some(credential))));
    }
    if state.as_deref() == Some("awaiting") {
        return Ok(None);
    }
    Ok(Some(Ok(None)))
}

/// A sign-in run by the hosted page's host: forward the start, then wait for
/// the host's answer, which its event stream carries for every attempt (a
/// credential, `null` for a cancel, or `{"error": …}`) and which wakes
/// `("auth", "result")`.
#[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
async fn on_host(method: &'static str, args: serde_json::Value) -> Result<Option<String>, String> {
    // An answer an earlier attempt left behind, which nobody awaited, is not
    // this attempt's.
    while crate::hosted::page::take_auth_result().is_some() {}
    crate::notify::request(
        "auth",
        "result",
        || {
            crate::hosted::page::command("auth", method, args);
            Ok(())
        },
        || Ok(crate::hosted::page::take_auth_result()),
    )
    .await?
}

#[cfg(test)]
mod tests {
    use super::{GoogleClientIds, google_request_json, is_oauth_client_id};

    #[test]
    fn one_set_of_google_ids_serves_every_platform() {
        let ids = GoogleClientIds::new("web.apps.googleusercontent.com")
            .ios("ios.apps.googleusercontent.com");
        let expected = if cfg!(target_os = "ios") {
            "ios.apps.googleusercontent.com"
        } else {
            "web.apps.googleusercontent.com"
        };
        assert_eq!(ids.for_this_platform(), expected);

        // A bare id, as every earlier release took it, is used everywhere.
        let bare = GoogleClientIds::from("only.apps.googleusercontent.com");
        assert_eq!(bare.for_this_platform(), "only.apps.googleusercontent.com");
    }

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

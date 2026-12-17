use serde_json::{Value, json};

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. The calls go through [`crate::android_bridge`] instead,
/// because the macro's own bindings resolve classes against the calling
/// thread's loader and Dioxus does not call from a thread that has one.
#[cfg(all(feature = "deep-links", target_os = "android"))]
#[manganis::ffi("src/android/deep_links")]
unsafe extern "Kotlin" {
    pub type DeepLinksPlugin;
}

#[cfg(all(feature = "deep-links", target_os = "android"))]
const DEEP_LINKS_CLASS: &str = "net.g3tech.native_plugins.deep_links.DeepLinksPlugin";

#[cfg(all(feature = "deep-links", target_os = "android"))]
type DeepLinksHandle = crate::android_bridge::AndroidPlugin;

#[cfg(all(feature = "deep-links", target_os = "ios"))]
type DeepLinksHandle = DeepLinksPlugin;

#[cfg(all(feature = "deep-links", target_os = "ios"))]
#[allow(
    missing_docs,
    reason = "These native FFI declarations mirror the platform bridge rather than the Rust API."
)]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    /// Native iOS deep-link queue bridge.
    pub type DeepLinksPlugin;

    /// Installs the native app-delegate hooks.
    pub fn prepareFromRust(this: &DeepLinksPlugin);

    /// Removes and returns the oldest queued link.
    pub fn takeLinkFromRust(this: &DeepLinksPlugin) -> Option<String>;

    /// Hands Swift the function `RustNotify` calls when a link is queued.
    pub fn setNotifyFromRust(this: &DeepLinksPlugin, address: u64);
}

/// The URLs a universal link, App Link, or custom scheme opened the app with.
///
/// On Android an app that declares an `ACTION_SEND` filter for `text/plain`
/// also receives what is shared to it here, as the shared text, which need
/// not be a URL at all.
///
/// This is the receiving half of deep linking. Declaring the links is already
/// handled elsewhere: the Dioxus CLI writes the `Info.plist` and manifest
/// entries from `[deep_links]` in `Dioxus.toml`, and the builders in this
/// module generate the `apple-app-site-association` and `assetlinks.json` files
/// the two platforms fetch to verify the claim. What neither covers is the URL
/// itself once the app is open, which is what this does.
///
/// Links are queued on the native side rather than pushed at a listener. A
/// link can arrive before the app has rendered anything able to receive it — a
/// cold start is the normal case, not the edge case — and unlike a back
/// gesture it is a value that must not be dropped. The native side tells Rust
/// when it queues one (`docs/callbacks.md`), and
/// [`next_link`](DeepLinks::next_link) answers with the oldest waiting link, at
/// once if one queued before anything asked. Await it wherever routing
/// decisions are made:
///
/// ```rust,ignore
/// let deep_links = DeepLinks::new();
///
/// use_future(move || async move {
///     while let Ok(url) = deep_links.next_link().await {
///         // Route on the URL however the app wants to.
///     }
/// });
/// ```
///
/// [`prepare`](DeepLinks::prepare) is worth calling as early as the app can
/// manage, because on iOS a cold-start link is read from the launch options and
/// they are only observable before launching finishes: call it in `main`.
/// Every handle reads the same process-wide queue, so a link is never stranded on a handle that
/// has since been dropped.
///
/// On Windows and Linux the OS starts the app with the URL as an argument,
/// which `prepare` reads; a second start while the app runs hands its URL to
/// the running one over a local socket and exits, so `prepare` belongs in
/// `main`. [`register_schemes`](DeepLinks::register_schemes) tells the desktop
/// to open the app's schemes with it. In a browser the router already has the
/// URL, and macOS has no delivery yet: there `prepare` does nothing and
/// `next_link` never answers, so a loop like the one above waits rather than
/// spins. A hosted page gets the links its host was opened with. Callers need
/// no cfg of their own.
#[cfg(all(
    feature = "deep-links",
    any(
        target_arch = "wasm32",
        target_os = "android",
        target_os = "ios",
        desktop
    )
))]
#[derive(Debug, Clone, Copy, Default)]
pub struct DeepLinks;

#[cfg(all(feature = "deep-links", any(target_os = "android", target_os = "ios")))]
static PLUGIN: crate::native::Shared<DeepLinksHandle> = crate::native::Shared::new();

/// Whether `prepare` has run in this process, so `next_link` can do it for an
/// app that never called it.
#[cfg(all(feature = "deep-links", any(target_os = "android", target_os = "ios")))]
static PREPARED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(all(feature = "deep-links", any(target_os = "android", target_os = "ios")))]
fn plugin() -> Result<&'static DeepLinksHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return DeepLinksHandle::new(DEEP_LINKS_CLASS);

        #[cfg(target_os = "ios")]
        {
            let created = DeepLinksPlugin::new()
                .map_err(|error| format!("Failed to create DeepLinksPlugin: {error:?}"))?;
            setNotifyFromRust(&created, crate::notify::swift_address())?;
            Ok(created)
        }
    })
}

#[cfg(all(
    feature = "deep-links",
    any(
        target_arch = "wasm32",
        target_os = "android",
        target_os = "ios",
        desktop
    )
))]
impl DeepLinks {
    /// A handle on the process-wide receiver, which is made on first use. Make
    /// one wherever it is needed, `main` included, to prepare the native side
    /// early: the queue is shared, so every handle sees the same links.
    pub const fn new() -> Self {
        Self
    }

    /// Whether links reach the app through [`next_link`](Self::next_link):
    /// Android, iOS, Windows, macOS, Linux and a hosted page. In a browser the
    /// router already has the URL; there `next_link` waits forever.
    pub const fn is_supported(&self) -> bool {
        cfg!(any(
            target_os = "android",
            target_os = "ios",
            windows,
            target_os = "linux",
            target_os = "macos",
            all(feature = "hosted-page", target_arch = "wasm32")
        ))
    }

    /// Tell the desktop to open links with these schemes (`"g3testbed"`) with
    /// this executable: the per-user registry on Windows, a `.desktop` entry
    /// and `xdg-mime` on Linux. Elsewhere (macOS, Android, iOS) the build
    /// already declares them from `[deep_links]` in `Dioxus.toml`, and this
    /// does nothing. Call it once
    /// at startup; registering again just points at the current executable.
    pub fn register_schemes(&self, schemes: &[&str]) -> Result<(), String> {
        #[cfg(any(windows, target_os = "linux"))]
        return desktop::register(schemes);

        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = schemes;
            Ok(())
        }
    }

    /// Start collecting links.
    ///
    /// Call this as early as the app can. On iOS a link that started the app is
    /// only readable from the launch options, so preparing after launch has
    /// finished can miss a cold-start link; on Android the launch Intent stays
    /// readable and timing does not matter. Calling it more than once is
    /// harmless and does not re-deliver a link already queued.
    pub fn prepare(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.keep_unit("prepareFromRust")?;
            #[cfg(target_os = "ios")]
            prepareFromRust(plugin)?;
            PREPARED.store(true, std::sync::atomic::Ordering::Release);
        }
        #[cfg(any(windows, target_os = "linux"))]
        desktop::prepare()?;
        #[cfg(target_os = "macos")]
        macos::prepare()?;
        Ok(())
    }

    /// The oldest link not yet handed out: at once if one is waiting (a
    /// cold-start link queued before anything asked included), otherwise when
    /// the next one arrives. Each link is returned once.
    ///
    /// Prepares the receiver first if [`prepare`](DeepLinks::prepare) has not
    /// run, so the queue fills at all; on iOS that may be too late for a
    /// cold-start link, which is why `prepare` belongs in `main`.
    ///
    /// Where nothing delivers links (a plain browser) it waits forever,
    /// so a loop around it waits rather than spins.
    pub async fn next_link(&self) -> Result<String, String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            if !PREPARED.load(std::sync::atomic::Ordering::Acquire) {
                self.prepare()?;
            }
            let plugin = plugin()?;
            crate::notify::next("deep_links", "link", || take_link(plugin)).await
        }

        #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
        {
            crate::notify::next(
                "deep_links",
                "link",
                || Ok(crate::hosted::page::take_link()),
            )
            .await
        }

        #[cfg(any(windows, target_os = "linux"))]
        {
            self.prepare()?;
            crate::notify::next("deep_links", "link", desktop::take).await
        }

        #[cfg(target_os = "macos")]
        {
            self.prepare()?;
            crate::notify::next("deep_links", "link", macos::take).await
        }

        #[cfg(not(any(
            target_os = "android",
            target_os = "ios",
            windows,
            target_os = "linux",
            target_os = "macos",
            all(feature = "hosted-page", target_arch = "wasm32")
        )))]
        // No link ever arrives here (the browser routes its own URL): a
        // stream with nothing in it, rather than an error a `loop` around it
        // would spin on.
        std::future::pending().await
    }
}

/// macOS: LaunchServices starts the app if it is not running and sends the
/// URL to it as a `GetURL` Apple Event, at launch or later; a second instance
/// never starts. The scheme comes from the `.app`'s `Info.plist`, which `dx`
/// writes from `[deep_links]`.
#[cfg(all(feature = "deep-links", target_os = "macos"))]
mod macos;

/// Windows and Linux: the OS starts the app with the URL as an argument. A
/// second start while the app runs hands its URL to the first over a local
/// socket (a named pipe on Windows), and exits.
#[cfg(all(feature = "deep-links", any(windows, target_os = "linux")))]
mod desktop;

/// The oldest queued link, removed from the queue, or `None`.
#[cfg(all(feature = "deep-links", any(target_os = "android", target_os = "ios")))]
fn take_link(plugin: &DeepLinksHandle) -> Result<Option<String>, String> {
    #[cfg(target_os = "android")]
    return plugin.call_string("takeLinkFromRust");

    #[cfg(target_os = "ios")]
    return Ok(takeLinkFromRust(plugin)?);
}

/// The contents of an `apple-app-site-association` file, which iOS fetches
/// from `https://<host>/.well-known/apple-app-site-association` to decide
/// which URLs open in the app instead of Safari.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppleAppSiteAssociation {
    /// The Apple Developer Team ID that prefixes the app identifier.
    pub team_id: String,
    /// The app's bundle identifier, e.g. `com.G3Tech.GreensidePartee`.
    pub bundle_id: String,
    /// URL paths claimed by the app. Supports Apple's wildcard syntax, so
    /// `/games/*/join` matches any game id.
    pub paths: Vec<String>,
}

impl AppleAppSiteAssociation {
    /// Build an association for one app and the paths it claims.
    pub fn new(
        team_id: impl Into<String>,
        bundle_id: impl Into<String>,
        paths: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            team_id: team_id.into(),
            bundle_id: bundle_id.into(),
            paths: paths.into_iter().map(Into::into).collect(),
        }
    }

    /// The fully qualified app identifier Apple expects: `<team_id>.<bundle_id>`.
    pub fn app_id(&self) -> String {
        format!("{}.{}", self.team_id, self.bundle_id)
    }

    /// Where iOS fetches the file.
    pub const PATH: &'static str = "/.well-known/apple-app-site-association";

    /// The file to serve, for any server: its path, content type and body.
    pub fn to_file(&self) -> WellKnownFile {
        WellKnownFile::json(Self::PATH, &self.to_json())
    }

    /// Render the association as the JSON body to serve at the well-known path.
    pub fn to_json(&self) -> Value {
        json!(
            { "applinks" : { "apps" : [], "details" : [{ "appID" : self.app_id(), "paths"
            : self.paths }] } }
        )
    }
}

/// The contents of an `assetlinks.json` file, which Android fetches from
/// `https://<host>/.well-known/assetlinks.json` to verify an App Link and
/// open matching URLs in the app without a disambiguation dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidAssetLinks {
    /// The application id of the Android app, e.g. `com.G3Tech.GreensidePartee`.
    pub package_name: String,
    /// SHA-256 fingerprints of the signing certificates. Include both the
    /// upload and Play-managed app-signing keys when Play App Signing is on,
    /// or verification fails for store builds.
    pub sha256_cert_fingerprints: Vec<String>,
}

impl AndroidAssetLinks {
    /// Build an asset-links statement for one app and its signing fingerprints.
    pub fn new(
        package_name: impl Into<String>,
        sha256_cert_fingerprints: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            package_name: package_name.into(),
            sha256_cert_fingerprints: sha256_cert_fingerprints
                .into_iter()
                .map(Into::into)
                .collect(),
        }
    }

    /// Where Android fetches the file.
    pub const PATH: &'static str = "/.well-known/assetlinks.json";

    /// The file to serve, for any server: its path, content type and body.
    pub fn to_file(&self) -> WellKnownFile {
        WellKnownFile::json(Self::PATH, &self.to_json())
    }

    /// Render the statement list as the JSON body to serve at the well-known path.
    pub fn to_json(&self) -> Value {
        json!(
            [{ "relation" : ["delegate_permission/common.handle_all_urls"], "target" : {
            "namespace" : "android_app", "package_name" : self.package_name,
            "sha256_cert_fingerprints" : self.sha256_cert_fingerprints } }]
        )
    }
}

/// A file a server hosts for the platforms to fetch: where, as what, and what
/// it says. Serve it from any server at [`path`](Self::path); with the `axum`
/// feature it is an axum response, and `router()` mounts it.
///
/// ```rust,ignore
/// let file = AndroidAssetLinks::new("com.example.app", [FINGERPRINT]).to_file();
/// // Any server: GET file.path answers file.body as file.content_type.
/// // axum, Dioxus fullstack included:
/// let app = app.merge(file.router());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WellKnownFile {
    /// The URL path to serve it at, e.g. `/.well-known/assetlinks.json`.
    pub path: &'static str,
    /// The `Content-Type` to serve it with: `application/json`.
    pub content_type: &'static str,
    /// The file itself.
    pub body: String,
}

impl WellKnownFile {
    fn json(path: &'static str, body: &Value) -> Self {
        Self {
            path,
            content_type: "application/json",
            body: body.to_string(),
        }
    }
}

#[cfg(all(feature = "axum", not(target_arch = "wasm32")))]
impl WellKnownFile {
    /// An axum router serving the file at its path, to merge into the app's.
    pub fn router<S: Clone + Send + Sync + 'static>(self) -> axum::Router<S> {
        let path = self.path;
        axum::Router::new().route(
            path,
            axum::routing::get(move || std::future::ready(self.clone())),
        )
    }
}

#[cfg(all(feature = "axum", not(target_arch = "wasm32")))]
impl axum::response::IntoResponse for WellKnownFile {
    fn into_response(self) -> axum::response::Response {
        (
            [(axum::http::header::CONTENT_TYPE, self.content_type)],
            self.body,
        )
            .into_response()
    }
}

/// Shorthand for [`AppleAppSiteAssociation::new`] followed by
/// [`AppleAppSiteAssociation::to_json`].
pub fn apple_app_site_association(
    team_id: impl Into<String>,
    bundle_id: impl Into<String>,
    paths: impl IntoIterator<Item = impl Into<String>>,
) -> Value {
    AppleAppSiteAssociation::new(team_id, bundle_id, paths).to_json()
}

/// Shorthand for [`AndroidAssetLinks::new`] followed by
/// [`AndroidAssetLinks::to_json`].
pub fn android_asset_links(
    package_name: impl Into<String>,
    sha256_cert_fingerprints: impl IntoIterator<Item = impl Into<String>>,
) -> Value {
    AndroidAssetLinks::new(package_name, sha256_cert_fingerprints).to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_apple_app_site_association() {
        let association = AppleAppSiteAssociation::new(
            "TEAM123456",
            "com.example.App",
            ["/account", "/games/*/join"],
        );
        assert_eq!(association.app_id(), "TEAM123456.com.example.App");
        assert_eq!(
            association.to_json(),
            json!(
                { "applinks" : { "apps" : [], "details" : [{ "appID" :
                "TEAM123456.com.example.App", "paths" : ["/account", "/games/*/join"] }]
                } }
            ),
        );
    }

    #[test]
    fn generates_android_asset_links() {
        assert_eq!(
            android_asset_links("com.example.App", ["AA:BB", "CC:DD"]),
            json!(
                [{ "relation" : ["delegate_permission/common.handle_all_urls"], "target"
                : { "namespace" : "android_app", "package_name" : "com.example.App",
                "sha256_cert_fingerprints" : ["AA:BB", "CC:DD"] } }]
            ),
        );
    }

    #[test]
    fn makes_well_known_files() {
        let apple = AppleAppSiteAssociation::new("TEAM123456", "com.example.App", ["/a"]);
        let file = apple.to_file();
        assert_eq!(file.path, "/.well-known/apple-app-site-association");
        assert_eq!(file.content_type, "application/json");
        assert_eq!(
            serde_json::from_str::<Value>(&file.body).expect("the body is JSON"),
            apple.to_json(),
        );
        let android = AndroidAssetLinks::new("com.example.App", ["AA:BB"]).to_file();
        assert_eq!(android.path, "/.well-known/assetlinks.json");
    }

    #[cfg(all(feature = "axum", not(target_arch = "wasm32")))]
    #[test]
    fn serves_a_well_known_file_through_axum() {
        use axum::response::IntoResponse;

        let file = AndroidAssetLinks::new("com.example.App", ["AA:BB"]).to_file();
        let _router: axum::Router = file.clone().router();
        let response = file.into_response();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        assert_eq!(
            response.headers()[axum::http::header::CONTENT_TYPE],
            "application/json"
        );
    }
}

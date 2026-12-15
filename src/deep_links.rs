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
const DEEP_LINKS_CLASS: &str = "dev.dioxus.g3_native_plugins.deep_links.DeepLinksPlugin";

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
/// let deep_links = use_context::<NativePlugins>().deep_links;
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
/// they are only observable before launching finishes. [`DeepLinks::new`] is
/// public so that can happen ahead of the plugin provider; every handle reads
/// the same process-wide queue, so a link is never stranded on a handle that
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
    /// A handle on the process-wide receiver, which is made on first use.
    ///
    /// Public, unlike most plugins here, so an app can prepare the native side
    /// before [`crate::NativePluginsProvider`] exists. The queue is shared
    /// across handles, so an early handle and the provider's own see the same
    /// links.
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
mod macos {
    use std::collections::VecDeque;
    use std::sync::{Mutex, OnceLock, PoisonError};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::NSObject;
    use objc2::{AllocAnyThread, define_class, msg_send, sel};
    use objc2_foundation::{
        NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter,
        NSOperationQueue, NSString,
    };

    /// `kInternetEventClass` and `kAEGetURL` are both 'GURL'; the URL is the
    /// event's direct object, `keyDirectObject` ('----').
    const GURL: u32 = u32::from_be_bytes(*b"GURL");
    const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

    static LINKS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
    static PREPARED: OnceLock<()> = OnceLock::new();

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "G3NativePluginsUrlHandler"]
        struct UrlHandler;

        impl UrlHandler {
            #[unsafe(method(handleURL:withReply:))]
            fn handle(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
                let url: Option<Retained<NSAppleEventDescriptor>> =
                    unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
                if let Some(url) = url.and_then(|url| url.stringValue()) {
                    LINKS
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push_back(url.to_string());
                    crate::notify::wake("deep_links", "link");
                }
            }
        }
    );

    /// Points `GetURL` at the handler, which lives for the process.
    fn install() {
        let this = UrlHandler::alloc().set_ivars(());
        let handler: Retained<UrlHandler> = unsafe { msg_send![super(this), init] };
        let manager = NSAppleEventManager::sharedAppleEventManager();
        let _: () = unsafe {
            msg_send![
                &manager,
                setEventHandler: &*handler,
                andSelector: sel!(handleURL:withReply:),
                forEventClass: GURL,
                andEventID: GURL
            ]
        };
        std::mem::forget(handler);
    }

    /// Installs the handler now, and again as the app finishes launching:
    /// AppKit points `GetURL` at its own handler then, and the launch link is
    /// sent after. Called from `main`, before `dioxus::launch`, it catches the
    /// link that started the app.
    pub(super) fn prepare() -> Result<(), String> {
        if PREPARED.set(()).is_err() {
            return Ok(());
        }
        let queue = NSOperationQueue::mainQueue();
        let install_block = RcBlock::new(install);
        // SAFETY: the block runs on the main queue and touches nothing else.
        unsafe { queue.addOperationWithBlock(&install_block) };
        let observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(&NSString::from_str(
                    "NSApplicationWillFinishLaunchingNotification",
                )),
                None,
                Some(&queue),
                &RcBlock::new(|_: std::ptr::NonNull<NSNotification>| install()),
            )
        };
        // The centre keeps it for the life of the process.
        std::mem::forget(observer);
        if objc2::MainThreadMarker::new().is_some() {
            install();
        }
        Ok(())
    }

    pub(super) fn take() -> Result<Option<String>, String> {
        Ok(LINKS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front())
    }
}

/// Windows and Linux: the OS starts the app with the URL as an argument. A
/// second start while the app runs hands its URL to the first over a local
/// socket (a named pipe on Windows), and exits.
#[cfg(all(feature = "deep-links", any(windows, target_os = "linux")))]
mod desktop {
    use std::collections::VecDeque;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::{Mutex, OnceLock, PoisonError};

    use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream, prelude::*};

    static LINKS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
    static PREPARED: OnceLock<()> = OnceLock::new();

    fn app_name() -> String {
        std::env::current_exe()
            .ok()
            .and_then(|exe| {
                exe.file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| "app".into())
    }

    fn socket_name() -> String {
        format!("g3-deep-links-{}.sock", app_name())
    }

    /// The URL among the process's arguments: the OS passes it as one.
    fn launch_link() -> Option<String> {
        std::env::args().skip(1).find(|arg| {
            arg.split_once("://").is_some_and(|(scheme, _)| {
                !scheme.is_empty()
                    && scheme
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
            })
        })
    }

    fn push(link: String) {
        LINKS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(link);
        crate::notify::wake("deep_links", "link");
    }

    pub(super) fn take() -> Result<Option<String>, String> {
        Ok(LINKS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front())
    }

    /// Become the app's one running instance, or hand the link to it and exit.
    pub(super) fn prepare() -> Result<(), String> {
        if PREPARED.set(()).is_err() {
            return Ok(());
        }
        let link = launch_link();
        let name = socket_name();
        let ns = name
            .as_str()
            .to_ns_name::<GenericNamespaced>()
            .map_err(|error| format!("Deep links: bad socket name: {error}"))?;
        match ListenerOptions::new().name(ns).create_sync() {
            Ok(listener) => {
                if let Some(link) = link {
                    push(link);
                }
                std::thread::Builder::new()
                    .name("g3-deep-links".into())
                    .spawn(move || {
                        for connection in listener.incoming().flatten() {
                            let mut line = String::new();
                            if BufReader::new(connection).read_line(&mut line).is_ok() {
                                let line = line.trim();
                                if !line.is_empty() {
                                    push(line.to_string());
                                }
                            }
                        }
                    })
                    .map_err(|error| format!("Deep links: could not listen: {error}"))?;
                Ok(())
            }
            // Taken by a running instance. Windows says so as "access denied"
            // for a pipe that already exists, Unix as "address in use".
            Err(listen_error) => {
                let ns = name
                    .as_str()
                    .to_ns_name::<GenericNamespaced>()
                    .map_err(|error| format!("Deep links: bad socket name: {error}"))?;
                match Stream::connect(ns) {
                    // Another instance runs: give it the link, and leave.
                    Ok(mut stream) => {
                        if let Some(link) = link {
                            let _ = writeln!(stream, "{link}");
                            let _ = stream.flush();
                        }
                        std::process::exit(0);
                    }
                    // A stale socket from an instance that is gone: carry on
                    // alone, with this launch's link.
                    Err(_) if listen_error.kind() == std::io::ErrorKind::AddrInUse => {
                        if let Some(link) = link {
                            push(link);
                        }
                        Ok(())
                    }
                    Err(_) => Err(format!("Deep links: could not listen: {listen_error}")),
                }
            }
        }
    }

    /// Tell the desktop to open `schemes` with this executable.
    #[cfg(windows)]
    pub(super) fn register(schemes: &[&str]) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let command = format!("\"{}\" \"%1\"", exe.display());
        for scheme in schemes {
            let base = format!(r"Software\Classes\{scheme}");
            set_value(&base, "", &format!("URL:{scheme}"))?;
            set_value(&base, "URL Protocol", "")?;
            set_value(&format!(r"{base}\shell\open\command"), "", &command)?;
        }
        Ok(())
    }

    #[cfg(windows)]
    fn set_value(key: &str, name: &str, value: &str) -> Result<(), String> {
        use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
        use windows::core::HSTRING;

        let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: the data is the NUL-terminated UTF-16 value, `wide.len() * 2`
        // bytes long; the key is created if it does not exist.
        let set = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key),
                &HSTRING::from(name),
                REG_SZ.0,
                Some(wide.as_ptr().cast()),
                (wide.len() * 2) as u32,
            )
        };
        if set.is_err() {
            return Err(format!("Could not register {key}: {set:?}"));
        }
        Ok(())
    }

    /// A `.desktop` entry naming this executable as the handler, made the
    /// default with `xdg-mime`.
    #[cfg(target_os = "linux")]
    pub(super) fn register(schemes: &[&str]) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let name = app_name();
        let dir = dirs::data_dir()
            .ok_or("This system has no data folder")?
            .join("applications");
        std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
        let file = format!("{name}-links.desktop");
        let mimes: String = schemes
            .iter()
            .map(|scheme| format!("x-scheme-handler/{scheme};"))
            .collect();
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec=\"{}\" %u\nNoDisplay=true\nMimeType={mimes}\n",
            exe.display()
        );
        std::fs::write(dir.join(&file), entry).map_err(|error| error.to_string())?;
        for scheme in schemes {
            let _ = std::process::Command::new("xdg-mime")
                .args(["default", &file, &format!("x-scheme-handler/{scheme}")])
                .status();
        }
        Ok(())
    }
}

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

    /// Render the statement list as the JSON body to serve at the well-known path.
    pub fn to_json(&self) -> Value {
        json!(
            [{ "relation" : ["delegate_permission/common.handle_all_urls"], "target" : {
            "namespace" : "android_app", "package_name" : self.package_name,
            "sha256_cert_fingerprints" : self.sha256_cert_fingerprints } }]
        )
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

/// Define the server route that serves the `apple-app-site-association`
/// file, so iOS universal links resolve for the given team, bundle, and
/// paths.
///
/// Expands to a `#[get]` handler; call it once in a server module.
#[macro_export]
macro_rules! ios_app_site_association_route {
    (
        team_id : $team_id:expr, bundle_id : $bundle_id:expr, paths : [$($path:expr),*
        $(,)?] $(,)?
    ) => {
        #[dioxus::prelude::get("/.well-known/apple-app-site-association")] async fn
        get_apple_app_site_association() -> dioxus::prelude::Result <
        dioxus_fullstack::Json < serde_json::Value >, dioxus::prelude::StatusCode > {
        Ok(dioxus_fullstack::Json($crate::deep_links::apple_app_site_association($team_id,
        $bundle_id, [$($path),*]))) }
    };
}

/// Define the server route that serves `assetlinks.json`, so Android App
/// Links resolve for the given package and signing fingerprints.
///
/// Expands to a `#[get]` handler; call it once in a server module.
#[macro_export]
macro_rules! android_asset_links_route {
    (
        package_name : $package_name:expr, sha256_cert_fingerprints :
        [$($fingerprint:expr),* $(,)?] $(,)?
    ) => {
        #[dioxus::prelude::get("/.well-known/assetlinks.json")] async fn
        get_android_asset_links() -> dioxus::prelude::Result < dioxus_fullstack::Json <
        serde_json::Value >, dioxus::prelude::StatusCode > {
        Ok(dioxus_fullstack::Json($crate::deep_links::android_asset_links($package_name,
        [$($fingerprint),*]))) }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn production_source() -> &'static str {
        include_str!("deep_links.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("source should split before tests")
    }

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
    fn exports_ios_and_android_route_macros() {
        let source = production_source();
        assert!(source.contains("macro_rules! ios_app_site_association_route"));
        assert!(source.contains("macro_rules! android_asset_links_route"));
        assert!(
            source
                .contains("#[dioxus::prelude::get(\"/.well-known/apple-app-site-association\")]",),
        );
        assert!(source.contains("#[dioxus::prelude::get(\"/.well-known/assetlinks.json\")]"),);
        assert!(source.contains("dioxus_fullstack::Json"));
    }
}

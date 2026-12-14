//! Dioxus wrappers around native platform capabilities: clipboard and share
//! sheets, Apple and Google sign-in, opening external URLs, system back
//! handling, background media playback, local and push notifications,
//! updating the installed app, and receiving the URL a deep link opened the
//! app with - plus helpers for the deep-link metadata files iOS and Android
//! expect a server to host.
//!
//! Every plugin sits behind a feature flag, so an app compiles in only what
//! it uses. Platform coverage is not uniform; see the support matrix in the
//! README. Where a plugin has no implementation for the current target it
//! compiles to an inert no-op rather than failing to build, which keeps the
//! same call sites working on web, desktop, and mobile.
#![allow(
    non_snake_case,
    reason = "Dioxus components and native FFI methods keep their framework names."
)]
#![warn(missing_docs)]

// The Swift product that holds exactly the enabled plugins, which is the one
// `dx` installs as the app's Swift framework. See `build.rs`.
#[cfg(target_os = "ios")]
mod swift_product {
    include!(concat!(env!("OUT_DIR"), "/swift_product.rs"));
}

#[cfg(all(
    target_os = "android",
    any(
        feature = "app-info",
        feature = "appearance",
        feature = "auth",
        feature = "back-button",
        feature = "camera-microphone",
        feature = "clipboard",
        feature = "deep-links",
        feature = "external-url",
        feature = "geolocation",
        feature = "in-app-purchases",
        feature = "media",
        feature = "notifications",
        feature = "safe-area",
        feature = "storage",
        feature = "updater"
    )
))]
// Each plugin uses only the call shapes its Kotlin methods need, so a build
// with some of the features (an app, or g3-route-transitions' `native-back`)
// leaves the rest of the bridge unused.
#[allow(
    dead_code,
    reason = "Shared definitions are used by selected platform, server or test builds."
)]
mod android_bridge;

#[cfg(feature = "app-info")]
mod app_info;

#[cfg(feature = "app-info")]
pub use app_info::{AppInfo, installed_app_info};

/// Both halves of deep linking: builders for the `apple-app-site-association`
/// and `assetlinks.json` files that make universal links and App Links resolve
/// to the app, and — behind the `deep-links` feature — the plugin that receives
/// the URL once one does.
#[cfg_attr(
    all(feature = "deep-links", target_os = "ios"),
    allow(
        missing_docs,
        reason = "These native FFI declarations mirror the platform bridge rather than the Rust API."
    )
)]
pub mod deep_links;

/// The permission states plugins here report, in one place so an app can treat
/// a refusal the same way whatever was refused.
pub mod permissions;

/// In the hosted page, sends a plugin call to the host and returns `Ok(())`
/// from the enclosing method; elsewhere it expands to nothing.
#[allow(unused_macros, reason = "Used by the plugin features that forward.")]
macro_rules! forward_to_host {
    ($plugin:literal, $method:literal, $args:tt) => {
        #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
        {
            crate::hosted::page::command($plugin, $method, serde_json::json!($args));
            return Ok(());
        }
    };
}
#[allow(unused_imports, reason = "Used by the plugin features that forward.")]
pub(crate) use forward_to_host;

#[cfg(any(
    all(feature = "hosted-page", target_arch = "wasm32"),
    all(feature = "hosted-host", not(target_arch = "wasm32"))
))]
pub mod hosted;

#[cfg(all(
    feature = "deep-links",
    any(
        target_arch = "wasm32",
        target_os = "android",
        target_os = "ios",
        desktop
    )
))]
#[allow(
    unused_imports,
    reason = "The shared facade exposes imports used only by selected platform features."
)]
pub use deep_links::DeepLinks;

#[allow(
    unused_imports,
    reason = "The shared facade exposes imports used only by selected platform features."
)]
pub use permissions::PermissionState;
cfg_if::cfg_if! {
    if #[cfg(feature = "clipboard")] { mod clipboard;

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use clipboard::Clipboard; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "appearance")] { mod appearance;

    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use appearance::SystemAppearance; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "auth")] { mod auth;

    #[cfg(any(target_os = "android", target_os = "ios", desktop, target_arch = "wasm32"))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use auth::Auth; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "back-button")] { mod back_button;

    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use back_button::NATIVE_BACK_EVENT;

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use back_button::BackButton; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "camera-microphone")] { mod camera_microphone;

    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use camera_microphone::CapturePermissions;

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use camera_microphone::CameraMicrophone; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "external-url")] { mod external_url;

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use external_url::ExternalUrl; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "geolocation")] { mod geolocation;

    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use geolocation::{Coordinates, LocationState, PermissionStatus, Position, PositionOptions};

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use geolocation::Geolocation; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "in-app-purchases")] { mod in_app_purchases;

    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use in_app_purchases::{AttributedEntitlement, Entitlement, ExternalContentLinkToken, Product, ProductKind, PurchaseState, SubscriptionOffer, SubscriptionPeriod};

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use in_app_purchases::InAppPurchases; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "media")] { mod media;

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use media::Media;
    }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "notifications")] { mod notifications;

    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use notifications::{Action, ActionType, Channel, DeliveredNotification, Importance, Notification, NotificationEvent, PendingNotification, Schedule, ScheduleInterval, Visibility, TAP_ACTION};

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use notifications::Notifications; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "push-notifications")] { mod push_notifications;

    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use push_notifications::{FirebaseOptions, PushEvent, PushService, PushToken};

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use push_notifications::PushNotifications; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "safe-area")] { mod safe_area;

    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use safe_area::SafeArea; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "storage")] { mod storage;

    #[cfg(any(windows, target_os = "macos"))]
    mod storage_desktop;

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use storage::KeyValueStore;

    pub use storage::clear_storage; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "updater")] { mod updater;

    // Every target. `Updater::new()` is the same process-wide updater as
    // `NativePlugins::updater`, for code that runs before the provider.
    pub use updater::{DownloadProgress, Update, Updater, UpdaterConfig, UpdaterState}; }
}
use dioxus::prelude::*;

#[cfg(all(
    any(
        feature = "appearance",
        feature = "auth",
        feature = "back-button",
        feature = "camera-microphone",
        feature = "clipboard",
        feature = "deep-links",
        feature = "external-url",
        feature = "geolocation",
        feature = "in-app-purchases",
        feature = "media",
        feature = "notifications",
        feature = "safe-area",
        feature = "storage",
        feature = "updater"
    ),
    any(
        target_arch = "wasm32",
        target_os = "android",
        target_os = "ios",
        desktop
    )
))]
#[allow(
    unused_imports,
    reason = "The shared facade exposes imports used only by selected platform features."
)]
use dioxus_signals::Signal;

#[cfg(any(
    target_arch = "wasm32",
    target_os = "android",
    target_os = "ios",
    desktop
))]
#[derive(Clone, Copy)]
/// Reactive handles for every enabled native plugin.
///
/// Construct this directly with [`NativePlugins::new`] or install it in the
/// Dioxus context with [`NativePluginsProvider`].
pub struct NativePlugins {
    /// The system's dark-mode setting where the web view misreports it. On
    /// every target: it answers `None` wherever the page can tell already.
    #[cfg(feature = "appearance")]
    pub appearance: Signal<SystemAppearance>,
    #[cfg(all(
        feature = "auth",
        any(
            target_os = "android",
            target_os = "ios",
            desktop,
            target_arch = "wasm32"
        )
    ))]
    /// Native Sign in with Apple and Google sign-in, on Android and iOS, and from
    /// a hosted page through its host. Inert on desktop and in a browser.
    pub auth: Signal<Auth>,
    /// Available on every target: the non-Android builds are inert, so callers
    /// need no cfg of their own.
    #[cfg(feature = "back-button")]
    pub back_button: Signal<BackButton>,
    /// Available on every target: the web and desktop builds are inert, so
    /// callers need no cfg of their own.
    #[cfg(feature = "camera-microphone")]
    pub camera_microphone: Signal<CameraMicrophone>,
    #[cfg(feature = "clipboard")]
    /// Clipboard copying and the platform share sheet.
    pub clipboard: Signal<Clipboard>,
    /// Available on every target: the web and desktop builds are inert, so
    /// callers need no cfg of their own.
    #[cfg(feature = "deep-links")]
    pub deep_links: Signal<DeepLinks>,
    #[cfg(all(
        feature = "external-url",
        any(
            target_arch = "wasm32",
            target_os = "android",
            target_os = "ios",
            desktop
        )
    ))]
    /// Opens a URL outside the app on supported targets.
    pub external_url: Signal<ExternalUrl>,
    /// Available on every target: the web and desktop builds are inert, so
    /// callers need no cfg of their own.
    #[cfg(feature = "geolocation")]
    pub geolocation: Signal<Geolocation>,
    /// Available on every target: the web and desktop builds are inert, so
    /// callers need no cfg of their own.
    #[cfg(feature = "in-app-purchases")]
    pub in_app_purchases: Signal<InAppPurchases>,
    #[cfg(feature = "media")]
    /// Background media playback, orientation, and picture-in-picture support.
    pub media: Signal<Media>,
    /// Local notifications. Available on every target: the web and desktop
    /// builds are inert, so callers need no cfg of their own.
    #[cfg(feature = "notifications")]
    pub notifications: Signal<Notifications>,
    /// Remote push through APNs and FCM. Available on every target: the web
    /// and desktop builds are inert, so callers need no cfg of their own.
    #[cfg(feature = "push-notifications")]
    pub push_notifications: Signal<PushNotifications>,
    /// Available on every target, but unlike the others the desktop build reports
    /// an error rather than doing nothing: a store that silently discards is
    /// worse than one that says it cannot help.
    #[cfg(feature = "storage")]
    pub storage: Signal<KeyValueStore>,
    /// Updating the installed app. Available on every target: the web build
    /// is inert, so callers need no cfg of their own. The same process-wide
    /// updater as `Updater::new()`.
    #[cfg(feature = "updater")]
    pub updater: Signal<Updater>,
    /// System-bar insets for an edge-to-edge page, and hiding the bars. On
    /// every target: inert where `env(safe-area-inset-*)` already works.
    #[cfg(feature = "safe-area")]
    pub safe_area: Signal<SafeArea>,
}

#[cfg(any(
    target_arch = "wasm32",
    target_os = "android",
    target_os = "ios",
    desktop
))]
impl NativePlugins {
    /// Creates reactive handles for every plugin enabled for this target.
    pub fn new() -> Self {
        Self {
            #[cfg(feature = "appearance")]
            appearance: Signal::new(SystemAppearance::new()),
            #[cfg(all(
                feature = "auth",
                any(
                    target_os = "android",
                    target_os = "ios",
                    desktop,
                    target_arch = "wasm32"
                )
            ))]
            auth: Signal::new(Auth::new()),
            #[cfg(feature = "back-button")]
            back_button: Signal::new(BackButton::new()),
            #[cfg(feature = "camera-microphone")]
            camera_microphone: Signal::new(CameraMicrophone::new()),
            #[cfg(feature = "clipboard")]
            clipboard: Signal::new(Clipboard::new()),
            #[cfg(feature = "deep-links")]
            deep_links: Signal::new(DeepLinks::new()),
            #[cfg(all(
                feature = "external-url",
                any(
                    target_arch = "wasm32",
                    target_os = "android",
                    target_os = "ios",
                    desktop
                )
            ))]
            external_url: Signal::new(ExternalUrl::new()),
            #[cfg(feature = "geolocation")]
            geolocation: Signal::new(Geolocation::new()),
            #[cfg(feature = "in-app-purchases")]
            in_app_purchases: Signal::new(InAppPurchases::new()),
            #[cfg(feature = "media")]
            media: Signal::new(Media::new()),
            #[cfg(feature = "notifications")]
            notifications: Signal::new(Notifications::new()),
            #[cfg(feature = "push-notifications")]
            push_notifications: Signal::new(PushNotifications::new()),
            #[cfg(feature = "storage")]
            storage: Signal::new(KeyValueStore::new()),
            #[cfg(feature = "updater")]
            updater: Signal::new(Updater::new()),
            #[cfg(feature = "safe-area")]
            safe_area: Signal::new(SafeArea::new()),
        }
    }
}

#[cfg(any(
    target_arch = "wasm32",
    target_os = "android",
    target_os = "ios",
    desktop
))]
impl Default for NativePlugins {
    fn default() -> Self {
        Self::new()
    }
}

#[component]
pub fn NativePluginsProvider(children: Element) -> Element {
    #[cfg(any(
        target_arch = "wasm32",
        target_os = "android",
        target_os = "ios",
        desktop
    ))]
    let _plugins = use_context_provider(NativePlugins::default);
    // After the first render, so the page exists to receive the insets.
    #[cfg(all(feature = "safe-area", target_os = "android"))]
    use_effect(move || {
        use dioxus_signals::WritableExt;
        let mut safe_area = _plugins.safe_area;
        let _ = safe_area.write().start();
    });

    rsx! {
        {children}
    }
}

#[cfg(test)]
mod tests {
    fn production_source(source: &str) -> &str {
        source
            .split("#[cfg(test)]")
            .next()
            .expect("source should split before tests")
    }

    #[test]
    fn appearance_asks_the_system_not_the_activity_theme() {
        let source = production_source(include_str!("appearance.rs"));
        let kotlin = include_str!(
            "android/appearance/src/main/kotlin/dev/dioxus/g3_native_plugins/appearance/AppearancePlugin.kt",
        );
        let gradle = include_str!("android/appearance/build.gradle.kts");
        assert!(source.contains("#[manganis::ffi(\"src/android/appearance\")]"));
        assert!(source.contains("call_string(\"isDarkFromRust\")"));
        // The Activity's own configuration follows its (light) theme.
        assert!(kotlin.contains("Resources.getSystem().configuration.uiMode"));
        assert!(kotlin.contains("fun isDarkFromRust(): String"));
        assert!(gradle.contains("namespace = \"dev.dioxus.g3_native_plugins.appearance\""));
    }

    /// Every call a hosted page forwards has a handler on the host, under the
    /// same plugin and method names, with the same argument names; and the
    /// page and the host agree on the event stream's address and shape.
    #[test]
    fn hosted_page_calls_match_the_host_routes() {
        let host = production_source(include_str!("hosted/host.rs"));
        let page = include_str!("hosted/page.rs");
        let plugins = [
            include_str!("appearance.rs"),
            include_str!("back_button.rs"),
            include_str!("clipboard.rs"),
            include_str!("external_url.rs"),
            include_str!("media.rs"),
            include_str!("safe_area.rs"),
        ];
        let mut forwarded = 0;
        for source in plugins.map(production_source) {
            for call in source.split("forward_to_host!(").skip(1) {
                let mut names = call.split('"').skip(1).step_by(2);
                let plugin = names.next().expect("a plugin name");
                let method = names.next().expect("a method name");
                assert!(
                    host.contains(&format!("\"{plugin}\" =>")),
                    "no host plugin {plugin}"
                );
                assert!(
                    host.contains(&format!("\"{method}\" =>")),
                    "no host method {plugin}/{method}"
                );
                let args = call
                    .split_once('{')
                    .map(|(_, rest)| rest)
                    .unwrap_or_default();
                let args = args
                    .split_once('}')
                    .map(|(args, _)| args)
                    .unwrap_or_default();
                for key in args.split('"').skip(1).step_by(2) {
                    assert!(
                        host.contains(&format!("args, \"{key}\"")),
                        "host reads no {key} for {plugin}/{method}"
                    );
                }
                forwarded += 1;
            }
        }
        assert!(forwarded >= 12, "only {forwarded} forwarded calls found");
        for shared in ["/__g3/native/", "/__g3/events", "\"values\"", "\"links\""] {
            assert!(host.contains(shared), "host lacks {shared}");
            assert!(page.contains(shared), "page lacks {shared}");
        }
        assert!(host.contains("\"appearance.dark\""));
        assert!(include_str!("appearance.rs").contains("value(\"appearance.dark\")"));
    }

    #[test]
    fn back_button_interception_is_opt_in() {
        let source = production_source(include_str!("back_button.rs"));
        assert!(source.contains("intercepting: false"));
        assert!(source.contains("pub fn set_intercepting"));
        let kotlin = include_str!(
            "android/back_button/src/main/kotlin/dev/dioxus/g3_native_plugins/back_button/BackButtonPlugin.kt",
        );
        assert!(kotlin.contains("g3nativeback"));
        assert!(kotlin.contains("cancelable: true"));
        assert!(kotlin.contains("evaluateJavascript(BACK_EVENT_SCRIPT"));
        assert!(kotlin.contains("OnBackPressedCallback(false)"));
        assert!(kotlin.contains("fun fallThroughFromRust()"));
        assert!(kotlin.contains("current?.isEnabled = false"));
        assert!(source.contains("pub fn fall_through"));
        assert!(source.contains("pub const NATIVE_BACK_EVENT"));
    }

    #[test]
    fn ios_back_button_raises_the_same_event_from_an_edge_swipe() {
        let source = production_source(include_str!("back_button.rs"));
        let swift = include_str!("ios/Sources/BackButtonPlugin.swift");
        assert!(source.contains("#[manganis::ffi(\"src/ios\")]"));
        assert!(source.contains(
            "pub fn setInterceptingFromRust(this: &BackButtonPlugin, intercepting: bool);",
        ),);
        assert!(source.contains("pub fn fallThroughFromRust(this: &BackButtonPlugin);"));
        assert!(swift.contains("UIScreenEdgePanGestureRecognizer"));
        assert!(swift.contains("created.edges = .left"));
        // The same event contract as Android, so one web listener serves both.
        assert!(swift.contains("g3nativeback"));
        assert!(swift.contains("cancelable: true"));
        assert!(swift.contains("webView.allowsBackForwardNavigationGestures = false"));
        assert!(swift.contains("panGestureRecognizer.require(toFail: created)"));
        assert!(swift.contains("created.isEnabled = false"));
    }

    #[test]
    fn deep_links_are_collected_from_both_launch_paths() {
        let source = production_source(include_str!("deep_links.rs"));
        let kotlin = include_str!(
            "android/deep_links/src/main/kotlin/dev/dioxus/g3_native_plugins/deep_links/DeepLinksPlugin.kt",
        );
        let swift = include_str!("ios/Sources/DeepLinksPlugin.swift");
        assert!(
            source.contains("pub fn takeLinkFromRust(this: &DeepLinksPlugin) -> Option<String>;"),
        );
        assert!(source.contains("pub fn take_link(&mut self) -> Result<Option<String>, String>"),);
        // Public so an app can prepare ahead of the provider, which is what
        // makes an iOS cold-start link catchable at all.
        assert!(source.contains("pub fn new() -> Self"));
        // Android: cold start from the launch Intent, read once; warm links
        // through the listener, since onNewIntent cannot be overridden here.
        assert!(kotlin.contains("Intent.ACTION_VIEW"));
        // Shared text too, for apps that declare a SEND filter.
        assert!(kotlin.contains("Intent.ACTION_SEND -> intent.getStringExtra(Intent.EXTRA_TEXT)"));
        assert!(kotlin.contains("enqueue(activity.intent)"));
        // Read once per Intent, not once per process: a later Activity's link
        // still counts, and Recents' replay of an old Intent does not.
        assert!(!kotlin.contains("launchIntentConsumed"));
        assert!(kotlin.contains("intent.putExtra(EXTRA_CONSUMED, true)"));
        assert!(kotlin.contains("FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY"));
        assert!(kotlin.contains("addOnNewIntentListener"));
        // Static, so a link is not stranded on a discarded plugin instance.
        assert!(kotlin.contains("companion object"));
        // iOS: cold start from the launch options, warm links from the
        // host's delegate methods, wrapped at runtime. tao's app delegate
        // already has them, so adding them alone did nothing; the original
        // is kept and called after the link is queued.
        assert!(swift.contains("didFinishLaunchingNotification"));
        assert!(swift.contains("LaunchOptionsKey.userActivityDictionary"));
        assert!(swift.contains("class_replaceMethod"));
        assert!(swift.contains("originalFn?("));
        // Under the UIScene life cycle dx sets up, links go to the scene.
        assert!(swift.contains("scene:openURLContexts:"));
        assert!(swift.contains("scene:willConnectToSession:options:"));
        assert!(swift.contains("application(_:continue:restorationHandler:)"));
        assert!(swift.contains("application(_:open:options:)"));
        // A cold-start link is reported through both paths; only one survives.
        assert!(swift.contains("duplicateWindow"));
    }

    #[test]
    fn android_plugins_resolve_classes_through_the_app_loader() {
        // Learned the hard way on a device: JNI's FindClass resolves against
        // the calling thread's loader, and a thread attached from native code
        // gets the system loader, which has never heard of the app's classes.
        // The macro's generated bindings use FindClass, so every Android call
        // here goes through the bridge instead, which asks the Activity.
        let bridge = include_str!("android_bridge.rs");
        assert!(bridge.contains("getClassLoader"));
        assert!(bridge.contains("loadClass"));
        // On the Dioxus fork `ndk_context` holds the Application, and Android
        // can recreate the Activity: plugins are built with the current
        // Activity and rebuilt when it changes.
        assert!(bridge.contains("manganis::android::with_activity"));
        assert!(bridge.contains("is_same_object"));
        assert!(!bridge.contains(".context()"));
        for source in [
            include_str!("auth.rs"),
            include_str!("back_button.rs"),
            include_str!("camera_microphone.rs"),
            include_str!("clipboard.rs"),
            include_str!("deep_links.rs"),
            include_str!("external_url.rs"),
            include_str!("geolocation.rs"),
            include_str!("in_app_purchases.rs"),
            include_str!("media.rs"),
            include_str!("notifications.rs"),
            include_str!("push_notifications.rs"),
            include_str!("storage.rs"),
            include_str!("updater/android.rs"),
        ] {
            let production = production_source(source);
            assert!(!production.contains("android_context()"));
            let android = production
                .split("unsafe extern \"Kotlin\" {")
                .nth(1)
                .expect("each plugin declares a Kotlin block")
                .split('}')
                .next()
                .expect("the Kotlin block should be closed");
            // Only the type, so `dx` still builds the module. A function
            // declared here would generate a FindClass binding and crash the
            // moment a Dioxus effect called it.
            assert!(
                !android.contains("pub fn "),
                "a Kotlin block still declares functions: {android}",
            );
            assert!(production.contains("crate::android_bridge::AndroidPlugin"));
        }
    }

    #[test]
    fn storage_encrypts_values_and_refuses_to_pretend_on_desktop() {
        let source = production_source(include_str!("storage.rs"));
        let kotlin = include_str!(
            "android/storage/src/main/kotlin/dev/dioxus/g3_native_plugins/storage/StoragePlugin.kt",
        );
        let swift = include_str!("ios/Sources/StoragePlugin.swift");
        let gradle = include_str!("android/storage/build.gradle.kts");
        assert!(source.contains("pub fn get(&mut self, key: &str)"));
        assert!(source.contains("pub fn set(&mut self, key: &str, value: &str)"));
        assert!(source.contains("pub fn set_durable(&mut self, key: &str, value: &str)"));
        assert!(source.contains("call_string_str_str(\"setDurableFromRust\", key, value)"));
        assert!(source.contains("Committed encrypted storage requires iOS or Android"));
        assert!(kotlin.contains("fun setDurableFromRust(key: String, value: String)"));
        let durable = kotlin
            .split("fun setDurableFromRust")
            .nth(1)
            .unwrap()
            .split("fun removeFromRust")
            .next()
            .unwrap();
        assert!(durable.contains("seal(value)).commit()"));
        assert!(!durable.contains(".apply()"));
        assert!(durable.contains("else errorJson("));
        assert!(source.contains("pub fn remove_durable(&mut self, key: &str)"));
        assert!(source.contains("call_string_str(\"removeDurableFromRust\", key)"));
        let removal = kotlin
            .split("fun removeDurableFromRust")
            .nth(1)
            .unwrap()
            .split("fun clearFromRust")
            .next()
            .unwrap();
        assert!(removal.contains("remove(key).commit()"));
        assert!(!removal.contains(".apply()"));
        assert!(removal.contains("else errorJson("));
        assert!(removal.contains("catch (_: Exception)"));
        assert!(source.contains("pub fn keys(&mut self)"));
        // Public so an app can read configuration before `dioxus::launch`.
        assert!(source.contains("pub fn new() -> Self"));
        // A store that silently discards is worse than one that says it cannot
        // help, so this plugin alone does not compile to an inert no-op.
        assert!(source.contains("Secure storage is not implemented on Linux"));
        // Windows and macOS: AES-GCM under a key the system keeps.
        let desktop = include_str!("storage_desktop.rs");
        assert!(desktop.contains("Aes256Gcm"));
        assert!(desktop.contains("keyring::Entry"));
        // Android: Keystore-held AES-GCM, and no Tink dependency behind an
        // unmaintained library to get it.
        assert!(kotlin.contains("AndroidKeyStore"));
        assert!(kotlin.contains("AES/GCM/NoPadding"));
        // No dependency at all, so nothing to argue about. The comment in that
        // file names security-crypto to explain why, hence matching on the
        // declaration form rather than the word.
        assert!(!gradle.contains("implementation("));
        // The cipher picks the nonce: a reused GCM nonce leaks the plaintext.
        assert!(kotlin.contains("val nonce = cipher.iv"));
        // kotlin.error() throws, so a helper of that name would be a live trap.
        assert!(!kotlin.contains(" error("));
        assert!(kotlin.contains("errorJson("));
        // iOS: keychain, readable in the background after one unlock.
        assert!(swift.contains("kSecClassGenericPassword"));
        assert!(swift.contains("kSecAttrAccessibleAfterFirstUnlock"));
        // The keychain has no upsert; update first, then add.
        assert!(swift.contains("SecItemUpdate"));
        assert!(swift.contains("SecItemAdd"));
        assert!(swift.contains("errSecItemNotFound"));
    }

    #[test]
    fn camera_microphone_leaves_the_webview_permission_bridge_to_wry() {
        let source = production_source(include_str!("camera_microphone.rs"));
        let kotlin = include_str!(
            "android/camera_microphone/src/main/kotlin/dev/dioxus/g3_native_plugins/camera_microphone/CameraMicrophonePlugin.kt",
        );
        let swift = include_str!("ios/Sources/CameraMicrophonePlugin.swift");
        assert!(source.contains("pub fn check_permissions"));
        assert!(source.contains("pub fn open_settings"));
        assert!(source.contains("pub struct CapturePermissions"));
        // wry already answers the WebView's own permission callbacks. Taking
        // either delegate over would break its file chooser and JS dialogs, so
        // neither native side may install one. The prose above each plugin says
        // as much, so these look for the code, not the words.
        assert!(!kotlin.contains("setWebChromeClient"));
        assert!(!kotlin.contains("override fun onPermissionRequest"));
        assert!(!swift.contains("uiDelegate ="));
        assert!(!swift.contains("func webView("));
        // What is left is the part the page cannot reach.
        assert!(kotlin.contains("ACTION_APPLICATION_DETAILS_SETTINGS"));
        assert!(kotlin.contains("shouldShowRequestPermissionRationale"));
        assert!(swift.contains("openSettingsURLString"));
        assert!(swift.contains("AVCaptureDevice.authorizationStatus"));
        assert!(swift.contains("AVCaptureDevice.requestAccess"));
        // A .playback session has no input, so a shared session needs moving.
        assert!(swift.contains("playAndRecord"));
        assert!(swift.contains("defaultToSpeaker"));
    }

    #[test]
    fn permission_state_is_shared_rather_than_duplicated_per_plugin() {
        // Both plugins glob-export at the crate root, so a second definition
        // would collide there rather than merely repeating itself.
        let permissions = include_str!("permissions.rs");
        let geolocation = production_source(include_str!("geolocation.rs"));
        let capture = production_source(include_str!("camera_microphone.rs"));
        assert!(permissions.contains("pub enum PermissionState"));
        assert!(!geolocation.contains("pub enum PermissionState"));
        assert!(!capture.contains("pub enum PermissionState"));
        assert!(geolocation.contains("use crate::permissions::PermissionState;"));
        assert!(capture.contains("use crate::permissions::PermissionState;"));
    }

    #[test]
    fn geolocation_starts_and_polls_rather_than_blocking() {
        let source = production_source(include_str!("geolocation.rs"));
        let kotlin = include_str!(
            "android/geolocation/src/main/kotlin/dev/dioxus/g3_native_plugins/geolocation/GeolocationPlugin.kt",
        );
        let swift = include_str!("ios/Sources/GeolocationPlugin.swift");
        let gradle = include_str!("android/geolocation/build.gradle.kts");
        assert!(source.contains("pub fn start_position_request"));
        assert!(
            source.contains("pub fn poll_position(&mut self) -> Result<Option<Position>, String>"),
        );
        assert!(source.contains("pub fn check_permissions"));
        assert!(source.contains("pub struct Position"));
        assert!(source.contains("pub struct Coordinates"));
        // The reference example blocks the caller on both platforms; this one
        // must not, because the call arrives on a Dioxus effect thread.
        assert!(!kotlin.contains("CountDownLatch"));
        assert!(!swift.contains("DispatchSemaphore"));
        assert!(!swift.contains("RunLoop.current.run"));
        // A library does not get to force Play Services on its consumers, so
        // no dependency may name the coordinate the fused provider ships under.
        assert!(!gradle.contains("com.google.android.gms"));
        assert!(!kotlin.contains("com.google.android.gms"));
        assert!(kotlin.contains("LocationManager"));
        assert!(kotlin.contains("requestLocationUpdates"));
        assert!(kotlin.contains("prompt-with-rationale"));
        assert!(swift.contains("CLLocationManagerDelegate"));
        assert!(swift.contains("manager.requestLocation()"));
        assert!(swift.contains("locationManagerDidChangeAuthorization"));
        // Negative CoreLocation accuracies mean invalid, not precise.
        assert!(swift.contains("location.verticalAccuracy >= 0"));
    }

    #[test]
    fn in_app_purchases_start_and_poll_on_both_stores() {
        let source = production_source(include_str!("in_app_purchases.rs"));
        let kotlin = include_str!(
            "android/in_app_purchases/src/main/kotlin/dev/dioxus/g3_native_plugins/in_app_purchases/InAppPurchasesPlugin.kt",
        );
        let catalogue = include_str!(
            "android/in_app_purchases/src/main/kotlin/dev/dioxus/g3_native_plugins/in_app_purchases/Catalogue.kt",
        );
        let swift = include_str!("ios/Sources/InAppPurchasesPlugin.swift");
        let store = include_str!("ios/Sources/StoreCatalogue.swift");
        let gradle = include_str!("android/in_app_purchases/build.gradle.kts");
        assert!(!kotlin.contains("queryPurchasesAsync(params) { _,"));
        assert!(!kotlin.contains("queryProductDetailsAsync(params) { _,"));
        assert!(kotlin.contains("publish(Catalogue.error(errorMessage), isProducts = true)"));
        assert!(kotlin.contains("else publishEntitlementsError(errorMessage)"));
        assert!(kotlin.contains("known.putAll(details)"));
        assert!(source.contains("pub fn start_purchase"));
        assert!(source.contains("pub fn poll_entitlements"));
        assert!(source.contains("pub fn start_external_content_link_token"));
        assert!(source.contains("pub fn launch_external_content_link"));
        assert!(
            production_source(include_str!("lib.rs"))
                .contains("pub use in_app_purchases::{AttributedEntitlement, Entitlement, ExternalContentLinkToken")
        );
        assert!(source.contains("pub fn finish(&mut self, transaction_id: &str, consume: bool)"),);
        assert!(source.contains("Subscription"));
        assert!(source.contains("pub struct SubscriptionOffer"));
        assert!(source.contains("pub will_auto_renew: bool"));
        // Play billing has no substitute, so it is a real dependency rather
        // than compileOnly like the androidx ones elsewhere.
        assert!(gradle.contains("com.android.billingclient:billing:8.2.1"));
        assert!(gradle.contains("implementation("));
        assert!(kotlin.contains("BillingProgram.EXTERNAL_CONTENT_LINK"));
        assert!(kotlin.contains("createBillingProgramReportingDetailsAsync"));
        assert!(kotlin.contains("launchExternalLink"));
        // A purchase left unacknowledged for three days is refunded by Play.
        assert!(kotlin.contains("acknowledgePurchase"));
        assert!(kotlin.contains("consumeAsync"));
        assert!(kotlin.contains("needsFinishing"));
        // Subscriptions cannot be bought without naming an offer token.
        assert!(kotlin.contains("setOfferToken"));
        assert!(kotlin.contains("queryPurchasesAsync"));
        assert!(catalogue.contains("subscriptionOfferDetails"));
        // StoreKit 2 is async Swift, which cannot cross the FFI boundary.
        assert!(swift.contains("Transaction.updates"));
        assert!(swift.contains("Transaction.currentEntitlements"));
        assert!(swift.contains("Transaction.unfinished"));
        assert!(swift.contains("AppStore.sync()"));
        assert!(swift.contains("jwsRepresentation"));
        assert!(swift.contains("renewal.willAutoRenew"));
        assert!(store.contains("nonRenewable"));
    }

    #[test]
    fn purchase_account_attribution_contract_matches_each_platform() {
        let rust = production_source(include_str!("in_app_purchases.rs"));
        let kotlin = include_str!(
            "android/in_app_purchases/src/main/kotlin/dev/dioxus/g3_native_plugins/in_app_purchases/InAppPurchasesPlugin.kt"
        );
        let swift = include_str!("ios/Sources/InAppPurchasesPlugin.swift");
        let catalogue = include_str!("ios/Sources/StoreCatalogue.swift");
        assert!(rust.contains("pub fn start_purchase_for_account"));
        assert!(rust.contains("pub fn poll_attributed_entitlements"));
        assert!(rust.contains("call_unit_str(\"startPurchaseForAccountFromRust\", &payload)"));
        assert!(kotlin.contains("fun startPurchaseForAccountFromRust(payloadJson: String)"));
        assert!(kotlin.contains("setObfuscatedAccountId(accountToken)"));
        assert!(kotlin.contains("accountIdentifiers?.obfuscatedAccountId"));
        assert!(swift.contains("payload[\"appAccountToken\"]"));
        assert!(swift.contains(".appAccountToken(accountToken)"));
        assert!(catalogue.contains("transaction.appAccountToken"));
        for source in [rust, kotlin, catalogue] {
            assert!(source.contains("appAccountToken"));
        }
    }

    #[test]
    fn ios_media_plugin_owns_background_audio_and_lock_screen_controls() {
        let source = production_source(include_str!("media.rs"));
        let swift = include_str!("ios/Sources/MediaPlugin.swift");
        assert!(source.contains("#[manganis::ffi(\"src/ios\")]"));
        assert!(source.contains(
            "pub fn setPlaybackActiveFromRust(this: &MediaPlugin, playbackJson: String);",
        ),);
        assert!(swift.contains("AVAudioSession.sharedInstance().setCategory(.playback"));
        assert!(swift.contains("MPNowPlayingInfoCenter"));
        assert!(swift.contains("MPRemoteCommandCenter.shared()"));
        assert!(swift.contains("beginReceivingRemoteControlEvents"));
        assert!(swift.contains("notifyOthersOnDeactivation"));
        assert!(swift.contains("webkitSetPresentationMode"));
        assert!(swift.contains("requestGeometryUpdate"));
        // Same duplicate-event guard as Android, for the same audible reason.
        assert!(swift.contains("if !wasActive || titleChanged"));
        assert!(swift.contains("__g3PlaybackIntent"));
        // The player is whatever the page marks, never one app's element.
        assert!(swift.contains("[data-g3-media] video, video[data-g3-media]"));
        assert!(!swift.to_lowercase().contains("tawny"));
    }

    #[test]
    fn native_plugins_provider_owns_plugin_construction() {
        let source = production_source(include_str!("lib.rs"));
        let provider_start = source
            .find("pub fn NativePluginsProvider(children: Element) -> Element")
            .expect("provider component should be exported");
        let provider_prefix = &source[..provider_start];
        assert!(source.contains("pub struct NativePlugins"));
        assert!(source.contains("pub fn NativePluginsProvider(children: Element) -> Element"),);
        assert!(
            !provider_prefix
                .trim_end()
                .ends_with("target_os = \"macos\"\n))]\n#[component]"),
        );
        assert!(source.contains("use_context_provider(NativePlugins::default)"));
        assert!(source.contains("{children}"));
        assert!(source.contains("pub auth: Signal<Auth>"));
        assert!(source.contains("pub camera_microphone: Signal<CameraMicrophone>"));
        assert!(source.contains("pub clipboard: Signal<Clipboard>"));
        assert!(source.contains("pub deep_links: Signal<DeepLinks>"));
        assert!(source.contains("pub external_url: Signal<ExternalUrl>"));
        assert!(source.contains("pub geolocation: Signal<Geolocation>"));
        assert!(source.contains("pub in_app_purchases: Signal<InAppPurchases>"));
        assert!(source.contains("pub media: Signal<Media>"));
        assert!(source.contains("pub storage: Signal<KeyValueStore>"));
        assert!(source.contains("auth: Signal::new(Auth::new())"));
        assert!(source.contains("camera_microphone: Signal::new(CameraMicrophone::new())"));
        assert!(source.contains("clipboard: Signal::new(Clipboard::new())"));
        assert!(source.contains("deep_links: Signal::new(DeepLinks::new())"));
        assert!(source.contains("external_url: Signal::new(ExternalUrl::new())"));
        assert!(source.contains("geolocation: Signal::new(Geolocation::new())"));
        assert!(source.contains("in_app_purchases: Signal::new(InAppPurchases::new())"));
        assert!(source.contains("media: Signal::new(Media::new())"));
        assert!(source.contains("storage: Signal::new(KeyValueStore::new())"));
        assert!(source.contains("pub notifications: Signal<Notifications>"));
        assert!(source.contains("pub push_notifications: Signal<PushNotifications>"));
        assert!(source.contains("pub updater: Signal<Updater>"));
        assert!(source.contains("notifications: Signal::new(Notifications::new())"));
        assert!(source.contains("push_notifications: Signal::new(PushNotifications::new())"));
        assert!(source.contains("updater: Signal::new(Updater::new())"));
        assert!(source.contains("impl Default for NativePlugins"));
        assert!(source.contains("Self::new()"));
    }

    #[test]
    fn ios_clipboard_plugin_supports_copy_and_scene_safe_share() {
        let swift = include_str!("ios/Sources/ClipboardPlugin.swift");
        let rust = include_str!("clipboard.rs");
        assert!(rust.contains("pub fn copy_to_clipboard(&mut self, text: String)"));
        assert!(rust.contains(
            "pub fn copyToClipboardFromRust(this: &ClipboardPlugin, text: String) -> String;",
        ),);
        assert!(swift.contains("public func copyToClipboardFromRust(_ text: String) -> String",),);
        assert!(swift.contains("UIPasteboard.general.string = text"));
        assert!(swift.contains("NSLog(\"[ClipboardPlugin]"));
        assert!(swift.contains("connectedScenes"));
        assert!(swift.contains("popover.sourceView = vc.view"));
        assert!(!swift.contains("keyWindow"));
    }

    #[test]
    fn desktop_clipboard_copies_for_real_and_shares_on_windows() {
        let rust = production_source(include_str!("clipboard.rs"));
        let build = include_str!("../build.rs");
        // Every desktop, not only macOS: Windows had no NativePlugins at all.
        assert!(build.contains("cargo::rustc-cfg=desktop"));
        assert!(production_source(include_str!("lib.rs")).contains(
            "target_os = \"android\",\n    target_os = \"ios\",\n    desktop\n))]\n#[derive(Clone, Copy)]",
        ));
        // A copy that reports success must have copied.
        assert!(rust.contains("arboard::Clipboard::new()"));
        assert!(rust.contains(".set_text(text)"));
        // Opened lazily, so a server never opens a clipboard.
        assert!(rust.contains("system: None"));
        // Windows' sheet needs a title, and one handler at a time.
        assert!(rust.contains("IDataTransferManagerInterop"));
        assert!(rust.contains("ShowShareUIForWindow"));
        assert!(rust.contains("SetTitle(&title)"));
        assert!(rust.contains("RemoveDataRequested(token)"));
        // Where share copies instead, an app can tell.
        assert_eq!(
            rust.matches("pub fn has_share_sheet(&self) -> bool")
                .count(),
            3
        );
    }

    #[test]
    fn ios_plugins_share_one_swift_package_for_current_dx() {
        let manifest = include_str!("ios/Package.swift");
        let auth = include_str!("auth.rs");
        let swift_auth = include_str!("ios/Sources/AuthPlugin.swift");
        let clipboard = include_str!("clipboard.rs");
        let external_url = include_str!("external_url.rs");
        assert!(manifest.contains("name: \"DioxusNativePlugins\""));
        // A product for each plugin's block, named after its Swift type.
        assert!(manifest.contains("Product.library(name: \"\\(plugin.token)Plugin\""));
        for framework in [
            "AuthenticationServices",
            "AVFoundation",
            "CoreLocation",
            "MediaPlayer",
            "Security",
            "StoreKit",
            "UserNotifications",
            "WebKit",
        ] {
            assert!(
                manifest.contains(&format!("\"{framework}\"")),
                "{framework}"
            );
        }
        assert!(auth.contains("#[manganis::ffi(\"src/ios\")]"));
        assert!(
            auth.contains("pub fn startAppleAuthFromRust(this: &AuthPlugin, requestJson: String) -> Option<String>;",),
        );
        assert!(auth.contains("pub fn getAuthState(this: &AuthPlugin) -> Option<String>;"),);
        assert!(!auth.contains("signOutFromRust"));
        assert!(swift_auth.contains("ASAuthorizationAppleIDProvider"));
        assert!(swift_auth.contains("request.nonce = Self.sha256(authRequest.nonce)"));
        assert!(swift_auth.contains("credential.authorizationCode"));
        assert!(swift_auth.contains("\"authorization_code\""));
        assert!(swift_auth.contains("public func getAuthState() -> String?"));
        assert!(swift_auth.contains("identity_token"));
        assert!(!swift_auth.contains("Email found:"));
        assert!(!swift_auth.contains("Display name:"));
        assert!(clipboard.contains("#[manganis::ffi(\"src/ios\")]"));
        assert!(external_url.contains("#[manganis::ffi(\"src/ios\")]"));
    }

    /// The Swift product is named in `build.rs` and parsed back in
    /// `Package.swift`; both must list the same plugins in the same order, with
    /// the same sources, or an app's framework misses a plugin (or the
    /// manifest stops the build).
    #[test]
    fn swift_product_tokens_match_between_build_script_and_manifest() {
        let build = include_str!("../build.rs");
        let manifest = include_str!("ios/Package.swift");

        let build_tokens: Vec<&str> = build
            .lines()
            .filter_map(|line| line.trim().strip_prefix("(\""))
            .map(|line| line.split('"').nth(2).expect("a (feature, token) pair"))
            .collect();
        let manifest_tokens: Vec<&str> = manifest
            .lines()
            .filter_map(|line| line.trim().strip_prefix("Plugin(token: \""))
            .map(|line| line.split('"').next().expect("a quoted token"))
            .collect();
        assert_eq!(build_tokens.len(), 14);
        assert_eq!(build_tokens, manifest_tokens);

        // Every Swift file belongs to exactly one plugin.
        for swift in [
            "AppInfoPlugin.swift",
            "AuthPlugin.swift",
            "BackButtonPlugin.swift",
            "CameraMicrophonePlugin.swift",
            "ClipboardPlugin.swift",
            "DeepLinksPlugin.swift",
            "ExternalUrlPlugin.swift",
            "GeolocationPlugin.swift",
            "InAppPurchasesPlugin.swift",
            "MediaPlugin.swift",
            "NotificationCenterRelay.swift",
            "NotificationsPlugin.swift",
            "PushNotificationsPlugin.swift",
            "StoragePlugin.swift",
            "StoreCatalogue.swift",
            "UpdaterPlugin.swift",
        ] {
            assert_eq!(
                manifest.matches(&format!("\"{swift}\"")).count(),
                1,
                "{swift}"
            );
        }
        let on_disk = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ios/Sources"))
            .expect("the Swift sources exist")
            .filter(|entry| {
                entry
                    .as_ref()
                    .is_ok_and(|entry| entry.path().extension().is_some_and(|ext| ext == "swift"))
            })
            .count();
        assert_eq!(
            on_disk, 16,
            "a new Swift file needs a plugin in Package.swift"
        );

        // dx installs the first dynamic library it builds. Only the product
        // build.rs names may be one: each plugin's own block asks for a
        // product named after its type, which must stay static and empty.
        assert!(build.contains("pub type {product};\n}}"));
        assert!(manifest.contains(".library(name: product, type: .dynamic"));
        assert!(manifest.contains("let staticLibrary: Product.Library.LibraryType = .static"));
        assert!(manifest.contains("type: staticLibrary, targets: [\"PluginBinding\"]"));
        // dx's rewrite is textual; the only `type: .static` left is a comment.
        assert_eq!(manifest.matches("type: .static").count(), 1);
        assert!(
            manifest
                .contains("// Spelled through a constant: `dx` rewrites the text `type: .static`")
        );
        let binding = include_str!("ios/PluginBinding/PluginBinding.swift");
        assert!(
            binding
                .lines()
                .all(|line| line.is_empty() || line.starts_with("//"))
        );
    }

    #[test]
    fn android_auth_plugin_exposes_google_sign_in() {
        let auth = include_str!("auth.rs");
        let kotlin_auth = include_str!(
            "android/auth/src/main/kotlin/dev/dioxus/g3_native_plugins/auth/AuthPlugin.kt",
        );
        assert!(auth.contains("#[manganis::ffi(\"src/android/auth\")]"));
        assert!(auth.contains("unsafe extern \"Kotlin\""));
        let android = auth
            .split("unsafe extern \"Kotlin\" {")
            .nth(1)
            .expect("auth declares its Kotlin module")
            .split('}')
            .next()
            .expect("the Kotlin block should be closed");
        assert!(!android.contains("pub fn "));
        assert!(auth.contains("type AuthHandle = crate::android_bridge::AndroidPlugin"));
        // The client id is the caller's, not the crate's. It names one Google
        // Cloud project and is checked against an Android client registered
        // there for the app's package and certificate, so a library carrying
        // its own could only ever authenticate the app it shipped with.
        assert!(auth.contains(
            "pub fn start_google_auth(&mut self, server_client_id: &str) -> Result<(), String>",
        ),);
        assert!(
            auth.contains("pub fn poll_auth_result(&mut self) -> Result<Option<String>, String>",)
        );
        assert!(auth.contains("pub fn is_auth_awaiting(&mut self) -> bool"));
        assert!(kotlin_auth.contains("fun startGoogleAuthFromRust(serverClientId: String)"));
        assert!(kotlin_auth.contains("fun getPendingResult(): String?"));
        assert!(kotlin_auth.contains("fun getAuthState(): String"));
        assert!(kotlin_auth.contains("setServerClientId(serverClientId)"));
        assert!(!kotlin_auth.contains("apps.googleusercontent.com"));
        assert!(!kotlin_auth.contains("CountDownLatch"));
        assert!(!kotlin_auth.contains("TimeUnit"));
        assert!(kotlin_auth.contains("GoogleIdTokenCredential.createFrom"));

        // The nonce-binding start: Rust passes two strings to a Kotlin method of
        // that name and shape, which sets the nonce on the Google ID option.
        assert!(auth.contains("pub fn start_google_auth_with_nonce("));
        assert!(auth.contains(
            "call_unit_str_str(\"startGoogleAuthWithNonceFromRust\", server_client_id, nonce)",
        ));
        assert!(kotlin_auth.contains(
            "fun startGoogleAuthWithNonceFromRust(serverClientId: String, nonce: String)",
        ));
        assert!(kotlin_auth.contains("builder.setNonce(nonce)"));
        // Without a nonce, the request is the one it always was.
        assert!(kotlin_auth.contains("startGoogleAuth(serverClientId, nonce = null)"));
    }

    #[test]
    fn android_signs_in_with_apple_in_a_custom_tab_and_waits_for_the_return_link() {
        let auth = include_str!("auth.rs");
        let kotlin_auth = include_str!(
            "android/auth/src/main/kotlin/dev/dioxus/g3_native_plugins/auth/AuthPlugin.kt",
        );
        let gradle = include_str!("android/auth/build.gradle.kts");
        // Two strings, in this order, to a Kotlin method of this name.
        assert!(auth.contains(
            "plugin.call_unit_str_str(\"startAppleAuthFromRust\", start_url, return_url)"
        ));
        assert!(
            kotlin_auth.contains("fun startAppleAuthFromRust(startUrl: String, returnUrl: String)")
        );
        // The browser, never the WebView, and a Custom Tab's dependency.
        assert!(kotlin_auth.contains("CustomTabsIntent.Builder()"));
        assert!(gradle.contains("androidx.browser:browser:"));
        // The return arrives as a new Intent on the running Activity, before
        // it resumes; resuming without one ends the attempt with no result.
        assert!(kotlin_auth.contains("owner.addOnNewIntentListener(this)"));
        assert!(kotlin_auth.contains("override fun onResume(owner: LifecycleOwner)"));
        assert!(kotlin_auth.contains("settle(generation, returned, error)"));
        // Only the return link with a query, so the app's own `/open` link
        // does not end the attempt.
        assert!(kotlin_auth.contains("!link.query.isNullOrEmpty()"));
        // The polled result and state are the ones Google uses.
        assert!(kotlin_auth.contains("fun getPendingResult(): String?"));
    }

    #[test]
    fn ios_signs_in_with_google_in_the_system_authentication_browser() {
        let auth = include_str!("auth.rs");
        let swift_auth = include_str!("ios/Sources/AuthPlugin.swift");
        // The Swift method Rust declares, and its JSON request's keys.
        assert!(auth.contains(
            "pub fn startGoogleAuthFromRust(this: &AuthPlugin, requestJson: String) -> Option<String>;"
        ));
        assert!(
            swift_auth
                .contains("public func startGoogleAuthFromRust(_ requestJson: String) -> String?")
        );
        assert!(auth.contains("serde_json::json!({ \"client_id\": client_id, \"nonce\": nonce })"));
        assert!(swift_auth.contains("let client_id: String"));
        assert!(swift_auth.contains("let nonce: String?"));
        // Not the app's WKWebView, where Google refuses OAuth.
        assert!(swift_auth.contains("ASWebAuthenticationSession("));
        assert!(!swift_auth.contains("import WebKit"));
        // Authorization code with PKCE, to the reversed client id, exchanged
        // on the device: an iOS client has no secret.
        assert!(swift_auth.contains("\"code_challenge_method\", value: \"S256\""));
        assert!(swift_auth.contains("callbackScheme = \"com.googleusercontent.apps.\\(prefix)\""));
        assert!(swift_auth.contains("redirectUri = \"\\(callbackScheme):/oauth2redirect\""));
        assert!(swift_auth.contains("(\"code_verifier\", verifier)"));
        assert!(!swift_auth.contains("client_secret"));
        assert!(swift_auth.contains("https://oauth2.googleapis.com/token"));
        // The redirect is this attempt's only when its state matches.
        assert!(
            swift_auth.contains("items.first(where: { $0.name == \"state\" })?.value == state")
        );
        // The server's nonce goes to Google as it is: Google does not hash it.
        assert!(swift_auth.contains("URLQueryItem(name: \"nonce\", value: nonce)"));
    }

    #[test]
    fn android_media_plugin_owns_mobile_playback_capabilities() {
        let rust = include_str!("media.rs");
        let kotlin = include_str!(
            "android/media/src/main/kotlin/dev/dioxus/g3_native_plugins/media/MediaPlugin.kt",
        );
        let service = include_str!(
            "android/media/src/main/kotlin/dev/dioxus/g3_native_plugins/media/PlaybackService.kt",
        );
        let manifest = include_str!("android/media/src/main/AndroidManifest.xml");
        assert!(rust.contains("crate::android_bridge::AndroidPlugin"));
        assert!(rust.contains("keep_unit(\"prepareFromRust\")"));
        assert!(rust.contains("enter_picture_in_picture"));
        assert!(rust.contains("set_orientation"));
        assert!(rust.contains("set_system_bars_hidden"));
        assert!(rust.contains("set_playback_active"));
        assert!(kotlin.contains("fun setSystemBarsHiddenFromRust(hidden: Boolean)"));
        assert!(kotlin.contains("enterPictureInPictureMode"));
        assert!(kotlin.contains("setActions(pipActions())"));
        assert!(kotlin.contains("COMMAND_REWIND"));
        assert!(kotlin.contains("COMMAND_FORWARD"));
        assert!(kotlin.contains("dataset.androidPip"));
        assert!(kotlin.contains("g3mediapictureinpicturechange"));
        assert!(kotlin.contains("g3mediaplaybackresume"));
        assert!(kotlin.contains("[data-g3-media] video, video[data-g3-media]"));
        assert!(!kotlin.to_lowercase().contains("tawny"));
        assert!(kotlin.contains("Application.ActivityLifecycleCallbacks"));
        assert!(kotlin.contains("playing && !serviceForeground"));
        assert!(rust.contains("clear_playback"));
        assert!(kotlin.contains("fun clearPlaybackFromRust()"));
        assert!(kotlin.contains("MediaSession(activity"));
        assert!(kotlin.contains("setMediaSession(session.sessionToken)"));
        assert!(kotlin.contains("OnWindowVisibilityChangeListener"));
        assert!(service.contains("STOP_FOREGROUND_DETACH"));
        assert!(manifest.contains("android.permission.WAKE_LOCK"));
        assert!(kotlin.contains("putExtra(PlaybackService.EXTRA_PLAYING, playing)"));
        assert!(kotlin.contains("PlaybackService.ACTION_UPDATE_PLAYBACK"));
        assert!(service.contains("getBooleanExtra(EXTRA_PLAYING, false)"));
        assert!(service.contains("PowerManager.PARTIAL_WAKE_LOCK"));
        assert!(service.contains("WifiManager.WIFI_MODE_FULL_HIGH_PERF"));
        assert!(service.contains("override fun onDestroy()"));
        assert!(manifest.contains("android:launchMode=\"singleTask\""));
        assert!(!kotlin.contains("setSourceRectHint"));
        assert!(kotlin.contains("SCREEN_ORIENTATION_SENSOR_LANDSCAPE"));
        assert!(kotlin.contains("--android-status-bar-inset"));
        assert!(service.contains("startForeground"));
        assert!(manifest.contains("android:supportsPictureInPicture=\"true\""));
        assert!(manifest.contains("foregroundServiceType=\"mediaPlayback\""));
    }

    #[test]
    fn updater_installs_nothing_unsigned_and_keeps_decisions_in_rust() {
        let engine = production_source(include_str!("updater/engine.rs"));
        let updater = production_source(include_str!("updater/mod.rs"));
        let android = production_source(include_str!("updater/android.rs"));
        let ios = production_source(include_str!("updater/ios.rs"));
        let kotlin = include_str!(
            "android/updater/src/main/kotlin/dev/dioxus/g3_native_plugins/updater/UpdaterPlugin.kt",
        );
        let installer = include_str!(
            "android/updater_install/src/main/kotlin/dev/dioxus/g3_native_plugins/updater_install/UpdaterInstallPlugin.kt",
        );
        let manifest = include_str!("android/updater/src/main/AndroidManifest.xml");
        let install_manifest = include_str!("android/updater_install/src/main/AndroidManifest.xml");
        let swift = include_str!("ios/Sources/UpdaterPlugin.swift");
        let gradle = include_str!("android/updater/build.gradle.kts");
        // Every download is checked before it is returned, and a failure
        // deletes it; the install step only ever sees a returned path.
        let verified = engine
            .find("release::verify_file(&config.pubkey, signature, &destination)")
            .expect("the download is verified");
        let returned = engine.find("Ok(destination)").unwrap();
        assert!(verified < returned);
        assert!(engine.contains("The release gives no signature for this build"));
        assert!(updater.contains("let Some(url) = platform::Native::download_url(&candidate)?"));
        // Network and installing happen off the Dioxus thread.
        assert!(updater.contains("std::thread::Builder::new()"));
        // The Rust ↔ Kotlin calls, by name, in the module that has each.
        for method in [
            "dataDirectoryFromRust",
            "downloadFromRust",
            "openUrlFromRust",
        ] {
            assert!(android.contains(&format!("\"{method}\"")), "{method}");
            assert!(kotlin.contains(&format!("fun {method}(")), "{method}");
        }
        for method in [
            "canInstallFromRust",
            "openInstallSettingsFromRust",
            "installFromRust",
            "installStatusFromRust",
        ] {
            assert!(android.contains(&format!("\"{method}\"")), "{method}");
            assert!(installer.contains(&format!("fun {method}(")), "{method}");
        }
        assert!(android.contains("format!(\"{}.part\""));
        assert!(kotlin.contains("File(destination.path + \".part\")"));
        assert!(kotlin.contains("File(destination.path + \".length\")"));
        assert!(installer.contains("USER_ACTION_NOT_REQUIRED"));
        assert!(installer.contains("STATUS_PENDING_USER_ACTION"));
        assert!(installer.contains("\"aborted\""));
        assert!(android.contains("\"aborted\" => Some(UpdaterState::Ready"));
        // A Play build gets the updater without the install permission: only
        // the separate module, behind `updater-install`, declares it.
        assert!(!manifest.contains("REQUEST_INSTALL_PACKAGES"));
        assert!(install_manifest.contains("android.permission.REQUEST_INSTALL_PACKAGES"));
        assert!(
            install_manifest.contains("android.permission.UPDATE_PACKAGES_WITHOUT_USER_ACTION")
        );
        let gated = android
            .find("#[cfg(feature = \"updater-install\")]\nmod install_module")
            .expect("the installer module is behind updater-install");
        let declared = android
            .find("#[manganis::ffi(\"src/android/updater_install\")]")
            .unwrap();
        assert!(gated < declared);
        assert!(!kotlin.contains("PackageInstaller"));
        // The Rust ↔ Swift calls, by name.
        for method in [
            "dataDirectoryFromRust",
            "downloadFromRust",
            "openUrlFromRust",
        ] {
            assert!(ios.contains(&format!("pub fn {method}(")), "{method}");
            assert!(
                swift.contains(&format!("public func {method}(")),
                "{method}"
            );
        }
        // The native sides move bytes: no verification there to drift.
        assert!(!kotlin.contains("MessageDigest"));
        assert!(!swift.contains("CryptoKit"));
        // A half-written file never sits where a finished one belongs.
        assert!(kotlin.contains("partial.renameTo(destination)"));
        assert!(!gradle.contains("implementation("));
        assert!(!kotlin.contains(" error("));
    }

    #[test]
    fn notifications_survive_reboots_without_claiming_exact_alarms() {
        let source = production_source(include_str!("notifications.rs"));
        let plugin = include_str!(
            "android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/NotificationsPlugin.kt",
        );
        let store = include_str!(
            "android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/Store.kt",
        );
        let poster = include_str!(
            "android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/NotificationPoster.kt",
        );
        let receivers = include_str!(
            "android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/Receivers.kt",
        );
        let manifest = include_str!("android/notifications/src/main/AndroidManifest.xml");
        let gradle = include_str!("android/notifications/build.gradle.kts");
        let swift = include_str!("ios/Sources/NotificationsPlugin.swift");
        let relay = include_str!("ios/Sources/NotificationCenterRelay.swift");
        assert!(
            source.contains(
                "pub fn take_event(&mut self) -> Result<Option<NotificationEvent>, String>"
            )
        );
        assert!(source.contains("pub fn new() -> Self"));
        // Android: alarms re-armed after a reboot, exact only when allowed,
        // and the restricted permission left for the app to claim.
        assert!(manifest.contains("android.permission.POST_NOTIFICATIONS"));
        assert!(manifest.contains("android.intent.action.BOOT_COMPLETED"));
        assert!(
            !manifest.contains(
                "uses-permission android:name=\"android.permission.SCHEDULE_EXACT_ALARM\""
            )
        );
        assert!(manifest.contains("android:launchMode=\"singleTask\""));
        assert!(store.contains("canScheduleExactAlarms()"));
        assert!(receivers.contains("class BootReceiver"));
        // Taps come back through both launch paths, like deep links.
        assert!(plugin.contains("addOnNewIntentListener"));
        assert!(!plugin.contains("launchIntentConsumed"));
        assert!(plugin.contains("FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY"));
        // PendingIntents differing only in extras collapse into one.
        assert!(poster.contains("requestCode(notification.getInt(\"id\"), action)"));
        // optString turns JSON null into the text "null".
        assert!(poster.contains("stringOrNull(\"body\")"));
        assert!(!gradle.contains("implementation("));
        for kotlin in [plugin, store, poster, receivers] {
            assert!(!kotlin.contains(" error("));
        }
        // iOS: one delegate for local and push, never displacing the host's.
        assert!(relay.contains("UNPushNotificationTrigger"));
        assert!(relay.contains("leaving it alone"));
        assert!(swift.contains("UNTextInputNotificationAction"));
        assert!(swift.contains("NotificationCenterRelay.install()"));
    }

    #[test]
    fn foreground_service_is_declared_only_by_its_feature() {
        let source = production_source(include_str!("notifications.rs"));
        let cargo = include_str!("../Cargo.toml");
        let plugin = include_str!(
            "android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/NotificationsPlugin.kt",
        );
        let service = include_str!(
            "android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/OngoingService.kt",
        );
        let poster = include_str!(
            "android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/NotificationPoster.kt",
        );
        let receivers = include_str!(
            "android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/Receivers.kt",
        );
        let manifest = include_str!("android/notifications/src/main/AndroidManifest.xml");
        let foreground_manifest =
            include_str!("android/notifications_foreground/src/main/AndroidManifest.xml");
        let rules = include_str!("android/notifications_foreground/consumer-rules.pro");
        assert!(cargo.contains("foreground-service = [\"notifications\"]"));
        // The Rust calls name the Kotlin methods.
        for method in ["startForegroundFromRust", "stopForegroundFromRust"] {
            assert!(source.contains(&format!("\"{method}\"")));
            assert!(plugin.contains(&format!("fun {method}(")));
        }
        // Only the feature's module declares the service and its permissions.
        let gated = source
            .find("#[cfg(all(target_os = \"android\", feature = \"foreground-service\"))]\nmod foreground_module")
            .expect("the module is behind foreground-service");
        let declared = source
            .find("#[manganis::ffi(\"src/android/notifications_foreground\")]")
            .unwrap();
        assert!(gated < declared);
        assert!(!manifest.contains("FOREGROUND_SERVICE"));
        assert!(!manifest.contains("OngoingService"));
        assert!(foreground_manifest.contains(
            "android:name=\"dev.dioxus.g3_native_plugins.notifications.OngoingService\""
        ));
        // `specialUse` by default: the only type that fits a general
        // keep-running service, and one an app can override.
        assert!(foreground_manifest.contains("android:foregroundServiceType=\"specialUse\""));
        assert!(foreground_manifest.contains("FOREGROUND_SERVICE_SPECIAL_USE"));
        assert!(foreground_manifest.contains("PROPERTY_SPECIAL_USE_FGS_SUBTYPE"));
        assert!(!foreground_manifest.contains("CHANGE_NETWORK_STATE"));
        assert!(rules.contains("notifications_foreground.NotificationsForeground"));
        // The type comes from the manifest, so an app may override it.
        assert!(
            service.contains(
                "startForeground(id, NotificationPoster.build(this, notification, true))"
            )
        );
        // Updates do not restart the service, which a background app may not.
        assert!(plugin.contains("OngoingService.currentId == id"));
        // A button press leaves an ongoing notification up.
        assert!(poster.contains(".putExtra(Keys.EXTRA_ONGOING, ongoing)"));
        assert!(receivers.contains("if (!intent.getBooleanExtra(Keys.EXTRA_ONGOING, false))"));
        assert!(!service.contains(" error("));
    }

    #[test]
    fn push_keeps_firebase_out_of_local_only_apps() {
        let source = production_source(include_str!("push_notifications.rs"));
        let manifest = include_str!("../Cargo.toml");
        let kotlin = include_str!(
            "android/push_notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/push_notifications/PushNotificationsPlugin.kt",
        );
        let service = include_str!(
            "android/push_notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/push_notifications/PushMessagingService.kt",
        );
        let android_manifest =
            include_str!("android/push_notifications/src/main/AndroidManifest.xml");
        let gradle = include_str!("android/push_notifications/build.gradle.kts");
        let swift = include_str!("ios/Sources/PushNotificationsPlugin.swift");
        assert!(manifest.contains("push-notifications = [\"notifications\"]"));
        assert!(gradle.contains("com.google.firebase:firebase-messaging"));
        assert!(source.contains("pub fn register(&mut self, firebase: Option<&FirebaseOptions>)"));
        // A generated Gradle project cannot run the google-services plugin,
        // so Firebase is initialized from values passed at run time.
        assert!(kotlin.contains("FirebaseApp.initializeApp(context, options)"));
        assert!(android_manifest.contains("com.google.firebase.MESSAGING_EVENT"));
        assert!(service.contains("override fun onNewToken"));
        // iOS: APNs answers the app delegate, which Dioxus's does not
        // implement, so the hooks are added at runtime.
        assert!(swift.contains("class_addMethod"));
        assert!(swift.contains("didRegisterForRemoteNotificationsWithDeviceToken"));
        assert!(swift.contains("registerForRemoteNotifications()"));
    }

    #[test]
    fn plugin_wrapper_constructors_stay_crate_private_and_lazy() {
        for (source, plugin_type, handle_type) in [
            (
                production_source(include_str!("auth.rs")),
                "AuthPlugin",
                "AuthHandle",
            ),
            (
                production_source(include_str!("clipboard.rs")),
                "ClipboardPlugin",
                "ClipboardHandle",
            ),
            (
                production_source(include_str!("external_url.rs")),
                "ExternalUrlPlugin",
                "ExternalUrlHandle",
            ),
        ] {
            assert!(source.contains("pub fn new() -> Self"));
            assert!(source.contains(&format!("plugin: Option<{handle_type}>")));
            assert!(source.contains("Self { plugin: None }"));
            assert!(source.contains("self.plugin = Some("));
            assert!(source.contains(&format!("{plugin_type}::new()")));
            assert!(!source.contains(&format!("plugin: Result<{plugin_type}, String>")));
        }
    }

    /// The classes named in a module's Rust source, which the bridge resolves
    /// through `loadClass` at run time.
    fn jni_classes(source: &str) -> Vec<String> {
        const PREFIX: &str = "dev.dioxus.g3_native_plugins.";
        let mut found: Vec<String> = Vec::new();
        for (index, _) in source.match_indices(PREFIX) {
            let tail = &source[index..];
            let end = tail
                .find(|character: char| {
                    !(character.is_ascii_alphanumeric() || character == '.' || character == '_')
                })
                .unwrap_or(tail.len());
            let name = tail[..end].trim_end_matches('.').to_owned();
            // The class names only, not a package namespace or an intent action.
            if name.split('.').count() == 5 && name.ends_with("Plugin") && !found.contains(&name) {
                found.push(name);
            }
        }
        found
    }

    /// No Java or Kotlin code references a plugin class: the Rust side loads it
    /// by name, so R8 sees it as dead code. Without a keep rule it is stripped
    /// or renamed out of a consuming app's *release* build only, and the
    /// failure is a `loadClass` error on a device, not a broken build.
    #[test]
    fn every_jni_loaded_class_has_an_r8_keep_rule() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut modules = 0;
        for entry in std::fs::read_dir(root.join("src/android")).expect("Android modules") {
            let directory = entry.expect("module entry").path();
            if !directory.is_dir() {
                continue;
            }
            let module = directory
                .file_name()
                .and_then(|name| name.to_str())
                .expect("module name")
                .to_owned();
            // A module that only contributes its manifest: nothing loads its
            // marker class, so there is no class to keep.
            if MANIFEST_ONLY.contains(&module.as_str()) {
                assert!(rust_source_declaring(&root.join("src"), &module).is_some());
                modules += 1;
                continue;
            }
            // Whichever Rust file declares the module, and of the classes it
            // names, those in the module's own package (the updater's file
            // names both of its modules' classes).
            let source = rust_source_declaring(&root.join("src"), &module)
                .unwrap_or_else(|| panic!("{module} has no Rust source declaring it"));
            let rules = std::fs::read_to_string(directory.join("consumer-rules.pro"))
                .unwrap_or_else(|error| panic!("{module} ships no consumer-rules.pro: {error}"));
            let package = format!("dev.dioxus.g3_native_plugins.{module}.");
            let classes: Vec<String> = jni_classes(production_source(&source))
                .into_iter()
                .filter(|class| class.starts_with(&package))
                .collect();
            assert!(
                !classes.is_empty(),
                "{module} names no plugin class, so this test cannot check its keep rule",
            );
            for class in classes {
                let package = class.rsplit_once('.').expect("qualified class").0;
                // The class by name, or a wildcard over its package.
                let kept = rules.contains(&format!("-keep class {class} "))
                    || rules.contains(&format!("-keep class {package}.** "));
                assert!(
                    kept,
                    "src/android/{module}/consumer-rules.pro keeps no rule for {class}, so R8 \
                     can strip it from a consuming app's release build",
                );
            }
            modules += 1;
        }
        assert_eq!(modules, 18, "a plugin module was added or removed");
    }

    /// Android modules with no class Rust loads: `notifications_foreground`
    /// declares a service (in the notifications module) and its permissions.
    const MANIFEST_ONLY: &[&str] = &["notifications_foreground"];

    /// The `.rs` file under `directory` that declares the Kotlin module.
    fn rust_source_declaring(directory: &std::path::Path, module: &str) -> Option<String> {
        let declaration = format!("manganis::ffi(\"src/android/{module}\")");
        for entry in std::fs::read_dir(directory).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = rust_source_declaring(&path, module) {
                    return Some(found);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let source = std::fs::read_to_string(&path).ok()?;
                if source.contains(&declaration) {
                    return Some(source);
                }
            }
        }
        None
    }
}

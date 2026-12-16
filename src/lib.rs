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

mod native;
mod notify;

/// The browser plumbing the web implementations share.
#[cfg(all(
    target_arch = "wasm32",
    any(
        feature = "appearance",
        feature = "camera-microphone",
        feature = "geolocation",
        feature = "media",
        feature = "notifications",
        feature = "push-notifications"
    )
))]
mod web;

#[cfg(feature = "app-info")]
mod app_info;

#[cfg(all(windows, feature = "app-info"))]
mod windows_version;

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
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use auth::Auth;
    pub use auth::GoogleClientIds; }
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

    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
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

#[cfg(any(
    target_arch = "wasm32",
    target_os = "android",
    target_os = "ios",
    desktop
))]
#[derive(Clone, Copy)]
/// Handles for every enabled native plugin. Each is `Copy` and reads the one
/// process-wide native object behind it, so copy a handle out and call it:
/// `let geolocation = use_context::<NativePlugins>().geolocation;`.
///
/// Construct this directly with [`NativePlugins::new`] or install it in the
/// Dioxus context with [`NativePluginsProvider`].
pub struct NativePlugins {
    /// The system's dark-mode setting where the web view misreports it. On
    /// every target: it answers `None` wherever the page can tell already.
    #[cfg(feature = "appearance")]
    pub appearance: SystemAppearance,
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
    pub auth: Auth,
    /// Available on every target: the non-Android builds are inert, so callers
    /// need no cfg of their own.
    #[cfg(feature = "back-button")]
    pub back_button: BackButton,
    /// Available on every target: the web and desktop builds are inert, so
    /// callers need no cfg of their own.
    #[cfg(feature = "camera-microphone")]
    pub camera_microphone: CameraMicrophone,
    #[cfg(feature = "clipboard")]
    /// Clipboard copying and the platform share sheet.
    pub clipboard: Clipboard,
    /// Available on every target: the web and desktop builds are inert, so
    /// callers need no cfg of their own.
    #[cfg(feature = "deep-links")]
    pub deep_links: DeepLinks,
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
    pub external_url: ExternalUrl,
    /// Available on every target: the web and desktop builds are inert, so
    /// callers need no cfg of their own.
    #[cfg(feature = "geolocation")]
    pub geolocation: Geolocation,
    /// Available on every target: the web and desktop builds are inert, so
    /// callers need no cfg of their own.
    #[cfg(feature = "in-app-purchases")]
    pub in_app_purchases: InAppPurchases,
    #[cfg(feature = "media")]
    /// Background media playback, orientation, and picture-in-picture support.
    pub media: Media,
    /// Local notifications. Available on every target: the web and desktop
    /// builds are inert, so callers need no cfg of their own.
    #[cfg(feature = "notifications")]
    pub notifications: Notifications,
    /// Remote push through APNs and FCM. Available on every target: the web
    /// and desktop builds are inert, so callers need no cfg of their own.
    #[cfg(feature = "push-notifications")]
    pub push_notifications: PushNotifications,
    /// Available on every target, but unlike the others the desktop build reports
    /// an error rather than doing nothing: a store that silently discards is
    /// worse than one that says it cannot help.
    #[cfg(feature = "storage")]
    pub storage: KeyValueStore,
    /// Updating the installed app. Available on every target: the web build
    /// is inert, so callers need no cfg of their own. The same process-wide
    /// updater as `Updater::new()`.
    #[cfg(feature = "updater")]
    pub updater: Updater,
    /// System-bar insets for an edge-to-edge page, and hiding the bars. On
    /// every target: inert where `env(safe-area-inset-*)` already works.
    #[cfg(feature = "safe-area")]
    pub safe_area: SafeArea,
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
            appearance: SystemAppearance::new(),
            #[cfg(all(
                feature = "auth",
                any(
                    target_os = "android",
                    target_os = "ios",
                    desktop,
                    target_arch = "wasm32"
                )
            ))]
            auth: Auth::new(),
            #[cfg(feature = "back-button")]
            back_button: BackButton::new(),
            #[cfg(feature = "camera-microphone")]
            camera_microphone: CameraMicrophone::new(),
            #[cfg(feature = "clipboard")]
            clipboard: Clipboard::new(),
            #[cfg(feature = "deep-links")]
            deep_links: DeepLinks::new(),
            #[cfg(all(
                feature = "external-url",
                any(
                    target_arch = "wasm32",
                    target_os = "android",
                    target_os = "ios",
                    desktop
                )
            ))]
            external_url: ExternalUrl::new(),
            #[cfg(feature = "geolocation")]
            geolocation: Geolocation::new(),
            #[cfg(feature = "in-app-purchases")]
            in_app_purchases: InAppPurchases::new(),
            #[cfg(feature = "media")]
            media: Media::new(),
            #[cfg(feature = "notifications")]
            notifications: Notifications::new(),
            #[cfg(feature = "push-notifications")]
            push_notifications: PushNotifications::new(),
            #[cfg(feature = "storage")]
            storage: KeyValueStore::new(),
            #[cfg(feature = "updater")]
            updater: Updater::new(),
            #[cfg(feature = "safe-area")]
            safe_area: SafeArea::new(),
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
        let _ = _plugins.safe_area.start();
    });

    rsx! {
        {children}
    }
}

#[cfg(test)]
mod tests;

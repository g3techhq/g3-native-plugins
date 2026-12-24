//! Native platform capabilities for apps built with `dx`: clipboard and share
//! sheets, sharing and saving files, Apple and Google sign-in, opening external URLs, system back
//! handling, background media playback, local and push notifications,
//! updating the installed app, and receiving the URL a deep link opened the
//! app with - plus helpers for the deep-link metadata files iOS and Android
//! expect a server to host.
//!
//! Each plugin is a handle you make where you use it and call directly:
//!
//! ```rust,ignore
//! use g3_native_plugins::{Geolocation, SystemAppearance};
//!
//! let dark = SystemAppearance.dark();
//! let position = Geolocation.current_position(Default::default()).await;
//! ```
//!
//! Handles are `Copy` and free to make: every one reaches the same
//! process-wide native object, made on first use. They need no context, so
//! they work from `main`, a thread or a `#[host]` function as well as a
//! component. The plugins reach Kotlin and Swift through manganis, which is
//! how `dx` builds them, and use no UI framework: Dioxus itself is a
//! dependency of `hosted-host` alone, since hosted mode is Dioxus's.
//!
//! Every plugin sits behind a feature flag, so an app compiles in only what
//! it uses. Platform coverage is not uniform; see the support matrix in the
//! README. Where a plugin has no implementation for the current target it
//! compiles to an inert no-op rather than failing to build, which keeps the
//! same call sites working on web, desktop, and mobile.
#![allow(
    non_snake_case,
    reason = "Native FFI methods keep their Kotlin and Swift names."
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
        feature = "biometrics",
        feature = "bluetooth-devices",
        feature = "camera-microphone",
        feature = "clipboard",
        feature = "deep-links",
        feature = "external-url",
        feature = "file-sharing",
        feature = "geolocation",
        feature = "haptics",
        feature = "in-app-purchases",
        feature = "location-recorder",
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
        feature = "file-sharing",
        feature = "geolocation",
        feature = "haptics",
        feature = "media",
        feature = "notifications",
        feature = "push-notifications"
    )
))]
mod web;

#[cfg(feature = "app-info")]
mod app_info;

#[cfg(all(windows, any(feature = "app-info", feature = "notifications")))]
mod windows_version;

#[cfg(all(windows, any(feature = "deep-links", feature = "notifications")))]
mod windows_registry;

#[cfg(all(
    windows,
    any(
        feature = "biometrics",
        feature = "clipboard",
        feature = "notifications"
    )
))]
mod windows_window;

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
/// from the enclosing method; elsewhere it expands to nothing. With
/// `unless <condition>;` first, the page keeps the call, and goes on past the
/// macro, whenever the condition holds.
#[allow(unused_macros, reason = "Used by the plugin features that forward.")]
macro_rules! forward_to_host {
    (unless $page_keeps:expr; $plugin:literal, $method:literal, $args:tt) => {
        #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
        if !$page_keeps {
            crate::hosted::page::command($plugin, $method, serde_json::json!($args));
            return Ok(());
        }
    };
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
    if #[cfg(feature = "biometrics")] { mod biometrics;
    pub use biometrics::{BiometricError, BiometricPrompt, Biometrics}; }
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
    if #[cfg(feature = "file-sharing")] { mod file_sharing;
    pub use file_sharing::{FileOutcome, FileSharing, SharedFile}; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "location-recorder")] { mod location_recorder;
    pub use location_recorder::{LocationRecorder, RecordedFix, RecorderConfig, RecorderPermission, RecorderPermissions, RecorderState, RecorderStatus, SCHEMA as LOCATION_RECORDER_SCHEMA}; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "bluetooth-devices")] { mod bluetooth_devices;
    pub use bluetooth_devices::{BluetoothDevices, BondedDevice}; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "geolocation")] { mod geolocation;

    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use geolocation::{Coordinates, LocationState, PermissionStatus, Position, PositionOptions};

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use geolocation::Geolocation; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "haptics")] { mod haptics;
    pub use haptics::{Haptic, Haptics}; }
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

    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", desktop))]
    #[allow(unused_imports, reason = "The shared facade exposes imports used only by selected platform features.")] pub use storage::KeyValueStore;

    pub use storage::clear_storage; }
}
cfg_if::cfg_if! {
    if #[cfg(feature = "updater")] { mod updater;

    // Every target. Every `Updater::new()` is the same process-wide updater.
    pub use updater::{DownloadProgress, Update, Updater, UpdaterConfig, UpdaterState}; }
}

#[cfg(test)]
mod tests;

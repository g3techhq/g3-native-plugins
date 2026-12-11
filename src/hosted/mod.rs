//! Hosted mode: the app's web build in the WebView of a native host (the
//! Dioxus fork's `dioxus-hosted`). The page's plugin calls cross to the host,
//! which runs them with the Android or iOS code the native build uses.
//!
//! - `hosted-page` (the web build): the plugins below forward to the host
//!   instead of being inert or using the browser's weaker equivalent.
//! - `hosted-host` (the Android or iOS app around it): [`router`] and [`startup`].

#[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
pub(crate) mod page;

#[cfg(all(feature = "hosted-host", any(target_os = "android", target_os = "ios")))]
mod host;

#[cfg(all(feature = "hosted-host", any(target_os = "android", target_os = "ios")))]
pub use host::{router, startup};

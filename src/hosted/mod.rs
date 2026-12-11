//! Hosted mode: the app's web build in the WebView of a native host (the
//! Dioxus fork's `dioxus-hosted`). The page's plugin calls cross to the host,
//! which runs them with the code the native build uses on that platform.
//!
//! - `hosted-page` (the web build): the plugins below forward to the host
//!   instead of being inert or using the browser's weaker equivalent.
//! - `hosted-host` (the Android, iOS or desktop app around it): [`router`] and
//!   [`startup`]. A plugin with nothing on that platform stays inert, as in the
//!   native build.

#[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
pub(crate) mod page;

#[cfg(all(feature = "hosted-host", not(target_arch = "wasm32")))]
mod host;

#[cfg(all(feature = "hosted-host", not(target_arch = "wasm32")))]
pub use host::{router, startup};

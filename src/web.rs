//! What the plugins share in a browser: running a little JavaScript, awaiting
//! its promise, and the Permissions API's answers.
//!
//! The browser APIs used here (Geolocation, Permissions, `getUserMedia`,
//! Media Session, picture-in-picture, `matchMedia`) are reached through short
//! scripts rather than `web-sys` bindings, so the crate does not grow a
//! `web-sys` feature per API, and each plugin's browser code reads as the
//! JavaScript a web developer would write.

#![allow(
    dead_code,
    reason = "Each plugin uses part of this; a build with one plugin leaves the rest."
)]

use crate::permissions::PermissionState;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

/// Runs `body` as a function of `args`, and returns what it returns.
pub(crate) fn run(args: &str, body: &str, values: &[JsValue]) -> Result<JsValue, String> {
    let function = js_sys::Function::new_with_args(args, body);
    let values: js_sys::Array = values.iter().collect();
    function
        .apply(&JsValue::NULL, &values)
        .map_err(|error| describe("The browser refused", &error))
}

/// Runs `body`, which returns a promise, and waits for it to settle.
pub(crate) async fn settle(args: &str, body: &str, values: &[JsValue]) -> Result<JsValue, JsValue> {
    let function = js_sys::Function::new_with_args(args, body);
    let values: js_sys::Array = values.iter().collect();
    let promise = function.apply(&JsValue::NULL, &values)?;
    let promise = promise
        .dyn_into::<js_sys::Promise>()
        .unwrap_or_else(|value| js_sys::Promise::resolve(&value));
    wasm_bindgen_futures::JsFuture::from(promise).await
}

/// A JavaScript error as text: `failed: NotAllowedError (message)`, with as
/// much as the browser gave.
pub(crate) fn describe(failed: &str, error: &JsValue) -> String {
    let field = |key: &str| {
        js_sys::Reflect::get(error, &key.into())
            .ok()
            .and_then(|value| value.as_string())
            .filter(|value| !value.is_empty())
    };
    match (field("name"), field("message")) {
        (Some(name), Some(message)) => format!("{failed}: {name} ({message})"),
        (Some(name), None) => format!("{failed}: {name}"),
        (None, Some(message)) => format!("{failed}: {message}"),
        (None, None) => error
            .as_string()
            .map(|text| format!("{failed}: {text}"))
            .unwrap_or_else(|| failed.to_string()),
    }
}

/// The DOMException name of a refusal (`NotAllowedError`), if it has one.
pub(crate) fn error_name(error: &JsValue) -> Option<String> {
    js_sys::Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
}

thread_local! {
    /// The Permissions API's last answer for each permission name.
    static PERMISSIONS: RefCell<HashMap<&'static str, PermissionState>> = RefCell::new(HashMap::new());
}

/// The browser's state for a permission (`"geolocation"`, `"camera"`), as
/// last reported.
///
/// The Permissions API answers with a promise, so the first read starts the
/// query and says [`PermissionState::Prompt`] until it settles; after that the
/// state follows the browser's `change` events. A request always ends with
/// the real answer, recorded here with [`record`].
pub(crate) fn permission(name: &'static str) -> PermissionState {
    let known = PERMISSIONS.with(|states| states.borrow().get(name).copied());
    match known {
        Some(state) => state,
        None => {
            PERMISSIONS.with(|states| states.borrow_mut().insert(name, PermissionState::Prompt));
            watch(name);
            PermissionState::Prompt
        }
    }
}

/// What a request found out, ahead of the Permissions API's own event.
pub(crate) fn record(name: &'static str, state: PermissionState) {
    PERMISSIONS.with(|states| states.borrow_mut().insert(name, state));
}

fn watch(name: &'static str) {
    let report = Closure::<dyn FnMut(String)>::new(move |state: String| {
        record(name, parse_state(&state));
    });
    // A browser without the API, or without this name in it (Firefox has no
    // "camera"), rejects: the state stays Prompt and a request finds out.
    let _ = run(
        "name, report",
        "if (!navigator.permissions || !navigator.permissions.query) return;
         navigator.permissions.query({ name }).then((status) => {
           report(status.state);
           status.addEventListener('change', () => report(status.state));
         }, () => {});",
        &[JsValue::from_str(name), report.as_ref().clone()],
    );
    // Called for as long as the page lives.
    report.forget();
}

/// A Permissions API state (`"granted"`, `"denied"`, `"prompt"`).
pub(crate) fn parse_state(state: &str) -> PermissionState {
    match state {
        "granted" => PermissionState::Granted,
        "denied" => PermissionState::Denied,
        _ => PermissionState::Prompt,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn permissions_api_states_map_to_the_shared_enum() {
        use super::parse_state;
        use crate::permissions::PermissionState;

        assert_eq!(parse_state("granted"), PermissionState::Granted);
        assert_eq!(parse_state("denied"), PermissionState::Denied);
        assert_eq!(parse_state("prompt"), PermissionState::Prompt);
    }
}

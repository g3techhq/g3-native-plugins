use crate::permissions::PermissionState;
use wasm_bindgen::{JsValue, closure::Closure};

pub(super) fn permission() -> PermissionState {
    let state = crate::web::run(
        "",
        "return typeof Notification === 'undefined' ? 'unsupported' : Notification.permission;",
        &[],
    )
    .ok()
    .and_then(|state| state.as_string());
    match state.as_deref() {
        Some("granted") => PermissionState::Granted,
        Some("denied") | Some("unsupported") => PermissionState::Denied,
        _ => PermissionState::Prompt,
    }
}

pub(super) async fn request() -> Result<PermissionState, String> {
    crate::web::settle(
        "",
        "if (typeof Notification === 'undefined') {
               return Promise.reject(new Error('this browser has no Notification API'));
             }
             return Notification.requestPermission();",
        &[],
    )
    .await
    .map_err(|error| crate::web::describe("Notification permission failed", &error))?;
    Ok(permission())
}

pub(super) fn show(
    notification: &super::Notification,
    _buttons: &[super::Action],
) -> Result<(), String> {
    let id = notification.id;
    let clicked =
        Closure::once_into_js(move || super::local::acted(id, super::TAP_ACTION.into(), None));
    let closed = Closure::once_into_js(move || super::local::closed(id));
    let options = serde_json::json!({
        "body": notification.body.clone().unwrap_or_default(),
        "tag": id.to_string(),
        "icon": notification.icon,
        "silent": notification.silent,
    });
    crate::web::run(
        "title, options, clicked, closed",
        "const shown = new Notification(title, JSON.parse(options));
             shown.onclick = () => { window.focus(); clicked(); shown.close(); };
             shown.onclose = () => closed();
             (window.__g3notifications ||= new Map()).set(shown.tag, shown);",
        &[
            JsValue::from_str(&notification.title),
            JsValue::from_str(&options.to_string()),
            clicked,
            closed,
        ],
    )
    .map(|_| ())
}

pub(super) fn close(id: i32) {
    let _ = crate::web::run(
        "tag",
        "const shown = window.__g3notifications?.get(tag);
             if (shown) { window.__g3notifications.delete(tag); shown.close(); }",
        &[JsValue::from_str(&id.to_string())],
    );
}

/// `setTimeout` takes at most 2^31 - 1 ms (24.8 days); a later timer
/// wakes then and is armed again by `fire`.
pub(super) fn arm(id: i32, generation: u64, at_ms: i64) {
    let delay = (at_ms - super::local::now_ms()).clamp(0, i64::from(i32::MAX));
    let fire = Closure::once_into_js(move || super::local::fire(id, generation));
    let _ = crate::web::run(
        "fire, delay",
        "setTimeout(fire, delay);",
        &[fire, JsValue::from_f64(delay as f64)],
    );
}

pub(super) fn in_front() -> bool {
    crate::web::run("", "return document.visibilityState === 'visible';", &[])
        .ok()
        .and_then(|visible| visible.as_bool())
        .unwrap_or(false)
}

/// A page's notifications carry no buttons, so there is nothing to tell the
/// browser.
pub(super) fn register(_types: &[super::ActionType]) {}

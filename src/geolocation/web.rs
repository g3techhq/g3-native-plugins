use super::{LocationState, PermissionStatus, Position, PositionOptions};
use crate::permissions::PermissionState;
use std::cell::Cell;
use wasm_bindgen::JsValue;

thread_local! {
    /// Requests in flight. The browser runs each one; the count only
    /// answers `location_state`.
    static LOCATING: Cell<u32> = const { Cell::new(0) };
}

/// `GeolocationPositionError.PERMISSION_DENIED`.
const PERMISSION_DENIED: f64 = 1.0;

pub(super) fn check() -> PermissionStatus {
    #[cfg(feature = "hosted-page")]
    if host::answers() {
        return host::check();
    }
    let state = crate::web::permission("geolocation");
    PermissionStatus {
        location: state,
        coarse_location: state,
    }
}

/// Answers as soon as the browser has a decision, not when a fix comes.
///
/// A decided state answers at once, as on a phone. Otherwise the only way
/// to prompt is to ask for a position, and the Permissions API's `change`
/// event answers the moment the user picks; the position's outcome
/// decides it where that event never comes (no Permissions API, or
/// Firefox's "allow once", which leaves the state at `prompt`). A user who
/// allows still waits on nothing: a slow or missing fix no longer holds
/// the answer back.
pub(super) async fn request() -> Result<PermissionStatus, String> {
    #[cfg(feature = "hosted-page")]
    if host::answers() {
        return host::request().await;
    }
    let any_fix = PositionOptions {
        enable_high_accuracy: false,
        timeout: 60_000,
        maximum_age: u32::MAX,
    };
    let options = serde_json::to_string(&any_fix)
        .map_err(|error| format!("Failed to encode position options: {error}"))?;
    LOCATING.with(|count| count.set(count.get() + 1));
    let settled = crate::web::settle(
        "options",
        "return new Promise((resolve, reject) => {
               if (!navigator.geolocation) {
                 reject(new Error('the Geolocation API is unavailable (it needs HTTPS)'));
                 return;
               }
               let done = false;
               const finish = (state) => { if (!done) { done = true; resolve(state); } };
               // Allowed but no fix (unavailable, or too slow) is still allowed.
               const ask = () => navigator.geolocation.getCurrentPosition(
                 () => finish('granted'),
                 (error) => finish(error.code === 1 ? 'denied' : 'granted'),
                 JSON.parse(options),
               );
               if (!navigator.permissions || !navigator.permissions.query) {
                 ask();
                 return;
               }
               navigator.permissions.query({ name: 'geolocation' }).then((status) => {
                 if (status.state !== 'prompt') {
                   finish(status.state);
                   return;
                 }
                 status.addEventListener('change', () => {
                   if (status.state !== 'prompt') finish(status.state);
                 });
                 ask();
               }, ask);
             });",
        &[JsValue::from_str(&options)],
    )
    .await;
    LOCATING.with(|count| count.set(count.get().saturating_sub(1)));
    let state = settled
        .map_err(|error| crate::web::describe("Geolocation failed", &error))?
        .as_string()
        .map(|state| crate::web::parse_state(&state))
        .ok_or_else(|| "the browser returned no permission state".to_string())?;
    crate::web::record("geolocation", state);
    Ok(check())
}

pub(super) async fn position(options: PositionOptions) -> Result<Position, String> {
    #[cfg(feature = "hosted-page")]
    if host::answers() {
        LOCATING.with(|count| count.set(count.get() + 1));
        let position = host::position(options).await;
        LOCATING.with(|count| count.set(count.get().saturating_sub(1)));
        return position;
    }
    match locate(options).await {
        Ok(position) => {
            crate::web::record("geolocation", PermissionState::Granted);
            Ok(position)
        }
        Err(error) => {
            if code(&error) == Some(PERMISSION_DENIED) {
                crate::web::record("geolocation", PermissionState::Denied);
            }
            Err(crate::web::describe("Geolocation failed", &error))
        }
    }
}

pub(super) fn state() -> LocationState {
    if LOCATING.with(Cell::get) > 0 {
        LocationState::Locating
    } else {
        LocationState::Idle
    }
}

/// One `getCurrentPosition`, with the error object as the browser gave it.
async fn locate(options: PositionOptions) -> Result<Position, JsValue> {
    let options = serde_json::to_string(&options).map_err(|error| {
        JsValue::from_str(&format!("Failed to encode position options: {error}"))
    })?;
    LOCATING.with(|count| count.set(count.get() + 1));
    // The options' serde names are the Geolocation API's own
    // (`enableHighAccuracy`, `timeout`, `maximumAge`), and so are the
    // position's, so the fix crosses as JSON both ways.
    let settled = crate::web::settle(
        "options",
        "return new Promise((resolve, reject) => {
               if (!navigator.geolocation) {
                 reject(new Error('the Geolocation API is unavailable (it needs HTTPS)'));
                 return;
               }
               navigator.geolocation.getCurrentPosition(
                 (fix) => resolve(JSON.stringify({
                   timestamp: fix.timestamp,
                   coords: {
                     latitude: fix.coords.latitude,
                     longitude: fix.coords.longitude,
                     accuracy: fix.coords.accuracy,
                     altitude: fix.coords.altitude,
                     altitudeAccuracy: fix.coords.altitudeAccuracy,
                     heading: Number.isNaN(fix.coords.heading) ? null : fix.coords.heading,
                     speed: fix.coords.speed,
                   },
                 })),
                 (error) => reject({ code: error.code, name: ['', 'PermissionDenied', 'PositionUnavailable', 'Timeout'][error.code] || 'GeolocationError', message: error.message }),
                 JSON.parse(options),
               );
             });",
        &[JsValue::from_str(&options)],
    )
    .await;
    LOCATING.with(|count| count.set(count.get().saturating_sub(1)));
    let json = settled?
        .as_string()
        .ok_or_else(|| JsValue::from_str("the browser returned no position"))?;
    serde_json::from_str(&json)
        .map_err(|error| JsValue::from_str(&format!("Failed to read position: {error}")))
}

fn code(error: &JsValue) -> Option<f64> {
    js_sys::Reflect::get(error, &"code".into())
        .ok()
        .and_then(|code| code.as_f64())
}

/// A page hosted by an iOS or macOS app: the app's own plugin answers. The
/// WebView's Geolocation API would ask a second time, after the app, and in
/// the name of the page's address ("127.0.0.1 would like to use your current
/// location").
#[cfg(feature = "hosted-page")]
mod host {
    use super::{PermissionStatus, Position, PositionOptions};
    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};
    use std::cell::RefCell;

    thread_local! {
        /// What the host last said, for a check that cannot wait.
        static KNOWN: RefCell<Option<PermissionStatus>> = const { RefCell::new(None) };
    }

    /// Whether the host says it answers. One older than this does not, and its
    /// page keeps to the browser's API.
    pub(super) fn answers() -> bool {
        crate::hosted::page::value("geolocation.native") == Some(Value::Bool(true))
    }

    /// Undecided until the host has answered the first check, as the
    /// Permissions API is.
    pub(super) fn check() -> PermissionStatus {
        if let Some(known) = KNOWN.with_borrow(Clone::clone) {
            return known;
        }
        KNOWN.set(Some(PermissionStatus::default()));
        wasm_bindgen_futures::spawn_local(async {
            let _ = permission("check").await;
        });
        PermissionStatus::default()
    }

    pub(super) async fn request() -> Result<PermissionStatus, String> {
        permission("request").await
    }

    pub(super) async fn position(options: PositionOptions) -> Result<Position, String> {
        ask("position", json!({ "options": options })).await
    }

    async fn permission(method: &str) -> Result<PermissionStatus, String> {
        let status: PermissionStatus = ask(method, json!({})).await?;
        KNOWN.set(Some(status.clone()));
        Ok(status)
    }

    async fn ask<T: DeserializeOwned>(method: &str, args: Value) -> Result<T, String> {
        let answer = crate::hosted::page::ask("geolocation", method, args)
            .await
            .ok_or("Geolocation failed: the app did not answer")?;
        if let Some(error) = answer.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        serde_json::from_value(answer)
            .map_err(|error| format!("Failed to read the app's answer: {error}"))
    }
}

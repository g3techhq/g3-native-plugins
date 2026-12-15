use crate::permissions::PermissionState;
use serde::{Deserialize, Serialize};

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. The calls go through [`crate::android_bridge`] instead,
/// because the macro's own bindings resolve classes against the calling
/// thread's loader and Dioxus does not call from a thread that has one.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/geolocation")]
unsafe extern "Kotlin" {
    pub type GeolocationPlugin;
}

#[cfg(target_os = "android")]
const GEOLOCATION_CLASS: &str = "dev.dioxus.g3_native_plugins.geolocation.GeolocationPlugin";

#[cfg(target_os = "android")]
type GeolocationHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type GeolocationHandle = GeolocationPlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type GeolocationPlugin;

    pub fn startPositionRequestFromRust(this: &GeolocationPlugin, optionsJson: String);

    pub fn getLocationStateFromRust(this: &GeolocationPlugin) -> Option<String>;

    pub fn takePositionFromRust(this: &GeolocationPlugin) -> Option<String>;

    pub fn checkPermissionsFromRust(this: &GeolocationPlugin) -> Option<String>;

    pub fn requestPermissionsFromRust(this: &GeolocationPlugin);

    pub fn setNotifyFromRust(this: &GeolocationPlugin, address: u64);
}

/// Location permission, split by precision.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionStatus {
    /// Precise location. `ACCESS_FINE_LOCATION` on Android; on iOS, location
    /// access at all.
    pub location: PermissionState,
    /// Approximate location. `ACCESS_COARSE_LOCATION` on Android, which the
    /// user can grant alone on Android 12+. Always equal to
    /// [`location`](PermissionStatus::location) on iOS, which does not split
    /// the grant this way.
    pub coarse_location: PermissionState,
}

/// How hard to work for a fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionOptions {
    /// Ask for GPS-grade accuracy rather than a cheap network fix. Ignored on
    /// Android 12+ when the user granted only approximate location.
    pub enable_high_accuracy: bool,
    /// How long to wait for a fix, in milliseconds, before giving up.
    pub timeout: u32,
    /// How stale a cached fix may be, in milliseconds, and still be returned
    /// immediately. Zero forces a fresh reading.
    pub maximum_age: u32,
}

impl Default for PositionOptions {
    fn default() -> Self {
        Self {
            enable_high_accuracy: false,
            timeout: 10_000,
            maximum_age: 0,
        }
    }
}

/// Where the device is, in the shape the web Geolocation API uses.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Coordinates {
    /// Latitude in decimal degrees.
    pub latitude: f64,
    /// Longitude in decimal degrees.
    pub longitude: f64,
    /// Radius of uncertainty around the coordinates, in meters.
    pub accuracy: f64,
    /// Uncertainty of [`altitude`](Coordinates::altitude), in meters, where the
    /// platform reports one. Android only supplies it from API 26.
    pub altitude_accuracy: Option<f64>,
    /// Height above the WGS 84 ellipsoid, in meters, where available.
    pub altitude: Option<f64>,
    /// Ground speed in meters per second, where available.
    pub speed: Option<f64>,
    /// Direction of travel in degrees clockwise from true north, where
    /// available.
    pub heading: Option<f64>,
}

/// A fix, and when it was taken.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    /// Milliseconds since the Unix epoch, as the platform reported them.
    pub timestamp: u64,
    /// The coordinates themselves.
    pub coords: Coordinates,
}

/// What the plugin is currently doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocationState {
    /// Not looking for a fix.
    #[default]
    Idle,
    /// A [`current_position`](Geolocation::current_position) is in flight.
    Locating,
}

/// The device's location.
///
/// A fix takes seconds, so [`current_position`](Geolocation::current_position)
/// is an `async fn`: the native side tells Rust when the fix is stored, and the
/// future wakes then (`docs/callbacks.md`). Nothing blocks a Dioxus thread,
/// and nothing polls.
///
/// ```rust,ignore
/// let geolocation = use_context::<NativePlugins>().geolocation;
/// spawn(async move {
///     if geolocation.check_permissions()?.location != PermissionState::Granted {
///         geolocation.request_permissions().await?;
///     }
///     let position = geolocation.current_position(PositionOptions::default()).await?;
///     println!("{}, {}", position.coords.latitude, position.coords.longitude);
///     Ok::<_, String>(())
/// });
/// ```
///
/// Permissions are declared in `Dioxus.toml`, not here — the Dioxus CLI maps
/// `[permissions] location = { precision = "fine", description = "..." }` to
/// `ACCESS_FINE_LOCATION` and `NSLocationWhenInUseUsageDescription`. This
/// plugin only asks the user at runtime, which Android additionally requires.
///
/// In a browser the same calls use the Geolocation API (`navigator.geolocation`)
/// and the Permissions API, so one call site serves the web build too. The
/// browser shows its own prompt, and only over HTTPS (or `localhost`).
/// Desktop has no implementation yet: there a position request fails at once
/// with an error saying so, and permissions read [`PermissionState::Prompt`].
/// [`is_supported`](Geolocation::is_supported) says which.
#[derive(Debug, Clone, Copy, Default)]
pub struct Geolocation;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<GeolocationHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static GeolocationHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return GeolocationHandle::new(GEOLOCATION_CLASS);

        #[cfg(target_os = "ios")]
        {
            let created = GeolocationPlugin::new()
                .map_err(|error| format!("Failed to create GeolocationPlugin: {error:?}"))?;
            setNotifyFromRust(&created, crate::notify::swift_address())?;
            Ok(created)
        }
    })
}

impl Geolocation {
    /// A handle on the process-wide plugin, which is made on first use.
    pub const fn new() -> Self {
        Self
    }

    /// Construct the native plugin without asking for anything yet.
    pub fn prepare(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        plugin()?;
        Ok(())
    }

    /// Whether this platform can locate the device: Android, iOS and the
    /// browser. Desktop cannot yet.
    pub const fn is_supported(&self) -> bool {
        cfg!(any(
            target_os = "android",
            target_os = "ios",
            target_arch = "wasm32"
        ))
    }

    /// Whether the app may read location right now. Cheap: it asks the
    /// platform, which answers at once.
    ///
    /// A browser answers the Permissions API with a promise, so there the first
    /// read says [`PermissionState::Prompt`] until the browser has answered, and
    /// later reads follow its changes; [`request_permissions`](Self::request_permissions)
    /// always ends with the real state.
    pub fn check_permissions(&self) -> Result<PermissionStatus, String> {
        #[cfg(target_arch = "wasm32")]
        return Ok(web::check());

        #[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
        return Ok(PermissionStatus::default());

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string("checkPermissionsFromRust")?;
            #[cfg(target_os = "ios")]
            let reported = checkPermissionsFromRust(plugin)?;
            let json =
                reported.ok_or_else(|| "Geolocation permissions were not reported".to_string())?;
            serde_json::from_str(&json)
                .map_err(|error| format!("Failed to read permission status: {error}"))
        }
    }

    /// Show the system permission prompt, and return the state once the user
    /// has answered. Both platforms prompt only once per install: when there
    /// is nothing to ask (granted, or refused for good), this answers at once
    /// with the state as it is.
    ///
    /// A browser has no prompt of its own apart from a position request, so
    /// there this asks for a position (any cached one will do) and reports
    /// whether the browser allowed it.
    pub async fn request_permissions(&self) -> Result<PermissionStatus, String> {
        #[cfg(target_arch = "wasm32")]
        return web::request().await;

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let current = self.check_permissions()?;
            let undecided = |state: &PermissionState| {
                matches!(
                    state,
                    PermissionState::Prompt | PermissionState::PromptWithRationale
                )
            };
            if !undecided(&current.location) && !undecided(&current.coarse_location) {
                return Ok(current);
            }
            let mut answered = crate::notify::listen("geolocation", "permissions");
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit("requestPermissionsFromRust")?;
            #[cfg(target_os = "ios")]
            requestPermissionsFromRust(plugin)?;
            answered.changed().await;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.check_permissions()
    }

    /// The device's position.
    ///
    /// A cached fix no older than [`maximum_age`](PositionOptions::maximum_age)
    /// answers at once; otherwise the platform is asked for a fresh one, for up
    /// to [`timeout`](PositionOptions::timeout). A request made while one is in
    /// flight replaces it, and both futures get the newer answer.
    pub async fn current_position(&self, options: PositionOptions) -> Result<Position, String> {
        #[cfg(target_arch = "wasm32")]
        return web::position(options).await;

        #[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
        {
            let _ = options;
            Err("Geolocation is not available on desktop yet".into())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let options = serde_json::to_string(&options)
                .map_err(|error| format!("Failed to encode position options: {error}"))?;
            let plugin = plugin()?;
            crate::notify::request(
                "geolocation",
                "position",
                || {
                    #[cfg(target_os = "android")]
                    plugin.call_unit_str("startPositionRequestFromRust", &options)?;
                    #[cfg(target_os = "ios")]
                    startPositionRequestFromRust(plugin, options.clone())?;
                    Ok(())
                },
                || take_position(plugin),
            )
            .await?
        }
    }

    /// Whether a position request is in flight.
    pub fn location_state(&self) -> LocationState {
        #[cfg(target_arch = "wasm32")]
        return web::state();

        #[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
        return LocationState::Idle;

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let Ok(plugin) = plugin() else {
                return LocationState::Idle;
            };
            #[cfg(target_os = "android")]
            let state = plugin
                .call_string("getLocationStateFromRust")
                .ok()
                .flatten();
            #[cfg(target_os = "ios")]
            let state = getLocationStateFromRust(plugin).ok().flatten();
            match state.as_deref() {
                Some("locating") => LocationState::Locating,
                _ => LocationState::Idle,
            }
        }
    }
}

/// The stored answer, once: `Ok(None)` until there is one, then the position
/// or the request's error.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn take_position(plugin: &GeolocationHandle) -> Result<Option<Result<Position, String>>, String> {
    #[cfg(target_os = "android")]
    let taken = plugin.call_string("takePositionFromRust")?;
    #[cfg(target_os = "ios")]
    let taken = takePositionFromRust(plugin)?;
    let Some(json) = taken else {
        return Ok(None);
    };
    let value: serde_json::Value =
        serde_json::from_str(&json).map_err(|error| format!("Failed to read position: {error}"))?;
    if let Some(error) = value.get("error").and_then(|error| error.as_str()) {
        return Ok(Some(Err(error.to_string())));
    }
    Ok(Some(serde_json::from_value(value).map_err(|error| {
        format!("Failed to read position: {error}")
    })))
}

/// The browser's Geolocation API, for the same calls.
#[cfg(target_arch = "wasm32")]
mod web {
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
        let state = crate::web::permission("geolocation");
        PermissionStatus {
            location: state,
            coarse_location: state,
        }
    }

    pub(super) async fn request() -> Result<PermissionStatus, String> {
        let any_fix = PositionOptions {
            enable_high_accuracy: false,
            timeout: 60_000,
            maximum_age: u32::MAX,
        };
        let state = match locate(any_fix).await {
            Ok(_) => PermissionState::Granted,
            Err(error) if code(&error) == Some(PERMISSION_DENIED) => PermissionState::Denied,
            // Allowed, but no fix came: unavailable or too slow.
            Err(error) if code(&error).is_some() => PermissionState::Granted,
            Err(error) => return Err(crate::web::describe("Geolocation failed", &error)),
        };
        crate::web::record("geolocation", state);
        Ok(check())
    }

    pub(super) async fn position(options: PositionOptions) -> Result<Position, String> {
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
}

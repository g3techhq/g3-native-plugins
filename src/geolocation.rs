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
///     let result = async {
///         if geolocation.check_permissions()?.location != PermissionState::Granted {
///             geolocation.request_permissions().await?;
///         }
///         let position = geolocation.current_position(PositionOptions::default()).await?;
///         println!("{}, {}", position.coords.latitude, position.coords.longitude);
///         Ok::<_, String>(())
///     }
///     .await;
///     if let Err(error) = result {
///         dioxus::logger::tracing::warn!("{error}");
///     }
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
/// On Windows the same calls use the Windows location service, under the
/// "Let desktop apps access your location" setting; on macOS CoreLocation,
/// whose usage string `dx` writes from `[permissions] location`; on Linux
/// GeoClue2, whose agent asks the user on the first position request.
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

    /// Whether this platform can locate the device: everywhere. Linux needs
    /// GeoClue running, as GNOME, KDE and most desktops do.
    pub const fn is_supported(&self) -> bool {
        true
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

        #[cfg(desktop)]
        return Ok(desktop_location::access());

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
    /// there this asks for a position (any cached one will do) and answers as
    /// soon as the user has picked, without waiting for the fix.
    pub async fn request_permissions(&self) -> Result<PermissionStatus, String> {
        #[cfg(target_arch = "wasm32")]
        return web::request().await;

        #[cfg(desktop)]
        return desktop_location::request().await;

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
        #[cfg(any(target_os = "android", target_os = "ios"))]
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

        #[cfg(desktop)]
        return desktop_location::position(options).await;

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

        #[cfg(desktop)]
        return desktop_location::state();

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

#[cfg(target_os = "linux")]
use linux_location as desktop_location;
#[cfg(target_os = "macos")]
use macos_location as desktop_location;
/// The Windows location service (`Windows.Devices.Geolocation`).
#[cfg(windows)]
use windows_location as desktop_location;

#[cfg(windows)]
mod windows_location {
    use super::{Coordinates, LocationState, PermissionStatus, Position, PositionOptions};
    use crate::permissions::PermissionState;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Mutex, PoisonError};
    use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator, PositionAccuracy};
    use windows::Foundation::{IReference, TimeSpan};

    /// The last fix or failure, taken once by the waiting future.
    static ANSWER: Mutex<Option<Result<Position, String>>> = Mutex::new(None);
    static LOCATING: AtomicU32 = AtomicU32::new(0);

    /// Whether desktop apps may read location. Windows does not prompt an
    /// unpackaged app: the answer is the Settings switch.
    pub(super) fn access() -> PermissionStatus {
        let state = match Geolocator::RequestAccessAsync().and_then(|asked| asked.join()) {
            Ok(status) if status == GeolocationAccessStatus::Allowed => PermissionState::Granted,
            Ok(status) if status == GeolocationAccessStatus::Denied => PermissionState::Denied,
            _ => PermissionState::Prompt,
        };
        PermissionStatus {
            location: state,
            coarse_location: state,
        }
    }

    /// Windows does not prompt an unpackaged app: the Settings switch is
    /// the answer.
    pub(super) async fn request() -> Result<PermissionStatus, String> {
        Ok(access())
    }

    pub(super) async fn position(options: PositionOptions) -> Result<Position, String> {
        crate::notify::request(
            "geolocation",
            "position",
            move || {
                *ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = None;
                LOCATING.fetch_add(1, Ordering::SeqCst);
                std::thread::Builder::new()
                    .name("g3-geolocation".into())
                    .spawn(move || {
                        let answer = locate(options);
                        LOCATING.fetch_sub(1, Ordering::SeqCst);
                        *ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
                        crate::notify::wake("geolocation", "position");
                    })
                    .map(|_| ())
                    .map_err(|error| format!("Failed to start a position request: {error}"))
            },
            || Ok(ANSWER.lock().unwrap_or_else(PoisonError::into_inner).take()),
        )
        .await?
    }

    pub(super) fn state() -> LocationState {
        if LOCATING.load(Ordering::SeqCst) > 0 {
            LocationState::Locating
        } else {
            LocationState::Idle
        }
    }

    /// `TimeSpan` counts 100 ns ticks.
    fn ticks(milliseconds: u32) -> TimeSpan {
        TimeSpan {
            Duration: i64::from(milliseconds) * 10_000,
        }
    }

    fn locate(options: PositionOptions) -> Result<Position, String> {
        let failed = |error: windows::core::Error| {
            // Windows words this refusal for a phone app's manifest.
            if error.code() == windows::Win32::Foundation::E_ACCESSDENIED {
                "Geolocation failed: location is off for desktop apps (Settings > Privacy & security > Location)".to_string()
            } else {
                format!("Geolocation failed: {}", error.message())
            }
        };
        let locator = Geolocator::new().map_err(failed)?;
        locator
            .SetDesiredAccuracy(if options.enable_high_accuracy {
                PositionAccuracy::High
            } else {
                PositionAccuracy::Default
            })
            .map_err(failed)?;
        let fix = locator
            .GetGeopositionAsyncWithAgeAndTimeout(
                ticks(options.maximum_age),
                ticks(options.timeout),
            )
            .and_then(|asked| asked.join())
            .map_err(failed)?;
        let coordinate = fix.Coordinate().map_err(failed)?;
        let optional = |value: windows::core::Result<IReference<f64>>| {
            value.ok().and_then(|reference| reference.Value().ok())
        };
        // DateTime counts 100 ns ticks from 1601; Unix time starts 11644473600 s later.
        let timestamp = coordinate
            .Timestamp()
            .map(|time| ((time.UniversalTime / 10_000) - 11_644_473_600_000).max(0) as u64)
            .unwrap_or_default();
        Ok(Position {
            timestamp,
            coords: Coordinates {
                latitude: coordinate.Latitude().map_err(failed)?,
                longitude: coordinate.Longitude().map_err(failed)?,
                accuracy: coordinate.Accuracy().map_err(failed)?,
                altitude_accuracy: optional(coordinate.AltitudeAccuracy()),
                altitude: optional(coordinate.Altitude()),
                speed: optional(coordinate.Speed()),
                heading: optional(coordinate.Heading()).filter(|heading| !heading.is_nan()),
            },
        })
    }
}

/// GeoClue2 over the system D-Bus, which GNOME, KDE and most desktops run. Its
/// agent (GNOME Shell, KDE's) asks the user the first time an app wants a
/// position, so there is no separate prompt: `request_permissions` asks for a
/// position and reports how that went.
#[cfg(target_os = "linux")]
mod linux_location {
    use super::{Coordinates, LocationState, PermissionStatus, Position, PositionOptions};
    use crate::permissions::PermissionState;
    use futures_util::StreamExt;
    use std::future::Future;
    use std::pin::pin;
    use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::task::{Context, Poll, Wake};
    use std::time::{Duration, Instant};
    use zbus::{Connection, OwnedObjectPath, Proxy};

    const SERVICE: &str = "org.freedesktop.GeoClue2";
    /// GeoClue's accuracy levels: street for a cheap fix, exact for GPS.
    const STREET: u32 = 6;
    const EXACT: u32 = 8;

    static ANSWER: Mutex<Option<Result<Position, String>>> = Mutex::new(None);
    static LOCATING: AtomicU32 = AtomicU32::new(0);
    /// What the last request learned: 0 unknown, 1 granted, 2 denied.
    static ACCESS: AtomicU8 = AtomicU8::new(0);

    /// What the last request learned; `Prompt` before there was one, since
    /// GeoClue has no way to ask without asking for a position.
    pub(super) fn access() -> PermissionStatus {
        let state = match ACCESS.load(Ordering::SeqCst) {
            1 => PermissionState::Granted,
            2 => PermissionState::Denied,
            _ => PermissionState::Prompt,
        };
        PermissionStatus {
            location: state,
            coarse_location: state,
        }
    }

    pub(super) async fn request() -> Result<PermissionStatus, String> {
        if ACCESS.load(Ordering::SeqCst) == 0 {
            // The agent's prompt comes with the first position request; any
            // answer settles the permission.
            let _ = position(PositionOptions {
                maximum_age: u32::MAX,
                ..PositionOptions::default()
            })
            .await;
        }
        Ok(access())
    }

    pub(super) async fn position(options: PositionOptions) -> Result<Position, String> {
        crate::notify::request(
            "geolocation",
            "position",
            move || {
                *ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = None;
                LOCATING.fetch_add(1, Ordering::SeqCst);
                std::thread::Builder::new()
                    .name("g3-geolocation".into())
                    .spawn(move || {
                        let deadline =
                            Instant::now() + Duration::from_millis(u64::from(options.timeout));
                        let answer = block_on_until(locate(options), deadline)
                            .unwrap_or_else(|| Err("Geolocation timed out".into()));
                        LOCATING.fetch_sub(1, Ordering::SeqCst);
                        *ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
                        crate::notify::wake("geolocation", "position");
                    })
                    .map(|_| ())
                    .map_err(|error| format!("Failed to start a position request: {error}"))
            },
            || Ok(ANSWER.lock().unwrap_or_else(PoisonError::into_inner).take()),
        )
        .await?
    }

    pub(super) fn state() -> LocationState {
        if LOCATING.load(Ordering::SeqCst) > 0 {
            LocationState::Locating
        } else {
            LocationState::Idle
        }
    }

    async fn locate(options: PositionOptions) -> Result<Position, String> {
        let failed = |error: zbus::Error| {
            let text = error.to_string();
            if text.contains("AccessDenied") {
                ACCESS.store(2, Ordering::SeqCst);
                "Geolocation failed: the location service refused this app".to_string()
            } else if text.contains("ServiceUnknown") {
                "Geolocation failed: GeoClue is not running".to_string()
            } else {
                format!("Geolocation failed: {text}")
            }
        };
        let connection = Connection::system().await.map_err(failed)?;
        let manager = Proxy::new(
            &connection,
            SERVICE,
            "/org/freedesktop/GeoClue2/Manager",
            "org.freedesktop.GeoClue2.Manager",
        )
        .await
        .map_err(failed)?;
        let path: OwnedObjectPath = manager.call("GetClient", &()).await.map_err(failed)?;
        let client = Proxy::new(
            &connection,
            SERVICE,
            path,
            "org.freedesktop.GeoClue2.Client",
        )
        .await
        .map_err(failed)?;
        // GeoClue wants a desktop id to show the user; the executable's name.
        let desktop_id = std::env::current_exe()
            .ok()
            .and_then(|exe| {
                exe.file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| "g3-native-plugins".into());
        client
            .set_property("DesktopId", desktop_id.as_str())
            .await
            .map_err(|error| failed(error.into()))?;
        let accuracy = if options.enable_high_accuracy {
            EXACT
        } else {
            STREET
        };
        client
            .set_property("RequestedAccuracyLevel", accuracy)
            .await
            .map_err(|error| failed(error.into()))?;
        // Subscribed before Start, so the first fix cannot be missed.
        let mut updates = client
            .receive_signal("LocationUpdated")
            .await
            .map_err(failed)?;
        client.call_method("Start", &()).await.map_err(failed)?;
        let update = updates.next().await;
        let _ = client.call_method("Stop", &()).await;
        let update = update.ok_or("Geolocation failed: the location service went away")?;
        let (_, latest): (OwnedObjectPath, OwnedObjectPath) =
            update.body().deserialize().map_err(failed)?;
        ACCESS.store(1, Ordering::SeqCst);

        let location = Proxy::new(
            &connection,
            SERVICE,
            latest,
            "org.freedesktop.GeoClue2.Location",
        )
        .await
        .map_err(failed)?;
        let number = |name: &'static str| {
            let location = &location;
            async move { location.get_property::<f64>(name).await }
        };
        // GeoClue marks what it does not know: the lowest double for altitude,
        // a negative speed or heading.
        let known = |value: zbus::Result<f64>, unknown: fn(f64) -> bool| {
            value.ok().filter(|value| !unknown(*value))
        };
        let (seconds, micros): (u64, u64) =
            location.get_property("Timestamp").await.map_err(failed)?;
        Ok(Position {
            timestamp: seconds * 1000 + micros / 1000,
            coords: Coordinates {
                latitude: number("Latitude").await.map_err(failed)?,
                longitude: number("Longitude").await.map_err(failed)?,
                accuracy: number("Accuracy").await.map_err(failed)?,
                altitude_accuracy: None,
                altitude: known(number("Altitude").await, |value| value <= -1e300),
                speed: known(number("Speed").await, |value| value < 0.0),
                heading: known(number("Heading").await, |value| value < 0.0),
            },
        })
    }

    /// Runs a future on this thread until it finishes or `deadline` passes.
    /// zbus drives its own I/O; this thread only sleeps until woken.
    fn block_on_until<T>(future: impl Future<Output = T>, deadline: Instant) -> Option<T> {
        struct Unpark(std::thread::Thread);
        impl Wake for Unpark {
            fn wake(self: Arc<Self>) {
                self.0.unpark();
            }
        }
        let waker = Arc::new(Unpark(std::thread::current())).into();
        let mut context = Context::from_waker(&waker);
        let mut future = pin!(future);
        loop {
            if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
                return Some(value);
            }
            let left = deadline.checked_duration_since(Instant::now())?;
            std::thread::park_timeout(left);
        }
    }
}

/// CoreLocation, as on iOS. Its manager and delegate live on the main thread,
/// whose run loop delivers the callbacks; requests are sent there, and the
/// callbacks store the answer and wake Rust. `dx` writes the usage string from
/// `[permissions] location` into the `.app`'s `Info.plist`, without which macOS
/// refuses at once.
#[cfg(target_os = "macos")]
mod macos_location {
    use super::{Coordinates, LocationState, PermissionStatus, Position, PositionOptions};
    use crate::permissions::PermissionState;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{AllocAnyThread, MainThreadMarker, define_class, msg_send};
    use objc2_core_location::{
        CLAuthorizationStatus, CLLocation, CLLocationManager, CLLocationManagerDelegate,
        kCLLocationAccuracyBest, kCLLocationAccuracyHundredMeters,
    };
    use objc2_foundation::{NSArray, NSError, NSOperationQueue};
    use std::cell::{Cell, RefCell};
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
    use std::sync::{Mutex, PoisonError, mpsc};
    use std::time::Duration;

    static ANSWER: Mutex<Option<Result<Position, String>>> = Mutex::new(None);
    static LOCATING: AtomicU32 = AtomicU32::new(0);
    /// Which request is current, so a late timeout does not answer a newer one.
    static GENERATION: AtomicU64 = AtomicU64::new(0);

    thread_local! {
        /// Main thread only: the manager, and the delegate it holds weakly.
        static MANAGER: RefCell<Option<(Retained<CLLocationManager>, Retained<Delegate>)>> =
            const { RefCell::new(None) };
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "G3NativePluginsLocationDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl CLLocationManagerDelegate for Delegate {
            #[unsafe(method(locationManager:didUpdateLocations:))]
            fn did_update(&self, manager: &CLLocationManager, locations: &NSArray<CLLocation>) {
                if let Some(location) = locations.lastObject() {
                    unsafe { manager.stopUpdatingLocation() };
                    finish(Ok(fix(&location)));
                }
            }

            #[unsafe(method(locationManager:didFailWithError:))]
            fn did_fail(&self, manager: &CLLocationManager, error: &NSError) {
                // kCLErrorLocationUnknown: no fix yet, as just after location is
                // switched on. Keep looking until the request times out, rather
                // than failing a request that a second later would succeed.
                if error.code() == 0 {
                    if LOCATING.load(Ordering::SeqCst) != 0 {
                        unsafe { manager.startUpdatingLocation() };
                    }
                    return;
                }
                unsafe { manager.stopUpdatingLocation() };
                // kCLErrorDenied
                let message = if error.code() == 1 {
                    "Geolocation failed: location is off for this app (System Settings > Privacy & Security > Location Services)".to_string()
                } else {
                    format!("Geolocation failed: {}", error.localizedDescription())
                };
                finish(Err(message));
            }

            #[unsafe(method(locationManagerDidChangeAuthorization:))]
            fn did_change_authorization(&self, manager: &CLLocationManager) {
                // Also called once as the manager is made, undecided: not an answer.
                if unsafe { manager.authorizationStatus() } != CLAuthorizationStatus::NotDetermined
                {
                    crate::notify::wake("geolocation", "permissions");
                }
            }
        }
    );

    impl Delegate {
        fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(());
            unsafe { msg_send![super(this), init] }
        }
    }

    /// Runs `work` on the main thread with the manager, made on first use, and
    /// returns what it returns: at once when already there, else by waiting for
    /// the main queue.
    fn with_manager<R: Send + 'static>(
        work: impl FnOnce(&CLLocationManager) -> R + Send + 'static,
    ) -> Option<R> {
        let run = move |_: MainThreadMarker| {
            MANAGER.with_borrow_mut(|slot| {
                let (manager, _) = slot.get_or_insert_with(|| {
                    let manager = unsafe { CLLocationManager::new() };
                    let delegate = Delegate::new();
                    unsafe { manager.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
                    (manager, delegate)
                });
                work(manager)
            })
        };
        if let Some(main) = MainThreadMarker::new() {
            return Some(run(main));
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let job = Cell::new(Some((run, sender)));
        let block = RcBlock::new(move || {
            if let (Some((run, sender)), Some(main)) = (job.take(), MainThreadMarker::new()) {
                let _ = sender.send(run(main));
            }
        });
        // SAFETY: the block runs once, on the main queue, with what it owns.
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
        receiver.recv().ok()
    }

    fn finish(answer: Result<Position, String>) {
        if LOCATING.swap(0, Ordering::SeqCst) == 0 {
            return;
        }
        *ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
        crate::notify::wake("geolocation", "position");
    }

    fn fix(location: &CLLocation) -> Position {
        let coordinate = unsafe { location.coordinate() };
        let vertical = unsafe { location.verticalAccuracy() };
        let known = |value: f64| (value >= 0.0).then_some(value);
        Position {
            timestamp: (unsafe { location.timestamp() }.timeIntervalSince1970() * 1000.0) as u64,
            coords: Coordinates {
                latitude: coordinate.latitude,
                longitude: coordinate.longitude,
                accuracy: unsafe { location.horizontalAccuracy() },
                altitude_accuracy: known(vertical),
                altitude: known(vertical).map(|_| unsafe { location.altitude() }),
                speed: known(unsafe { location.speed() }),
                heading: known(unsafe { location.course() }),
            },
        }
    }

    fn state_of(status: CLAuthorizationStatus) -> PermissionState {
        match status {
            CLAuthorizationStatus::NotDetermined => PermissionState::Prompt,
            CLAuthorizationStatus::Denied | CLAuthorizationStatus::Restricted => {
                PermissionState::Denied
            }
            _ => PermissionState::Granted,
        }
    }

    pub(super) fn access() -> PermissionStatus {
        let state = with_manager(|manager| state_of(unsafe { manager.authorizationStatus() }))
            .unwrap_or(PermissionState::Prompt);
        PermissionStatus {
            location: state,
            coarse_location: state,
        }
    }

    pub(super) async fn request() -> Result<PermissionStatus, String> {
        let mut answered = crate::notify::listen("geolocation", "permissions");
        let asked = with_manager(|manager| {
            let undecided =
                unsafe { manager.authorizationStatus() } == CLAuthorizationStatus::NotDetermined;
            if undecided {
                unsafe { manager.requestWhenInUseAuthorization() };
            }
            undecided
        });
        if asked == Some(true) {
            answered.changed().await;
        }
        Ok(access())
    }

    pub(super) async fn position(options: PositionOptions) -> Result<Position, String> {
        crate::notify::request(
            "geolocation",
            "position",
            move || {
                *ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = None;
                let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
                LOCATING.store(1, Ordering::SeqCst);
                with_manager(move |manager| {
                    if let Some(last) = unsafe { manager.location() } {
                        let age = -unsafe { last.timestamp() }.timeIntervalSinceNow() * 1000.0;
                        if age <= f64::from(options.maximum_age) {
                            finish(Ok(fix(&last)));
                            return;
                        }
                    }
                    let accuracy = if options.enable_high_accuracy {
                        unsafe { kCLLocationAccuracyBest }
                    } else {
                        unsafe { kCLLocationAccuracyHundredMeters }
                    };
                    unsafe {
                        manager.setDesiredAccuracy(accuracy);
                        manager.requestLocation();
                    }
                })
                .ok_or_else(|| "The main thread did not answer".to_string())?;
                // A timer, not a poll: one sleep, then a timeout unless a
                // newer request or an answer came first.
                let timeout = Duration::from_millis(u64::from(options.timeout));
                std::thread::Builder::new()
                    .name("g3-geolocation".into())
                    .spawn(move || {
                        std::thread::sleep(timeout);
                        if GENERATION.load(Ordering::SeqCst) == generation {
                            finish(Err("Geolocation timed out".into()));
                            with_manager(|manager| unsafe { manager.stopUpdatingLocation() });
                        }
                    })
                    .map(|_| ())
                    .map_err(|error| format!("Failed to start a position request: {error}"))
            },
            || Ok(ANSWER.lock().unwrap_or_else(PoisonError::into_inner).take()),
        )
        .await?
    }

    pub(super) fn state() -> LocationState {
        if LOCATING.load(Ordering::SeqCst) > 0 {
            LocationState::Locating
        } else {
            LocationState::Idle
        }
    }
}

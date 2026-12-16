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
        .GetGeopositionAsyncWithAgeAndTimeout(ticks(options.maximum_age), ticks(options.timeout))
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

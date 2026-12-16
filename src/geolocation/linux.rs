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
    let (seconds, micros): (u64, u64) = location.get_property("Timestamp").await.map_err(failed)?;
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

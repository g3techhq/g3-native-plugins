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
            if unsafe { manager.authorizationStatus() } != CLAuthorizationStatus::NotDetermined {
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

//! An always-on location recorder: Android only, for now.

use crate::permissions::PermissionState;
use serde::{Deserialize, Serialize};

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module, and merge its manifest (the service, its receivers and
/// permissions). The calls go through [`crate::android_bridge`].
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/location_recorder")]
unsafe extern "Kotlin" {
    pub type LocationRecorderPlugin;
}

#[cfg(target_os = "android")]
const RECORDER_CLASS: &str = "net.g3tech.native_plugins.location_recorder.LocationRecorderPlugin";

/// The tables the recorder writes, in the SQLite file
/// [`RecorderConfig::database`] names. It only appends; an app reads them
/// with its own SQLite (write-ahead logging, so reading while it writes is
/// fine) and keeps what it derives in tables of its own. `PRAGMA
/// user_version` is the schema's version, `1`.
///
/// `point.provider` is `gps` for the fixes the recorder asked for, and
/// `passive:<provider>` for fixes other apps asked for. `event.kind` is one
/// of `service_start`, `service_stop`, `state_moving`, `state_still` (with
/// the reason in `detail`), `motion`, `safety_check`, `device_connected` and
/// `device_disconnected` (with `{"address","name"}` in `detail`, and
/// `"debug": true` for a faked one).
pub const SCHEMA: &str = "\
CREATE TABLE point (id INTEGER PRIMARY KEY, t_ms INTEGER NOT NULL, lat REAL NOT NULL, \
lon REAL NOT NULL, accuracy_m REAL, speed_mps REAL, bearing REAL, altitude_m REAL, \
provider TEXT NOT NULL);
CREATE TABLE event (id INTEGER PRIMARY KEY, t_ms INTEGER NOT NULL, kind TEXT NOT NULL, \
detail TEXT);";

/// How the recorder samples, and where it writes. Saved on the device, so a
/// restart after a reboot uses it too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecorderConfig {
    /// Absolute path of the SQLite file. Empty: `location-recorder.db` in
    /// the app's files directory.
    pub database: String,
    /// GPS interval while moving, in milliseconds.
    pub moving_interval_ms: u64,
    /// GPS interval for [`boost_for_ms`](Self::boost_for_ms) after a trigger
    /// device connects, to catch the start of a trip closely.
    pub boost_interval_ms: u64,
    /// How long the boost lasts, in milliseconds.
    pub boost_for_ms: u64,
    /// The recorder goes still when every fix for
    /// [`still_after_ms`](Self::still_after_ms) lies within this many meters
    /// of their centre, or when fixes stop coming for that long.
    pub still_radius_m: f64,
    /// See [`still_radius_m`](Self::still_radius_m).
    pub still_after_ms: u64,
    /// While still, a fix farther than this from where it settled starts
    /// moving again.
    pub depart_radius_m: f64,
    /// While still, how often to take one GPS fix anyway, in milliseconds.
    pub safety_check_ms: u64,
    /// How long that check waits for a fix.
    pub safety_fix_timeout_ms: u64,
    /// Fixes less accurate than this are recorded, but do not move the state.
    pub max_accuracy_m: f64,
    /// Bluetooth addresses (the car) whose connecting starts moving at once.
    /// Hearing them needs the `bluetooth-devices` feature's permission.
    pub trigger_devices: Vec<String>,
    /// The service's notification title.
    pub notification_title: String,
    /// The notification channel's name in the system settings.
    pub channel_name: String,
}

impl Default for RecorderConfig {
    fn default() -> Self {
        Self {
            database: String::new(),
            moving_interval_ms: 5_000,
            boost_interval_ms: 2_000,
            boost_for_ms: 60_000,
            still_radius_m: 75.0,
            still_after_ms: 300_000,
            depart_radius_m: 150.0,
            safety_check_ms: 1_200_000,
            safety_fix_timeout_ms: 60_000,
            max_accuracy_m: 50.0,
            trigger_devices: Vec::new(),
            notification_title: "Recording trips".into(),
            channel_name: "Trip recording".into(),
        }
    }
}

/// What the recorder needs, each asked for on its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecorderPermissions {
    /// Precise location.
    pub location: PermissionState,
    /// "Allow all the time", without which Android stops a recorder that
    /// starts in the background (after a reboot).
    pub background_location: PermissionState,
    /// The service's notification (Android 13+).
    pub notifications: PermissionState,
    /// Exempt from battery optimisation, which aggressive OEM battery
    /// managers otherwise use to kill the recorder.
    pub battery_unrestricted: bool,
}

/// One of [`RecorderPermissions`], to ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecorderPermission {
    /// Precise location: the system prompt.
    Location,
    /// "Allow all the time": a settings page, once precise location is granted.
    BackgroundLocation,
    /// The notification permission.
    Notifications,
    /// The system dialog exempting the app from battery optimisation.
    BatteryUnrestricted,
}

impl RecorderPermission {
    #[cfg_attr(not(target_os = "android"), expect(dead_code, reason = "Android only"))]
    fn name(self) -> &'static str {
        match self {
            Self::Location => "location",
            Self::BackgroundLocation => "backgroundLocation",
            Self::Notifications => "notifications",
            Self::BatteryUnrestricted => "batteryUnrestricted",
        }
    }
}

/// What the recorder is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecorderState {
    /// Not running.
    #[default]
    Off,
    /// GPS on, sampling.
    Moving,
    /// GPS off, waiting for motion.
    Still,
}

/// The latest fix the recorder wrote.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedFix {
    /// Milliseconds since the Unix epoch.
    pub timestamp: u64,
    /// Latitude in decimal degrees.
    pub latitude: f64,
    /// Longitude in decimal degrees.
    pub longitude: f64,
    /// Radius of uncertainty in meters, where reported.
    pub accuracy: Option<f64>,
    /// As in the `point.provider` column.
    pub provider: String,
}

/// The recorder's status.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecorderStatus {
    /// Whether recording is turned on (it restarts after a reboot).
    pub enabled: bool,
    /// What it is doing now.
    pub state: RecorderState,
    /// When it entered [`state`](Self::state), in milliseconds since the epoch.
    pub since: Option<u64>,
    /// Rows in the `point` table.
    pub points: u64,
    /// The SQLite file.
    pub database: Option<String>,
    /// The latest fix, since the service started.
    pub last_fix: Option<RecordedFix>,
    /// Why it is not recording, when it tried and could not.
    pub error: Option<String>,
}

/// Records the device's location all day, with the app closed, into a
/// SQLite file the app reads ([`SCHEMA`]).
///
/// A foreground service of type `location` behind a quiet notification. It
/// uses the GPS and the passive provider only, never the `network` provider,
/// which on a phone with Google services sends Wi-Fi and cell scans to
/// Google. Still, the GPS is off: the significant-motion sensor, a trigger
/// device (the car) connecting, a passive fix far away or a periodic check
/// wakes it. Once on, it stays on (restarting after a reboot or an update)
/// until [`stop`](Self::stop).
///
/// ```rust,ignore
/// let recorder = LocationRecorder;
/// for permission in [RecorderPermission::Location, RecorderPermission::BackgroundLocation] {
///     recorder.request_permission(permission).await?;
/// }
/// recorder.start(&RecorderConfig::default())?;
/// loop {
///     let status = recorder.next_status().await?;
///     println!("{:?}, {} points", status.state, status.points);
/// }
/// ```
///
/// Android only: elsewhere [`is_supported`](Self::is_supported) is `false`,
/// calls answer `Err`, and [`next_status`](Self::next_status) never yields.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocationRecorder;

#[cfg(target_os = "android")]
static PLUGIN: crate::native::Shared<crate::android_bridge::AndroidPlugin> =
    crate::native::Shared::new();

#[cfg(target_os = "android")]
fn plugin() -> Result<&'static crate::android_bridge::AndroidPlugin, String> {
    PLUGIN.get(|| crate::android_bridge::AndroidPlugin::new(RECORDER_CLASS))
}

#[cfg(not(target_os = "android"))]
const UNSUPPORTED: &str = "The location recorder is only available on Android.";

impl LocationRecorder {
    /// A handle on the process-wide plugin, made on first use.
    pub const fn new() -> Self {
        Self
    }

    /// Whether this platform has the recorder: Android only.
    pub const fn is_supported(&self) -> bool {
        cfg!(target_os = "android")
    }

    /// What is granted now. Answers at once.
    pub fn check_permissions(&self) -> Result<RecorderPermissions, String> {
        #[cfg(target_os = "android")]
        {
            let json = plugin()?
                .call_string("checkPermissionsFromRust")?
                .ok_or_else(|| "Recorder permissions were not reported".to_string())?;
            serde_json::from_str(&json)
                .map_err(|error| format!("Failed to read recorder permissions: {error}"))
        }
        #[cfg(not(target_os = "android"))]
        Err(UNSUPPORTED.into())
    }

    /// Ask for one permission, and answer once the user is back.
    pub async fn request_permission(
        &self,
        permission: RecorderPermission,
    ) -> Result<RecorderPermissions, String> {
        #[cfg(target_os = "android")]
        {
            let mut answered = crate::notify::listen("location_recorder", "permissions");
            plugin()?.call_unit_str("requestPermissionFromRust", permission.name())?;
            answered.changed().await;
            self.check_permissions()
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = permission;
            Err(UNSUPPORTED.into())
        }
    }

    /// Turn recording on with `config`, or restart it with a new one.
    pub fn start(&self, config: &RecorderConfig) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            let json = serde_json::to_string(config)
                .map_err(|error| format!("Failed to encode recorder config: {error}"))?;
            plugin()?.call_unit_str("startFromRust", &json)
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = config;
            Err(UNSUPPORTED.into())
        }
    }

    /// Turn recording off. It stays off after a reboot. Rows are kept.
    pub fn stop(&self) -> Result<(), String> {
        #[cfg(target_os = "android")]
        return plugin()?.call_unit("stopFromRust");
        #[cfg(not(target_os = "android"))]
        Err(UNSUPPORTED.into())
    }

    /// The recorder's status now.
    pub fn status(&self) -> Result<RecorderStatus, String> {
        #[cfg(target_os = "android")]
        {
            let json = plugin()?
                .call_string("statusFromRust")?
                .ok_or_else(|| "Recorder status was not reported".to_string())?;
            serde_json::from_str(&json)
                .map_err(|error| format!("Failed to read recorder status: {error}"))
        }
        #[cfg(not(target_os = "android"))]
        Err(UNSUPPORTED.into())
    }

    /// The status, the next time it changes (a fix, a state change, an
    /// error). Never yields where the recorder is unsupported.
    pub async fn next_status(&self) -> Result<RecorderStatus, String> {
        #[cfg(target_os = "android")]
        {
            let mut changed = crate::notify::listen("location_recorder", "status");
            plugin()?;
            changed.changed().await;
            self.status()
        }
        #[cfg(not(target_os = "android"))]
        std::future::pending().await
    }
}

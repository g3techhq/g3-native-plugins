//! The phone's paired Bluetooth devices: Android only, for now.

use crate::permissions::PermissionState;
use serde::{Deserialize, Serialize};

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module and merge its manifest. The calls go through
/// [`crate::android_bridge`].
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/bluetooth_devices")]
unsafe extern "Kotlin" {
    pub type BluetoothDevicesPlugin;
}

#[cfg(target_os = "android")]
const BLUETOOTH_CLASS: &str = "net.g3tech.native_plugins.bluetooth_devices.BluetoothDevicesPlugin";

/// A device paired with the phone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BondedDevice {
    /// Its address, upper case (`AA:BB:CC:DD:EE:FF`): what
    /// [`RecorderConfig::trigger_devices`](crate::RecorderConfig) takes.
    pub address: String,
    /// Its name, where the system knows one.
    pub name: Option<String>,
}

/// The phone's paired Bluetooth devices, so an app can let the user pick one
/// (a car for the location recorder), and the permission reading them needs
/// (`BLUETOOTH_CONNECT` on Android 12+).
///
/// ```rust,ignore
/// if BluetoothDevices.request_permission().await? == PermissionState::Granted {
///     for device in BluetoothDevices.bonded_devices()? {
///         println!("{} {:?}", device.address, device.name);
///     }
/// }
/// ```
///
/// Android only: elsewhere [`is_supported`](Self::is_supported) is `false`
/// and calls answer `Err`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BluetoothDevices;

#[cfg(target_os = "android")]
static PLUGIN: crate::native::Shared<crate::android_bridge::AndroidPlugin> =
    crate::native::Shared::new();

#[cfg(target_os = "android")]
fn plugin() -> Result<&'static crate::android_bridge::AndroidPlugin, String> {
    PLUGIN.get(|| crate::android_bridge::AndroidPlugin::new(BLUETOOTH_CLASS))
}

#[cfg(not(target_os = "android"))]
const UNSUPPORTED: &str = "Bluetooth devices are only available on Android.";

impl BluetoothDevices {
    /// A handle on the process-wide plugin, made on first use.
    pub const fn new() -> Self {
        Self
    }

    /// Whether this platform has it: Android only.
    pub const fn is_supported(&self) -> bool {
        cfg!(target_os = "android")
    }

    /// Whether the app may read paired devices. Answers at once.
    pub fn check_permission(&self) -> Result<PermissionState, String> {
        #[cfg(target_os = "android")]
        {
            let state = plugin()?
                .call_string("checkPermissionFromRust")?
                .ok_or_else(|| "Bluetooth permission was not reported".to_string())?;
            serde_json::from_value(serde_json::Value::String(state))
                .map_err(|error| format!("Failed to read Bluetooth permission: {error}"))
        }
        #[cfg(not(target_os = "android"))]
        Err(UNSUPPORTED.into())
    }

    /// Show the system prompt, and answer with the state once the user has.
    pub async fn request_permission(&self) -> Result<PermissionState, String> {
        #[cfg(target_os = "android")]
        {
            let mut answered = crate::notify::listen("bluetooth_devices", "permission");
            plugin()?.call_unit("requestPermissionFromRust")?;
            answered.changed().await;
            self.check_permission()
        }
        #[cfg(not(target_os = "android"))]
        Err(UNSUPPORTED.into())
    }

    /// The paired devices.
    pub fn bonded_devices(&self) -> Result<Vec<BondedDevice>, String> {
        #[cfg(target_os = "android")]
        {
            let json = plugin()?
                .call_string("bondedDevicesFromRust")?
                .ok_or_else(|| "Bonded devices were not reported".to_string())?;
            let value: serde_json::Value = serde_json::from_str(&json)
                .map_err(|error| format!("Failed to read bonded devices: {error}"))?;
            if let Some(error) = value.get("error").and_then(|error| error.as_str()) {
                return Err(error.to_string());
            }
            serde_json::from_value(value)
                .map_err(|error| format!("Failed to read bonded devices: {error}"))
        }
        #[cfg(not(target_os = "android"))]
        Err(UNSUPPORTED.into())
    }
}

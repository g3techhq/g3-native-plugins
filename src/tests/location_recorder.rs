//! The location recorder and Bluetooth devices: method names, notify kinds,
//! the database schema and the JSON shapes, on both sides of the bridge.

use super::production_source;

const RUST: &str = include_str!("../location_recorder.rs");
const PLUGIN: &str = include_str!(
    "../android/location_recorder/src/main/kotlin/net/g3tech/native_plugins/location_recorder/LocationRecorderPlugin.kt"
);
const SERVICE: &str = include_str!(
    "../android/location_recorder/src/main/kotlin/net/g3tech/native_plugins/location_recorder/RecorderService.kt"
);
const STORE: &str = include_str!(
    "../android/location_recorder/src/main/kotlin/net/g3tech/native_plugins/location_recorder/RecorderStore.kt"
);
const CONFIG: &str = include_str!(
    "../android/location_recorder/src/main/kotlin/net/g3tech/native_plugins/location_recorder/RecorderConfig.kt"
);
const STATUS: &str = include_str!(
    "../android/location_recorder/src/main/kotlin/net/g3tech/native_plugins/location_recorder/RecorderStatus.kt"
);
const TRACKER: &str = include_str!(
    "../android/location_recorder/src/main/kotlin/net/g3tech/native_plugins/location_recorder/Tracker.kt"
);
const MANIFEST: &str = include_str!("../android/location_recorder/src/main/AndroidManifest.xml");
const GRADLE: &str = include_str!("../android/location_recorder/build.gradle.kts");
const BLUETOOTH_RUST: &str = include_str!("../bluetooth_devices.rs");
const BLUETOOTH_PLUGIN: &str = include_str!(
    "../android/bluetooth_devices/src/main/kotlin/net/g3tech/native_plugins/bluetooth_devices/BluetoothDevicesPlugin.kt"
);

#[test]
fn every_method_rust_calls_exists_in_kotlin() {
    let rust = production_source(RUST);
    for method in [
        "checkPermissionsFromRust",
        "requestPermissionFromRust",
        "startFromRust",
        "stopFromRust",
        "statusFromRust",
    ] {
        assert!(rust.contains(&format!("\"{method}\"")), "{method}");
        assert!(PLUGIN.contains(&format!("fun {method}(")), "{method}");
    }
    let bluetooth = production_source(BLUETOOTH_RUST);
    for method in [
        "checkPermissionFromRust",
        "requestPermissionFromRust",
        "bondedDevicesFromRust",
    ] {
        assert!(bluetooth.contains(&format!("\"{method}\"")), "{method}");
        assert!(
            BLUETOOTH_PLUGIN.contains(&format!("fun {method}(")),
            "{method}"
        );
    }
}

#[test]
fn rust_waits_on_the_kinds_kotlin_notifies() {
    let rust = production_source(RUST);
    assert!(PLUGIN.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(PLUGIN.contains("private const val PLUGIN = \"location_recorder\""));
    assert!(rust.contains("listen(\"location_recorder\", \"permissions\")"));
    assert!(rust.contains("listen(\"location_recorder\", \"status\")"));
    assert!(PLUGIN.contains("notify(\"permissions\")"));
    assert!(SERVICE.contains("LocationRecorderPlugin.notify(\"status\")"));
    let bluetooth = production_source(BLUETOOTH_RUST);
    assert!(BLUETOOTH_PLUGIN.contains("private const val PLUGIN = \"bluetooth_devices\""));
    assert!(bluetooth.contains("listen(\"bluetooth_devices\", \"permission\")"));
    assert!(BLUETOOTH_PLUGIN.contains("notify(\"permission\")"));
}

#[test]
fn permission_names_match() {
    for name in [
        "location",
        "backgroundLocation",
        "notifications",
        "batteryUnrestricted",
    ] {
        assert!(RUST.contains(&format!("=> \"{name}\"")), "{name}");
        assert!(PLUGIN.contains(&format!("\"{name}\"")), "{name}");
    }
}

/// Every column the documented schema names is one Kotlin creates, and the
/// other way round, so an app reading by `SCHEMA` reads what is there.
#[test]
fn the_documented_schema_is_the_one_kotlin_creates() {
    let rust = production_source(RUST);
    let schema = rust
        .split("pub const SCHEMA: &str = \"")
        .nth(1)
        .expect("SCHEMA")
        .split("\";")
        .next()
        .expect("end");
    for table in ["point", "event"] {
        let documented = columns(schema, &format!("CREATE TABLE {table} ("));
        let created = columns(STORE, &format!("CREATE TABLE IF NOT EXISTS {table} ("));
        assert_eq!(documented, created, "{table}");
    }
    for kind in [
        "service_start",
        "service_stop",
        "state_moving",
        "state_still",
        "motion",
        "safety_check",
        "device_connected",
        "device_disconnected",
    ] {
        assert!(
            rust.contains(&format!("`{kind}`")),
            "{kind} is undocumented"
        );
        assert!(
            TRACKER.contains(&format!("\"{kind}\"")),
            "{kind} is never written"
        );
    }
}

/// The column names of the `CREATE TABLE` starting at `start`, from either
/// source's spelling of it.
fn columns(source: &str, start: &str) -> Vec<String> {
    let body = source
        .split(start)
        .nth(1)
        .unwrap_or_else(|| panic!("{start}"));
    let body = body
        .split(")\"")
        .next()
        .expect("end")
        .split(");")
        .next()
        .expect("end");
    body.split(',')
        .map(|column| column.replace(['"', '+', '\\', '\n'], " "))
        .filter_map(|column| column.split_whitespace().next().map(str::to_owned))
        .collect()
}

#[test]
fn config_and_status_fields_match() {
    for field in [
        "database",
        "movingIntervalMs",
        "boostIntervalMs",
        "boostForMs",
        "stillRadiusM",
        "stillAfterMs",
        "departRadiusM",
        "safetyCheckMs",
        "safetyFixTimeoutMs",
        "maxAccuracyM",
        "triggerDevices",
        "notificationTitle",
        "channelName",
    ] {
        assert!(CONFIG.contains(&format!("\"{field}\"")), "config {field}");
    }
    for field in ["state", "since", "points", "database", "error", "lastFix"] {
        assert!(
            STATUS.contains(&format!(".put(\"{field}\"")),
            "status {field}"
        );
    }
    assert!(PLUGIN.contains(".put(\"enabled\""));
    for state in ["\"off\"", "\"moving\"", "\"still\""] {
        assert!(STATUS.contains(state), "{state}");
    }
    for field in ["timestamp", "latitude", "longitude", "accuracy", "provider"] {
        assert!(
            TRACKER.contains(&format!(".put(\"{field}\"")),
            "fix {field}"
        );
    }
}

/// Private by construction: never Google's network location, never Play
/// Services, and a location-type service with background location declared.
#[test]
fn the_recorder_never_uses_network_location_or_play_services() {
    for source in [SERVICE, TRACKER, PLUGIN, GRADLE] {
        assert!(!source.contains("NETWORK_PROVIDER"));
        assert!(!source.contains("FUSED_PROVIDER"));
        assert!(!source.contains("com.google.android.gms"));
    }
    assert!(SERVICE.contains("LocationManager.GPS_PROVIDER"));
    assert!(SERVICE.contains("LocationManager.PASSIVE_PROVIDER"));
    assert!(MANIFEST.contains("android:foregroundServiceType=\"location\""));
    assert!(MANIFEST.contains("ACCESS_BACKGROUND_LOCATION"));
    assert!(MANIFEST.contains("FOREGROUND_SERVICE_LOCATION"));
    // The fake car broadcast exists only in debuggable builds.
    assert!(SERVICE.contains("ApplicationInfo.FLAG_DEBUGGABLE"));
}

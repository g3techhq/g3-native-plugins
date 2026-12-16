use super::production_source;

#[test]
fn geolocation_awaits_its_fix_rather_than_blocking_or_polling() {
    let source = production_source(include_str!("../geolocation.rs"));
    let kotlin = include_str!(
        "../android/geolocation/src/main/kotlin/dev/dioxus/g3_native_plugins/geolocation/GeolocationPlugin.kt",
    );
    let swift = include_str!("../ios/Sources/GeolocationPlugin.swift");
    let gradle = include_str!("../android/geolocation/build.gradle.kts");
    assert!(source.contains(
        "pub async fn current_position(&self, options: PositionOptions) -> Result<Position, String>"
    ));
    assert!(source.contains("pub async fn request_permissions(&self)"));
    assert!(!source.contains("pub fn poll_position"));
    assert!(source.contains("pub fn check_permissions"));
    // The native side wakes the future: a fix, and a permission answer.
    assert!(kotlin.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(kotlin.contains("notify(\"position\")"));
    assert!(kotlin.contains("notify(\"permissions\")"));
    assert!(swift.contains("RustNotify.send(\"geolocation\", \"position\")"));
    assert!(swift.contains("RustNotify.send(\"geolocation\", \"permissions\")"));
    assert!(swift.contains("public func setNotifyFromRust(_ address: UInt64)"));
    assert!(source.contains("setNotifyFromRust(&created, crate::notify::swift_address())"));
    assert!(source.contains("pub struct Position"));
    assert!(source.contains("pub struct Coordinates"));
    // The reference example blocks the caller on both platforms; this one
    // must not, because the call arrives on a Dioxus effect thread.
    assert!(!kotlin.contains("CountDownLatch"));
    assert!(!swift.contains("DispatchSemaphore"));
    assert!(!swift.contains("RunLoop.current.run"));
    // A library does not get to force Play Services on its consumers, so
    // no dependency may name the coordinate the fused provider ships under.
    assert!(!gradle.contains("com.google.android.gms"));
    assert!(!kotlin.contains("com.google.android.gms"));
    assert!(kotlin.contains("LocationManager"));
    assert!(kotlin.contains("requestLocationUpdates"));
    assert!(kotlin.contains("prompt-with-rationale"));
    assert!(swift.contains("CLLocationManagerDelegate"));
    assert!(swift.contains("manager.requestLocation()"));
    assert!(swift.contains("locationManagerDidChangeAuthorization"));
    // Negative CoreLocation accuracies mean invalid, not precise.
    assert!(swift.contains("location.verticalAccuracy >= 0"));
    // "No fix yet" keeps looking until the timeout instead of failing, and
    // the updates that does it stop when the request settles.
    assert!(swift.contains("(error as? CLError)?.code == .locationUnknown"));
    assert!(swift.contains("manager.startUpdatingLocation()"));
    assert!(swift.contains("manager?.stopUpdatingLocation()"));
    assert!(source.contains("if error.code() == 0 {"));
    assert!(source.contains("manager.startUpdatingLocation()"));
    assert_eq!(source.matches("manager.stopUpdatingLocation()").count(), 3);
}

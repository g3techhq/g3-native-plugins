use super::production_source;

#[test]
fn camera_microphone_leaves_the_webview_permission_bridge_to_wry() {
    let source = production_source(include_str!("../camera_microphone.rs"));
    let kotlin = include_str!(
        "../android/camera_microphone/src/main/kotlin/dev/dioxus/g3_native_plugins/camera_microphone/CameraMicrophonePlugin.kt",
    );
    let swift = include_str!("../ios/Sources/CameraMicrophonePlugin.swift");
    assert!(source.contains("pub fn check_permissions(&self)"));
    assert!(source.contains("pub fn open_settings(&self)"));
    assert!(source.contains("pub struct CapturePermissions"));
    // A request waits for the user's answer, which the native side
    // notifies rather than Rust polling for it.
    assert!(
        source.contains("pub async fn request_camera(&self) -> Result<CapturePermissions, String>")
    );
    assert!(
        source.contains(
            "pub async fn request_microphone(&self) -> Result<CapturePermissions, String>"
        )
    );
    assert!(
        source.contains("#[derive(Debug, Clone, Copy, Default)]\npub struct CameraMicrophone;")
    );
    assert!(source.contains("crate::notify::listen(\"camera_microphone\", \"permissions\")"));
    assert!(kotlin.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(kotlin.contains("private const val PLUGIN = \"camera_microphone\""));
    assert!(kotlin.contains("notify(\"permissions\")"));
    assert!(swift.contains("RustNotify.send(\"camera_microphone\", \"permissions\")"));
    assert!(swift.contains("public func setNotifyFromRust(_ address: UInt64)"));
    assert!(source.contains("setNotifyFromRust(&created, crate::notify::swift_address())"));
    // wry already answers the WebView's own permission callbacks. Taking
    // either delegate over would break its file chooser and JS dialogs, so
    // neither native side may install one. The prose above each plugin says
    // as much, so these look for the code, not the words.
    assert!(!kotlin.contains("setWebChromeClient"));
    assert!(!kotlin.contains("override fun onPermissionRequest"));
    assert!(!swift.contains("uiDelegate ="));
    assert!(!swift.contains("func webView("));
    // What is left is the part the page cannot reach.
    assert!(kotlin.contains("ACTION_APPLICATION_DETAILS_SETTINGS"));
    assert!(kotlin.contains("shouldShowRequestPermissionRationale"));
    assert!(swift.contains("openSettingsURLString"));
    assert!(swift.contains("AVCaptureDevice.authorizationStatus"));
    assert!(swift.contains("AVCaptureDevice.requestAccess"));
    // A .playback session has no input, so a shared session needs moving.
    assert!(swift.contains("playAndRecord"));
    assert!(swift.contains("defaultToSpeaker"));
}

#[test]
fn permission_state_is_shared_rather_than_duplicated_per_plugin() {
    // Both plugins glob-export at the crate root, so a second definition
    // would collide there rather than merely repeating itself.
    let permissions = include_str!("../permissions.rs");
    let geolocation = production_source(include_str!("../geolocation.rs"));
    let capture = production_source(include_str!("../camera_microphone.rs"));
    assert!(permissions.contains("pub enum PermissionState"));
    assert!(!geolocation.contains("pub enum PermissionState"));
    assert!(!capture.contains("pub enum PermissionState"));
    assert!(geolocation.contains("use crate::permissions::PermissionState;"));
    assert!(capture.contains("use crate::permissions::PermissionState;"));
}

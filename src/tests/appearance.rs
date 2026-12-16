use super::production_source;

#[test]
fn appearance_asks_the_system_not_the_activity_theme() {
    let source = production_source(include_str!("../appearance.rs"));
    let kotlin = include_str!(
        "../android/appearance/src/main/kotlin/dev/dioxus/g3_native_plugins/appearance/AppearancePlugin.kt",
    );
    let gradle = include_str!("../android/appearance/build.gradle.kts");
    assert!(source.contains("#[manganis::ffi(\"src/android/appearance\")]"));
    assert!(source.contains("call_string(\"isDarkFromRust\")"));
    // The Activity's own configuration follows its (light) theme.
    assert!(kotlin.contains("Resources.getSystem().configuration.uiMode"));
    assert!(kotlin.contains("fun isDarkFromRust(): String"));
    assert!(gradle.contains("namespace = \"dev.dioxus.g3_native_plugins.appearance\""));
    // A switch between light and dark notifies Rust, once per process.
    assert!(kotlin.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(kotlin.contains("activity.application.registerComponentCallbacks"));
    assert!(kotlin.contains("notify(\"dark\")"));

    // iOS answers from the scene's interface style, and wakes the same
    // `("appearance", "dark")` waiter when it flips.
    let swift = include_str!("../ios/Sources/AppearancePlugin.swift");
    assert!(source.contains("pub fn isDarkFromRust(this: &AppearancePlugin) -> Option<String>;"));
    assert!(source.contains("setNotifyFromRust(&created, crate::notify::swift_address())"));
    assert!(swift.contains("@objc(AppearancePlugin)"));
    assert!(swift.contains("public func isDarkFromRust() -> String?"));
    assert!(swift.contains("public func setNotifyFromRust(_ address: UInt64)"));
    assert!(swift.contains("RustNotify.send(\"appearance\", \"dark\")"));
    assert!(source.contains("crate::notify::listen(\"appearance\", \"dark\")"));
}

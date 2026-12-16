use super::production_source;

#[test]
fn updater_installs_nothing_unsigned_and_keeps_decisions_in_rust() {
    let engine = production_source(include_str!("../updater/engine.rs"));
    let updater = production_source(include_str!("../updater/mod.rs"));
    let android = production_source(include_str!("../updater/android.rs"));
    let ios = production_source(include_str!("../updater/ios.rs"));
    let kotlin = include_str!(
        "../android/updater/src/main/kotlin/dev/dioxus/g3_native_plugins/updater/UpdaterPlugin.kt",
    );
    let installer = include_str!(
        "../android/updater_install/src/main/kotlin/dev/dioxus/g3_native_plugins/updater_install/UpdaterInstallPlugin.kt",
    );
    let manifest = include_str!("../android/updater/src/main/AndroidManifest.xml");
    let install_manifest = include_str!("../android/updater_install/src/main/AndroidManifest.xml");
    let swift = include_str!("../ios/Sources/UpdaterPlugin.swift");
    let gradle = include_str!("../android/updater/build.gradle.kts");
    // Every download is checked before it is returned, and a failure
    // deletes it; the install step only ever sees a returned path.
    let verified = engine
        .find("release::verify_file(&config.pubkey, signature, &destination)")
        .expect("the download is verified");
    let returned = engine.find("Ok(destination)").unwrap();
    assert!(verified < returned);
    assert!(engine.contains("The release gives no signature for this build"));
    assert!(updater.contains("let Some(url) = platform::Native::download_url(&candidate)?"));
    // Network and installing happen off the Dioxus thread.
    assert!(updater.contains("std::thread::Builder::new()"));
    // Every state change wakes whatever follows the state, and the
    // system installer's answer is notified from Kotlin, not polled.
    assert!(
        updater.contains("pub async fn state_changed(&self, seen: &UpdaterState) -> UpdaterState")
    );
    assert!(updater.contains("pub fn state(&self) -> UpdaterState"));
    assert!(updater.contains("crate::notify::wake(\"updater\", \"state\")"));
    assert!(updater.contains("crate::notify::listen(\"updater\", \"state\")"));
    assert!(updater.contains("#[derive(Debug, Clone, Copy, Default)]\npub struct Updater;"));
    assert!(installer.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(installer.contains("private const val PLUGIN = \"updater\""));
    assert!(installer.contains("notify(\"state\")"));
    // The Rust ↔ Kotlin calls, by name, in the module that has each.
    for method in [
        "dataDirectoryFromRust",
        "downloadFromRust",
        "openUrlFromRust",
    ] {
        assert!(android.contains(&format!("\"{method}\"")), "{method}");
        assert!(kotlin.contains(&format!("fun {method}(")), "{method}");
    }
    for method in [
        "canInstallFromRust",
        "openInstallSettingsFromRust",
        "installFromRust",
        "installStatusFromRust",
    ] {
        assert!(android.contains(&format!("\"{method}\"")), "{method}");
        assert!(installer.contains(&format!("fun {method}(")), "{method}");
    }
    assert!(android.contains("format!(\"{}.part\""));
    assert!(kotlin.contains("File(destination.path + \".part\")"));
    assert!(kotlin.contains("File(destination.path + \".length\")"));
    assert!(installer.contains("USER_ACTION_NOT_REQUIRED"));
    assert!(installer.contains("STATUS_PENDING_USER_ACTION"));
    assert!(installer.contains("\"aborted\""));
    assert!(android.contains("\"aborted\" => Some(UpdaterState::Ready"));
    // A Play build gets the updater without the install permission: only
    // the separate module, behind `updater-install`, declares it.
    assert!(!manifest.contains("REQUEST_INSTALL_PACKAGES"));
    assert!(install_manifest.contains("android.permission.REQUEST_INSTALL_PACKAGES"));
    assert!(install_manifest.contains("android.permission.UPDATE_PACKAGES_WITHOUT_USER_ACTION"));
    let gated = android
        .find("#[cfg(feature = \"updater-install\")]\nmod install_module")
        .expect("the installer module is behind updater-install");
    let declared = android
        .find("#[manganis::ffi(\"src/android/updater_install\")]")
        .unwrap();
    assert!(gated < declared);
    assert!(!kotlin.contains("PackageInstaller"));
    // The Rust ↔ Swift calls, by name.
    for method in [
        "dataDirectoryFromRust",
        "downloadFromRust",
        "openUrlFromRust",
    ] {
        assert!(ios.contains(&format!("pub fn {method}(")), "{method}");
        assert!(
            swift.contains(&format!("public func {method}(")),
            "{method}"
        );
    }
    // The native sides move bytes: no verification there to drift.
    assert!(!kotlin.contains("MessageDigest"));
    assert!(!swift.contains("CryptoKit"));
    // A half-written file never sits where a finished one belongs.
    assert!(kotlin.contains("partial.renameTo(destination)"));
    assert!(!gradle.contains("implementation("));
    assert!(!kotlin.contains(" error("));
}

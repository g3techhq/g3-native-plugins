use super::{
    CLIPBOARD, DEEP_LINKS, FILE_SHARING, GEOLOCATION, NOTIFICATIONS, STORAGE, jni_classes,
    production_source, rust_source_declaring,
};

#[test]
fn android_plugins_resolve_classes_through_the_app_loader() {
    // Learned the hard way on a device: JNI's FindClass resolves against
    // the calling thread's loader, and a thread attached from native code
    // gets the system loader, which has never heard of the app's classes.
    // The macro's generated bindings use FindClass, so every Android call
    // here goes through the bridge instead, which asks the Activity.
    let bridge = include_str!("../android_bridge.rs");
    assert!(bridge.contains("getClassLoader"));
    assert!(bridge.contains("loadClass"));
    // On the Dioxus fork `ndk_context` holds the Application, and Android
    // can recreate the Activity: plugins are built with the current
    // Activity and rebuilt when it changes.
    assert!(bridge.contains("manganis::android::with_activity"));
    assert!(bridge.contains("is_same_object"));
    assert!(!bridge.contains(".context()"));
    for source in [
        include_str!("../auth.rs"),
        include_str!("../back_button.rs"),
        include_str!("../biometrics/mod.rs"),
        include_str!("../bluetooth_devices.rs"),
        include_str!("../camera_microphone.rs"),
        CLIPBOARD,
        DEEP_LINKS,
        include_str!("../external_url.rs"),
        FILE_SHARING,
        GEOLOCATION,
        include_str!("../haptics.rs"),
        include_str!("../in_app_purchases.rs"),
        include_str!("../location_recorder.rs"),
        include_str!("../media.rs"),
        NOTIFICATIONS,
        include_str!("../push_notifications.rs"),
        STORAGE,
        include_str!("../updater/android.rs"),
    ] {
        let production = production_source(source);
        assert!(!production.contains("android_context()"));
        let android = production
            .split("unsafe extern \"Kotlin\" {")
            .nth(1)
            .expect("each plugin declares a Kotlin block")
            .split('}')
            .next()
            .expect("the Kotlin block should be closed");
        // Only the type, so `dx` still builds the module. A function
        // declared here would generate a FindClass binding and crash the
        // moment a Dioxus effect called it.
        assert!(
            !android.contains("pub fn "),
            "a Kotlin block still declares functions: {android}",
        );
        assert!(production.contains("crate::android_bridge::AndroidPlugin"));
    }
}

/// No Java or Kotlin code references a plugin class: the Rust side loads it
/// by name, so R8 sees it as dead code. Without a keep rule it is stripped
/// or renamed out of a consuming app's *release* build only, and the
/// failure is a `loadClass` error on a device, not a broken build.
#[test]
fn every_jni_loaded_class_has_an_r8_keep_rule() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut modules = 0;
    for entry in std::fs::read_dir(root.join("src/android")).expect("Android modules") {
        let directory = entry.expect("module entry").path();
        if !directory.is_dir() {
            continue;
        }
        let module = directory
            .file_name()
            .and_then(|name| name.to_str())
            .expect("module name")
            .to_owned();
        // A module that only contributes its manifest: nothing loads its
        // marker class, so there is no class to keep.
        if MANIFEST_ONLY.contains(&module.as_str()) {
            assert!(rust_source_declaring(&root.join("src"), &module).is_some());
            modules += 1;
            continue;
        }
        // Whichever Rust file declares the module, and of the classes it
        // names, those in the module's own package (the updater's file
        // names both of its modules' classes).
        let source = rust_source_declaring(&root.join("src"), &module)
            .unwrap_or_else(|| panic!("{module} has no Rust source declaring it"));
        let rules = std::fs::read_to_string(directory.join("consumer-rules.pro"))
            .unwrap_or_else(|error| panic!("{module} ships no consumer-rules.pro: {error}"));
        let package = format!("net.g3tech.native_plugins.{module}.");
        let classes: Vec<String> = jni_classes(production_source(&source))
            .into_iter()
            .filter(|class| class.starts_with(&package))
            .collect();
        assert!(
            !classes.is_empty(),
            "{module} names no plugin class, so this test cannot check its keep rule",
        );
        for class in classes {
            let package = class.rsplit_once('.').expect("qualified class").0;
            // The class by name, or a wildcard over its package.
            let kept = rules.contains(&format!("-keep class {class} "))
                || rules.contains(&format!("-keep class {package}.** "));
            assert!(
                kept,
                "src/android/{module}/consumer-rules.pro keeps no rule for {class}, so R8 \
                 can strip it from a consuming app's release build",
            );
        }
        modules += 1;
    }
    assert_eq!(modules, 23, "a plugin module was added or removed");
}

/// Android modules with no class Rust loads: `notifications_foreground`
/// declares a service (in the notifications module) and its permissions.
const MANIFEST_ONLY: &[&str] = &["notifications_foreground"];

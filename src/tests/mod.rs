//! Source tests for the contracts between the Rust side and the Kotlin and
//! Swift sides (event names, method names, message shapes), which no build
//! on one platform checks.

mod android;
mod appearance;
mod auth;
mod back_button;
mod biometrics;
mod camera_microphone;
mod clipboard;
mod deep_links;
#[cfg(feature = "file-sharing")]
mod file_sharing;
mod geolocation;
mod handles;
mod haptics;
mod hosted;
mod in_app_purchases;
mod ios;
mod location_recorder;
mod media;
mod notifications;
mod storage;
mod updater;

// Plugins split into a folder, each as one source: its files joined, `mod.rs`
// last so that `production_source` drops only the tests at its end
// (`notifications/windows.rs`, which has its own, is left out).
const GEOLOCATION: &str = concat!(
    include_str!("../geolocation/web.rs"),
    include_str!("../geolocation/windows.rs"),
    include_str!("../geolocation/linux.rs"),
    include_str!("../geolocation/macos.rs"),
    include_str!("../geolocation/mod.rs"),
);
const NOTIFICATIONS: &str = concat!(
    include_str!("../notifications/local.rs"),
    include_str!("../notifications/web.rs"),
    include_str!("../notifications/desktop.rs"),
    include_str!("../notifications/macos.rs"),
    include_str!("../notifications/mod.rs"),
);
const DEEP_LINKS: &str = concat!(
    include_str!("../deep_links/macos.rs"),
    include_str!("../deep_links/desktop.rs"),
    include_str!("../deep_links/mod.rs"),
);
const STORAGE: &str = concat!(
    include_str!("../storage/mobile.rs"),
    include_str!("../storage/web.rs"),
    include_str!("../storage/mod.rs"),
);
const FILE_SHARING: &str = concat!(
    include_str!("../file_sharing/web.rs"),
    include_str!("../file_sharing/name.rs"),
    include_str!("../file_sharing/native.rs"),
    include_str!("../file_sharing/turn.rs"),
    include_str!("../file_sharing/mod.rs"),
);
const CLIPBOARD: &str = concat!(
    include_str!("../clipboard/web.rs"),
    include_str!("../clipboard/windows_share.rs"),
    include_str!("../clipboard/mod.rs"),
);

fn production_source(source: &str) -> &str {
    source
        .split("#[cfg(test)]")
        .next()
        .expect("source should split before tests")
}

/// The classes named in a module's Rust source, which the bridge resolves
/// through `loadClass` at run time.
fn jni_classes(source: &str) -> Vec<String> {
    const PREFIX: &str = "net.g3tech.native_plugins.";
    let mut found: Vec<String> = Vec::new();
    for (index, _) in source.match_indices(PREFIX) {
        let tail = &source[index..];
        let end = tail
            .find(|character: char| {
                !(character.is_ascii_alphanumeric() || character == '.' || character == '_')
            })
            .unwrap_or(tail.len());
        let name = tail[..end].trim_end_matches('.').to_owned();
        // The class names only, not a package namespace or an intent action.
        if name.split('.').count() == 5 && name.ends_with("Plugin") && !found.contains(&name) {
            found.push(name);
        }
    }
    found
}

/// The `.rs` file under `directory` that declares the Kotlin module.
fn rust_source_declaring(directory: &std::path::Path, module: &str) -> Option<String> {
    let declaration = format!("manganis::ffi(\"src/android/{module}\")");
    for entry in std::fs::read_dir(directory).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = rust_source_declaring(&path, module) {
                return Some(found);
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let source = std::fs::read_to_string(&path).ok()?;
            if source.contains(&declaration) {
                return Some(source);
            }
        }
    }
    None
}

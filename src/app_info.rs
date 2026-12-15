//! Installed native package metadata, independent of over-the-air content.
use serde::{Deserialize, Serialize};

/// Version and build from the installed package, not Cargo.toml.
///
/// | Platform | `identifier` | `version` | `build` |
/// | --- | --- | --- | --- |
/// | Android | application ID | `versionName` | `longVersionCode` |
/// | iOS, macOS | `CFBundleIdentifier` | `CFBundleShortVersionString` | `CFBundleVersion` |
/// | Windows | the executable's name | `ProductVersion` | `FileVersion` |
/// | Linux (Snap) | `SNAP_NAME` | `SNAP_VERSION` | `SNAP_REVISION` |
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    /// Bundle identifier, Android application ID, Windows executable name, or
    /// snap name.
    pub identifier: String,
    /// The version people see.
    pub version: String,
    /// The build number, preserved as text.
    pub build: String,
}

#[cfg(target_os = "android")]
#[manganis::ffi("src/android/app_info")]
unsafe extern "Kotlin" {
    pub type AppInfoPlugin;
}

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type AppInfoPlugin;

    pub fn appInfoFromRust(this: &AppInfoPlugin) -> Option<String>;
}

#[cfg(any(target_os = "android", target_os = "ios", test))]
fn decode(value: &str) -> Result<AppInfo, String> {
    let info: AppInfo = serde_json::from_str(value).map_err(|_| "Invalid native app metadata")?;
    checked(info)
}

#[cfg(any(target_os = "android", target_os = "ios", desktop, test))]
fn checked(info: AppInfo) -> Result<AppInfo, String> {
    if [&info.identifier, &info.version, &info.build]
        .iter()
        .any(|value| value.is_empty() || value.len() > 255)
    {
        return Err("Incomplete native app metadata".into());
    }
    Ok(info)
}

/// Read the installed package metadata. A hosted page gets its host's, from the
/// snapshot it loaded with.
///
/// - **Android and iOS**: the installed package's.
/// - **macOS**: the `Info.plist` of the `.app` the executable runs from;
///   `None` outside one (`cargo run`).
/// - **Windows**: the version resource `dx bundle` writes into the executable;
///   `None` without one (`cargo run`).
/// - **Linux**: the snap's, inside a Snap; `None` otherwise, since a `.deb`,
///   `.rpm` or AppImage records nothing the app can read back.
/// - **Web**: `None`. Nothing is installed; the page is whatever the server
///   sent, and its version is the app's own business.
///
/// No provider context or permission request is needed. Never substitute a
/// content-bundle version for this result when deciding whether a store update
/// is required.
pub fn installed_app_info() -> Result<Option<AppInfo>, String> {
    #[cfg(target_os = "android")]
    {
        let plugin = crate::android_bridge::AndroidPlugin::new(
            "dev.dioxus.g3_native_plugins.app_info.AppInfoPlugin",
        )?;
        let value = plugin
            .call_string("appInfoFromRust")?
            .ok_or("Native metadata unavailable")?;
        decode(&value).map(Some)
    }

    #[cfg(target_os = "ios")]
    {
        let plugin = AppInfoPlugin::new().map_err(|_| "App metadata bridge unavailable")?;
        let value = appInfoFromRust(&plugin)?.ok_or("Native metadata unavailable")?;
        decode(&value).map(Some)
    }

    #[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
    return Ok(
        crate::hosted::page::value("app_info").and_then(|info| serde_json::from_value(info).ok())
    );

    #[cfg(desktop)]
    return desktop::read();

    #[cfg(not(any(
        target_os = "android",
        target_os = "ios",
        desktop,
        all(feature = "hosted-page", target_arch = "wasm32")
    )))]
    {
        Ok(None)
    }
}

#[cfg(all(desktop, windows))]
mod desktop {
    use super::{AppInfo, checked};
    use std::ffi::c_void;
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::core::{HSTRING, PCWSTR};

    /// The executable's version resource, which `dx bundle` writes from
    /// `bundle.version` (or the crate's) and `bundle.file_version`.
    pub(super) fn read() -> Result<Option<AppInfo>, String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        from_executable(&exe)
    }

    pub(super) fn from_executable(exe: &std::path::Path) -> Result<Option<AppInfo>, String> {
        let identifier = exe
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let path = HSTRING::from(exe.as_os_str());
        let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
        if size == 0 {
            return Ok(None);
        }
        let mut block = vec![0u8; size as usize];
        unsafe { GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()) }
            .map_err(|error| format!("Could not read the version resource: {error}"))?;
        let Some([language, code_page]) = translation(&block) else {
            return Ok(None);
        };
        let field = |name: &str| {
            string(
                &block,
                &format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\{name}"),
            )
        };
        let (Some(version), Some(build)) = (field("ProductVersion"), field("FileVersion")) else {
            return Ok(None);
        };
        checked(AppInfo {
            identifier,
            version,
            build,
        })
        .map(Some)
    }

    fn query(block: &[u8], path: &str) -> Option<(*const c_void, u32)> {
        let path = HSTRING::from(path);
        let mut value: *mut c_void = std::ptr::null_mut();
        let mut length = 0u32;
        let found = unsafe {
            VerQueryValueW(
                block.as_ptr().cast(),
                PCWSTR(path.as_ptr()),
                &mut value,
                &mut length,
            )
        };
        (found.as_bool() && !value.is_null() && length > 0).then_some((value.cast_const(), length))
    }

    /// The first language and code page the resource has strings for.
    fn translation(block: &[u8]) -> Option<[u16; 2]> {
        let (value, length) = query(block, "\\VarFileInfo\\Translation")?;
        (length >= 4).then(|| unsafe { std::ptr::read_unaligned(value.cast::<[u16; 2]>()) })
    }

    fn string(block: &[u8], path: &str) -> Option<String> {
        let (value, length) = query(block, path)?;
        // `length` counts UTF-16 units, the terminating NUL among them.
        let units = unsafe { std::slice::from_raw_parts(value.cast::<u16>(), length as usize) };
        let text = String::from_utf16_lossy(units);
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_string())
    }
}

#[cfg(all(desktop, target_os = "macos"))]
mod desktop {
    use super::{AppInfo, checked};

    /// The `Info.plist` of the `.app` this executable runs from, as `dx bundle`
    /// writes it: `<App>.app/Contents/MacOS/<exe>`.
    pub(super) fn read() -> Result<Option<AppInfo>, String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let Some(contents) = exe.parent().and_then(|macos| macos.parent()) else {
            return Ok(None);
        };
        let plist = contents.join("Info.plist");
        if contents.file_name().is_none_or(|name| name != "Contents") || !plist.is_file() {
            return Ok(None);
        }
        let value = plist::Value::from_file(&plist)
            .map_err(|error| format!("Could not read Info.plist: {error}"))?;
        let dictionary = value
            .as_dictionary()
            .ok_or("Info.plist is not a dictionary")?;
        let field = |key: &str| {
            dictionary
                .get(key)
                .and_then(plist::Value::as_string)
                .unwrap_or_default()
                .to_string()
        };
        checked(AppInfo {
            identifier: field("CFBundleIdentifier"),
            version: field("CFBundleShortVersionString"),
            build: field("CFBundleVersion"),
        })
        .map(Some)
    }
}

#[cfg(all(desktop, not(any(windows, target_os = "macos"))))]
mod desktop {
    use super::{AppInfo, checked};

    /// Snap sets these for the app it runs. Flatpak, AppImage and distribution
    /// packages leave nothing to read back.
    pub(super) fn read() -> Result<Option<AppInfo>, String> {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let (Some(identifier), Some(version), Some(build)) =
            (var("SNAP_NAME"), var("SNAP_VERSION"), var("SNAP_REVISION"))
        else {
            return Ok(None);
        };
        checked(AppInfo {
            identifier,
            version,
            build,
        })
        .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_native_builds_without_semver_assumptions() {
        let value =
            decode(r#"{"identifier":"net.g3tech.app","version":"1.2","build":"4294967297"}"#)
                .unwrap();
        assert_eq!(value.build, "4294967297");
        assert!(decode(r#"{"identifier":"net.g3tech.app","version":"1.2","build":""}"#).is_err());
    }

    #[test]
    fn bridge_contracts_match_both_platforms() {
        let kotlin = include_str!(
            "android/app_info/src/main/kotlin/dev/dioxus/g3_native_plugins/app_info/AppInfoPlugin.kt"
        );
        let swift = include_str!("ios/Sources/AppInfoPlugin.swift");
        for source in [kotlin, swift] {
            for key in ["identifier", "version", "build", "appInfoFromRust"] {
                assert!(source.contains(key));
            }
        }
        assert!(kotlin.contains("longVersionCode"));
        assert!(swift.contains("CFBundleShortVersionString"));
        assert!(swift.contains("CFBundleVersion"));
    }

    #[cfg(all(desktop, windows))]
    #[test]
    fn reads_a_windows_version_resource() {
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let notepad = std::path::Path::new(&windows).join(r"System32\notepad.exe");
        let info = desktop::from_executable(&notepad)
            .unwrap()
            .expect("notepad has a version");
        assert_eq!(info.identifier, "notepad");
        assert!(
            info.version
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit()),
            "{info:?}"
        );
        assert!(info.build.contains('.'), "{info:?}");
        // A test binary has no version resource.
        assert_eq!(installed_app_info(), Ok(None));
    }
}

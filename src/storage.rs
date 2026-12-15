/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. The calls go through [`crate::android_bridge`] instead,
/// because the macro's own bindings resolve classes against the calling
/// thread's loader and Dioxus does not call from a thread that has one.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/storage")]
unsafe extern "Kotlin" {
    pub type StoragePlugin;
}

#[cfg(target_os = "android")]
const STORAGE_CLASS: &str = "dev.dioxus.g3_native_plugins.storage.StoragePlugin";

#[cfg(target_os = "android")]
type StorageHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type StorageHandle = StoragePlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type StoragePlugin;

    pub fn getFromRust(this: &StoragePlugin, key: String) -> Option<String>;

    pub fn setFromRust(this: &StoragePlugin, entryJson: String) -> Option<String>;

    pub fn removeFromRust(this: &StoragePlugin, key: String) -> Option<String>;

    pub fn clearFromRust(this: &StoragePlugin) -> Option<String>;

    pub fn keysFromRust(this: &StoragePlugin) -> Option<String>;
}

/// Key-value storage that survives restarts, encrypted where the platform can.
///
/// Named `KeyValueStore` rather than `Storage` because `dioxus::prelude` already
/// exports a `Storage` trait. An app doing `use dioxus::prelude::*;` alongside
/// `use g3_native_plugins::*;` would otherwise find the name ambiguous and fail
/// to compile, which is a poor greeting from a plugin crate.
///
/// Values are held by the platform's own secret store: the Keychain on iOS, and
/// on Android AES-GCM under a key the hardware-backed Keystore will not hand
/// out. On Windows, macOS and Linux, values in a file of the app's, encrypted
/// with a key the system keeps (Credential Manager, the Keychain, the
/// desktop's Secret Service such as GNOME Keyring or KWallet); see
/// `storage_desktop`. `localStorage` on the web, which is **not** encrypted and
/// is readable by any script on the origin — see below.
///
/// ```rust,ignore
/// let storage = use_context::<NativePlugins>().storage;
///
/// storage.set("session", &token)?;
/// if let Some(token) = storage.get("session")? {
///     // Use it.
/// }
/// storage.remove("session")?;
/// ```
///
/// Unlike most plugins here these calls are synchronous, because every store
/// is: a Keychain lookup and a `SharedPreferences` read are ordinary in-process
/// work, and there is nothing to wait for.
///
/// Every handle reads the same store; on Android and iOS the native object
/// behind it is made on first use and kept for the life of the process.
///
/// # What is and is not protected
///
/// **Key names are stored in the clear** on both platforms, and only values are
/// encrypted. Name a key `session` rather than putting anything meaningful in
/// the name itself.
///
/// **The web build offers no confidentiality at all.** `localStorage` is plain
/// text on disk and readable by any script running on the origin. It is here so
/// one call site works everywhere, not because it is equivalent. Anything that
/// would matter if it leaked does not belong in a web build of this.
///
/// On iOS the Keychain entry is written with `kSecAttrAccessibleAfterFirstUnlock`,
/// so it survives a reboot and is readable in the background once the user has
/// unlocked the device at least once, but never while it has never been
/// unlocked.
///
/// # Without a key store, an error
///
/// Every other plugin here compiles to an inert no-op where a platform is not
/// implemented, because nothing happening is an acceptable outcome for a share
/// sheet or a back gesture. It is not acceptable for a store: a `set` that
/// silently discarded and a `get` that always returned `None` would look like a
/// working cache and lose data. So a Linux session with no Secret Service
/// running (a server, a bare window manager), and the BSDs, report an error
/// from every call instead.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyValueStore;

impl KeyValueStore {
    /// Construct without touching the platform; the store opens on first use.
    ///
    /// Public, unlike most plugins here, so an app can read its configuration
    /// before `dioxus::launch`, when there is no context to hold a
    /// [`crate::NativePlugins`] yet.
    pub const fn new() -> Self {
        Self
    }

    /// Whether values are stored: Android, iOS, Windows, macOS, Linux (under
    /// the desktop's Secret Service) and a browser (`localStorage`, **not
    /// encrypted**).
    pub const fn is_supported(&self) -> bool {
        cfg!(any(
            target_arch = "wasm32",
            target_os = "android",
            target_os = "ios",
            windows,
            target_os = "macos",
            target_os = "linux"
        ))
    }

    /// Open the store, creating its encryption key if this is the first run.
    /// Nothing to open on the web.
    pub fn prepare(&self) -> Result<(), String> {
        backend::prepare()
    }

    /// Read a value, or `None` if nothing is stored under `key`.
    pub fn get(&self, key: &str) -> Result<Option<String>, String> {
        backend::get(key)
    }

    /// Write a value, replacing whatever was under `key`. Not encrypted on the
    /// web: see the type documentation.
    pub fn set(&self, key: &str, value: &str) -> Result<(), String> {
        backend::set(key, value)
    }

    /// Commit an encrypted native value before reporting success.
    ///
    /// Android waits for `SharedPreferences.commit` and reports a failed disk
    /// write; iOS uses the synchronous Keychain result. Use this for small retry
    /// checkpoints before acknowledging external work. It can block the caller.
    /// The web returns an error; this method never writes browser storage.
    /// Windows and macOS write the file as [`Self::set`] does, which is
    /// already a committed write.
    pub fn set_durable(&self, key: &str, value: &str) -> Result<(), String> {
        backend::set_durable(key, value)
    }

    /// Delete a value. Removing a key that is not there is not an error.
    pub fn remove(&self, key: &str) -> Result<(), String> {
        backend::remove(key)
    }

    /// Delete an encrypted native value and wait for the platform write result.
    /// Android uses a synchronous preferences commit; iOS uses Keychain deletion.
    /// Use for cleanup checkpoints whose success must survive process restart.
    /// The web returns an error, as for [`Self::set_durable`].
    pub fn remove_durable(&self, key: &str) -> Result<(), String> {
        backend::remove_durable(key)
    }

    /// Delete everything this app stored.
    ///
    /// Scoped to this app: it cannot reach another app's Keychain items or
    /// preferences. On iOS it removes only entries written through this plugin,
    /// not Keychain items the app put there by other means. On the web it
    /// clears `localStorage` for the whole origin. On Windows and macOS the
    /// key stays with the system for the next value.
    pub fn clear(&self) -> Result<(), String> {
        backend::clear()
    }

    /// Every key currently stored, in no particular order.
    pub fn keys(&self) -> Result<Vec<String>, String> {
        backend::keys()
    }

    /// Whether anything is stored under `key`.
    pub fn contains(&self, key: &str) -> Result<bool, String> {
        backend::contains(key)
    }
}

/// Deletes everything the app stored through [`KeyValueStore`]: the call to
/// make when the user deletes their account, after the server has.
///
/// Needs no [`crate::NativePlugins`] context, so it works from the handler that
/// confirms the deletion, from a sign-out path, or before `dioxus::launch`. It
/// is [`KeyValueStore::clear`] on a fresh store:
///
/// - **iOS:** removes this plugin's Keychain items. Do this on deletion: iOS
///   keeps Keychain items after the app itself is deleted, so a reinstall
///   would otherwise find the old values.
/// - **Android:** removes the encrypted preferences.
/// - **Web:** clears `localStorage` for the whole origin, including anything
///   other code on the page put there.
/// - **Windows and macOS:** empties the app's storage file.
/// - **Server and other targets:** `Ok(())`; nothing is stored there.
pub fn clear_storage() -> Result<(), String> {
    #[cfg(any(
        target_arch = "wasm32",
        target_os = "android",
        target_os = "ios",
        target_os = "macos",
        windows
    ))]
    return KeyValueStore::new().clear();

    #[cfg(not(any(
        target_arch = "wasm32",
        target_os = "android",
        target_os = "ios",
        target_os = "macos",
        windows
    )))]
    Ok(())
}

/// The Keychain on iOS, Keystore-sealed preferences on Android.
#[cfg(any(target_os = "android", target_os = "ios"))]
mod backend {
    use super::StorageHandle;
    #[cfg(target_os = "ios")]
    use super::{clearFromRust, getFromRust, keysFromRust, removeFromRust, setFromRust};

    static PLUGIN: crate::native::Shared<StorageHandle> = crate::native::Shared::new();

    fn plugin() -> Result<&'static StorageHandle, String> {
        PLUGIN.get(|| {
            #[cfg(target_os = "android")]
            return StorageHandle::new(super::STORAGE_CLASS);

            #[cfg(target_os = "ios")]
            super::StoragePlugin::new()
                .map_err(|error| format!("Failed to create StoragePlugin: {error:?}"))
        })
    }

    pub(super) fn prepare() -> Result<(), String> {
        plugin().map(|_| ())
    }

    pub(super) fn get(key: &str) -> Result<Option<String>, String> {
        let plugin = plugin()?;

        #[cfg(target_os = "android")]
        let raw = plugin.call_string_str("getFromRust", key)?;

        #[cfg(target_os = "ios")]
        let raw = getFromRust(plugin, key.to_string())?;
        let Some(raw) = raw else {
            return Ok(None);
        };
        unwrap_result(&raw).map(Some)
    }

    pub(super) fn set(key: &str, value: &str) -> Result<(), String> {
        let plugin = plugin()?;

        #[cfg(target_os = "android")]
        return check(plugin.call_string_str_str("setFromRust", key, value)?);

        #[cfg(target_os = "ios")]
        {
            let entry = serde_json::to_string(&serde_json::json!({
                "key": key,
                "value": value,
            }))
            .map_err(|error| format!("Failed to encode storage entry: {error}"))?;
            check(setFromRust(plugin, entry)?)
        }
    }

    pub(super) fn set_durable(key: &str, value: &str) -> Result<(), String> {
        #[cfg(target_os = "android")]
        return check(plugin()?.call_string_str_str("setDurableFromRust", key, value)?);

        // The Keychain write is synchronous already.
        #[cfg(target_os = "ios")]
        set(key, value)
    }

    pub(super) fn remove(key: &str) -> Result<(), String> {
        let plugin = plugin()?;

        #[cfg(target_os = "android")]
        return check(plugin.call_string_str("removeFromRust", key)?);

        #[cfg(target_os = "ios")]
        return check(removeFromRust(plugin, key.to_string())?);
    }

    pub(super) fn remove_durable(key: &str) -> Result<(), String> {
        #[cfg(target_os = "android")]
        return check(plugin()?.call_string_str("removeDurableFromRust", key)?);

        #[cfg(target_os = "ios")]
        remove(key)
    }

    pub(super) fn clear() -> Result<(), String> {
        let plugin = plugin()?;

        #[cfg(target_os = "android")]
        return check(plugin.call_string("clearFromRust")?);

        #[cfg(target_os = "ios")]
        return check(clearFromRust(plugin)?);
    }

    pub(super) fn keys() -> Result<Vec<String>, String> {
        let plugin = plugin()?;

        #[cfg(target_os = "android")]
        let reported = plugin.call_string("keysFromRust")?;

        #[cfg(target_os = "ios")]
        let reported = keysFromRust(plugin)?;
        let raw = reported.ok_or_else(|| "The store did not report its keys".to_string())?;
        let value: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|error| format!("Failed to read stored keys: {error}"))?;
        if let Some(error) = value.get("error").and_then(|error| error.as_str()) {
            return Err(error.to_string());
        }
        serde_json::from_value(value)
            .map_err(|error| format!("Failed to read stored keys: {error}"))
    }

    pub(super) fn contains(key: &str) -> Result<bool, String> {
        Ok(get(key)?.is_some())
    }

    /// The native side answers with the value itself, or with a JSON object
    /// carrying `error`. A stored value that happens to look like that object
    /// is still returned as a value: only a failure produces one.
    fn unwrap_result(raw: &str) -> Result<String, String> {
        if let Some(error) = error_in(raw) {
            return Err(error);
        }
        Ok(raw.to_string())
    }

    fn check(raw: Option<String>) -> Result<(), String> {
        match raw.as_deref().and_then(error_in) {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn error_in(raw: &str) -> Option<String> {
        if !raw.starts_with('{') {
            return None;
        }
        serde_json::from_str::<serde_json::Value>(raw)
            .ok()?
            .get("error")?
            .as_str()
            .map(str::to_string)
    }
}

/// `localStorage`, which encrypts nothing: see [`KeyValueStore`].
#[cfg(target_arch = "wasm32")]
mod backend {
    fn store() -> Result<web_sys::Storage, String> {
        web_sys::window()
            .ok_or_else(|| "Window is not available".to_string())?
            .local_storage()
            .map_err(|_| "Local storage is not available".to_string())?
            .ok_or_else(|| "Local storage is disabled".to_string())
    }

    /// `localStorage` needs no setting up.
    pub(super) fn prepare() -> Result<(), String> {
        Ok(())
    }

    pub(super) fn get(key: &str) -> Result<Option<String>, String> {
        store()?
            .get_item(key)
            .map_err(|_| "Unable to read from local storage".to_string())
    }

    pub(super) fn set(key: &str, value: &str) -> Result<(), String> {
        store()?
            .set_item(key, value)
            // Browsers throw here when the origin's quota is full, and in
            // private modes that refuse storage outright.
            .map_err(|_| "Unable to write to local storage".to_string())
    }

    /// Committed encrypted checkpoints require a native store.
    pub(super) fn set_durable(_key: &str, _value: &str) -> Result<(), String> {
        Err("Committed encrypted storage requires iOS or Android".to_string())
    }

    pub(super) fn remove(key: &str) -> Result<(), String> {
        store()?
            .remove_item(key)
            .map_err(|_| "Unable to remove from local storage".to_string())
    }

    pub(super) fn remove_durable(_key: &str) -> Result<(), String> {
        Err("Committed encrypted storage requires iOS or Android".to_string())
    }

    pub(super) fn clear() -> Result<(), String> {
        store()?
            .clear()
            .map_err(|_| "Unable to clear local storage".to_string())
    }

    pub(super) fn keys() -> Result<Vec<String>, String> {
        let store = store()?;
        let length = store
            .length()
            .map_err(|_| "Unable to read local storage".to_string())?;
        let mut keys = Vec::new();
        for index in 0..length {
            if let Ok(Some(key)) = store.key(index) {
                keys.push(key);
            }
        }
        Ok(keys)
    }

    pub(super) fn contains(key: &str) -> Result<bool, String> {
        Ok(get(key)?.is_some())
    }
}

/// The encrypted file `storage_desktop` keeps.
#[cfg(all(desktop, any(windows, target_os = "macos", target_os = "linux")))]
mod backend {
    pub(super) use crate::storage_desktop::{clear, get, keys, remove, set};

    /// Makes the app's key on the first run.
    pub(super) fn prepare() -> Result<(), String> {
        keys().map(|_| ())
    }

    /// The file is written whole and renamed into place on every `set`, so
    /// that is already a committed write.
    pub(super) fn set_durable(key: &str, value: &str) -> Result<(), String> {
        set(key, value)
    }

    pub(super) fn remove_durable(key: &str) -> Result<(), String> {
        remove(key)
    }

    pub(super) fn contains(key: &str) -> Result<bool, String> {
        Ok(keys()?.iter().any(|stored| stored == key))
    }
}

/// No store yet (the BSDs): every call says so rather than pretending to work.
#[cfg(all(desktop, not(any(windows, target_os = "macos", target_os = "linux"))))]
mod backend {
    fn unimplemented<T>() -> Result<T, String> {
        Err("Secure storage is not implemented on this system".to_string())
    }

    pub(super) fn prepare() -> Result<(), String> {
        unimplemented()
    }

    /// An error rather than `None`, which would read as "nothing stored" and
    /// hide the fact that nothing can be stored.
    pub(super) fn get(_key: &str) -> Result<Option<String>, String> {
        unimplemented()
    }

    /// An error rather than silently discarding the value.
    pub(super) fn set(_key: &str, _value: &str) -> Result<(), String> {
        unimplemented()
    }

    pub(super) fn set_durable(_key: &str, _value: &str) -> Result<(), String> {
        unimplemented()
    }

    pub(super) fn remove(_key: &str) -> Result<(), String> {
        unimplemented()
    }

    pub(super) fn remove_durable(_key: &str) -> Result<(), String> {
        unimplemented()
    }

    pub(super) fn clear() -> Result<(), String> {
        unimplemented()
    }

    pub(super) fn keys() -> Result<Vec<String>, String> {
        unimplemented()
    }

    pub(super) fn contains(_key: &str) -> Result<bool, String> {
        unimplemented()
    }
}

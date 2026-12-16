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
    serde_json::from_value(value).map_err(|error| format!("Failed to read stored keys: {error}"))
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

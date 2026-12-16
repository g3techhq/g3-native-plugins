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

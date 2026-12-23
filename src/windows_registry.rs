//! What the app tells Windows about itself: the links it opens, and the name
//! its notifications go by.

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
use windows::core::HSTRING;

/// Sets a string value under this user's registry, making its key if needed.
pub(crate) fn set_value(key: &str, name: &str, value: &str) -> Result<(), String> {
    let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the data is the NUL-terminated UTF-16 value, `wide.len() * 2`
    // bytes long; the key is created if it does not exist.
    let set = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_SZ.0,
            Some(wide.as_ptr().cast()),
            (wide.len() * 2) as u32,
        )
    };
    if set.is_err() {
        return Err(format!("Could not register {key}: {set:?}"));
    }
    Ok(())
}

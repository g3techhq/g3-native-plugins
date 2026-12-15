//! The key-value store on Windows, macOS and Linux, built like Android's: the
//! values in a file of the app's, each encrypted with AES-256-GCM, under a key
//! the operating system keeps (Windows Credential Manager, the macOS Keychain,
//! the Secret Service on Linux). The file alone reveals nothing; the key never
//! leaves the system's store.
//!
//! The file is `<local data>/<app>/g3-storage.json`, where `<app>` is the
//! executable's name: `%LOCALAPPDATA%\tawny\` for `tawny.exe`.

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use aes_gcm::{
    Aes256Gcm, Key, Nonce,
    aead::{Aead, AeadCore, KeyInit, OsRng},
};

/// One process reads and writes the file at a time, whole.
static FILE: Mutex<()> = Mutex::new(());

const SERVICE: &str = "g3-native-plugins";

fn app_name() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    exe.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .ok_or_else(|| "The app has no name to keep its storage under".to_string())
}

fn file() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir().ok_or("This system has no local data folder")?;
    Ok(base.join(app_name()?).join("g3-storage.json"))
}

/// The app's key, made on first use and kept by the system.
fn cipher() -> Result<Aes256Gcm, String> {
    let entry = keyring::Entry::new(SERVICE, &format!("{}/storage-key", app_name()?))
        .map_err(|error| format!("The system key store is unavailable: {error}"))?;
    let key = match entry.get_password() {
        Ok(hex) => decode(&hex).ok_or("The stored key is damaged")?,
        Err(keyring::Error::NoEntry) => {
            let key = Aes256Gcm::generate_key(OsRng);
            entry
                .set_password(&encode(&key))
                .map_err(|error| format!("Could not keep the storage key: {error}"))?;
            key.to_vec()
        }
        Err(error) => return Err(format!("Could not read the storage key: {error}")),
    };
    if key.len() != 32 {
        return Err("The stored key is damaged".into());
    }
    Ok(Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key)))
}

fn read() -> Result<BTreeMap<String, String>, String> {
    match std::fs::read(file()?) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(error.to_string()),
    }
}

/// Replace the file, through a temporary one so a crash never leaves half of it.
fn write(values: &BTreeMap<String, String>) -> Result<(), String> {
    let path = file()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    let temporary = path.with_extension("json.new");
    let json = serde_json::to_vec(values).map_err(|error| error.to_string())?;
    std::fs::write(&temporary, json).map_err(|error| error.to_string())?;
    std::fs::rename(&temporary, &path).map_err(|error| error.to_string())
}

pub(crate) fn get(key: &str) -> Result<Option<String>, String> {
    let _file = FILE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(sealed) = read()?.remove(key) else {
        return Ok(None);
    };
    let sealed = decode(&sealed).ok_or("A stored value is damaged")?;
    if sealed.len() < 12 {
        return Err("A stored value is damaged".into());
    }
    let (nonce, ciphertext) = sealed.split_at(12);
    let plain = cipher()?
        .decrypt(Nonce::from_slice(nonce), ciphertext)
        .map_err(|_| "A stored value could not be decrypted".to_string())?;
    String::from_utf8(plain)
        .map(Some)
        .map_err(|error| error.to_string())
}

pub(crate) fn set(key: &str, value: &str) -> Result<(), String> {
    let _file = FILE.lock().unwrap_or_else(PoisonError::into_inner);
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let ciphertext = cipher()?
        .encrypt(&nonce, value.as_bytes())
        .map_err(|_| "The value could not be encrypted".to_string())?;
    let mut sealed = nonce.to_vec();
    sealed.extend_from_slice(&ciphertext);
    let mut values = read()?;
    values.insert(key.to_string(), encode(&sealed));
    write(&values)
}

pub(crate) fn remove(key: &str) -> Result<(), String> {
    let _file = FILE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut values = read()?;
    if values.remove(key).is_some() {
        write(&values)?;
    }
    Ok(())
}

pub(crate) fn clear() -> Result<(), String> {
    let _file = FILE.lock().unwrap_or_else(PoisonError::into_inner);
    write(&BTreeMap::new())
}

pub(crate) fn keys() -> Result<Vec<String>, String> {
    let _file = FILE.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(read()?.into_keys().collect())
}

fn encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn decode(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn hex_round_trips() {
        let bytes = [0u8, 1, 127, 128, 255];
        assert_eq!(super::decode(&super::encode(&bytes)).unwrap(), bytes);
        assert!(super::decode("abc").is_none());
        assert!(super::decode("zz").is_none());
    }

    /// Writes to the real system key store and data folder, under the test
    /// binary's name; run by hand.
    #[test]
    #[ignore = "uses the system key store"]
    fn values_round_trip() {
        super::set("g3-test", "a value").unwrap();
        assert_eq!(super::get("g3-test").unwrap().as_deref(), Some("a value"));
        assert!(super::keys().unwrap().contains(&"g3-test".to_string()));
        super::remove("g3-test").unwrap();
        assert_eq!(super::get("g3-test").unwrap(), None);
    }
}

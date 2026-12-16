use super::production_source;

#[test]
fn storage_encrypts_values_and_refuses_to_pretend_on_desktop() {
    let source = production_source(include_str!("../storage.rs"));
    let kotlin = include_str!(
        "../android/storage/src/main/kotlin/dev/dioxus/g3_native_plugins/storage/StoragePlugin.kt",
    );
    let swift = include_str!("../ios/Sources/StoragePlugin.swift");
    let gradle = include_str!("../android/storage/build.gradle.kts");
    assert!(source.contains("pub fn get(&self, key: &str)"));
    assert!(source.contains("pub fn set(&self, key: &str, value: &str)"));
    assert!(source.contains("pub fn set_durable(&self, key: &str, value: &str)"));
    assert!(source.contains("call_string_str_str(\"setDurableFromRust\", key, value)"));
    assert!(source.contains("Committed encrypted storage requires iOS or Android"));
    assert!(kotlin.contains("fun setDurableFromRust(key: String, value: String)"));
    let durable = kotlin
        .split("fun setDurableFromRust")
        .nth(1)
        .unwrap()
        .split("fun removeFromRust")
        .next()
        .unwrap();
    assert!(durable.contains("seal(value)).commit()"));
    assert!(!durable.contains(".apply()"));
    assert!(durable.contains("else errorJson("));
    assert!(source.contains("pub fn remove_durable(&self, key: &str)"));
    assert!(source.contains("call_string_str(\"removeDurableFromRust\", key)"));
    let removal = kotlin
        .split("fun removeDurableFromRust")
        .nth(1)
        .unwrap()
        .split("fun clearFromRust")
        .next()
        .unwrap();
    assert!(removal.contains("remove(key).commit()"));
    assert!(!removal.contains(".apply()"));
    assert!(removal.contains("else errorJson("));
    assert!(removal.contains("catch (_: Exception)"));
    assert!(source.contains("pub fn keys(&self)"));
    // Public so an app can read configuration before `dioxus::launch`.
    assert!(source.contains("pub const fn new() -> Self"));
    // A store that silently discards is worse than one that says it cannot
    // help, so this plugin alone does not compile to an inert no-op.
    assert!(source.contains("Secure storage is not implemented on this system"));
    // Windows, macOS and Linux: AES-GCM under a key the system keeps.
    let desktop = include_str!("../storage_desktop.rs");
    assert!(desktop.contains("Aes256Gcm"));
    assert!(desktop.contains("keyring::Entry"));
    // Android: Keystore-held AES-GCM, and no Tink dependency behind an
    // unmaintained library to get it.
    assert!(kotlin.contains("AndroidKeyStore"));
    assert!(kotlin.contains("AES/GCM/NoPadding"));
    // No dependency at all, so nothing to argue about. The comment in that
    // file names security-crypto to explain why, hence matching on the
    // declaration form rather than the word.
    assert!(!gradle.contains("implementation("));
    // The cipher picks the nonce: a reused GCM nonce leaks the plaintext.
    assert!(kotlin.contains("val nonce = cipher.iv"));
    // kotlin.error() throws, so a helper of that name would be a live trap.
    assert!(!kotlin.contains(" error("));
    assert!(kotlin.contains("errorJson("));
    // iOS: keychain, readable in the background after one unlock.
    assert!(swift.contains("kSecClassGenericPassword"));
    assert!(swift.contains("kSecAttrAccessibleAfterFirstUnlock"));
    // The keychain has no upsert; update first, then add.
    assert!(swift.contains("SecItemUpdate"));
    assert!(swift.contains("SecItemAdd"));
    assert!(swift.contains("errSecItemNotFound"));
}

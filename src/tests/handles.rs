use super::{CLIPBOARD, STORAGE, production_source};

/// Handles are the API: nothing to install, no context to read, so no part of
/// the crate is tied to a UI framework's context.
#[test]
fn handles_need_no_provider_or_context() {
    let source = production_source(include_str!("../lib.rs"));
    assert!(!source.contains("NativePlugins"));
    assert!(!source.contains("use_context"));
    assert!(!source.contains("rsx!"));
}

/// The plugins that answer at once: one `Copy` handle for every target,
/// `&self` methods, and one native object per process.
#[test]
fn immediate_plugins_are_copy_handles_on_one_native_object() {
    for (source, handle) in [
        (include_str!("../appearance.rs"), "SystemAppearance"),
        (CLIPBOARD, "Clipboard"),
        (include_str!("../external_url.rs"), "ExternalUrl"),
        (include_str!("../haptics.rs"), "Haptics"),
        (include_str!("../safe_area.rs"), "SafeArea"),
        (STORAGE, "KeyValueStore"),
    ] {
        let source = production_source(source);
        let declaration = format!("#[derive(Debug, Clone, Copy, Default)]\npub struct {handle};");
        assert_eq!(source.matches(&declaration).count(), 1, "{handle}");
        assert_eq!(
            source.matches(&format!("pub struct {handle}")).count(),
            1,
            "{handle}"
        );
        assert!(source.contains("pub const fn new() -> Self"), "{handle}");
        assert!(source.contains("crate::native::Shared::new()"), "{handle}");
        assert!(
            source
                .lines()
                .filter(|line| line.contains("pub fn ") || line.contains("pub async fn "))
                .all(|line| !line.contains("&mut self")),
            "{handle}"
        );
        assert!(!source.contains("pub fn poll_"), "{handle}");
        assert!(!source.contains("pub fn take_"), "{handle}");
    }
}

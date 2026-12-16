use super::production_source;

#[test]
fn native_plugins_provider_owns_plugin_construction() {
    let source = production_source(include_str!("../lib.rs"));
    let provider_start = source
        .find("pub fn NativePluginsProvider(children: Element) -> Element")
        .expect("provider component should be exported");
    let provider_prefix = &source[..provider_start];
    assert!(source.contains("pub struct NativePlugins"));
    assert!(source.contains("pub fn NativePluginsProvider(children: Element) -> Element"),);
    assert!(
        !provider_prefix
            .trim_end()
            .ends_with("target_os = \"macos\"\n))]\n#[component]"),
    );
    assert!(source.contains("use_context_provider(NativePlugins::default)"));
    assert!(source.contains("{children}"));
    assert!(source.contains("pub auth: Auth,"));
    assert!(source.contains("pub camera_microphone: CameraMicrophone,"));
    assert!(source.contains("pub clipboard: Clipboard,"));
    assert!(source.contains("pub deep_links: DeepLinks,"));
    assert!(source.contains("pub external_url: ExternalUrl,"));
    assert!(source.contains("pub geolocation: Geolocation,"));
    assert!(source.contains("pub in_app_purchases: InAppPurchases,"));
    assert!(source.contains("pub media: Media,"));
    assert!(source.contains("pub storage: KeyValueStore,"));
    assert!(source.contains("auth: Auth::new(),"));
    assert!(source.contains("camera_microphone: CameraMicrophone::new(),"));
    assert!(source.contains("clipboard: Clipboard::new(),"));
    assert!(source.contains("deep_links: DeepLinks::new(),"));
    assert!(source.contains("external_url: ExternalUrl::new(),"));
    assert!(source.contains("geolocation: Geolocation::new(),"));
    assert!(source.contains("in_app_purchases: InAppPurchases::new(),"));
    assert!(source.contains("media: Media::new(),"));
    assert!(source.contains("storage: KeyValueStore::new(),"));
    assert!(source.contains("pub notifications: Notifications,"));
    assert!(source.contains("pub push_notifications: PushNotifications,"));
    assert!(source.contains("pub updater: Updater,"));
    assert!(source.contains("notifications: Notifications::new(),"));
    assert!(source.contains("push_notifications: PushNotifications::new(),"));
    assert!(source.contains("updater: Updater::new(),"));
    assert!(source.contains("impl Default for NativePlugins"));
    assert!(source.contains("Self::new()"));
}

/// The plugins that answer at once: one `Copy` handle for every target,
/// `&self` methods, and one native object per process.
#[test]
fn immediate_plugins_are_copy_handles_on_one_native_object() {
    for (source, handle) in [
        (include_str!("../appearance.rs"), "SystemAppearance"),
        (include_str!("../clipboard.rs"), "Clipboard"),
        (include_str!("../external_url.rs"), "ExternalUrl"),
        (include_str!("../safe_area.rs"), "SafeArea"),
        (include_str!("../storage.rs"), "KeyValueStore"),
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

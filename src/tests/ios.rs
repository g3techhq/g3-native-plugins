use super::CLIPBOARD;

#[test]
fn ios_plugins_share_one_swift_package_for_current_dx() {
    let manifest = include_str!("../ios/Package.swift");
    let auth = include_str!("../auth.rs");
    let swift_auth = include_str!("../ios/Sources/AuthPlugin.swift");
    let clipboard = CLIPBOARD;
    let external_url = include_str!("../external_url.rs");
    assert!(manifest.contains("name: \"DioxusNativePlugins\""));
    // A product for each plugin's block, named after its Swift type.
    assert!(manifest.contains("Product.library(name: \"\\(plugin.token)Plugin\""));
    for framework in [
        "AuthenticationServices",
        "AVFoundation",
        "CoreLocation",
        "MediaPlayer",
        "Security",
        "StoreKit",
        "UserNotifications",
        "WebKit",
    ] {
        assert!(
            manifest.contains(&format!("\"{framework}\"")),
            "{framework}"
        );
    }
    assert!(auth.contains("#[manganis::ffi(\"src/ios\")]"));
    assert!(auth.contains(
        "pub fn startAppleAuthFromRust(this: &AuthPlugin, requestJson: String) -> Option<String>;",
    ),);
    assert!(auth.contains("pub fn getAuthState(this: &AuthPlugin) -> Option<String>;"),);
    assert!(!auth.contains("signOutFromRust"));
    assert!(swift_auth.contains("ASAuthorizationAppleIDProvider"));
    assert!(swift_auth.contains("request.nonce = Self.sha256(authRequest.nonce)"));
    assert!(swift_auth.contains("credential.authorizationCode"));
    assert!(swift_auth.contains("\"authorization_code\""));
    assert!(swift_auth.contains("public func getAuthState() -> String?"));
    assert!(swift_auth.contains("identity_token"));
    assert!(!swift_auth.contains("Email found:"));
    assert!(!swift_auth.contains("Display name:"));
    assert!(clipboard.contains("#[manganis::ffi(\"src/ios\")]"));
    assert!(external_url.contains("#[manganis::ffi(\"src/ios\")]"));
}

/// The Swift product is named in `build.rs` and parsed back in
/// `Package.swift`; both must list the same plugins in the same order, with
/// the same sources, or an app's framework misses a plugin (or the
/// manifest stops the build).
#[test]
fn swift_product_tokens_match_between_build_script_and_manifest() {
    let build = include_str!("../../build.rs");
    let manifest = include_str!("../ios/Package.swift");

    let build_tokens: Vec<&str> = build
        .lines()
        .filter_map(|line| line.trim().strip_prefix("(\""))
        .map(|line| line.split('"').nth(2).expect("a (feature, token) pair"))
        .collect();
    let manifest_tokens: Vec<&str> = manifest
        .lines()
        .filter_map(|line| line.trim().strip_prefix("Plugin(token: \""))
        .map(|line| line.split('"').next().expect("a quoted token"))
        .collect();
    assert_eq!(build_tokens.len(), 18);
    assert_eq!(build_tokens, manifest_tokens);

    // Every Swift file belongs to exactly one plugin.
    for swift in [
        "AppInfoPlugin.swift",
        "AppearancePlugin.swift",
        "AuthPlugin.swift",
        "BackButtonPlugin.swift",
        "BiometricsPlugin.swift",
        "CameraMicrophonePlugin.swift",
        "ClipboardPlugin.swift",
        "DeepLinksPlugin.swift",
        "ExternalUrlPlugin.swift",
        "GeolocationPlugin.swift",
        "HapticsPlugin.swift",
        "InAppPurchasesPlugin.swift",
        "MediaPlugin.swift",
        "NotificationCenterRelay.swift",
        "NotificationsPlugin.swift",
        "PushNotificationsPlugin.swift",
        "StoragePlugin.swift",
        "StoreCatalogue.swift",
        "UpdaterPlugin.swift",
    ] {
        assert_eq!(
            manifest.matches(&format!("\"{swift}\"")).count(),
            1,
            "{swift}"
        );
    }
    let on_disk = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ios/Sources"))
        .expect("the Swift sources exist")
        .filter(|entry| {
            entry
                .as_ref()
                .is_ok_and(|entry| entry.path().extension().is_some_and(|ext| ext == "swift"))
        })
        .count();
    // Plus RustNotify.swift, which every build holds.
    assert_eq!(
        on_disk, 21,
        "a new Swift file needs a plugin in Package.swift"
    );
    assert!(manifest.contains("let commonSources = [\"RustNotify.swift\"]"));

    // dx installs the first dynamic library it builds. Only the product
    // build.rs names may be one: each plugin's own block asks for a
    // product named after its type, which must stay static and empty.
    assert!(build.contains("pub type {product};\n}}"));
    assert!(manifest.contains(".library(name: product, type: .dynamic"));
    assert!(manifest.contains("let staticLibrary: Product.Library.LibraryType = .static"));
    assert!(manifest.contains("type: staticLibrary, targets: [\"PluginBinding\"]"));
    // dx's rewrite is textual; the only `type: .static` left is a comment.
    assert_eq!(manifest.matches("type: .static").count(), 1);
    assert!(
        manifest.contains("// Spelled through a constant: `dx` rewrites the text `type: .static`")
    );
    let binding = include_str!("../ios/PluginBinding/PluginBinding.swift");
    assert!(
        binding
            .lines()
            .all(|line| line.is_empty() || line.starts_with("//"))
    );
}

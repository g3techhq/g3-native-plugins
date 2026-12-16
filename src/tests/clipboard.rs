use super::production_source;

#[test]
fn ios_clipboard_plugin_supports_copy_and_scene_safe_share() {
    let swift = include_str!("../ios/Sources/ClipboardPlugin.swift");
    let rust = include_str!("../clipboard.rs");
    assert!(rust.contains("pub async fn copy_to_clipboard(&self, text: String)"));
    assert!(rust.contains(
        "pub fn copyToClipboardFromRust(this: &ClipboardPlugin, text: String) -> String;",
    ),);
    assert!(swift.contains("public func copyToClipboardFromRust(_ text: String) -> String",),);
    assert!(swift.contains("UIPasteboard.general.string = text"));
    assert!(swift.contains("NSLog(\"[ClipboardPlugin]"));
    assert!(swift.contains("connectedScenes"));
    assert!(swift.contains("popover.sourceView = vc.view"));
    assert!(!swift.contains("keyWindow"));
}

#[test]
fn desktop_clipboard_copies_for_real_and_shares_on_windows() {
    let rust = production_source(include_str!("../clipboard.rs"));
    let build = include_str!("../../build.rs");
    // Every desktop, not only macOS: Windows had no NativePlugins at all.
    assert!(build.contains("cargo::rustc-cfg=desktop"));
    assert!(production_source(include_str!("../lib.rs")).contains(
        "target_os = \"android\",\n    target_os = \"ios\",\n    desktop\n))]\n#[derive(Clone, Copy)]",
    ));
    // A copy that reports success must have copied.
    assert!(rust.contains("arboard::Clipboard::new()"));
    assert!(rust.contains(".set_text(text)"));
    // Opened lazily, so a server never opens a clipboard, and kept for
    // the process, so Linux keeps serving what was copied.
    assert!(rust.contains("Mutex<Option<arboard::Clipboard>> = std::sync::Mutex::new(None)"));
    // Windows' sheet needs a title, and one handler at a time.
    assert!(rust.contains("IDataTransferManagerInterop"));
    assert!(rust.contains("ShowShareUIForWindow"));
    assert!(rust.contains("SetTitle(&title)"));
    assert!(rust.contains("RemoveDataRequested(token)"));
    // Where share copies instead, an app can tell.
    assert_eq!(
        rust.matches("pub fn has_share_sheet(&self) -> bool")
            .count(),
        1
    );
}

#[test]
fn web_clipboard_reports_a_refusal_and_external_urls_open_everywhere() {
    let clipboard = production_source(include_str!("../clipboard.rs"));
    let external_url = production_source(include_str!("../external_url.rs"));
    let manifest = include_str!("../../Cargo.toml");
    // The browser's answer is a promise; only awaiting it shows a refusal.
    assert!(
        clipboard
            .contains("pub async fn copy_to_clipboard(&self, text: String) -> Result<(), String>")
    );
    assert!(clipboard.contains("pub async fn share(&self, text: String) -> Result<(), String>"));
    assert!(clipboard.contains("wasm_bindgen_futures::JsFuture::from(promise)"));
    assert!(
        manifest.contains(
            "clipboard = [\"dep:arboard\", \"dep:windows\", \"dep:wasm-bindgen-futures\"]"
        )
    );
    // Desktop opens the URL rather than answering Ok for nothing, and
    // never hands its opener a path.
    assert!(external_url.contains("\"rundll32.exe\""));
    assert!(external_url.contains("\"url.dll,FileProtocolHandler\""));
    assert!(external_url.contains("\"/usr/bin/open\""));
    assert!(external_url.contains("\"xdg-open\""));
    assert!(external_url.contains("eq_ignore_ascii_case(\"file\")"));
    // A browser opens a tab instead of navigating the app away.
    assert!(
        external_url
            .contains("open_with_url_and_target_and_features(url, \"_blank\", \"noopener\")")
    );
    assert!(!external_url.contains(".assign("));
}

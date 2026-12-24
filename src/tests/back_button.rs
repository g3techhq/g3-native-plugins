use super::production_source;

#[test]
fn back_button_interception_is_opt_in() {
    let source = production_source(include_str!("../back_button.rs"));
    assert!(source.contains("static INTERCEPTING: AtomicBool = AtomicBool::new(false);"));
    assert!(source.contains("pub fn set_intercepting(&self, intercepting: bool)"));
    // One Back per process, behind a Copy handle.
    assert!(source.contains("#[derive(Debug, Clone, Copy, Default)]\npub struct BackButton;"));
    assert!(source.contains("crate::native::Shared<BackButtonHandle>"));
    let kotlin = include_str!(
        "../android/back_button/src/main/kotlin/net/g3tech/native_plugins/back_button/BackButtonPlugin.kt",
    );
    assert!(kotlin.contains("g3nativeback"));
    assert!(kotlin.contains("cancelable: true"));
    assert!(kotlin.contains("evaluateJavascript(BACK_EVENT_SCRIPT"));
    assert!(kotlin.contains("OnBackPressedCallback(false)"));
    assert!(kotlin.contains("fun fallThroughFromRust()"));
    assert!(kotlin.contains("current?.isEnabled = false"));
    assert!(source.contains("pub fn fall_through"));
    assert!(source.contains("pub const NATIVE_BACK_EVENT"));
}

#[test]
fn ios_back_button_raises_the_same_event_from_an_edge_swipe() {
    let source = production_source(include_str!("../back_button.rs"));
    let swift = include_str!("../ios/Sources/BackButtonPlugin.swift");
    assert!(source.contains("#[manganis::ffi(\"src/ios\")]"));
    assert!(
        source.contains(
            "pub fn setInterceptingFromRust(this: &BackButtonPlugin, intercepting: bool);",
        ),
    );
    assert!(source.contains("pub fn fallThroughFromRust(this: &BackButtonPlugin);"));
    assert!(swift.contains("UIScreenEdgePanGestureRecognizer"));
    assert!(swift.contains("created.edges = .left"));
    // The same event contract as Android, so one web listener serves both.
    assert!(swift.contains("g3nativeback"));
    assert!(swift.contains("cancelable: true"));
    assert!(swift.contains("webView.allowsBackForwardNavigationGestures = false"));
    // Every scrolling area of the page waits for it, not the page's own alone.
    assert!(swift.contains("created.delegate = self"));
    assert!(swift.contains("shouldBeRequiredToFailBy otherGestureRecognizer"));
    assert!(swift.contains("otherGestureRecognizer === scrollView.panGestureRecognizer"));
    assert!(swift.contains("created.isEnabled = false"));
}

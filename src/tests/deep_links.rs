use super::production_source;

#[test]
fn deep_links_are_collected_from_both_launch_paths() {
    let source = production_source(include_str!("../deep_links.rs"));
    let kotlin = include_str!(
        "../android/deep_links/src/main/kotlin/dev/dioxus/g3_native_plugins/deep_links/DeepLinksPlugin.kt",
    );
    let swift = include_str!("../ios/Sources/DeepLinksPlugin.swift");
    assert!(source.contains("pub fn takeLinkFromRust(this: &DeepLinksPlugin) -> Option<String>;"),);
    // Public so an app can prepare ahead of the provider, which is what
    // makes an iOS cold-start link catchable at all.
    assert!(source.contains("pub const fn new() -> Self"));
    // Android: cold start from the launch Intent, read once; warm links
    // through the listener, since onNewIntent cannot be overridden here.
    assert!(kotlin.contains("Intent.ACTION_VIEW"));
    // Shared text too, for apps that declare a SEND filter.
    assert!(kotlin.contains("Intent.ACTION_SEND -> intent.getStringExtra(Intent.EXTRA_TEXT)"));
    assert!(kotlin.contains("enqueue(activity.intent)"));
    // Read once per Intent, not once per process: a later Activity's link
    // still counts, and Recents' replay of an old Intent does not.
    assert!(!kotlin.contains("launchIntentConsumed"));
    assert!(kotlin.contains("intent.putExtra(EXTRA_CONSUMED, true)"));
    assert!(kotlin.contains("FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY"));
    assert!(kotlin.contains("addOnNewIntentListener"));
    // Static, so a link is not stranded on a discarded plugin instance.
    assert!(kotlin.contains("companion object"));
    // iOS: cold start from the launch options, warm links from the
    // host's delegate methods, wrapped at runtime. tao's app delegate
    // already has them, so adding them alone did nothing; the original
    // is kept and called after the link is queued.
    assert!(swift.contains("didFinishLaunchingNotification"));
    assert!(swift.contains("LaunchOptionsKey.userActivityDictionary"));
    assert!(swift.contains("class_replaceMethod"));
    assert!(swift.contains("originalFn?("));
    // Under the UIScene life cycle dx sets up, links go to the scene.
    assert!(swift.contains("scene:openURLContexts:"));
    assert!(swift.contains("scene:willConnectToSession:options:"));
    assert!(swift.contains("application(_:continue:restorationHandler:)"));
    assert!(swift.contains("application(_:open:options:)"));
    // A cold-start link is reported through both paths; only one survives.
    assert!(swift.contains("duplicateWindow"));
}

#[test]
fn deep_links_await_the_next_link_rather_than_polling() {
    let source = production_source(include_str!("../deep_links.rs"));
    let kotlin = include_str!(
        "../android/deep_links/src/main/kotlin/dev/dioxus/g3_native_plugins/deep_links/DeepLinksPlugin.kt",
    );
    let swift = include_str!("../ios/Sources/DeepLinksPlugin.swift");
    assert!(source.contains("pub struct DeepLinks;"));
    assert!(source.contains("pub async fn next_link(&self) -> Result<String, String>"));
    assert!(source.contains("pub fn prepare(&self) -> Result<(), String>"));
    assert!(!source.contains("pub fn take_link"));
    assert!(source.contains("crate::notify::next(\"deep_links\", \"link\""));
    // Each queued link wakes the waiter, after it is stored.
    assert!(kotlin.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(kotlin.contains("private const val PLUGIN = \"deep_links\""));
    assert!(
        kotlin.contains(
            "synchronized(pending) { pending.addLast(link) }\n            notify(\"link\")"
        )
    );
    assert!(swift.contains("RustNotify.send(\"deep_links\", \"link\")"));
    assert!(swift.contains("public func setNotifyFromRust(_ address: UInt64)"));
    assert!(source.contains("pub fn setNotifyFromRust(this: &DeepLinksPlugin, address: u64);"));
    assert!(source.contains("setNotifyFromRust(&created, crate::notify::swift_address())"));
    // Swift notifies outside its lock, as the contract allows, so Rust
    // can take the link at once.
    let enqueue = swift
        .split("fileprivate static func enqueue(_ url: String) {")
        .nth(1)
        .expect("Swift enqueues links")
        .split("\n    }\n")
        .next()
        .expect("enqueue ends");
    assert!(!enqueue.contains("defer"));
    let unlocked = enqueue
        .find("lock.unlock()\n        NSLog")
        .expect("unlocks after queueing");
    let notified = enqueue
        .find("RustNotify.send(\"deep_links\", \"link\")")
        .expect("notifies after queueing");
    assert!(unlocked < notified);
}

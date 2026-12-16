use super::{NOTIFICATIONS, production_source};

#[test]
fn notifications_survive_reboots_without_claiming_exact_alarms() {
    let source = production_source(NOTIFICATIONS);
    let plugin = include_str!(
        "../android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/NotificationsPlugin.kt",
    );
    let store = include_str!(
        "../android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/Store.kt",
    );
    let poster = include_str!(
        "../android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/NotificationPoster.kt",
    );
    let receivers = include_str!(
        "../android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/Receivers.kt",
    );
    let manifest = include_str!("../android/notifications/src/main/AndroidManifest.xml");
    let gradle = include_str!("../android/notifications/build.gradle.kts");
    let swift = include_str!("../ios/Sources/NotificationsPlugin.swift");
    let relay = include_str!("../ios/Sources/NotificationCenterRelay.swift");
    assert!(source.contains("pub async fn next_event(&self) -> Result<NotificationEvent, String>"));
    assert!(
        source
            .contains("pub async fn request_permissions(&self) -> Result<PermissionState, String>")
    );
    assert!(!source.contains("pub fn take_event"));
    assert!(source.contains("pub const fn new() -> Self"));
    // Every queued event and every permission answer wakes Rust, from the
    // receivers and the service too (guarded, for a process without Rust).
    assert!(plugin.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(plugin.contains("catch (_: UnsatisfiedLinkError)"));
    assert!(plugin.contains("notify(\"permissions\")"));
    assert!(store.contains("NotificationsPlugin.notify(\"event\")"));
    assert!(receivers.contains("EventQueue.push("));
    assert!(relay.contains("RustNotify.send(\"notifications\", \"event\")"));
    assert!(swift.contains("RustNotify.send(\"notifications\", \"permissions\")"));
    assert!(swift.contains("RustNotify.send(\"notifications\", \"answer\")"));
    assert!(swift.contains("public func setNotifyFromRust(_ address: UInt64)"));
    assert!(source.contains("setNotifyFromRust(&created, crate::notify::swift_address())"));
    // iOS answers through completion handlers: awaited, never waited for
    // on the calling thread.
    for method in [
        "startCheckPermissionsFromRust",
        "startShowFromRust",
        "startPendingFromRust",
        "startActiveFromRust",
        "takeAnswerFromRust",
    ] {
        assert!(source.contains(&format!("pub fn {method}(")), "{method}");
        assert!(
            swift.contains(&format!("public func {method}(")),
            "{method}"
        );
    }
    assert!(!swift.contains("DispatchSemaphore"));
    assert!(!plugin.contains("CountDownLatch"));
    // Android: alarms re-armed after a reboot, exact only when allowed,
    // and the restricted permission left for the app to claim.
    assert!(manifest.contains("android.permission.POST_NOTIFICATIONS"));
    assert!(manifest.contains("android.intent.action.BOOT_COMPLETED"));
    assert!(
        !manifest
            .contains("uses-permission android:name=\"android.permission.SCHEDULE_EXACT_ALARM\"")
    );
    assert!(manifest.contains("android:launchMode=\"singleTask\""));
    assert!(store.contains("canScheduleExactAlarms()"));
    assert!(receivers.contains("class BootReceiver"));
    // Taps come back through both launch paths, like deep links.
    assert!(plugin.contains("addOnNewIntentListener"));
    assert!(!plugin.contains("launchIntentConsumed"));
    assert!(plugin.contains("FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY"));
    // PendingIntents differing only in extras collapse into one.
    assert!(poster.contains("requestCode(notification.getInt(\"id\"), action)"));
    // optString turns JSON null into the text "null".
    assert!(poster.contains("stringOrNull(\"body\")"));
    assert!(!gradle.contains("implementation("));
    for kotlin in [plugin, store, poster, receivers] {
        assert!(!kotlin.contains(" error("));
    }
    // iOS: one delegate for local and push, never displacing the host's.
    assert!(relay.contains("UNPushNotificationTrigger"));
    assert!(relay.contains("leaving it alone"));
    assert!(swift.contains("UNTextInputNotificationAction"));
    assert!(swift.contains("NotificationCenterRelay.install()"));
}

#[test]
fn foreground_service_is_declared_only_by_its_feature() {
    let source = production_source(NOTIFICATIONS);
    let cargo = include_str!("../../Cargo.toml");
    let plugin = include_str!(
        "../android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/NotificationsPlugin.kt",
    );
    let service = include_str!(
        "../android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/OngoingService.kt",
    );
    let poster = include_str!(
        "../android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/NotificationPoster.kt",
    );
    let receivers = include_str!(
        "../android/notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/notifications/Receivers.kt",
    );
    let manifest = include_str!("../android/notifications/src/main/AndroidManifest.xml");
    let foreground_manifest =
        include_str!("../android/notifications_foreground/src/main/AndroidManifest.xml");
    let rules = include_str!("../android/notifications_foreground/consumer-rules.pro");
    assert!(cargo.contains("foreground-service = [\"notifications\"]"));
    // The Rust calls name the Kotlin methods.
    for method in ["startForegroundFromRust", "stopForegroundFromRust"] {
        assert!(source.contains(&format!("\"{method}\"")));
        assert!(plugin.contains(&format!("fun {method}(")));
    }
    // Only the feature's module declares the service and its permissions.
    let gated = source
        .find("#[cfg(all(target_os = \"android\", feature = \"foreground-service\"))]\nmod foreground_module")
        .expect("the module is behind foreground-service");
    let declared = source
        .find("#[manganis::ffi(\"src/android/notifications_foreground\")]")
        .unwrap();
    assert!(gated < declared);
    assert!(!manifest.contains("FOREGROUND_SERVICE"));
    assert!(!manifest.contains("OngoingService"));
    assert!(
        foreground_manifest
            .contains("android:name=\"dev.dioxus.g3_native_plugins.notifications.OngoingService\"")
    );
    // `specialUse` by default: the only type that fits a general
    // keep-running service, and one an app can override.
    assert!(foreground_manifest.contains("android:foregroundServiceType=\"specialUse\""));
    assert!(foreground_manifest.contains("FOREGROUND_SERVICE_SPECIAL_USE"));
    assert!(foreground_manifest.contains("PROPERTY_SPECIAL_USE_FGS_SUBTYPE"));
    assert!(!foreground_manifest.contains("CHANGE_NETWORK_STATE"));
    assert!(rules.contains("notifications_foreground.NotificationsForeground"));
    // The type comes from the manifest, so an app may override it.
    assert!(
        service.contains("startForeground(id, NotificationPoster.build(this, notification, true))")
    );
    // Updates do not restart the service, which a background app may not.
    assert!(plugin.contains("OngoingService.currentId == id"));
    // A button press leaves an ongoing notification up.
    assert!(poster.contains(".putExtra(Keys.EXTRA_ONGOING, ongoing)"));
    assert!(receivers.contains("if (!intent.getBooleanExtra(Keys.EXTRA_ONGOING, false))"));
    assert!(!service.contains(" error("));
}

#[test]
fn push_keeps_firebase_out_of_local_only_apps() {
    let source = production_source(include_str!("../push_notifications.rs"));
    let manifest = include_str!("../../Cargo.toml");
    let kotlin = include_str!(
        "../android/push_notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/push_notifications/PushNotificationsPlugin.kt",
    );
    let service = include_str!(
        "../android/push_notifications/src/main/kotlin/dev/dioxus/g3_native_plugins/push_notifications/PushMessagingService.kt",
    );
    let android_manifest =
        include_str!("../android/push_notifications/src/main/AndroidManifest.xml");
    let gradle = include_str!("../android/push_notifications/build.gradle.kts");
    let swift = include_str!("../ios/Sources/PushNotificationsPlugin.swift");
    let push_feature = manifest
        .lines()
        .find(|line| line.starts_with("push-notifications = "))
        .expect("push-notifications feature");
    assert_eq!(
        push_feature,
        "push-notifications = [\"notifications\", \"dep:wasm-bindgen-futures\"]"
    );
    assert!(gradle.contains("com.google.firebase:firebase-messaging"));
    assert!(source.contains(
        "pub async fn register(&self, firebase: Option<&FirebaseOptions>) -> Result<PushToken, String>"
    ));
    assert!(source.contains("pub async fn next_event(&self) -> Result<PushEvent, String>"));
    assert!(!source.contains("pub fn take_event"));
    // The registration's answer and every queued event wake Rust; FCM's
    // service may run where Rust is not loaded, so the call is guarded.
    assert!(kotlin.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(kotlin.contains("catch (_: UnsatisfiedLinkError)"));
    assert!(kotlin.contains("fun takeRegistrationFromRust()"));
    assert!(source.contains("\"takeRegistrationFromRust\""));
    assert!(service.contains("PushNotificationsPlugin.notify(\"token\")"));
    assert!(service.contains("PushNotificationsPlugin.notify(\"event\")"));
    assert!(swift.contains("RustNotify.send(\"push_notifications\", \"token\")"));
    assert!(swift.contains("public func takeRegistrationFromRust()"));
    assert!(swift.contains("public func setNotifyFromRust(_ address: UInt64)"));
    assert!(source.contains("setNotifyFromRust(&created, crate::notify::swift_address())"));
    assert!(
        include_str!("../ios/Sources/NotificationCenterRelay.swift")
            .contains("RustNotify.send(\"push_notifications\", \"event\")")
    );
    // A generated Gradle project cannot run the google-services plugin,
    // so Firebase is initialized from values passed at run time.
    assert!(kotlin.contains("FirebaseApp.initializeApp(context, options)"));
    assert!(android_manifest.contains("com.google.firebase.MESSAGING_EVENT"));
    assert!(service.contains("override fun onNewToken"));
    // iOS: APNs answers the app delegate, which Dioxus's does not
    // implement, so the hooks are added at runtime.
    assert!(swift.contains("class_addMethod"));
    assert!(swift.contains("didRegisterForRemoteNotificationsWithDeviceToken"));
    assert!(swift.contains("registerForRemoteNotifications()"));
}

#[test]
fn macos_notifications_use_the_apps_own_user_notifications() {
    let macos = include_str!("../notifications/macos.rs");
    let desktop = include_str!("../notifications/desktop.rs");
    // The current framework, under the app's bundle, with its delegate.
    assert!(macos.contains("UNUserNotificationCenter::currentNotificationCenter()"));
    assert!(macos.contains("impl UNUserNotificationCenterDelegate for Delegate"));
    assert!(
        macos.contains(
            "userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:"
        )
    );
    assert!(
        macos.contains("userNotificationCenter:willPresentNotification:withCompletionHandler:")
    );
    assert!(macos.contains("UNNotificationDefaultActionIdentifier"));
    assert!(macos.contains("TAP_ACTION.to_string()"));
    // A first show asks rather than being dropped, and a refusal is an Err.
    assert!(macos.contains("Some(UNAuthorizationStatus::NotDetermined) => {"));
    assert!(
        macos.contains("Some(UNAuthorizationStatus::Denied) => return Err(DENIED.to_string()),")
    );
    // macOS refusing to ask at all (an unsigned bundle) is an Err, not Denied.
    assert!(macos.contains("macOS would not ask for notification permission"));
    // The permission prompt wakes its future; nothing polls.
    assert!(macos.contains("crate::notify::wake(\"notifications\", \"permissions\")"));
    // Outside a .app the framework throws: every desktop entry point checks
    // first, and the rest stays on notify-rust.
    assert!(macos.contains("bundle.bundleIdentifier().is_some()"));
    assert_eq!(desktop.matches("if super::macos::available() {").count(), 7);
    assert!(desktop.contains("notify_rust::Notification::new()"));
    // macOS reports a foreground delivery itself; notify-rust cannot.
    assert!(desktop.contains("return false;"));
}

//! One card per plugin: what it proves, how it did, and what you can poke.
//!
//! Each card says in a line what the plugin is actually for, because the point
//! of a test bed that doubles as a demo is that someone who has not read the
//! crate can tell whether the thing works.

use crate::report::Reporter;
use crate::status::{Check, Status};
use dioxus::prelude::*;
use g3_native_plugins::{
    Action as NotificationAction, ActionType, Auth, BackButton, BiometricPrompt, Biometrics,
    CameraMicrophone, Clipboard, ExternalUrl, FileSharing, Geolocation, Haptic, Haptics,
    InAppPurchases, KeyValueStore, Media, Notification, Notifications, PositionOptions, Product,
    PushNotifications, Schedule, SharedFile, SystemAppearance, Updater,
};

/// A titled card with a one-line explanation of what the plugin is for.
#[component]
fn Card(title: String, what: String, children: Element) -> Element {
    rsx! {
        section {
            div { class: "section-head",
                h2 { "{title}" }
                span { class: "what", "{what}" }
            }

            div { class: "card", {children} }
        }
    }
}

#[component]
fn Action(label: String, onclick: EventHandler<MouseEvent>) -> Element {
    rsx! {
        button { onclick: move |event| onclick.call(event), "{label}" }
    }
}

/// Products as the card shows them: id and the store's own price string.
fn describe_products(products: Vec<Product>) -> String {
    if products.is_empty() {
        return "store returned no matching products".to_string();
    }
    products
        .iter()
        .map(|product| format!("{} {}", product.id, product.display_price))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What the user owns, by product id. Shared with the entitlement stream in
/// `main`, so a restore, a purchase and a background update read alike.
pub fn describe_owned<'a>(product_ids: impl Iterator<Item = &'a str>) -> String {
    let owned = product_ids.collect::<Vec<_>>();
    if owned.is_empty() {
        return "store reached, nothing owned".to_string();
    }
    owned.join(", ")
}

#[component]
pub fn StorageCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Storage", what: "Keystore-encrypted key/value",
            Check { area: "storage", label: "Round trip on launch" }
            Check { area: "storage.manual", label: "Manual write and read" }
            Check { area: "storage.keys", label: "List keys" }
            Check { area: "storage.clear", label: "Clear" }
            div { class: "row",
                Action { label: "Write and read", onclick: move |_| {
                    let storage = KeyValueStore::new();
                    let result = (|| -> Result<String, String> {
                        storage.set("manual", "hello from the test bed")?;
                        Ok(format!("{:?}", storage.get("manual")?))
                    })();
                    reporter.result("storage.manual", result);
                } }
                Action { label: "List keys", onclick: move |_| {
                    let result = KeyValueStore::new().keys();
                    reporter.result("storage.keys", result);
                } }
                Action { label: "Clear", onclick: move |_| {
                    let result = KeyValueStore::new().clear();
                    reporter.result("storage.clear", result);
                } }
            }
        }
    }
}

#[component]
pub fn BackButtonCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Back button", what: "System back as an app event",
            Check { area: "back-button", label: "Plugin ready" }
            Check { area: "back-button.intercept", label: "Interception" }
            Check { area: "back-button.event", label: "Back reached the page" }
            div { class: "row",
                Action { label: "Intercept on", onclick: move |_| {
                    let result = BackButton::new().set_intercepting(true)
                        .map(|_| "on: back now stays in the app");
                    reporter.result("back-button.intercept", result);
                } }
                Action { label: "Intercept off", onclick: move |_| {
                    let result = BackButton::new().set_intercepting(false)
                        .map(|_| "off: back now leaves the app");
                    reporter.result("back-button.intercept", result);
                } }
            }
            p { class: "hint", "Turn it on, then press back (adb shell input keyevent 4)" }
        }
    }
}

#[component]
pub fn DeepLinksCard() -> Element {
    rsx! {
        Card { title: "Deep links", what: "The URL that opened the app",
            Check { area: "deep-links", label: "Listening" }
            Check { area: "deep-links.received", label: "Link received" }
            p { class: "hint",
                "adb shell am start -a android.intent.action.VIEW -d \"g3testbed://open/hello\""
            }
        }
    }
}

#[component]
pub fn GeolocationCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Geolocation", what: "Permission and a position fix",
            Check { area: "geolocation.permissions", label: "Permission state" }
            Check { area: "geolocation.position", label: "Position" }
            div { class: "row",
                Action { label: "Request permission", onclick: move |_| {
                    let geolocation = Geolocation::new();
                    reporter.waiting("geolocation.request", "prompt shown");
                    spawn(async move {
                        let result = geolocation.request_permissions().await;
                        reporter.result("geolocation.request", result);
                    });
                } }
                Action { label: "Check permission", onclick: move |_| {
                    let result = Geolocation::new().check_permissions();
                    reporter.result("geolocation.permissions", result);
                } }
                Action { label: "Get position", onclick: move |_| {
                    let geolocation = Geolocation::new();
                    reporter.waiting("geolocation.position", "looking for a fix");
                    spawn(async move {
                        match geolocation.current_position(PositionOptions::default()).await {
                            Ok(position) => reporter.record(
                                "geolocation.position",
                                Status::Pass,
                                format!(
                                    "{:.5}, {:.5}  ±{:.0}m",
                                    position.coords.latitude,
                                    position.coords.longitude,
                                    position.coords.accuracy
                                ),
                            ),
                            Err(error) => reporter.record("geolocation.position", Status::Fail, error),
                        }
                    });
                } }
            }
            p { class: "hint", "On an emulator: adb emu geo fix -122.084 37.4220" }
        }
    }
}

/// Attach a live camera to the preview element.
///
/// The stream is parked on `window` so the stop button can find it again; a
/// stream nobody holds a reference to keeps the camera light on.
fn start_preview(reporter: Reporter, facing: &'static str) {
    reporter.waiting("camera-microphone.getUserMedia", "opening the camera");
    spawn(async move {
        let script = format!(
            r#"
            (async () => {{
              const video = document.getElementById('g3-camera-preview');
              try {{
                if (window.__g3stream) {{
                  window.__g3stream.getTracks().forEach(track => track.stop());
                }}
                const stream = await navigator.mediaDevices.getUserMedia({{
                  video: {{ facingMode: '{facing}' }}, audio: false
                }});
                window.__g3stream = stream;
                video.srcObject = stream;
                video.autoplay = true;
                video.muted = true;
                video.playsInline = true;
                await video.play();
                const track = stream.getVideoTracks()[0];
                const size = track.getSettings();
                dioxus.send('live ' + size.width + 'x' + size.height
                  + ' from ' + (track.label || 'camera'));
              }} catch (error) {{
                dioxus.send('ERR ' + error.name);
              }}
            }})();
            "#
        );
        let mut preview = document::eval(&script);
        if let Ok(outcome) = preview.recv::<String>().await {
            let result = match outcome.strip_prefix("ERR ") {
                Some(error) => Err(error.to_string()),
                None => Ok(outcome),
            };
            reporter.result("camera-microphone.getUserMedia", result);
        }
    });
}

const STOP_PREVIEW: &str = r#"
    if (window.__g3stream) {
      window.__g3stream.getTracks().forEach(track => track.stop());
      window.__g3stream = null;
    }
    const video = document.getElementById('g3-camera-preview');
    if (video) { video.srcObject = null; }
    dioxus.send('stopped');
"#;

#[component]
pub fn CaptureCard() -> Element {
    let reporter = use_context::<Reporter>();
    // The video element stays in the DOM whether or not it is showing, so the
    // script above can always find it; only its visibility changes.
    let mut streaming = use_signal(|| false);

    rsx! {
        Card { title: "Camera and microphone", what: "Permission around getUserMedia",
            Check { area: "camera-microphone.permissions", label: "Permission state" }
            Check { area: "camera-microphone.getUserMedia", label: "getUserMedia" }
            div {
                class: if streaming() { "preview-wrap on" } else { "preview-wrap" },
                video { id: "g3-camera-preview", class: "preview" }
            }

            div { class: "row",
                Action { label: "Check", onclick: move |_| {
                    let result = CameraMicrophone::new().check_permissions();
                    reporter.result("camera-microphone.permissions", result);
                } }
                Action { label: "Request camera", onclick: move |_| {
                    let camera_microphone = CameraMicrophone::new();
                    reporter.waiting("camera-microphone.request", "prompt shown");
                    spawn(async move {
                        let result = camera_microphone.request_camera().await;
                        reporter.result("camera-microphone.request", result);
                    });
                } }
                Action { label: "Request mic", onclick: move |_| {
                    let camera_microphone = CameraMicrophone::new();
                    reporter.waiting("camera-microphone.request", "prompt shown");
                    spawn(async move {
                        let result = camera_microphone.request_microphone().await;
                        reporter.result("camera-microphone.request", result);
                    });
                } }
                Action { label: "Open settings", onclick: move |_| {
                    let result = CameraMicrophone::new().open_settings()
                        .map(|_| "left the app for Settings");
                    reporter.result("camera-microphone.settings", result);
                } }
                // Plain web code: wry bridges the WebView permission itself.
                // An emulator has no real camera, but it does have synthetic
                // ones — a navigable 3D room on the back lens and a moving test
                // pattern on the front — so a preview here shows real frames.
                Action { label: "Back camera", onclick: move |_| {
                    streaming.set(true);
                    start_preview(reporter, "environment");
                } }
                Action { label: "Front camera", onclick: move |_| {
                    streaming.set(true);
                    start_preview(reporter, "user");
                } }
                Action { label: "Stop", onclick: move |_| {
                    streaming.set(false);
                    spawn(async move {
                        let mut stop = document::eval(STOP_PREVIEW);
                        let _ = stop.recv::<String>().await;
                    });
                    reporter.result::<&str>(
                        "camera-microphone.getUserMedia",
                        Ok("stopped"),
                    );
                } }
            }
        }
    }
}

#[component]
pub fn BiometricsCard() -> Element {
    let reporter = use_context::<Reporter>();
    let ask = move |prompt: BiometricPrompt| {
        reporter.waiting("biometrics.authenticate", "prompt shown");
        spawn(async move {
            let result = Biometrics.authenticate(prompt).await;
            let result = result
                .map(|()| "verified")
                .map_err(|error| format!("{error:?}"));
            reporter.result("biometrics.authenticate", result);
        });
    };

    rsx! {
        Card { title: "Biometrics", what: "Is the device's owner holding it?",
            Check { area: "biometrics.check", label: "Set up on this device" }
            Check { area: "biometrics.authenticate", label: "Verified" }
            div { class: "row",
                Action { label: "Biometrics or PIN", onclick: move |_| {
                    ask(BiometricPrompt::new("Unlock the test bed"));
                } }
                Action { label: "Biometrics only", onclick: move |_| {
                    ask(BiometricPrompt::new("Unlock the test bed").biometrics_only());
                } }
            }
            p { class: "hint", "On an emulator with a fingerprint enrolled: adb emu finger touch 1" }
        }
    }
}

#[component]
pub fn HapticsCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Haptics", what: "Taps you can feel",
            Check { area: "haptics.supported", label: "This device can be felt" }
            Check { area: "haptics.play", label: "Played" }
            div { class: "row",
                for haptic in Haptic::ALL {
                    Action { label: "{haptic:?}", onclick: move |_| {
                        let result = Haptics.play(haptic).map(|()| format!("{haptic:?}"));
                        reporter.result("haptics.play", result);
                    } }
                }
            }
        }
    }
}

#[component]
pub fn ClipboardCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Clipboard", what: "Copy and the native share sheet",
            Check { area: "clipboard.copy", label: "Copy" }
            Check { area: "clipboard.share", label: "Share sheet" }
            div { class: "row",
                Action { label: "Copy text", onclick: move |_| {
                    let clipboard = Clipboard::new();
                    spawn(async move {
                        let result = clipboard
                            .copy_to_clipboard("g3-testbed-clipboard".to_string())
                            .await
                            .map(|_| "copied g3-testbed-clipboard to the system clipboard");
                        reporter.result("clipboard.copy", result);
                    });
                } }
                Action { label: "Share sheet", onclick: move |_| {
                    let clipboard = Clipboard::new();
                    spawn(async move {
                        let result = clipboard
                            .share("g3-testbed-share".to_string())
                            .await
                            .map(|_| "chooser opened");
                        reporter.result("clipboard.share", result);
                    });
                } }
            }
        }
    }
}

#[component]
pub fn FileSharingCard() -> Element {
    let reporter = use_context::<Reporter>();
    // Not a Latin title, and with characters a file name cannot have.
    let file =
        || SharedFile::from_bytes("Lied 1/2: \"月の光\".csv", "text/csv", "note,beat\nC4,1\n");

    rsx! {
        Card { title: "File sharing", what: "The share sheet and \"save to files\"",
            Check { area: "file-sharing.share", label: "Share a file" }
            Check { area: "file-sharing.save", label: "Save a file" }
            div { class: "row",
                Action { label: "Share a CSV", onclick: move |_| {
                    spawn(async move {
                        let result = FileSharing.share_file(file()).await;
                        reporter.result("file-sharing.share", result.map(|how| format!("{how:?}")));
                    });
                } }
                Action { label: "Save a CSV", onclick: move |_| {
                    spawn(async move {
                        let result = FileSharing.save_file(file()).await;
                        reporter.result("file-sharing.save", result.map(|how| format!("{how:?}")));
                    });
                } }
            }
        }
    }
}

#[component]
pub fn MediaCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Media", what: "Background playback and orientation",
            Check { area: "media", label: "Plugin ready" }
            Check { area: "media.playback", label: "Foreground service" }
            Check { area: "media.orientation", label: "Orientation" }
            div { class: "row",
                Action { label: "Playback on", onclick: move |_| {
                    let result = Media::new()
                        .set_playback_active(true, "Testbed track")
                        .map(|_| "service started, check the notification");
                    reporter.result("media.playback", result);
                } }
                Action { label: "Playback off", onclick: move |_| {
                    let result = Media::new()
                        .set_playback_active(false, "")
                        .map(|_| "service stopped");
                    reporter.result("media.playback", result);
                } }
                Action { label: "Landscape", onclick: move |_| {
                    let result = Media::new().set_orientation("landscape")
                        .map(|_| "locked to landscape");
                    reporter.result("media.orientation", result);
                } }
                Action { label: "Unlock", onclick: move |_| {
                    let result = Media::new().set_orientation("unspecified")
                        .map(|_| "orientation unlocked");
                    reporter.result("media.orientation", result);
                } }
            }
        }
    }
}

#[component]
pub fn ExternalUrlCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "External URL", what: "Hand a link to the system browser",
            Check { area: "external-url", label: "Open in browser" }
            div { class: "row",
                Action { label: "Open example.com", onclick: move |_| {
                    let result = ExternalUrl::new().open("https://example.com")
                        .map(|_| "browser opened; come back with the back gesture");
                    reporter.result("external-url", result);
                } }
            }
        }
    }
}

#[component]
pub fn AppInfoCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "App info", what: "Installed package version and native build",
            Check { area: "app-info", label: "Read installed metadata" }
            Action { label: "Read app info", onclick: move |_| {
                let result = g3_native_plugins::installed_app_info().and_then(|info| {
                    info.map(|value| format!("{} {} ({})", value.identifier, value.version, value.build))
                        .ok_or_else(|| "Native metadata is unavailable on this platform".into())
                });
                reporter.result("app-info", result);
            } }
        }
    }
}

#[component]
pub fn AppearanceCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Appearance", what: "Light or dark, and the switch between them",
            Check { area: "appearance.dark", label: "dark()" }
            Check { area: "appearance.changed", label: "dark_changed(): switch the system theme" }
            Action { label: "Ask dark()", onclick: move |_| {
                reporter.result("appearance.dark", Ok(SystemAppearance::new().dark()));
            } }
        }
    }
}

#[component]
pub fn PurchasesCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "In-app purchases", what: "Store connection, products, ownership",
            Check { area: "in-app-purchases", label: "Store connected" }
            Check { area: "in-app-purchases.products", label: "Products" }
            Check { area: "in-app-purchases.entitlements", label: "Owned" }
            div { class: "row",
                Action { label: "Load products", onclick: move |_| {
                    let in_app_purchases = InAppPurchases::new();
                    reporter.waiting("in-app-purchases.products", "asking the store");
                    spawn(async move {
                        let products = in_app_purchases
                            .products(&["testbed.subscription".to_string()])
                            .await;
                        reporter.text("in-app-purchases.products", products.map(describe_products));
                    });
                } }
                Action { label: "Restore", onclick: move |_| {
                    let in_app_purchases = InAppPurchases::new();
                    reporter.waiting("in-app-purchases.entitlements", "re-reading the store");
                    spawn(async move {
                        let owned = in_app_purchases.restore().await.map(|owned| {
                            describe_owned(owned.iter().map(|item| item.product_id.as_str()))
                        });
                        reporter.text("in-app-purchases.entitlements", owned);
                    });
                } }
                Action { label: "Buy subscription", onclick: move |_| {
                    let in_app_purchases = InAppPurchases::new();
                    reporter.waiting("in-app-purchases.entitlements", "checkout");
                    spawn(async move {
                        let owned = in_app_purchases
                            .purchase_for_account(
                                "testbed.subscription",
                                None,
                                "b91f6307-5cbe-4145-9042-45acdb7c2544",
                            )
                            .await
                            .map(|owned| {
                                describe_owned(
                                    owned.iter().map(|item| item.entitlement.product_id.as_str()),
                                )
                            });
                        reporter.text("in-app-purchases.entitlements", owned);
                    });
                } }
            }
            p { class: "hint", "Needs products in the store console and a licensed tester" }
        }
    }
}

/// The Google Cloud web client id to sign in against.
///
/// It lives here rather than in the crate because it names one project, and a
/// library carrying one could only ever authenticate the app it was written
/// for. This is Greenside Partee's, borrowed to exercise the call path — it is
/// registered against that app's package name and signing certificate, not this
/// test bed's, so Credential Manager is expected to refuse it. That still
/// proves the plugin reports a refusal cleanly instead of hanging.
#[cfg(target_os = "android")]
const GOOGLE_SERVER_CLIENT_ID: &str =
    "670494631267-ig0mogebnadg4badthak02cilpb57ufv.apps.googleusercontent.com";

#[component]
pub fn AuthCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Auth", what: "Google on Android, Apple on iOS",
            Check { area: "auth", label: "Sign-in" }
            div { class: "row",
                Action { label: "Start sign-in", onclick: move |_| {
                    let auth = Auth::new();
                    reporter.waiting("auth", "native account UI opened");
                    spawn(async move {
                        #[cfg(target_os = "android")]
                        let signed_in = auth.sign_in_with_google(GOOGLE_SERVER_CLIENT_ID).await;

                        // Everywhere else Apple's sheet is the one to try; where
                        // there is none, the error says so.
                        #[cfg(not(target_os = "android"))]
                        let signed_in = auth.sign_in_with_apple("test-state", "test-nonce").await;

                        match signed_in {
                            Ok(Some(credential)) => reporter.record(
                                "auth",
                                Status::Pass,
                                format!("credential received ({} bytes)", credential.len()),
                            ),
                            Ok(None) => reporter.record(
                                "auth",
                                Status::Fail,
                                "sign-in ended without a credential",
                            ),
                            Err(error) => reporter.record("auth", Status::Fail, error),
                        }
                    });
                } }
            }
            p { class: "hint",
                "Needs an account on the device, and this app registered against the client id"
            }
        }
    }
}

#[component]
pub fn NotificationsCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Notifications", what: "Local notifications, now and later",
            Check { area: "notifications.permissions", label: "Permission state" }
            Check { area: "notifications.show", label: "Shown or scheduled" }
            Check { area: "notifications.event", label: "Tap or delivery came back" }
            div { class: "row",
                Action { label: "Request permission", onclick: move |_| {
                    let notifications = Notifications::new();
                    reporter.waiting("notifications.permissions", "prompt raised");
                    spawn(async move {
                        let result = notifications.request_permissions().await;
                        reporter.result("notifications.permissions", result);
                    });
                } }
                Action { label: "Check permission", onclick: move |_| {
                    let notifications = Notifications::new();
                    spawn(async move {
                        let result = notifications.check_permissions().await;
                        reporter.result("notifications.permissions", result);
                    });
                } }
                Action { label: "Show now", onclick: move |_| {
                    let notifications = Notifications::new();
                    spawn(async move {
                        let result = notifications
                            .show(&Notification::new(1, "Test bed").body("Shown immediately"))
                            .await
                            .map(|_| "shown; tap it to see the event");
                        reporter.result("notifications.show", result);
                    });
                } }
                Action { label: "In 10 seconds, with buttons", onclick: move |_| {
                    let notifications = Notifications::new();
                    spawn(async move {
                        let result = schedule_with_buttons(notifications).await;
                        reporter.result("notifications.show", result);
                    });
                } }
            }
        }
    }
}

/// Register the two-button action type, then schedule a notification that
/// uses it ten seconds from now.
async fn schedule_with_buttons(notifications: Notifications) -> Result<&'static str, String> {
    notifications.register_action_types(&[ActionType {
        id: "testbed".to_string(),
        actions: vec![
            NotificationAction {
                id: "ok".to_string(),
                title: "OK".to_string(),
                ..NotificationAction::default()
            },
            NotificationAction {
                id: "reply".to_string(),
                title: "Reply".to_string(),
                input: true,
                ..NotificationAction::default()
            },
        ],
    }])?;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default();
    notifications
        .show(
            &Notification::new(2, "Test bed")
                .body("Scheduled ten seconds ago")
                .action_type("testbed")
                .extra("from", "testbed")
                .schedule(Schedule::At {
                    at_ms: now_ms + 10_000,
                    allow_while_idle: false,
                }),
        )
        .await?;
    Ok("scheduled; background the app to see it arrive")
}

#[component]
pub fn PushCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Push", what: "APNs or FCM token and messages",
            Check { area: "push.token", label: "Token" }
            Check { area: "push.event", label: "Push received or opened" }
            div { class: "row",
                Action { label: "Register", onclick: move |_| {
                    let push_notifications = PushNotifications::new();
                    reporter.waiting("push.token", "registering");
                    spawn(async move {
                        // No Firebase project behind the test bed, so Android
                        // reports that plainly; iOS needs the aps-environment
                        // entitlement, and says so through the token check.
                        match push_notifications.register(None).await {
                            Ok(token) => reporter.record(
                                "push.token",
                                Status::Pass,
                                format!("{:?} {}", token.service, token.token),
                            ),
                            Err(error) => reporter.record("push.token", Status::Fail, error),
                        }
                    });
                } }
            }
        }
    }
}

#[component]
pub fn UpdaterCard() -> Element {
    let reporter = use_context::<Reporter>();

    rsx! {
        Card { title: "Updater", what: "Signed app updates",
            Check { area: "updater", label: "Configured" }
            Check { area: "updater.check", label: "Update check" }
            div { class: "row",
                Action { label: "Check", onclick: move |_| {
                    let result = Updater::new().start_check()
                        .map(|_| "checking");
                    reporter.result("updater.check", result);
                } }
                Action { label: "Download", onclick: move |_| {
                    let result = Updater::new().start_download()
                        .map(|_| "downloading");
                    reporter.result("updater.check", result);
                } }
                Action { label: "Install", onclick: move |_| {
                    let result = Updater::new().install()
                        .map(|_| "installing");
                    reporter.result("updater.check", result);
                } }
            }
            p { class: "hint", "The test endpoint does not exist, so a check reports that no endpoint answered." }
        }
    }
}

//! A test bed and demo for every plugin in `g3-native-plugins`.
//!
//! Two audiences, one set of facts. On screen each plugin is a card with a
//! pass/fail badge and its last result, so a person can see at a glance whether
//! the thing works. In the system log the same results appear under a
//! `G3TESTBED` tag, so a terminal can drive and read the whole run:
//!
//! ```text
//! adb logcat -s RustStdoutStderr:* | grep G3TESTBED
//! ```
//!
//! Everything that can be checked without a person runs on launch. The rest —
//! a share sheet, a purchase, a permission dialog — needs a tap, so those are
//! buttons.

mod cards;

mod demo;

mod report;

mod status;

mod style;

use dioxus::prelude::*;
use g3_native_plugins::{
    Auth, BackButton, BiometricPrompt, Biometrics, CameraMicrophone, Clipboard, DeepLinks,
    ExternalUrl, Geolocation, Haptics, InAppPurchases, KeyValueStore, Media, NotificationEvent,
    Notifications, PushEvent, PushNotifications, SafeArea, SystemAppearance, Updater,
    UpdaterConfig, UpdaterState,
};
use report::Reporter;
use status::{Results, Status, Summary};
use std::collections::BTreeMap;

/// A throwaway minisign key whose secret half is a published test fixture in
/// the crate's updater tests. Fine for proving the plumbing; a real app ships
/// the public half of a key nobody else has.
const UPDATER_TEST_KEY: &str = "RWQBI0VniavN7wOhB7/zzhC+HXDdGOdLwJln5NYwm6UNXx3chmQSVTG4";

fn main() {
    dioxus::logger::initialize_default();
    // Before launch, where they belong: a notification tap that starts the
    // app is delivered during launch, and on iOS a cold-start link only
    // reaches a scene that connects after `prepare` has run.
    let deep_links = DeepLinks::new();
    // Windows and Linux learn the scheme at run time (the per-user registry,
    // a `.desktop` entry); elsewhere the build declares it and this is inert.
    let _ = deep_links.register_schemes(&["g3testbed"]);
    let _ = deep_links.prepare();
    let _ = Notifications::new().prepare();
    let push = PushNotifications::new();
    // The public half of a throwaway VAPID key whose private half was never
    // kept: enough to subscribe in a browser, not to send.
    push.set_web_push_key(
        "BJg7NvK0kyxFBHv-xM9q2hcfEgoLZhHYw1RYYNGKmDgPTiGOKkw-EY3xO68gCEnL3iP53RNGBjYftJgd4ZFAbw4",
    );
    let _ = push.prepare();
    // Desktop Media runs its script in the page; Media is called from
    // components and handlers, where `eval` finds this window's page.
    Media::new().set_page_runner(|script| {
        dioxus::document::eval(script);
        Ok(())
    });
    let _ = Updater::new().configure(
        UpdaterConfig::new(UPDATER_TEST_KEY, env!("CARGO_PKG_VERSION")).endpoint(
            "https://g3-testbed.example.com/updates/{{target}}/{{arch}}/{{current_version}}",
        ),
    );
    // `--features demo` opens on the screens recorded for the README.
    let app: fn() -> Element = if cfg!(feature = "demo") {
        demo::DemoApp
    } else {
        App
    };
    // On desktop, a phone-shaped window, so the demo screens read as they do
    // on a phone.
    #[cfg(feature = "desktop")]
    {
        use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
        dioxus::LaunchBuilder::desktop()
            .with_cfg(
                Config::new().with_menu(None).with_window(
                    WindowBuilder::new()
                        .with_title("g3-plugins-testbed")
                        .with_inner_size(LogicalSize::new(430.0, 900.0))
                        // The demo screens are recorded from the screen:
                        // nothing else may cover them.
                        .with_always_on_top(cfg!(feature = "demo")),
                ),
            )
            .launch(app);
    }
    #[cfg(not(feature = "desktop"))]
    dioxus::launch(app);
}

#[component]
fn App() -> Element {
    rsx! {
        Harness {}
    }
}

#[component]
fn Harness() -> Element {
    let log = use_signal(Vec::<String>::new);
    let results: Results = use_signal(BTreeMap::new);
    use_context_provider(|| results);
    let reporter = Reporter { log, results };
    use_context_provider(|| reporter);

    // After the first render, so the page exists to receive the insets.
    use_effect(move || reporter.result("safe-area.start", SafeArea::new().start()));

    // The automatic half of the run: everything that either succeeds or fails
    // on its own, with nobody waiting to tap anything. A task rather than an
    // effect because some checks now answer asynchronously, and `run ready`
    // must come after the last of them.
    use_future(move || async move {
        reporter.milestone("start", "self-test beginning");

        // Storage is the one plugin provable end to end without a store
        // account, a fix, or a tap: write, read back, list, delete, and
        // complain if any step disagrees.
        let storage = KeyValueStore::new();
        let round_trip = (|| -> Result<String, String> {
            storage.prepare()?;
            // A second launch also checks that the previous successful native
            // deletion survived process death, before writing the probe again.
            if storage.get("testbed.durable-removal-probe")?.is_some() {
                return Err("a completed deletion returned after restart".into());
            }
            storage.set_durable("testbed.durable-removal-probe", "synthetic-removal-probe")?;
            storage.remove_durable("testbed.durable-removal-probe")?;
            storage.set_durable("testbed.key", "round-trip-value")?;
            let read = storage.get("testbed.key")?;
            if read.as_deref() != Some("round-trip-value") {
                return Err(format!("read back {read:?}, expected what was written"));
            }
            let keys = storage.keys()?;
            if !keys.iter().any(|key| key == "testbed.key") {
                return Err(format!("keys() omitted the key just written: {keys:?}"));
            }
            storage.remove_durable("testbed.key")?;
            if storage.get("testbed.key")?.is_some() {
                return Err("value survived durable removal".to_string());
            }
            Ok("wrote, read, listed and deleted through the Keystore".to_string())
        })();
        reporter.result("storage", round_trip);

        reporter.result("deep-links", DeepLinks::new().prepare());
        reporter.result("appearance.dark", Ok(SystemAppearance::new().dark()));
        reporter.text(
            "app-info",
            g3_native_plugins::installed_app_info().and_then(|info| {
                info.map(|value| {
                    format!("{} {} ({})", value.identifier, value.version, value.build)
                })
                .ok_or_else(|| "Native metadata is unavailable on this platform".into())
            }),
        );
        reporter.result(
            "geolocation.permissions",
            Geolocation::new().check_permissions(),
        );
        reporter.result(
            "camera-microphone.permissions",
            CameraMicrophone::new().check_permissions(),
        );
        let could = Biometrics
            .check(&BiometricPrompt::new("Test bed"))
            .await
            .map(|()| "ready to ask")
            .map_err(String::from);
        reporter.result("biometrics.check", could);
        reporter.result("haptics.supported", Ok(Haptics.is_supported()));
        reporter.result("media", Media::new().prepare());
        reporter.result("in-app-purchases", InAppPurchases::new().prepare());
        reporter.result("back-button", BackButton::new().prepare());
        reporter.result(
            "notifications.permissions",
            Notifications::new().check_permissions().await,
        );
        let running = Updater::new().current_version();
        reporter.result(
            "updater",
            running
                .map(|version| format!("configured for {version}"))
                .ok_or_else(|| "configure failed".to_string()),
        );

        // These used to go through manganis-generated Android calls, whose
        // FindClass fails specifically from the Dioxus runtime thread this task
        // runs on. Keep an automatic call here so that regression is exercised
        // on a device rather than hidden by the manual buttons' calls.
        reporter.result(
            "clipboard.effect",
            Clipboard::new()
                .copy_to_clipboard("g3-testbed-effect-clipboard".to_string())
                .await,
        );
        reporter.result("external-url.effect", ExternalUrl::new().prepare());
        reporter.result("auth.effect", Auth::new().prepare());

        reporter.milestone("ready", "self-test done, listening for async results");
    });

    // The back event only exists inside the page, so the page has to be the
    // one to notice it and pass it back out.
    use_future(move || async move {
        let mut listener = document::eval(
            "window.addEventListener('g3nativeback', () => { dioxus.send('back'); });",
        );
        while listener.recv::<String>().await.is_ok() {
            reporter.record(
                "back-button.event",
                Status::Pass,
                "page received g3nativeback",
            );
        }
    });

    // Anything that arrives later, one listener per stream. Each waits for the
    // plugin to say something happened; nothing here polls. A stream that
    // fails stops, with the failure on screen: an error that comes back at
    // once would come back again at once, and the loop would spin.
    use_future(move || async move {
        let deep_links = DeepLinks::new();
        loop {
            match deep_links.next_link().await {
                Ok(url) => reporter.record("deep-links.received", Status::Pass, url),
                Err(error) => {
                    reporter.record("deep-links.received", Status::Fail, error);
                    break;
                }
            }
        }
    });

    use_future(move || async move {
        let appearance = SystemAppearance::new();
        while let Some(dark) = appearance.dark_changed().await {
            reporter.record("appearance.changed", Status::Pass, format!("dark: {dark}"));
        }
    });

    use_future(move || async move {
        let notifications = Notifications::new();
        loop {
            let detail = match notifications.next_event().await {
                Ok(NotificationEvent::Received { notification }) => {
                    format!("delivered in foreground: {}", notification.title)
                }
                Ok(NotificationEvent::Action {
                    action_id,
                    input,
                    notification,
                }) => format!("{action_id} on {} {input:?}", notification.title),
                Err(error) => {
                    reporter.record("notifications.event", Status::Fail, error);
                    break;
                }
            };
            reporter.record("notifications.event", Status::Pass, detail);
        }
    });

    use_future(move || async move {
        let push_notifications = PushNotifications::new();
        loop {
            match push_notifications.next_event().await {
                Ok(PushEvent::Token(token)) => reporter.record(
                    "push.token",
                    Status::Pass,
                    format!("{:?} {}", token.service, token.token),
                ),
                Ok(PushEvent::RegistrationFailed(error)) => {
                    reporter.record("push.token", Status::Fail, error)
                }
                Ok(other) => reporter.record("push.event", Status::Pass, format!("{other:?}")),
                Err(error) => {
                    reporter.record("push.event", Status::Fail, error);
                    break;
                }
            }
        }
    });

    // Ownership changes the app did not ask for: a renewal, a pending purchase
    // approved, a purchase that finished while the app was closed. An error
    // here is a background refresh that failed, and the stream carries on
    // after it.
    use_future(move || async move {
        let in_app_purchases = InAppPurchases::new();
        loop {
            let owned = in_app_purchases.next_entitlements().await.map(|owned| {
                cards::describe_owned(owned.iter().map(|item| item.product_id.as_str()))
            });
            reporter.text("in-app-purchases.entitlements", owned);
        }
    });

    // The updater reports a state, not events, so only a change is news.
    use_future(move || async move {
        let updater = Updater::new();
        let mut seen = UpdaterState::Idle;
        loop {
            let state = updater.state_changed(&seen).await;
            match &state {
                UpdaterState::Checking | UpdaterState::Idle => {}
                UpdaterState::Failed(error) => {
                    reporter.record("updater.check", Status::Fail, error)
                }
                state => reporter.record("updater.check", Status::Pass, format!("{state:?}")),
            }
            seen = state;
        }
    });

    rsx! {
        style { {style::STYLE} }
        main {
            header {
                h1 { "g3-native-plugins" }
                p { class: "sub", "Every plugin, on this device. Log tag: G3TESTBED" }
                Summary {}
            }
            cards::StorageCard {}
            cards::BackButtonCard {}
            cards::DeepLinksCard {}
            cards::GeolocationCard {}
            cards::CaptureCard {}
            cards::BiometricsCard {}
            cards::HapticsCard {}
            cards::ClipboardCard {}
            cards::FileSharingCard {}
            cards::MediaCard {}
            cards::ExternalUrlCard {}
            cards::AppInfoCard {}
            cards::AppearanceCard {}
            cards::PurchasesCard {}
            cards::AuthCard {}
            cards::NotificationsCard {}
            cards::PushCard {}
            cards::UpdaterCard {}

            details {
                summary { "Full log ({log.read().len()} lines)" }
                pre { class: "log",
                    for line in log.read().iter().rev() {
                        "{line}\n"
                    }
                }
            }
        }
    }
}

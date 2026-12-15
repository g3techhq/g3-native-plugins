#[cfg(any(target_os = "android", target_os = "ios", test))]
use serde::Deserialize;
use serde::Serialize;

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. The calls go through [`crate::android_bridge`] instead,
/// because the macro's own bindings resolve classes against the calling
/// thread's loader and Dioxus does not call from a thread that has one.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/push_notifications")]
unsafe extern "Kotlin" {
    pub type PushNotificationsPlugin;
}

#[cfg(target_os = "android")]
const PUSH_NOTIFICATIONS_CLASS: &str =
    "dev.dioxus.g3_native_plugins.push_notifications.PushNotificationsPlugin";

#[cfg(target_os = "android")]
type PushNotificationsHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type PushNotificationsHandle = PushNotificationsPlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type PushNotificationsPlugin;

    pub fn setNotifyFromRust(this: &PushNotificationsPlugin, address: u64);

    pub fn prepareFromRust(this: &PushNotificationsPlugin);

    pub fn registerFromRust(this: &PushNotificationsPlugin, configJson: String) -> Option<String>;

    pub fn takeRegistrationFromRust(this: &PushNotificationsPlugin) -> Option<String>;

    pub fn unregisterFromRust(this: &PushNotificationsPlugin) -> Option<String>;

    pub fn tokenFromRust(this: &PushNotificationsPlugin) -> Option<String>;

    pub fn takeEventFromRust(this: &PushNotificationsPlugin) -> Option<String>;
}

/// The four values Firebase Cloud Messaging needs on Android, from the
/// Firebase console's Android app settings or its `google-services.json`.
/// Ignored on iOS, which receives push from APNs directly.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirebaseOptions {
    /// `mobilesdk_app_id`, shaped like `1:1234567890:android:abc123`.
    pub application_id: String,
    /// `current_key` under `api_key`.
    pub api_key: String,
    /// `project_id`.
    pub project_id: String,
    /// `project_number`, which FCM calls the sender id.
    pub sender_id: String,
}

/// Which service a [`PushToken`] addresses, and so which API the server sends
/// through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum PushService {
    /// Apple Push Notification service: an iOS device token, hex encoded.
    Apns,
    /// Firebase Cloud Messaging: an Android registration token.
    Fcm,
    /// Web Push: the browser's `PushSubscription` as JSON (`endpoint` and
    /// `keys`), which a server sends to with its VAPID key.
    WebPush,
}

/// The address a server pushes to for this install.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct PushToken {
    /// The service the token belongs to.
    pub service: PushService,
    /// The token itself. Send it to your server; it changes from time to time,
    /// and each change arrives as a [`PushEvent::Token`].
    pub token: String,
}

/// Something that happened with remote push.
#[derive(Debug, Clone, PartialEq)]
pub enum PushEvent {
    /// This install has a token, new or changed. Send it to the server.
    Token(PushToken),
    /// Registering with APNs or FCM failed.
    RegistrationFailed(String),
    /// A push arrived that the system did not display: any push while the app
    /// is in the foreground, and data-only pushes in the background. Show it
    /// yourself with [`crate::Notifications::show`] if it should be seen.
    Message {
        /// The push's custom data. On iOS the whole payload, `aps` included.
        data: serde_json::Map<String, serde_json::Value>,
        /// The notification title, if the push had one.
        title: Option<String>,
        /// The notification body, if the push had one.
        body: Option<String>,
    },
    /// The user tapped a push the system displayed.
    Opened {
        /// `"tap"` for the notification itself, otherwise the button's id.
        action_id: String,
        /// The push's custom data.
        data: serde_json::Map<String, serde_json::Value>,
    },
}

/// How events cross the bridge. Kept apart from [`PushEvent`] so the public
/// type can carry the service a token belongs to, which only Rust knows.
#[cfg(any(target_os = "android", target_os = "ios", test))]
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum WireEvent {
    Token {
        token: String,
    },
    RegistrationFailed {
        error: String,
    },
    Message {
        #[serde(default)]
        data: serde_json::Map<String, serde_json::Value>,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        body: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Opened {
        #[serde(default = "tap")]
        action_id: String,
        #[serde(default)]
        data: serde_json::Map<String, serde_json::Value>,
    },
}

#[cfg(any(target_os = "android", target_os = "ios", test))]
fn tap() -> String {
    crate::notifications::TAP_ACTION.to_string()
}

#[cfg(any(target_os = "android", target_os = "ios", test))]
impl WireEvent {
    fn into_event(self, service: PushService) -> PushEvent {
        match self {
            WireEvent::Token { token } => PushEvent::Token(PushToken { service, token }),
            WireEvent::RegistrationFailed { error } => PushEvent::RegistrationFailed(error),
            WireEvent::Message { data, title, body } => PushEvent::Message { data, title, body },
            WireEvent::Opened { action_id, data } => PushEvent::Opened { action_id, data },
        }
    }
}

/// Remote push: APNs on iOS, Firebase Cloud Messaging on Android.
///
/// ```rust,ignore
/// // In `main`, before `dioxus::launch`, so a push that launched the app is
/// // not missed:
/// let _ = Notifications::new().prepare();
/// let _ = PushNotifications::new().prepare();
///
/// // Then in a component:
/// let plugins = use_context::<NativePlugins>();
/// let (notifications, push) = (plugins.notifications, plugins.push_notifications);
/// spawn(async move {
///     let result = async {
///         notifications.request_permissions().await?;
///         let token = push.register(Some(&FIREBASE_OPTIONS)).await?;
///         // Send token.token to the server.
///         while let Ok(event) = push.next_event().await {
///             match event {
///                 PushEvent::Token(token) => { /* it changed: send it again */ }
///                 PushEvent::Opened { data, .. } => { /* route on data */ }
///                 _ => {}
///             }
///         }
///         Ok::<_, String>(())
///     }
///     .await;
///     if let Err(error) = result {
///         dioxus::logger::tracing::warn!("{error}");
///     }
/// });
/// ```
///
/// [`register`](PushNotifications::register) resolves with the token once
/// APNs or FCM hands one over, or with the platform's refusal. Later token
/// changes and the pushes themselves are queued natively, since a push can
/// start the app before Rust runs, and the native side tells Rust when one is
/// stored (`docs/callbacks.md`): [`next_event`](PushNotifications::next_event)
/// answers at once while events wait, and wakes for the next one otherwise.
///
/// A push can only be *seen* with the notification permission, which is
/// [`crate::Notifications`]'s to ask for — that is why this feature turns that
/// one on. Registering and receiving data pushes need no permission at all.
///
/// Neither platform lets a library do this alone:
///
/// - **iOS** needs the Push Notifications capability — an `aps-environment`
///   entitlement in the app's provisioning profile — and, for data-only
///   pushes, the `remote-notification` background mode. Without the
///   entitlement registration fails, which `register` returns (and the queue
///   reports as [`PushEvent::RegistrationFailed`]).
/// - **Android** needs a Firebase project with this app registered in it.
///   Pass its [`FirebaseOptions`] to [`register`](PushNotifications::register).
///
/// On iOS the token goes to APNs directly; there is no Firebase on that side.
/// A server that sends through FCM for both platforms can still address the
/// APNs token through FCM's APNs support, or send to APNs itself.
///
/// The web and desktop builds are inert, so callers need no cfg of their own:
/// there is no token, `register` fails at once saying so, and `next_event`
/// never yields.
#[derive(Debug, Clone, Copy, Default)]
pub struct PushNotifications;

#[cfg(target_os = "android")]
const SERVICE: PushService = PushService::Fcm;

#[cfg(target_os = "ios")]
const SERVICE: PushService = PushService::Apns;

#[cfg(not(any(
    target_os = "android",
    target_os = "ios",
    all(target_arch = "wasm32", not(feature = "hosted-page"))
)))]
const UNAVAILABLE: &str = "Push notifications are not available here";

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<PushNotificationsHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static PushNotificationsHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return PushNotificationsHandle::new(PUSH_NOTIFICATIONS_CLASS);

        #[cfg(target_os = "ios")]
        {
            let created = PushNotificationsPlugin::new()
                .map_err(|error| format!("Failed to create PushNotificationsPlugin: {error:?}"))?;
            setNotifyFromRust(&created, crate::notify::swift_address())?;
            Ok(created)
        }
    })
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn check(reported: Option<String>) -> Result<(), String> {
    let Some(raw) = reported else {
        return Ok(());
    };
    match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(value) => match value.get("error").and_then(|error| error.as_str()) {
            Some(error) => Err(error.to_string()),
            None => Ok(()),
        },
        Err(_) => Ok(()),
    }
}

/// The answer to the registration in flight, once: `Ok(None)` until there is
/// one, then the token or the platform's refusal.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn take_registration(
    plugin: &PushNotificationsHandle,
) -> Result<Option<Result<PushToken, String>>, String> {
    #[cfg(target_os = "android")]
    let taken = plugin.call_string("takeRegistrationFromRust")?;
    #[cfg(target_os = "ios")]
    let taken = takeRegistrationFromRust(plugin)?;
    let Some(json) = taken else {
        return Ok(None);
    };
    let value: serde_json::Value = serde_json::from_str(&json)
        .map_err(|error| format!("Failed to read the push registration: {error}"))?;
    if let Some(error) = value.get("error").and_then(|error| error.as_str()) {
        return Ok(Some(Err(error.to_string())));
    }
    let token = value
        .get("token")
        .and_then(|token| token.as_str())
        .ok_or("The push registration carried no token")?;
    Ok(Some(Ok(PushToken {
        service: SERVICE,
        token: token.to_string(),
    })))
}

/// The oldest queued event, if any.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn take_event(plugin: &PushNotificationsHandle) -> Result<Option<PushEvent>, String> {
    #[cfg(target_os = "android")]
    let reported = plugin.call_string("takeEventFromRust")?;
    #[cfg(target_os = "ios")]
    let reported = takeEventFromRust(plugin)?;
    let Some(raw) = reported else {
        return Ok(None);
    };
    let wire: WireEvent = serde_json::from_str(&raw)
        .map_err(|error| format!("Failed to read a push event: {error}"))?;
    Ok(Some(wire.into_event(SERVICE)))
}

impl PushNotifications {
    /// A handle on the process-wide plugin, which is made on first use.
    ///
    /// Public so an app can [`prepare`](PushNotifications::prepare) in `main`.
    /// Events are queued natively and shared by every handle.
    pub const fn new() -> Self {
        Self
    }

    /// Whether the app can register for push: Android (FCM), iOS (APNs) and
    /// a browser (Web Push). Elsewhere `register` answers `Err` and
    /// `next_event` waits forever.
    pub const fn is_supported(&self) -> bool {
        cfg!(any(
            target_os = "android",
            target_os = "ios",
            all(target_arch = "wasm32", not(feature = "hosted-page"))
        ))
    }

    /// The app's VAPID public key (URL-safe base64), which Web Push
    /// subscribes with. Call it once at startup, on every platform; it is
    /// used only in a browser.
    pub fn set_web_push_key(&self, key: &str) {
        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        web::set_key(key);

        #[cfg(not(all(target_arch = "wasm32", not(feature = "hosted-page"))))]
        let _ = key;
    }

    /// Start listening for taps on pushes and, on iOS, for the token. Call it
    /// in `main`: a push that launched the app is delivered during launch.
    pub fn prepare(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.keep_unit("prepareFromRust")?;
            #[cfg(target_os = "ios")]
            prepareFromRust(plugin)?;
        }
        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        web::prepare()?;
        Ok(())
    }

    /// Register with APNs or FCM, and return this install's token once the
    /// platform hands it over, or the platform's refusal. The token is also
    /// kept for [`token`](PushNotifications::token), and when it is new or
    /// changed it is queued as a [`PushEvent::Token`] too.
    ///
    /// `firebase` is required on Android unless the app bundles its own
    /// Firebase configuration, and ignored on iOS.
    pub async fn register(&self, firebase: Option<&FirebaseOptions>) -> Result<PushToken, String> {
        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        {
            let _ = firebase;
            web::register().await
        }

        #[cfg(not(any(
            target_os = "android",
            target_os = "ios",
            all(target_arch = "wasm32", not(feature = "hosted-page"))
        )))]
        {
            let _ = firebase;
            Err(UNAVAILABLE.to_string())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let config = serde_json::json!({ "firebase": firebase }).to_string();
            let plugin = plugin()?;
            crate::notify::request(
                "push_notifications",
                "token",
                || {
                    #[cfg(target_os = "android")]
                    let reported = plugin.call_string_str("registerFromRust", &config)?;
                    #[cfg(target_os = "ios")]
                    let reported = registerFromRust(plugin, config.clone())?;
                    check(reported)
                },
                || take_registration(plugin),
            )
            .await?
        }
    }

    /// Stop receiving pushes: the token is invalidated, and a later
    /// [`register`](PushNotifications::register) gets a new one.
    pub fn unregister(&self) -> Result<(), String> {
        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        web::unregister();

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return Ok(());

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string("unregisterFromRust")?;
            #[cfg(target_os = "ios")]
            let reported = unregisterFromRust(plugin)?;
            check(reported)
        }
    }

    /// The last token this install received, if any. Answers at once from
    /// what is stored; [`register`](PushNotifications::register) asks for one.
    pub fn token(&self) -> Result<Option<PushToken>, String> {
        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        return Ok(web::token());

        #[cfg(not(any(
            target_os = "android",
            target_os = "ios",
            all(target_arch = "wasm32", not(feature = "hosted-page"))
        )))]
        return Ok(None);

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let token = plugin.call_string("tokenFromRust")?;
            #[cfg(target_os = "ios")]
            let token = tokenFromRust(plugin)?;
            Ok(token.map(|token| PushToken {
                service: SERVICE,
                token,
            }))
        }
    }

    /// The next token change, push or tap: at once while events are queued,
    /// oldest first, otherwise when the next one arrives. Call it in a loop to
    /// handle them all.
    pub async fn next_event(&self) -> Result<PushEvent, String> {
        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        {
            web::prepare()?;
            crate::notify::next("push_notifications", "event", web::take).await
        }

        // Nothing ever arrives here: a stream with nothing in it, which a
        // loop around it waits on rather than spins.
        #[cfg(not(any(
            target_os = "android",
            target_os = "ios",
            all(target_arch = "wasm32", not(feature = "hosted-page"))
        )))]
        return std::future::pending().await;

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            crate::notify::next("push_notifications", "event", || take_event(plugin)).await
        }
    }
}

/// Web Push: the service worker this crate ships, a subscription made with
/// the app's VAPID key, and the worker's messages as events.
#[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
mod web {
    use super::{PushEvent, PushService, PushToken};
    use std::collections::VecDeque;
    use std::sync::{Mutex, PoisonError};
    use wasm_bindgen::{JsValue, closure::Closure};

    /// The worker, bundled by `dx` beside the app.
    const WORKER: manganis::Asset = manganis::asset!("/src/web/push-sw.js");

    static KEY: Mutex<Option<String>> = Mutex::new(None);
    static TOKEN: Mutex<Option<String>> = Mutex::new(None);
    static EVENTS: Mutex<VecDeque<PushEvent>> = Mutex::new(VecDeque::new());
    static LISTENING: Mutex<bool> = Mutex::new(false);

    pub(super) fn set_key(key: &str) {
        *KEY.lock().unwrap_or_else(PoisonError::into_inner) = Some(key.to_string());
    }

    fn push(event: PushEvent) {
        EVENTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(event);
        crate::notify::wake("push_notifications", "event");
    }

    pub(super) fn take() -> Result<Option<PushEvent>, String> {
        Ok(EVENTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front())
    }

    pub(super) fn token() -> Option<PushToken> {
        TOKEN
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .map(|token| PushToken {
                service: PushService::WebPush,
                token,
            })
    }

    /// Listen for the worker's messages. A page the worker opened for a click
    /// gets that click once it listens: the browser holds the message until
    /// then.
    pub(super) fn prepare() -> Result<(), String> {
        let mut listening = LISTENING.lock().unwrap_or_else(PoisonError::into_inner);
        if *listening {
            return Ok(());
        }
        let received = Closure::<dyn FnMut(String)>::new(|message: String| {
            let Ok(message) = serde_json::from_str::<serde_json::Value>(&message) else {
                return;
            };
            let data = message
                .get("data")
                .and_then(|data| data.as_object())
                .cloned()
                .unwrap_or_default();
            let text = |key: &str| {
                message
                    .get(key)
                    .and_then(|value| value.as_str())
                    .map(str::to_owned)
            };
            match message.get("g3push").and_then(|kind| kind.as_str()) {
                Some("message") => push(PushEvent::Message {
                    data,
                    title: text("title"),
                    body: text("body"),
                }),
                Some("opened") => push(PushEvent::Opened {
                    action_id: text("actionId").unwrap_or_else(|| "tap".into()),
                    data,
                }),
                _ => {}
            }
        });
        crate::web::run(
            "received",
            "if (!('serviceWorker' in navigator)) return;
             navigator.serviceWorker.addEventListener('message', (event) => {
               if (event.data && event.data.g3push) received(JSON.stringify(event.data));
             });
             navigator.serviceWorker.startMessages();",
            &[received.as_ref().clone()],
        )?;
        received.forget();
        *listening = true;
        Ok(())
    }

    pub(super) async fn register() -> Result<PushToken, String> {
        prepare()?;
        let key = KEY
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or("Web Push needs the app's VAPID public key: call set_web_push_key first")?;
        let subscription = crate::web::settle(
            "worker, key",
            "return (async () => {
             if (!('serviceWorker' in navigator) || !('PushManager' in window)) {
               throw new Error('this browser has no Web Push (it needs HTTPS)');
             }
             // The worker lives with the app's assets, so its scope does not
             // cover the page and `serviceWorker.ready` would never settle; push
             // needs no page in scope, only the worker active.
             const registration = await navigator.serviceWorker.register(worker);
             const pending = registration.installing ?? registration.waiting;
             if (!registration.active && pending) {
               await new Promise((resolve) => {
                 pending.addEventListener('statechange', () => {
                   if (pending.state === 'activated' || pending.state === 'redundant') resolve();
                 });
               });
             }
             const permission = await Notification.requestPermission();
             if (permission !== 'granted') throw new Error('notification permission was ' + permission);
             const padded = key + '='.repeat((4 - key.length % 4) % 4);
             const raw = atob(padded.replace(/-/g, '+').replace(/_/g, '/'));
             const applicationServerKey = Uint8Array.from(raw, (c) => c.charCodeAt(0));
             const subscription = (await registration.pushManager.getSubscription())
               ?? (await registration.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey }));
             return JSON.stringify(subscription);
             })();",
            &[JsValue::from_str(&WORKER.to_string()), JsValue::from_str(&key)],
        )
        .await;
        let subscription = match subscription {
            Ok(subscription) => subscription.as_string().unwrap_or_default(),
            Err(error) => {
                let error = crate::web::describe("Web Push registration failed", &error);
                push(PushEvent::RegistrationFailed(error.clone()));
                return Err(error);
            }
        };
        let changed = {
            let mut stored = TOKEN.lock().unwrap_or_else(PoisonError::into_inner);
            let changed = stored.as_deref() != Some(subscription.as_str());
            *stored = Some(subscription.clone());
            changed
        };
        let token = PushToken {
            service: PushService::WebPush,
            token: subscription,
        };
        if changed {
            push(PushEvent::Token(token.clone()));
        }
        Ok(token)
    }

    pub(super) fn unregister() {
        *TOKEN.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let _ = crate::web::run(
            "worker",
            "navigator.serviceWorker?.getRegistration(worker)
               .then((registration) => registration?.pushManager.getSubscription())
               .then((subscription) => subscription?.unsubscribe());",
            &[JsValue::from_str(&WORKER.to_string())],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(json: &str, service: PushService) -> PushEvent {
        serde_json::from_str::<WireEvent>(json)
            .expect("wire event should parse")
            .into_event(service)
    }

    #[test]
    fn events_from_either_platform_parse_into_the_public_shape() {
        assert_eq!(
            event(r#"{"type":"token","token":"abc"}"#, PushService::Fcm),
            PushEvent::Token(PushToken {
                service: PushService::Fcm,
                token: "abc".to_string(),
            })
        );
        let PushEvent::Message { data, title, .. } = event(
            r#"{"type":"message","messageId":"1","title":"Hi","body":null,"data":{"game":"7"}}"#,
            PushService::Fcm,
        ) else {
            panic!("a message");
        };
        assert_eq!(title.as_deref(), Some("Hi"));
        assert_eq!(data["game"], "7");
        // iOS leaves the action out of a plain tap on a push.
        assert_eq!(
            event(r#"{"type":"opened","data":{}}"#, PushService::Apns),
            PushEvent::Opened {
                action_id: "tap".to_string(),
                data: serde_json::Map::new(),
            }
        );
        assert_eq!(
            event(
                r#"{"type":"registrationFailed","error":"no entitlement"}"#,
                PushService::Apns
            ),
            PushEvent::RegistrationFailed("no entitlement".to_string())
        );
    }

    #[test]
    fn firebase_options_reach_kotlin_under_the_names_it_reads() {
        let options = FirebaseOptions {
            application_id: "1:2:android:3".to_string(),
            api_key: "key".to_string(),
            project_id: "project".to_string(),
            sender_id: "2".to_string(),
        };
        let config = serde_json::json!({ "firebase": options });
        for key in ["applicationId", "apiKey", "projectId", "senderId"] {
            assert!(config["firebase"].get(key).is_some(), "{key}");
        }
    }
}

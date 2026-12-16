use crate::permissions::PermissionState;
use serde::{Deserialize, Serialize};

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. The calls go through [`crate::android_bridge`] instead,
/// because the macro's own bindings resolve classes against the calling
/// thread's loader and Dioxus does not call from a thread that has one.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/notifications")]
unsafe extern "Kotlin" {
    pub type NotificationsPlugin;
}

/// The foreground service's module, only in a build with `foreground-service`:
/// its manifest declares the service and the permissions Android asks of one.
/// A module of its own, since `dx` takes one Kotlin block per Rust module.
#[cfg(all(target_os = "android", feature = "foreground-service"))]
mod foreground_module {
    #[manganis::ffi("src/android/notifications_foreground")]
    unsafe extern "Kotlin" {
        pub type NotificationsForeground;
    }
}

#[cfg(target_os = "android")]
const NOTIFICATIONS_CLASS: &str = "dev.dioxus.g3_native_plugins.notifications.NotificationsPlugin";

#[cfg(target_os = "android")]
type NotificationsHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type NotificationsHandle = NotificationsPlugin;

/// iOS answers the settings, add, pending and delivered queries only through
/// completion handlers, so those are started here and their answers taken by
/// id once Swift says one is stored (`takeAnswerFromRust`).
#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type NotificationsPlugin;

    pub fn setNotifyFromRust(this: &NotificationsPlugin, address: u64);

    pub fn prepareFromRust(this: &NotificationsPlugin);

    pub fn startCheckPermissionsFromRust(this: &NotificationsPlugin, id: String);

    pub fn requestPermissionsFromRust(this: &NotificationsPlugin);

    pub fn openSettingsFromRust(this: &NotificationsPlugin);

    pub fn startShowFromRust(this: &NotificationsPlugin, requestJson: String);

    pub fn startPendingFromRust(this: &NotificationsPlugin, id: String);

    pub fn cancelFromRust(this: &NotificationsPlugin, idsJson: String) -> Option<String>;

    pub fn cancelAllFromRust(this: &NotificationsPlugin) -> Option<String>;

    pub fn startActiveFromRust(this: &NotificationsPlugin, id: String);

    pub fn removeActiveFromRust(this: &NotificationsPlugin, idsJson: String) -> Option<String>;

    pub fn removeAllActiveFromRust(this: &NotificationsPlugin) -> Option<String>;

    pub fn createChannelFromRust(this: &NotificationsPlugin, channelJson: String)
    -> Option<String>;

    pub fn deleteChannelFromRust(this: &NotificationsPlugin, id: String) -> Option<String>;

    pub fn channelsFromRust(this: &NotificationsPlugin) -> Option<String>;

    pub fn registerActionTypesFromRust(
        this: &NotificationsPlugin,
        typesJson: String,
    ) -> Option<String>;

    pub fn takeAnswerFromRust(this: &NotificationsPlugin, id: String) -> Option<String>;

    pub fn takeEventFromRust(this: &NotificationsPlugin) -> Option<String>;
}

/// The action id reported when the user taps the notification itself rather
/// than one of its buttons.
pub const TAP_ACTION: &str = "tap";

/// A notification to show now or later.
///
/// ```rust,ignore
/// let reminder = Notification::new(7, "Tee time in 30 minutes")
///     .body("Hole 1, Pine Valley")
///     .schedule(Schedule::At { at_ms: tee_time_ms - 30 * 60_000, allow_while_idle: true });
/// notifications.show(&reminder).await?;
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    /// Identifies the notification for [`Notifications::cancel`] and
    /// [`Notifications::remove_active`]. Showing another with the same id
    /// replaces it.
    pub id: i32,
    /// The bold first line.
    pub title: String,
    /// The text under the title.
    pub body: Option<String>,
    /// Android: the channel to post to, which decides its sound, importance,
    /// and whether it makes any noise at all. A `default` channel is created on
    /// first use when this is `None`. Ignored on iOS.
    pub channel_id: Option<String>,
    /// Groups related notifications together: Android's group key, iOS's
    /// thread identifier.
    pub group: Option<String>,
    /// Which [`ActionType`] supplies this notification's buttons.
    pub action_type_id: Option<String>,
    /// iOS: a sound file in the app bundle to play instead of the default.
    /// Android 8+ takes sound from the channel instead; see [`Channel`].
    pub sound: Option<String>,
    /// Play no sound. On Android 8+ the channel decides, so use a channel with
    /// [`Importance::Low`] for quiet notifications there.
    pub silent: bool,
    /// iOS: the number to show on the app icon. Android: the count some
    /// launchers show on the notification.
    pub badge: Option<u32>,
    /// Android: a drawable resource name for the status-bar icon, which must
    /// be a white-on-transparent silhouette. Falls back to the app icon, which
    /// Android renders as a white square. Ignored on iOS.
    pub icon: Option<String>,
    /// Anything the app wants back when the notification is delivered or
    /// tapped: a route, a record id.
    pub extra: serde_json::Map<String, serde_json::Value>,
    /// When to show it. `None` shows it now.
    pub schedule: Option<Schedule>,
}

impl Notification {
    /// A notification with only an id and a title.
    pub fn new(id: i32, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            ..Self::default()
        }
    }

    /// Set the text under the title.
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// Show it later rather than now.
    pub fn schedule(mut self, schedule: Schedule) -> Self {
        self.schedule = Some(schedule);
        self
    }

    /// Post to an Android channel created with [`Notifications::create_channel`].
    pub fn channel(mut self, channel_id: impl Into<String>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// Give it the buttons of a registered [`ActionType`].
    pub fn action_type(mut self, action_type_id: impl Into<String>) -> Self {
        self.action_type_id = Some(action_type_id.into());
        self
    }

    /// Attach a value the app gets back in [`NotificationEvent`]s.
    pub fn extra(mut self, key: impl Into<String>, value: impl Into<serde_json::Value>) -> Self {
        self.extra.insert(key.into(), value.into());
        self
    }
}

/// When a scheduled notification fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Schedule {
    /// Once, at a moment in time. A moment already past fires immediately.
    #[serde(rename_all = "camelCase")]
    At {
        /// Milliseconds since the Unix epoch.
        at_ms: i64,
        /// Android: fire even in Doze. Costs battery, so only for things the
        /// user would be upset to get late. iOS always delivers on time.
        allow_while_idle: bool,
    },
    /// Repeatedly, every `count` intervals, starting one period from now.
    #[serde(rename_all = "camelCase")]
    Every {
        /// The unit.
        interval: ScheduleInterval,
        /// How many units between firings. iOS refuses repeats more often
        /// than once a minute.
        count: u32,
    },
}

/// The unit of a repeating [`Schedule`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScheduleInterval {
    /// Sixty seconds.
    Minute,
    /// Sixty minutes.
    Hour,
    /// Twenty-four hours.
    Day,
    /// Seven days.
    Week,
}

/// A scheduled notification that has not fired yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingNotification {
    /// The id it was shown with.
    pub id: i32,
    /// Its title.
    pub title: String,
    /// Its body.
    pub body: Option<String>,
    /// When it will fire.
    pub schedule: Option<Schedule>,
}

/// A notification as it comes back from the system: one on screen, or one in
/// a [`NotificationEvent`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeliveredNotification {
    /// The id it was shown with.
    pub id: i32,
    /// Its title.
    pub title: String,
    /// Its body.
    pub body: Option<String>,
    /// Its group or thread.
    pub group: Option<String>,
    /// The action type that supplied its buttons.
    pub action_type_id: Option<String>,
    /// The [`Notification::extra`] it was shown with.
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Something that happened to a notification this app showed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum NotificationEvent {
    /// Delivered while the app was in the foreground.
    Received {
        /// What was delivered.
        notification: DeliveredNotification,
    },
    /// The user tapped the notification or one of its buttons.
    #[serde(rename_all = "camelCase")]
    Action {
        /// [`TAP_ACTION`] for the notification itself, otherwise the
        /// [`Action::id`] of the button.
        action_id: String,
        /// What the user typed, for an [`Action`] with `input`.
        input: Option<String>,
        /// What was tapped.
        notification: DeliveredNotification,
    },
}

/// How insistently an Android channel interrupts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Importance {
    /// Never shown.
    None,
    /// In the shade only, collapsed.
    Min,
    /// Shown, silently.
    Low,
    /// Shown, with sound.
    #[default]
    Default,
    /// Shown, with sound, and peeks onto the screen.
    High,
}

/// What an Android channel shows on the lock screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Visibility {
    /// That a notification arrived, not what it says.
    #[default]
    Private,
    /// All of it.
    Public,
    /// Nothing.
    Secret,
}

/// An Android notification channel: the unit the user turns on and off in
/// Settings, and the owner of a notification's sound and importance on
/// Android 8 and later. iOS has no channels, and the channel calls do nothing
/// there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Channel {
    /// Stable identifier, used by [`Notification::channel_id`].
    pub id: String,
    /// Name shown in Settings.
    pub name: String,
    /// Description shown in Settings.
    pub description: Option<String>,
    /// How insistently it interrupts.
    pub importance: Importance,
    /// What it shows on the lock screen.
    pub visibility: Visibility,
    /// Whether it vibrates.
    pub vibration: bool,
    /// A sound in `res/raw` to play instead of the default, by resource name.
    pub sound: Option<String>,
}

/// A set of buttons a notification can carry, registered once and referred to
/// by [`Notification::action_type_id`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionType {
    /// Identifier for [`Notification::action_type_id`].
    pub id: String,
    /// The buttons, in order. Android shows at most three.
    pub actions: Vec<Action>,
}

/// One button on a notification.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Action {
    /// Reported as [`NotificationEvent::Action::action_id`].
    pub id: String,
    /// The button label.
    pub title: String,
    /// Bring the app to the foreground when tapped. Otherwise the event is
    /// recorded without opening the app, and waits in the queue until the app
    /// runs again to read it.
    pub foreground: bool,
    /// iOS: show it in red.
    pub destructive: bool,
    /// iOS: require the device to be unlocked first.
    pub requires_authentication: bool,
    /// Let the user type a reply, reported as
    /// [`NotificationEvent::Action::input`].
    pub input: bool,
    /// The placeholder in the reply field.
    pub input_placeholder: Option<String>,
    /// iOS: the send button's label.
    pub input_button_title: Option<String>,
}

/// Local notifications: shown now or scheduled, with buttons, on both
/// platforms — the counterpart of Tauri's notification plugin.
///
/// ```rust,ignore
/// let notifications = use_context::<NativePlugins>().notifications;
/// spawn(async move {
///     let result = async {
///         if notifications.check_permissions().await? != PermissionState::Granted {
///             notifications.request_permissions().await?;
///         }
///         notifications.show(&Notification::new(1, "Round saved").body("18 holes, 72")).await?;
///         Ok::<_, String>(())
///     }
///     .await;
///     if let Err(error) = result {
///         dioxus::logger::tracing::warn!("{error}");
///     }
/// });
///
/// // Taps, button presses and foreground deliveries, as they happen:
/// spawn(async move {
///     while let Ok(event) = notifications.next_event().await {
///         if let NotificationEvent::Action { notification, .. } = event {
///             // Route on notification.extra.
///         }
///     }
/// });
/// ```
///
/// Taps and foreground deliveries arrive on platform callbacks, often before
/// the app has rendered anything, so they are queued natively and the native
/// side tells Rust when one is stored (`docs/callbacks.md`):
/// [`next_event`](Notifications::next_event) answers at once while events
/// wait, and wakes for the next one otherwise. A tap that launched the app is
/// only caught if [`prepare`](Notifications::prepare) ran before launching
/// finished, so call it in `main` — [`Notifications::new`] is public for that.
///
/// Android 13 and later asks for the `POST_NOTIFICATIONS` permission at run
/// time, which is what [`request_permissions`](Notifications::request_permissions)
/// raises; older Android grants it at install. iOS always asks. The request
/// resolves once the user has answered.
///
/// iOS answers permission checks, adding a notification, and the pending and
/// delivered lists only through completion handlers, which is why
/// [`check_permissions`](Notifications::check_permissions),
/// [`show`](Notifications::show), [`pending`](Notifications::pending) and
/// [`active`](Notifications::active) are `async fn`s. Android answers them at
/// once. The rest answer at once on both and stay synchronous.
///
/// The same calls work in a browser and on desktop, where this process shows
/// the notifications itself: the browser's Notification API, and Windows
/// toasts, macOS Notification Center or the freedesktop service through
/// `notify-rust`. A click comes back as the same `tap` event. There is no
/// system alarm to hand a schedule to, so a scheduled notification fires only
/// while the app runs. A browser page cannot show buttons or replies (they
/// need a service worker), and Android Chrome refuses page notifications
/// altogether, so there `show` answers `Err`. Desktop shows buttons, and
/// reports which one was pressed, but no reply field. Channels and the
/// foreground service are Android's own and do nothing elsewhere.
#[derive(Debug, Clone, Copy, Default)]
pub struct Notifications;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<NotificationsHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static NotificationsHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return NotificationsHandle::new(NOTIFICATIONS_CLASS);

        #[cfg(target_os = "ios")]
        {
            let created = NotificationsPlugin::new()
                .map_err(|error| format!("Failed to create NotificationsPlugin: {error:?}"))?;
            setNotifyFromRust(&created, crate::notify::swift_address())?;
            Ok(created)
        }
    })
}

/// The native side answers a command with nothing, or with a JSON object
/// carrying `error`.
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

/// Read a JSON answer, turning an `error` object into `Err`.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn parse<T: serde::de::DeserializeOwned>(
    reported: Option<String>,
    what: &str,
) -> Result<T, String> {
    let raw = reported.ok_or_else(|| format!("The platform did not report {what}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&raw).map_err(|error| format!("Failed to read {what}: {error}"))?;
    if let Some(error) = value.get("error").and_then(|error| error.as_str()) {
        return Err(error.to_string());
    }
    serde_json::from_value(value).map_err(|error| format!("Failed to read {what}: {error}"))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn encode<T: Serialize>(value: &T, what: &str) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| format!("Failed to encode {what}: {error}"))
}

/// The permission as both platforms spell it: a bare state name.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn permission(reported: Option<String>) -> Result<PermissionState, String> {
    let state = reported.ok_or("Notification permission was not reported")?;
    serde_json::from_value(serde_json::Value::String(state))
        .map_err(|error| format!("Failed to read notification permission: {error}"))
}

/// Start an iOS query with `start`, handing it a fresh id, and wait for the
/// answer Swift stores under that id. Ids rather than one slot, so two
/// `show`s in flight cannot swap each other's errors.
#[cfg(target_os = "ios")]
async fn ask(
    start: impl FnOnce(&'static NotificationsHandle, String) -> Result<(), String>,
) -> Result<String, String> {
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(1);
    let plugin = plugin()?;
    let id = NEXT.fetch_add(1, Ordering::Relaxed).to_string();
    let started = id.clone();
    crate::notify::request(
        "notifications",
        "answer",
        move || start(plugin, started),
        || Ok(takeAnswerFromRust(plugin, id.clone())?),
    )
    .await
}

/// The oldest queued event, if any.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn take_event(plugin: &NotificationsHandle) -> Result<Option<NotificationEvent>, String> {
    #[cfg(target_os = "android")]
    let reported = plugin.call_string("takeEventFromRust")?;
    #[cfg(target_os = "ios")]
    let reported = takeEventFromRust(plugin)?;
    match reported {
        None => Ok(None),
        Some(_) => parse(reported, "a notification event").map(Some),
    }
}

impl Notifications {
    /// A handle on the process-wide plugin, which is made on first use.
    ///
    /// Public, unlike most plugins here, so an app can
    /// [`prepare`](Notifications::prepare) in `main`. The event queue lives on
    /// the native side, so an early handle and the provider's own see the
    /// same events.
    pub const fn new() -> Self {
        Self
    }

    /// Whether notifications can be shown: everywhere but a hosted page,
    /// whose WebView has no Notification API and whose host does not show
    /// them for it yet.
    pub const fn is_supported(&self) -> bool {
        !cfg!(all(feature = "hosted-page", target_arch = "wasm32"))
    }

    /// Start listening for taps and deliveries. Call it as early as the app
    /// can: a tap that launched the app is delivered during launch, and only
    /// to a listener already in place. Calling it again is harmless.
    pub fn prepare(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.keep_unit("prepareFromRust")?;
            #[cfg(target_os = "ios")]
            prepareFromRust(plugin)?;
        }
        #[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
        platform::prepare();
        Ok(())
    }

    /// Whether the app may show notifications. Android answers at once; iOS
    /// only through a completion handler.
    pub async fn check_permissions(&self) -> Result<PermissionState, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return Ok(platform::permission());

        #[cfg(target_os = "android")]
        return permission(plugin()?.call_string("checkPermissionsFromRust")?);

        #[cfg(target_os = "ios")]
        {
            let answer = ask(|plugin, id| Ok(startCheckPermissionsFromRust(plugin, id)?)).await?;
            permission(Some(answer))
        }
    }

    /// Show the system permission prompt, and return the state once the user
    /// has answered. When there is nothing to ask (granted, refused for good,
    /// or Android before 13, which grants at install) this answers at once
    /// with the state as it is.
    pub async fn request_permissions(&self) -> Result<PermissionState, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return platform::request().await;

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let current = self.check_permissions().await?;
            if !matches!(
                current,
                PermissionState::Prompt | PermissionState::PromptWithRationale
            ) {
                return Ok(current);
            }
            let mut answered = crate::notify::listen("notifications", "permissions");
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit("requestPermissionsFromRust")?;
            #[cfg(target_os = "ios")]
            requestPermissionsFromRust(plugin)?;
            answered.changed().await;
            self.check_permissions().await
        }
    }

    /// Open the app's notification settings: the only way back once the user
    /// has refused.
    pub fn open_settings(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit("openSettingsFromRust")?;
            #[cfg(target_os = "ios")]
            openSettingsFromRust(plugin)?;
        }
        Ok(())
    }

    /// Show a notification now, or schedule it if it has a
    /// [`schedule`](Notification::schedule). Resolves once the platform has
    /// taken it, with its refusal if it did not.
    pub async fn show(&self, notification: &Notification) -> Result<(), String> {
        if let Some(Schedule::Every { count: 0, .. }) = notification.schedule {
            return Err("A repeating schedule needs a count of at least one".to_string());
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return local::show(notification);

        #[cfg(target_os = "android")]
        {
            let json = encode(notification, "the notification")?;
            check(plugin()?.call_string_str("showFromRust", &json)?)
        }

        #[cfg(target_os = "ios")]
        {
            let notification = serde_json::to_value(notification)
                .map_err(|error| format!("Failed to encode the notification: {error}"))?;
            let answer = ask(|plugin, id| {
                let request = serde_json::json!({ "id": id, "notification": notification });
                Ok(startShowFromRust(plugin, request.to_string())?)
            })
            .await?;
            check(Some(answer))
        }
    }

    /// Scheduled notifications that have not fired yet.
    pub async fn pending(&self) -> Result<Vec<PendingNotification>, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return Ok(local::pending());

        #[cfg(target_os = "android")]
        return parse(
            plugin()?.call_string("pendingFromRust")?,
            "pending notifications",
        );

        #[cfg(target_os = "ios")]
        {
            let answer = ask(|plugin, id| Ok(startPendingFromRust(plugin, id)?)).await?;
            parse(Some(answer), "pending notifications")
        }
    }

    /// Cancel scheduled notifications before they fire.
    pub fn cancel(&self, ids: &[i32]) -> Result<(), String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            local::cancel(Some(ids));
            Ok(())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let json = encode(&ids, "notification ids")?;
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string_str("cancelFromRust", &json)?;
            #[cfg(target_os = "ios")]
            let reported = cancelFromRust(plugin, json)?;
            check(reported)
        }
    }

    /// Cancel every scheduled notification.
    pub fn cancel_all(&self) -> Result<(), String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            local::cancel(None);
            Ok(())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string("cancelAllFromRust")?;
            #[cfg(target_os = "ios")]
            let reported = cancelAllFromRust(plugin)?;
            check(reported)
        }
    }

    /// Notifications from this app on screen now.
    pub async fn active(&self) -> Result<Vec<DeliveredNotification>, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return Ok(local::active());

        #[cfg(target_os = "android")]
        return parse(
            plugin()?.call_string("activeFromRust")?,
            "active notifications",
        );

        #[cfg(target_os = "ios")]
        {
            let answer = ask(|plugin, id| Ok(startActiveFromRust(plugin, id)?)).await?;
            parse(Some(answer), "active notifications")
        }
    }

    /// Take notifications off the screen.
    pub fn remove_active(&self, ids: &[i32]) -> Result<(), String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            local::remove_active(Some(ids));
            Ok(())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let json = encode(&ids, "notification ids")?;
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string_str("removeActiveFromRust", &json)?;
            #[cfg(target_os = "ios")]
            let reported = removeActiveFromRust(plugin, json)?;
            check(reported)
        }
    }

    /// Take every notification from this app off the screen.
    pub fn remove_all_active(&self) -> Result<(), String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            local::remove_active(None);
            Ok(())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string("removeAllActiveFromRust")?;
            #[cfg(target_os = "ios")]
            let reported = removeAllActiveFromRust(plugin)?;
            check(reported)
        }
    }

    /// Create or update an Android channel. Once created, Android lets the app
    /// change only its name and description; the rest belongs to the user.
    pub fn create_channel(&self, channel: &Channel) -> Result<(), String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = channel;
            Ok(())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let json = encode(channel, "the channel")?;
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string_str("createChannelFromRust", &json)?;
            #[cfg(target_os = "ios")]
            let reported = createChannelFromRust(plugin, json)?;
            check(reported)
        }
    }

    /// Delete an Android channel.
    pub fn delete_channel(&self, id: &str) -> Result<(), String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = id;
            Ok(())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string_str("deleteChannelFromRust", id)?;
            #[cfg(target_os = "ios")]
            let reported = deleteChannelFromRust(plugin, id.to_string())?;
            check(reported)
        }
    }

    /// The app's Android channels. Always empty on iOS.
    pub fn channels(&self) -> Result<Vec<Channel>, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return Ok(Vec::new());

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string("channelsFromRust")?;
            #[cfg(target_os = "ios")]
            let reported = channelsFromRust(plugin)?;
            parse(reported, "notification channels")
        }
    }

    /// Register the button sets notifications can use, replacing any
    /// registered before.
    pub fn register_action_types(&self, types: &[ActionType]) -> Result<(), String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            local::register(types);
            Ok(())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let json = encode(&types, "the action types")?;
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string_str("registerActionTypesFromRust", &json)?;
            #[cfg(target_os = "ios")]
            let reported = registerActionTypesFromRust(plugin, json)?;
            check(reported)
        }
    }

    /// Android: show `notification` as the notification of a foreground
    /// service that keeps the app running until
    /// [`stop_foreground`](Notifications::stop_foreground). Calling it again
    /// with the same id updates the text in place, silently, even while the
    /// app is in the background.
    ///
    /// The point is the buttons. Without a foreground service Android freezes
    /// a background app within seconds, and a button that does not open the
    /// app waits in the event queue until the user comes back. With one, the
    /// app keeps running, so [`next_event`](Notifications::next_event) wakes
    /// for a press at once.
    ///
    /// The notification cannot be swiped away and its buttons leave it up.
    /// Post it to a [`Importance::Low`] channel, or every start sounds.
    /// Android 12 and later only start a foreground service while the app is
    /// in the foreground, so start it from something the user did in the app.
    /// Swiping the app out of recents stops it.
    ///
    /// The service is declared with the `specialUse` type, which Google Play
    /// asks the app to justify in its listing. An app whose work fits a
    /// specific type (`connectedDevice`, `mediaPlayback`, ...) overrides it in
    /// its own manifest (see the README).
    ///
    /// iOS has no foreground services: inert there, and on the web and
    /// desktop.
    #[cfg(feature = "foreground-service")]
    pub fn start_foreground(&self, notification: &Notification) -> Result<(), String> {
        if notification.schedule.is_some() {
            return Err("A foreground service's notification is shown now, not scheduled".into());
        }

        #[cfg(not(target_os = "android"))]
        return Ok(());

        #[cfg(target_os = "android")]
        {
            let json = encode(notification, "the notification")?;
            check(plugin()?.call_string_str("startForegroundFromRust", &json)?)
        }
    }

    /// Stop the service [`start_foreground`](Notifications::start_foreground)
    /// started, taking its notification down. Harmless when none is running.
    #[cfg(feature = "foreground-service")]
    pub fn stop_foreground(&self) -> Result<(), String> {
        #[cfg(not(target_os = "android"))]
        return Ok(());

        #[cfg(target_os = "android")]
        check(plugin()?.call_string("stopForegroundFromRust")?)
    }

    /// The next tap, button press or foreground delivery: at once while
    /// events are queued, oldest first, otherwise when the next one arrives.
    /// Call it in a loop to handle them all.
    pub async fn next_event(&self) -> Result<NotificationEvent, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return crate::notify::next("notifications", "event", local::take).await;

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            crate::notify::next("notifications", "event", || take_event(plugin)).await
        }
    }
}

/// Web and desktop: notifications this process shows and schedules itself.
///
/// There is no system alarm to hand a schedule to, so a scheduled
/// notification fires only while the app runs. Events are queued here and
/// [`next_event`](Notifications::next_event) is woken through the same
/// `("notifications", "event")` key the native plugins use.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod local;

/// The browser's Notification API.
///
/// A page shows notifications with `new Notification`, which desktop browsers
/// allow and Android Chrome refuses (it wants a service worker); there `show`
/// answers that refusal. Buttons and replies need a service worker too, so a
/// page's notification shows its text only, and a click is its one action.
#[cfg(target_arch = "wasm32")]
#[path = "web.rs"]
mod platform;

/// The desktop's own notifications: Windows toasts and the freedesktop
/// notification service on Linux through `notify-rust`, and on macOS the
/// UserNotifications framework (`macos.rs`) in a `.app`.
#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
#[path = "desktop.rs"]
mod platform;

/// macOS notifications through the UserNotifications framework, as on iOS:
/// under the app's own name and icon, behind the app's own permission, with
/// buttons as categories, and taps reported by the notification center's
/// delegate. The framework needs a `.app` with a bundle identifier (outside
/// one it throws), so a bare binary, as under `cargo run`, keeps `notify-rust`.
///
/// Schedules stay with `local`'s timers, as on Windows and Linux: the
/// notification is handed over when it is due, while the app runs.
#[cfg(target_os = "macos")]
mod macos;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifications_cross_the_bridge_in_the_shape_both_platforms_read() {
        let notification = Notification::new(7, "Tee time")
            .body("Hole 1")
            .action_type("reply")
            .extra("route", "/games/7")
            .schedule(Schedule::At {
                at_ms: 1_800_000_000_000,
                allow_while_idle: true,
            });
        let json = serde_json::to_value(&notification).unwrap();
        assert_eq!(json["actionTypeId"], "reply");
        assert_eq!(json["extra"]["route"], "/games/7");
        assert_eq!(json["schedule"]["kind"], "at");
        assert_eq!(json["schedule"]["atMs"], 1_800_000_000_000_i64);
        assert_eq!(json["schedule"]["allowWhileIdle"], true);
        let every = serde_json::to_value(Schedule::Every {
            interval: ScheduleInterval::Day,
            count: 2,
        })
        .unwrap();
        assert_eq!(
            every,
            serde_json::json!({ "kind": "every", "interval": "day", "count": 2 })
        );
    }

    #[test]
    fn events_from_either_platform_parse() {
        let tap: NotificationEvent = serde_json::from_str(
            r#"{"type":"action","actionId":"tap","input":null,
                "notification":{"id":7,"title":"Tee time","body":"Hole 1","extra":{"route":"/games/7"}}}"#,
        )
        .unwrap();
        let NotificationEvent::Action {
            action_id,
            notification,
            ..
        } = tap
        else {
            panic!("a tap is an action");
        };
        assert_eq!(action_id, TAP_ACTION);
        assert_eq!(notification.extra["route"], "/games/7");
        // Fields a platform leaves out take their defaults.
        let received: NotificationEvent =
            serde_json::from_str(r#"{"type":"received","notification":{"id":1,"title":"Hi"}}"#)
                .unwrap();
        assert!(matches!(received, NotificationEvent::Received { .. }));
    }
}

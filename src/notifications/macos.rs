use super::{Action, ActionType, DeliveredNotification, Notification, TAP_ACTION};
use crate::permissions::PermissionState;
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AllocAnyThread, define_class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSError, NSSet, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationAction, UNNotificationActionOptions, UNNotificationCategory,
    UNNotificationCategoryOptions, UNNotificationDefaultActionIdentifier,
    UNNotificationDismissActionIdentifier, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNNotificationSettings, UNNotificationSound,
    UNTextInputNotificationAction, UNTextInputNotificationResponse, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use std::ptr::NonNull;
use std::sync::{Mutex, OnceLock, PoisonError, mpsc};
use std::time::Duration;

/// Where a notification's `extra` rides in its `userInfo`, as JSON.
const EXTRA_KEY: &str = "g3.extra";
/// How long to wait for the center's own answers (settings, a request
/// taken). They come from a background queue within milliseconds; the
/// permission prompt is never waited on like this.
const ANSWER_WAIT: Duration = Duration::from_secs(5);
const DENIED: &str = "Notifications are off for this app (System Settings > Notifications)";

/// What the last permission request learned, for [`request`].
static ASKED: Mutex<Option<Result<PermissionState, String>>> = Mutex::new(None);

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "G3NativePluginsNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// A notification arriving while the app is in front: shown as a
        /// banner all the same, since the app asked for it, and reported.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            notification: &UNNotification,
            completion: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            if let Some(shown) = summary(&notification.request()) {
                super::local::received(shown);
            }
            completion.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        /// A click on the notification or one of its buttons.
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &DynBlock<dyn Fn()>,
        ) {
            if let Some(shown) = summary(&response.notification().request()) {
                let action = response.actionIdentifier();
                let action_id = if action
                    .isEqualToString(unsafe { UNNotificationDefaultActionIdentifier })
                {
                    TAP_ACTION.to_string()
                } else if action.isEqualToString(unsafe { UNNotificationDismissActionIdentifier }) {
                    "dismiss".to_string()
                } else {
                    action.to_string()
                };
                let any: &AnyObject = response.as_ref();
                let input = any
                    .downcast_ref::<UNTextInputNotificationResponse>()
                    .map(|reply| reply.userText().to_string());
                super::local::acted_on(shown, action_id, input);
            }
            completion.call(());
        }
    }
);

impl Delegate {
    fn new() -> Retained<Self> {
        let this = Self::alloc().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

/// Whether this process is a `.app` with a bundle identifier, which the
/// framework needs.
pub(super) fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let bundle = NSBundle::mainBundle();
        bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")
    })
}

/// The center, with this plugin's delegate in place. An app that set a
/// delegate of its own keeps it, and gets the taps itself.
fn center() -> Retained<UNUserNotificationCenter> {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    let center = UNUserNotificationCenter::currentNotificationCenter();
    INSTALLED.get_or_init(|| {
        if center.delegate().is_none() {
            let delegate = Delegate::new();
            center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            // The center holds its delegate weakly; this one lives as long
            // as the process.
            std::mem::forget(delegate);
        }
    });
    center
}

pub(super) fn prepare() {
    let _ = center();
}

fn options() -> UNAuthorizationOptions {
    UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound | UNAuthorizationOptions::Badge
}

fn status() -> Option<UNAuthorizationStatus> {
    let (sender, receiver) = mpsc::sync_channel(1);
    let block = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        let _ = sender.send(unsafe { settings.as_ref() }.authorizationStatus());
    });
    center().getNotificationSettingsWithCompletionHandler(&block);
    receiver.recv_timeout(ANSWER_WAIT).ok()
}

pub(super) fn permission() -> PermissionState {
    match status() {
        Some(UNAuthorizationStatus::Denied) => PermissionState::Denied,
        Some(UNAuthorizationStatus::NotDetermined) | None => PermissionState::Prompt,
        // Authorized, provisional and ephemeral all let the app post.
        Some(_) => PermissionState::Granted,
    }
}

fn asked() -> std::sync::MutexGuard<'static, Option<Result<PermissionState, String>>> {
    ASKED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks, once the state is undecided; macOS answers at once when it is
/// decided already. An error is macOS refusing to ask at all, as for an
/// app whose bundle is not code signed, and is answered as `Err` rather
/// than passed off as the user's `Denied`.
pub(super) async fn request() -> Result<PermissionState, String> {
    crate::notify::request(
        "notifications",
        "permissions",
        || {
            *asked() = None;
            let block = RcBlock::new(|granted: Bool, error: *mut NSError| {
                *asked() = Some(match unsafe { error.as_ref() } {
                    Some(error) if !granted.as_bool() => Err(format!(
                        "macOS would not ask for notification permission: {}",
                        error.localizedDescription()
                    )),
                    _ if granted.as_bool() => Ok(PermissionState::Granted),
                    _ => Ok(PermissionState::Denied),
                });
                crate::notify::wake("notifications", "permissions");
            });
            center().requestAuthorizationWithOptions_completionHandler(options(), &block);
            Ok(())
        },
        || asked().take().transpose(),
    )
    .await
}

/// Hands the notification to the center now. While the permission is
/// undecided it asks first and posts once allowed, as macOS did for apps
/// on the old API, so a first `show` is not silently lost.
pub(super) fn show(notification: &Notification) -> Result<(), String> {
    let request = request_for(notification)?;
    let center = center();
    match status() {
        Some(UNAuthorizationStatus::Denied) => return Err(DENIED.to_string()),
        Some(UNAuthorizationStatus::NotDetermined) => {
            let asking = center.clone();
            let block = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
                if granted.as_bool() {
                    asking.addNotificationRequest_withCompletionHandler(&request, None);
                }
                crate::notify::wake("notifications", "permissions");
            });
            center.requestAuthorizationWithOptions_completionHandler(options(), &block);
            return Ok(());
        }
        _ => {}
    }
    let (sender, receiver) = mpsc::sync_channel(1);
    let block = RcBlock::new(move |error: *mut NSError| {
        let refusal = unsafe { error.as_ref() }.map(|error| {
            format!(
                "Failed to show the notification: {}",
                error.localizedDescription()
            )
        });
        let _ = sender.send(refusal);
    });
    center.addNotificationRequest_withCompletionHandler(&request, Some(&block));
    match receiver.recv_timeout(ANSWER_WAIT) {
        Ok(Some(refusal)) => Err(refusal),
        _ => Ok(()),
    }
}

fn request_for(notification: &Notification) -> Result<Retained<UNNotificationRequest>, String> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notification.title));
    if let Some(body) = &notification.body {
        content.setBody(&NSString::from_str(body));
    }
    if let Some(group) = &notification.group {
        content.setThreadIdentifier(&NSString::from_str(group));
    }
    if let Some(kind) = &notification.action_type_id {
        content.setCategoryIdentifier(&NSString::from_str(kind));
    }
    if !notification.silent {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    if !notification.extra.is_empty() {
        let extra = serde_json::to_string(&notification.extra)
            .map_err(|error| format!("Failed to encode the notification's extra: {error}"))?;
        let key = NSString::from_str(EXTRA_KEY);
        let value = NSString::from_str(&extra);
        let info = NSDictionary::<NSString, NSString>::from_slices(&[&*key], &[&*value]);
        // SAFETY: a dictionary of strings is a valid `userInfo`.
        unsafe { content.setUserInfo(Retained::cast_unchecked::<NSDictionary>(info).as_ref()) };
    }
    Ok(
        UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&notification.id.to_string()),
            &content,
            None,
        ),
    )
}

/// What the plugin reports for a notification the center hands back.
/// `None` for one it did not post (its identifier is not a number).
fn summary(request: &UNNotificationRequest) -> Option<DeliveredNotification> {
    let id = request.identifier().to_string().parse().ok()?;
    let content = request.content();
    let text = |value: Retained<NSString>| Some(value.to_string()).filter(|text| !text.is_empty());
    let key = NSString::from_str(EXTRA_KEY);
    let extra = content
        .userInfo()
        .objectForKey(key.as_ref())
        .and_then(|value| value.downcast::<NSString>().ok())
        .and_then(|json| serde_json::from_str(&json.to_string()).ok())
        .unwrap_or_default();
    Some(DeliveredNotification {
        id,
        title: content.title().to_string(),
        body: text(content.body()),
        group: text(content.threadIdentifier()),
        action_type_id: text(content.categoryIdentifier()),
        extra,
    })
}

pub(super) fn close(id: i32) {
    let ids = NSArray::from_retained_slice(&[NSString::from_str(&id.to_string())]);
    center().removeDeliveredNotificationsWithIdentifiers(&ids);
}

pub(super) fn register(types: &[ActionType]) {
    let categories: Vec<Retained<UNNotificationCategory>> = types
        .iter()
        .map(|kind| {
            let actions: Vec<Retained<UNNotificationAction>> =
                kind.actions.iter().map(button).collect();
            UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                &NSString::from_str(&kind.id),
                &NSArray::from_retained_slice(&actions),
                &NSArray::new(),
                UNNotificationCategoryOptions::empty(),
            )
        })
        .collect();
    center().setNotificationCategories(&NSSet::from_retained_slice(&categories));
}

fn button(action: &Action) -> Retained<UNNotificationAction> {
    let mut options = UNNotificationActionOptions::empty();
    if action.foreground {
        options |= UNNotificationActionOptions::Foreground;
    }
    if action.destructive {
        options |= UNNotificationActionOptions::Destructive;
    }
    if action.requires_authentication {
        options |= UNNotificationActionOptions::AuthenticationRequired;
    }
    let id = NSString::from_str(&action.id);
    let title = NSString::from_str(&action.title);
    if action.input {
        let send = NSString::from_str(action.input_button_title.as_deref().unwrap_or("Send"));
        let placeholder = NSString::from_str(action.input_placeholder.as_deref().unwrap_or(""));
        let reply = UNTextInputNotificationAction::actionWithIdentifier_title_options_textInputButtonTitle_textInputPlaceholder(
            &id, &title, options, &send, &placeholder,
        );
        return Retained::into_super(reply);
    }
    UNNotificationAction::actionWithIdentifier_title_options(&id, &title, options)
}

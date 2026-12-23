use crate::permissions::PermissionState;

/// macOS answers for a `.app`; Windows and Linux let desktop apps notify
/// without asking.
pub(super) fn permission() -> PermissionState {
    #[cfg(target_os = "macos")]
    if super::macos::available() {
        return super::macos::permission();
    }
    PermissionState::Granted
}

pub(super) async fn request() -> Result<PermissionState, String> {
    #[cfg(target_os = "macos")]
    if super::macos::available() {
        return super::macos::request().await;
    }
    Ok(permission())
}

/// macOS: take over the notification center's delegate, so taps reach the
/// app, including the one that launched it. Windows: the same, by answering
/// for the class it calls.
pub(super) fn prepare() {
    #[cfg(windows)]
    super::windows::prepare();
    #[cfg(target_os = "macos")]
    if super::macos::available() {
        super::macos::prepare();
    }
}

/// macOS: the action types become notification categories. Elsewhere the
/// buttons go with each notification.
pub(super) fn register(_types: &[super::ActionType]) {
    #[cfg(target_os = "macos")]
    if super::macos::available() {
        super::macos::register(_types);
    }
}

pub(super) fn show(
    notification: &super::Notification,
    buttons: &[super::Action],
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if super::macos::available() {
        return super::macos::show(notification);
    }
    #[cfg(windows)]
    if let Some(shown) = super::windows::show(notification, buttons) {
        return shown;
    }
    let mut shown = notify_rust::Notification::new();
    shown.summary(&notification.title);
    if let Some(body) = &notification.body {
        shown.body(body);
    }
    for button in buttons {
        shown.action(&button.id, &button.title);
    }
    // Linux reports a click on the body only as this action.
    #[cfg(not(any(windows, target_os = "macos")))]
    shown.action("default", "Open");
    let handle = shown
        .show()
        .map_err(|error| format!("Failed to show the notification: {error}"))?;
    let id = notification.id;
    // Each notification's answer arrives on its own wait, so it gets a
    // thread until the user acts on it or it leaves the screen.
    let _ = std::thread::Builder::new()
        .name("g3-notification".into())
        .spawn(move || wait(id, handle));
    Ok(())
}

#[cfg(windows)]
fn wait(id: i32, handle: notify_rust::NotificationHandle) {
    use notify_rust::NotificationResponse;

    let _ = handle.wait_for_response(|response: &NotificationResponse| match response {
        NotificationResponse::Default => super::local::acted(id, super::TAP_ACTION.into(), None),
        NotificationResponse::Action(action) => super::local::acted(id, action.clone(), None),
        NotificationResponse::Reply(text) => {
            super::local::acted(id, super::TAP_ACTION.into(), Some(text.clone()))
        }
        NotificationResponse::Closed(_) => super::local::closed(id),
    });
}

#[cfg(not(windows))]
fn wait(id: i32, handle: notify_rust::NotificationHandle) {
    handle.wait_for_action(|action: &str| match action {
        "__closed" => super::local::closed(id),
        "default" | "" => super::local::acted(id, super::TAP_ACTION.into(), None),
        action => super::local::acted(id, action.to_string(), None),
    });
}

/// The desktop keeps its notifications in its own history; the plugin
/// forgets one, and macOS and Windows take it out of theirs.
pub(super) fn close(_id: i32) {
    #[cfg(windows)]
    super::windows::close(_id);
    #[cfg(target_os = "macos")]
    if super::macos::available() {
        super::macos::close(_id);
    }
}

/// One sleeping thread per armed schedule. A cancelled or replaced one
/// finds a newer generation when it wakes, and does nothing.
pub(super) fn arm(id: i32, generation: u64, at_ms: i64) {
    let delay = (at_ms - super::local::now_ms()).max(0) as u64;
    let _ = std::thread::Builder::new()
        .name("g3-notification-timer".into())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            super::local::fire(id, generation);
        });
}

/// Whether the app is in front is not something `notify-rust` can see, so
/// with it each delivery counts as received. macOS reports a delivery to an
/// app in front itself, through its delegate.
pub(super) fn in_front() -> bool {
    #[cfg(target_os = "macos")]
    if super::macos::available() {
        return false;
    }
    true
}

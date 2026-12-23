use super::{
    ActionType, DeliveredNotification, Notification, NotificationEvent, PendingNotification,
    Schedule, ScheduleInterval,
};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

struct Store {
    events: VecDeque<NotificationEvent>,
    /// Scheduled and not yet fired, with the generation its timer carries:
    /// a timer from before a cancel or a replacement finds a newer one.
    pending: BTreeMap<i32, (Notification, u64)>,
    active: BTreeMap<i32, DeliveredNotification>,
    types: Vec<ActionType>,
    generation: u64,
}

static STORE: Mutex<Store> = Mutex::new(Store {
    events: VecDeque::new(),
    pending: BTreeMap::new(),
    active: BTreeMap::new(),
    types: Vec::new(),
    generation: 0,
});

fn store() -> MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn delivered(notification: &Notification) -> DeliveredNotification {
    DeliveredNotification {
        id: notification.id,
        title: notification.title.clone(),
        body: notification.body.clone(),
        group: notification.group.clone(),
        action_type_id: notification.action_type_id.clone(),
        extra: notification.extra.clone(),
    }
}

pub(super) fn now_ms() -> i64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now() as i64;

    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

/// When a schedule next fires, from `now`.
fn due(schedule: &Schedule, now: i64) -> i64 {
    match schedule {
        Schedule::At { at_ms, .. } => *at_ms,
        Schedule::Every { interval, count } => {
            let unit: i64 = match interval {
                ScheduleInterval::Minute => 60_000,
                ScheduleInterval::Hour => 3_600_000,
                ScheduleInterval::Day => 86_400_000,
                ScheduleInterval::Week => 604_800_000,
            };
            now + unit * i64::from(*count)
        }
    }
}

/// Show now, or arm a timer for the schedule.
pub(super) fn show(notification: &Notification) -> Result<(), String> {
    let Some(schedule) = &notification.schedule else {
        return deliver(notification);
    };
    let at = due(schedule, now_ms());
    let generation = {
        let mut store = store();
        store.generation += 1;
        let generation = store.generation;
        store
            .pending
            .insert(notification.id, (notification.clone(), generation));
        generation
    };
    super::platform::arm(notification.id, generation, at);
    Ok(())
}

/// A timer went off. It shows the notification if it is still the one
/// armed, and re-arms a repeating one.
pub(super) fn fire(id: i32, generation: u64) {
    let notification = {
        let store = store();
        match store.pending.get(&id) {
            Some((notification, armed)) if *armed == generation => notification.clone(),
            _ => return,
        }
    };
    // A timer can wake early (a browser clamps long delays): wait again.
    if let Some(Schedule::At { at_ms, .. }) = notification.schedule
        && at_ms > now_ms()
    {
        super::platform::arm(id, generation, at_ms);
        return;
    }
    if let Some(schedule @ Schedule::Every { .. }) = &notification.schedule {
        super::platform::arm(id, generation, due(schedule, now_ms()));
    } else {
        store().pending.remove(&id);
    }
    let _ = deliver(&notification);
}

fn deliver(notification: &Notification) -> Result<(), String> {
    let buttons = notification
        .action_type_id
        .as_deref()
        .and_then(|kind| store().types.iter().find(|known| known.id == kind).cloned())
        .map(|kind| kind.actions)
        .unwrap_or_default();
    super::platform::show(notification, &buttons)?;
    store()
        .active
        .insert(notification.id, delivered(notification));
    if super::platform::in_front() {
        push(NotificationEvent::Received {
            notification: delivered(notification),
        });
    }
    Ok(())
}

/// The user clicked the notification (`action_id` "tap") or a button.
pub(super) fn acted(id: i32, action_id: String, input: Option<String>) {
    let notification = store().active.remove(&id);
    if let Some(notification) = notification {
        push(NotificationEvent::Action {
            action_id,
            input,
            notification,
        });
    }
}

/// As [`acted`], for a platform that knows the notification itself: one
/// shown before this launch is not in the store, and `shown` stands in.
#[cfg(any(windows, target_os = "macos"))]
pub(super) fn acted_on(shown: DeliveredNotification, action_id: String, input: Option<String>) {
    let notification = store().active.remove(&shown.id).unwrap_or(shown);
    push(NotificationEvent::Action {
        action_id,
        input,
        notification,
    });
}

/// The platform delivered a notification while the app was in front.
#[cfg(target_os = "macos")]
pub(super) fn received(shown: DeliveredNotification) {
    let notification = store().active.get(&shown.id).cloned().unwrap_or(shown);
    push(NotificationEvent::Received { notification });
}

/// The notification left the screen without an action.
pub(super) fn closed(id: i32) {
    store().active.remove(&id);
}

fn push(event: NotificationEvent) {
    store().events.push_back(event);
    crate::notify::wake("notifications", "event");
}

pub(super) fn take() -> Result<Option<NotificationEvent>, String> {
    Ok(store().events.pop_front())
}

pub(super) fn pending() -> Vec<PendingNotification> {
    store()
        .pending
        .values()
        .map(|(notification, _)| PendingNotification {
            id: notification.id,
            title: notification.title.clone(),
            body: notification.body.clone(),
            schedule: notification.schedule,
        })
        .collect()
}

pub(super) fn cancel(ids: Option<&[i32]>) {
    let mut store = store();
    match ids {
        Some(ids) => ids.iter().for_each(|id| {
            store.pending.remove(id);
        }),
        None => store.pending.clear(),
    }
}

pub(super) fn active() -> Vec<DeliveredNotification> {
    store().active.values().cloned().collect()
}

pub(super) fn remove_active(ids: Option<&[i32]>) {
    let removed: Vec<i32> = {
        let mut store = store();
        let ids: Vec<i32> = match ids {
            Some(ids) => ids.to_vec(),
            None => store.active.keys().copied().collect(),
        };
        ids.into_iter()
            .filter(|id| store.active.remove(id).is_some())
            .collect()
    };
    for id in removed {
        super::platform::close(id);
    }
}

pub(super) fn register(types: &[ActionType]) {
    store().types = types.to_vec();
    super::platform::register(types);
}

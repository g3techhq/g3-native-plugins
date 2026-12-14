//! How results reach Rust: native code says something is ready, and whatever
//! waits for it wakes and reads it. The contract is in `docs/callbacks.md`.
//!
//! A notification is only a wake-up for `(plugin, kind)`, never the data: the
//! data stays in the native queue or slot it was stored in, read by the
//! plugin's own `take…`/`get…` call. So a notification cannot overtake its
//! data, and one nobody waits for loses nothing.

#![allow(
    dead_code,
    reason = "Only the plugins that wait on native results use every part."
)]

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

#[derive(Default)]
struct Slot {
    /// Notifications so far. A listener remembers the count it last saw.
    count: u64,
    wakers: Vec<Waker>,
}

static SLOTS: Mutex<Option<HashMap<(String, String), Slot>>> = Mutex::new(None);

fn with_slot<T>(plugin: &str, kind: &str, action: impl FnOnce(&mut Slot) -> T) -> T {
    let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
    let slots = slots.get_or_insert_with(HashMap::new);
    let key = (plugin.to_string(), kind.to_string());
    action(slots.entry(key).or_default())
}

/// The key [`listen_any`] waits on, which every notification also bumps.
const ANY: (&str, &str) = ("*", "*");

/// Something for `(plugin, kind)` is ready: wake everything waiting on it.
pub(crate) fn wake(plugin: &str, kind: &str) {
    let mut wakers = with_slot(plugin, kind, |slot| {
        slot.count += 1;
        std::mem::take(&mut slot.wakers)
    });
    wakers.extend(with_slot(ANY.0, ANY.1, |slot| {
        slot.count += 1;
        std::mem::take(&mut slot.wakers)
    }));
    for waker in wakers {
        waker.wake();
    }
}

/// Waits for notifications on one `(plugin, kind)`.
pub(crate) struct Listener {
    plugin: &'static str,
    kind: &'static str,
    seen: u64,
}

/// A listener that counts from now. Take it **before** starting a request or
/// reading a queue, so a notification in between is not missed.
pub(crate) fn listen(plugin: &'static str, kind: &'static str) -> Listener {
    let seen = with_slot(plugin, kind, |slot| slot.count);
    Listener { plugin, kind, seen }
}

/// A listener woken by every notification, whatever its key: for a watcher
/// that re-reads everything it reports (a hosted app's host).
pub(crate) fn listen_any() -> Listener {
    listen(ANY.0, ANY.1)
}

impl Listener {
    /// Returns once a notification has arrived since the listener was made,
    /// or since the last `changed`.
    pub(crate) fn changed(&mut self) -> Changed<'_> {
        Changed { listener: self }
    }
}

/// The future [`Listener::changed`] returns.
pub(crate) struct Changed<'a> {
    listener: &'a mut Listener,
}

impl Future for Changed<'_> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let listener = &mut *self.listener;
        let (plugin, kind, seen) = (listener.plugin, listener.kind, listener.seen);
        let count = with_slot(plugin, kind, |slot| {
            if slot.count == seen {
                slot.wakers.push(context.waker().clone());
            }
            slot.count
        });
        if count == seen {
            return Poll::Pending;
        }
        listener.seen = count;
        Poll::Ready(())
    }
}

/// Start a request with `start`, then wait until `take` has its answer.
///
/// `start` must clear any earlier answer, so `take` cannot hand back a stale
/// one, and the native side must notify `(plugin, kind)` when the answer is
/// stored, failures included.
pub(crate) async fn request<T>(
    plugin: &'static str,
    kind: &'static str,
    start: impl FnOnce() -> Result<(), String>,
    mut take: impl FnMut() -> Result<Option<T>, String>,
) -> Result<T, String> {
    let mut listener = listen(plugin, kind);
    start()?;
    loop {
        if let Some(answer) = take()? {
            return Ok(answer);
        }
        listener.changed().await;
    }
}

/// Wait for the next item `take` reads from a queue: at once if one is
/// waiting, else when the native side notifies `(plugin, kind)`.
pub(crate) async fn next<T>(
    plugin: &'static str,
    kind: &'static str,
    mut take: impl FnMut() -> Result<Option<T>, String>,
) -> Result<T, String> {
    let mut listener = listen(plugin, kind);
    loop {
        if let Some(item) = take()? {
            return Ok(item);
        }
        listener.changed().await;
    }
}

// ---- The bridges ----

/// What Kotlin's `notifyRust(plugin, kind)` runs; `android_bridge` registers
/// it on each plugin class that declares the method.
#[cfg(target_os = "android")]
pub(crate) extern "system" fn from_kotlin(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    plugin: jni::objects::JString<'_>,
    kind: jni::objects::JString<'_>,
) {
    // Nothing may unwind into the JVM.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let plugin: Option<String> = env.get_string(&plugin).ok().map(Into::into);
        let kind: Option<String> = env.get_string(&kind).ok().map(Into::into);
        if let (Some(plugin), Some(kind)) = (plugin, kind) {
            wake(&plugin, &kind);
        }
    }));
}

/// What Swift's `RustNotify.send(plugin, kind)` calls, through the pointer
/// [`swift_address`] hands it.
#[cfg(target_os = "ios")]
extern "C" fn from_swift(plugin: *const std::ffi::c_char, kind: *const std::ffi::c_char) {
    if plugin.is_null() || kind.is_null() {
        return;
    }
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: Swift passes two NUL-terminated strings that live for the
        // length of the call (`withCString`).
        let (plugin, kind) = unsafe {
            (
                std::ffi::CStr::from_ptr(plugin).to_string_lossy(),
                std::ffi::CStr::from_ptr(kind).to_string_lossy(),
            )
        };
        wake(&plugin, &kind);
    });
}

/// The address of [`from_swift`], for a plugin's `setNotifyFromRust`.
#[cfg(target_os = "ios")]
pub(crate) fn swift_address() -> u64 {
    from_swift as extern "C" fn(*const std::ffi::c_char, *const std::ffi::c_char) as usize as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::task::Wake;

    struct Flag(AtomicBool);

    impl Wake for Flag {
        fn wake(self: Arc<Self>) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    fn poll_once<F: Future>(future: Pin<&mut F>, flag: &Arc<Flag>) -> Poll<F::Output> {
        let waker = Waker::from(flag.clone());
        future.poll(&mut Context::from_waker(&waker))
    }

    #[test]
    fn a_listener_wakes_only_for_notifications_after_it_was_made() {
        wake("test", "before");
        let mut listener = listen("test", "before");
        let flag = Arc::new(Flag(AtomicBool::new(false)));
        let mut changed = std::pin::pin!(listener.changed());
        assert!(poll_once(changed.as_mut(), &flag).is_pending());
        wake("test", "before");
        assert!(flag.0.load(Ordering::SeqCst));
        assert!(poll_once(changed.as_mut(), &flag).is_ready());
        // Another kind does not wake it.
        let mut changed = std::pin::pin!(listener.changed());
        assert!(poll_once(changed.as_mut(), &flag).is_pending());
        wake("test", "other");
        assert!(poll_once(changed.as_mut(), &flag).is_pending());
    }

    #[test]
    fn any_listener_wakes_for_every_key() {
        let mut listener = listen_any();
        let flag = Arc::new(Flag(AtomicBool::new(false)));
        let mut changed = std::pin::pin!(listener.changed());
        assert!(poll_once(changed.as_mut(), &flag).is_pending());
        wake("test", "anything");
        assert!(poll_once(changed.as_mut(), &flag).is_ready());
    }

    #[test]
    fn a_request_reads_its_answer_after_the_notification() {
        let answer = Arc::new(Mutex::new(None::<u32>));
        let reader = answer.clone();
        let mut request = std::pin::pin!(request(
            "test",
            "answer",
            || Ok(()),
            move || Ok(reader.lock().unwrap().take()),
        ));
        let flag = Arc::new(Flag(AtomicBool::new(false)));
        assert!(poll_once(request.as_mut(), &flag).is_pending());
        *answer.lock().unwrap() = Some(7);
        wake("test", "answer");
        assert_eq!(poll_once(request.as_mut(), &flag), Poll::Ready(Ok(7)));
    }
}

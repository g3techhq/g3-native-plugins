//! One sheet at a time, so that a double press opens one and not two.

use std::sync::atomic::{AtomicU64, Ordering};

/// How long a request in flight turns others away. A sheet covers the app well
/// before this, so a press that comes later means the sheet is gone, and one
/// answer that never came must not end sharing until the app restarts.
const HELD_MS: u64 = 10_000;

/// When the request in flight began, in milliseconds; 0 for none.
static IN_FLIGHT: AtomicU64 = AtomicU64::new(0);

/// Held while a request is in flight.
pub(crate) struct Turn {
    slot: &'static AtomicU64,
    began: u64,
}

impl Turn {
    /// `None` if another request has only just begun.
    pub(crate) fn take() -> Option<Self> {
        Self::take_at(&IN_FLIGHT, now())
    }

    pub(crate) fn take_at(slot: &'static AtomicU64, now: u64) -> Option<Self> {
        let held = slot.load(Ordering::SeqCst);
        // A clock set back is no reason to turn anyone away.
        if held != 0 && now >= held && now - held < HELD_MS {
            return None;
        }
        slot.compare_exchange(held, now, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| Self { slot, began: now })
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        // Only its own: a later request may have the slot by now.
        let _ = self
            .slot
            .compare_exchange(self.began, 0, Ordering::SeqCst, Ordering::SeqCst);
    }
}

#[cfg(target_arch = "wasm32")]
fn now() -> u64 {
    js_sys::Date::now() as u64
}

#[cfg(not(target_arch = "wasm32"))]
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(1, |since| since.as_millis() as u64)
}

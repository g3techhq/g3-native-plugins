//! The app's own window, for the plugins that open something over it or bring
//! it back.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowThreadProcessId,
    IsWindowVisible,
};
use windows::core::BOOL;

/// This process's window in front, else its topmost visible one. A minimised
/// window counts as visible.
pub(crate) fn main_window() -> Option<HWND> {
    // SAFETY: no arguments.
    let front = unsafe { GetForegroundWindow() };
    if is_ours(front) {
        return Some(front);
    }
    let mut found = HWND::default();
    // SAFETY: the callback writes to `found`, which outlives the call. An
    // `Err` only means the callback stopped it early.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut found as isize)) };
    (!found.is_invalid()).then_some(found)
}

fn is_ours(window: HWND) -> bool {
    if window.is_invalid() {
        return false;
    }
    let mut process = 0;
    // SAFETY: any window handle may be asked about; a dead one answers 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process == std::process::id()
}

unsafe extern "system" fn visit(window: HWND, found: LPARAM) -> BOOL {
    // SAFETY: as in `is_ours`.
    let is_main = is_ours(window)
        && unsafe { IsWindowVisible(window) }.as_bool()
        // An owned window is a dialog or a tooltip.
        && unsafe { GetWindow(window, GW_OWNER) }.map_or(true, |owner| owner.is_invalid());
    if !is_main {
        return true.into();
    }
    // SAFETY: `main_window` passed a pointer to its own HWND.
    unsafe { *(found.0 as *mut HWND) = window };
    false.into()
}

/// Brings the app's window back, as clicking its notification should.
#[cfg(feature = "notifications")]
pub(crate) fn bring_to_front() {
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
    };

    if let Some(window) = main_window() {
        // SAFETY: a window of this process; a dead handle is refused.
        unsafe {
            if IsIconic(window).as_bool() {
                let _ = ShowWindowAsync(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
        }
    }
}

//! The app's own window, for the plugins that open something over it or bring
//! it back.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowThreadProcessId,
    IsWindowVisible,
};
use windows::core::BOOL;

/// Runs `job` on the thread that made `window` and waits for its answer. A
/// hosted app's plugin calls come in on another thread, and what Windows opens
/// over a window belongs to the window's own.
///
/// The job is posted, not sent: Windows refuses COM calls to other processes
/// from inside a sent message.
#[cfg(feature = "clipboard")]
pub(crate) fn on_window_thread<R: Send + 'static>(
    window: HWND,
    job: impl FnOnce() -> R + Send + 'static,
) -> Result<R, String> {
    use std::sync::{PoisonError, atomic, mpsc};
    use windows::Win32::Foundation::WPARAM;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_GETMESSAGE,
    };

    static NEXT: atomic::AtomicUsize = atomic::AtomicUsize::new(1);

    // SAFETY: any window handle may be asked about; a dead one answers 0.
    let thread = unsafe { GetWindowThreadProcessId(window, None) };
    // SAFETY: no arguments.
    if thread == unsafe { GetCurrentThreadId() } {
        return Ok(job());
    }
    let id = NEXT.fetch_add(1, atomic::Ordering::Relaxed);
    let (answer, answered) = mpsc::channel();
    let jobs = || JOBS.lock().unwrap_or_else(PoisonError::into_inner);
    jobs().push((
        id,
        Box::new(move || {
            let _ = answer.send(job());
        }),
    ));
    // SAFETY: `run_job` has the signature the hook wants, and only runs on that
    // thread of this process. The hook comes off again below.
    let ran =
        unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(run_job), None, thread) }.and_then(|hook| {
            // SAFETY: a message with no pointers in it.
            let posted = unsafe { PostThreadMessageW(thread, RUN_JOB, WPARAM(id), LPARAM(0)) }
                .map(|()| answered.recv_timeout(std::time::Duration::from_secs(5)));
            // SAFETY: the hook made above.
            let _ = unsafe { UnhookWindowsHookEx(hook) };
            posted
        });
    // Still there if the window's thread never came for it.
    jobs().retain(|(waiting, _)| *waiting != id);
    match ran {
        Ok(Ok(result)) => Ok(result),
        Ok(Err(_)) => Err("The app window did not answer".to_string()),
        Err(error) => Err(error.message()),
    }
}

/// `WM_APP` and a number of our own; only looked at on messages without a window.
#[cfg(feature = "clipboard")]
const RUN_JOB: u32 = 0x8000 + 0x673;

/// A job for a window's thread, and the id its message names it by.
#[cfg(feature = "clipboard")]
type WindowJob = (usize, Box<dyn FnOnce() + Send>);

#[cfg(feature = "clipboard")]
static JOBS: std::sync::Mutex<Vec<WindowJob>> = std::sync::Mutex::new(Vec::new());

#[cfg(feature = "clipboard")]
unsafe extern "system" fn run_job(
    code: i32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, HC_ACTION, MSG};

    if code == HC_ACTION as i32 {
        // SAFETY: for `HC_ACTION`, Windows passes the message being read.
        let message = unsafe { &*(lparam.0 as *const MSG) };
        if message.message == RUN_JOB && message.hwnd.is_invalid() {
            let job = {
                let mut jobs = JOBS
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let at = jobs.iter().position(|(id, _)| *id == message.wParam.0);
                at.map(|at| jobs.remove(at).1)
            };
            if let Some(job) = job {
                job();
            }
        }
    }
    // SAFETY: passes on what Windows gave this hook.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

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

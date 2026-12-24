use windows::{
    ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager},
    Foundation::TypedEventHandler,
    Win32::{
        Foundation::HWND,
        UI::{Input::KeyboardAndMouse::GetActiveWindow, Shell::IDataTransferManagerInterop},
    },
    core::{HSTRING, Ref, factory},
};

thread_local! {
    /// Per thread, because the sheet belongs to a window and a window to
    /// the thread that made it; the registered handler is a WinRT object
    /// that stays on that thread too.
    pub(super) static SHEET: std::cell::RefCell<ShareSheet> = std::cell::RefCell::default();
}

/// Opens the sheet over the app's window, on that window's thread.
///
/// An event handler of a native app is on that thread already, and its active
/// window is the one the click came from. A hosted page's call is not: it comes
/// in on the plugins' thread, which has no window of its own.
pub(super) fn show(text: String) -> Result<(), String> {
    // SAFETY: no arguments; it reads the calling thread's state.
    let active = unsafe { GetActiveWindow() };
    let window = if active.is_invalid() {
        crate::windows_window::main_window()
            .ok_or_else(|| "There is no window to share from".to_string())?
    } else {
        active
    };
    // A handle is only a number; as a pointer it could not change threads.
    let handle = window.0 as usize;
    crate::windows_window::on_window_thread(window, move || {
        SHEET.with_borrow_mut(|sheet| sheet.show(HWND(handle as *mut _), text))
    })?
}

#[derive(Default)]
pub(super) struct ShareSheet {
    registered: Option<(DataTransferManager, i64)>,
    /// Set once an open sheet has taken the text: Windows asks for it only
    /// when the sheet is on screen, so this is how a test knows it was.
    pub(super) answered: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl ShareSheet {
    fn show(&mut self, window: HWND, text: String) -> Result<(), String> {
        let interop =
            factory::<DataTransferManager, IDataTransferManagerInterop>().map_err(describe)?;
        // SAFETY: `window` is a live top-level window of this thread.
        let manager: DataTransferManager =
            unsafe { interop.GetForWindow(window) }.map_err(describe)?;

        if let Some((previous, token)) = self.registered.take() {
            let _ = previous.RemoveDataRequested(token);
        }
        let title = HSTRING::from("Share");
        let body = HSTRING::from(text);
        let answered = std::sync::Arc::clone(&self.answered);
        let handler = TypedEventHandler::new(move |_, args: Ref<DataRequestedEventArgs>| {
            let data = args.ok()?.Request()?.Data()?;
            // Windows shows an error instead of the sheet for a
            // package without a title.
            data.Properties()?.SetTitle(&title)?;
            data.SetText(&body)?;
            answered.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        });
        let token = manager.DataRequested(&handler).map_err(describe)?;
        self.registered = Some((manager, token));

        // SAFETY: as for `GetForWindow`.
        unsafe { interop.ShowShareUIForWindow(window) }.map_err(describe)
    }
}

fn describe(error: windows::core::Error) -> String {
    format!("Unable to open the share sheet: {}", error.message())
}

use windows::{
    ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager},
    Foundation::TypedEventHandler,
    Win32::UI::{Input::KeyboardAndMouse::GetActiveWindow, Shell::IDataTransferManagerInterop},
    core::{HSTRING, Ref, factory},
};

thread_local! {
    /// Per thread, because the sheet belongs to a window and a window to
    /// the thread that made it; the registered handler is a WinRT object
    /// that stays on that thread too.
    pub(super) static SHEET: std::cell::RefCell<ShareSheet> = std::cell::RefCell::default();
}

/// Opens the sheet for the calling thread's active window.
pub(super) fn show(text: String) -> Result<(), String> {
    SHEET.with_borrow_mut(|sheet| sheet.show(text))
}

#[derive(Default)]
pub(super) struct ShareSheet {
    registered: Option<(DataTransferManager, i64)>,
    /// Set once an open sheet has taken the text: Windows asks for it only
    /// when the sheet is on screen, so this is how a test knows it was.
    pub(super) answered: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl ShareSheet {
    pub(super) fn show(&mut self, text: String) -> Result<(), String> {
        // Event handlers run on the UI thread, where the active window is
        // the one the click came from.
        // SAFETY: no arguments; it reads the calling thread's state.
        let window = unsafe { GetActiveWindow() };
        if window.is_invalid() {
            return Err("There is no window to share from".to_string());
        }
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

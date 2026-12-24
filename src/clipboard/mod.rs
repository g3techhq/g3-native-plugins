/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. Android calls go through [`crate::android_bridge`] so
/// they resolve the class through the app's loader on Dioxus worker threads.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/clipboard")]
unsafe extern "Kotlin" {
    pub type ClipboardPlugin;
}

#[cfg(target_os = "android")]
const CLIPBOARD_CLASS: &str = "net.g3tech.native_plugins.clipboard.ClipboardPlugin";

#[cfg(target_os = "android")]
type ClipboardHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type ClipboardHandle = ClipboardPlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
#[allow(
    missing_docs,
    reason = "These native FFI declarations mirror the platform bridge rather than the Rust API."
)]
unsafe extern "Swift" {
    /// Native Apple clipboard and share-sheet bridge.
    pub type ClipboardPlugin;

    /// Copies text to the Apple platform clipboard.
    pub fn copyToClipboardFromRust(this: &ClipboardPlugin, text: String) -> String;

    /// Opens the Apple platform share sheet.
    pub fn shareFromRust(this: &ClipboardPlugin, text: String) -> String;
}

/// The system clipboard and share sheet.
///
/// Copying and sharing are `async fn`s because the browser's Clipboard and Web
/// Share APIs answer with a promise, and a refusal (no permission, no user
/// gesture, a dismissed sheet) only shows up when it settles. Everywhere else
/// they finish on the first poll.
///
/// ```rust,ignore
/// spawn(async move {
///     let result = async {
///         if Clipboard.has_share_sheet() {
///             Clipboard.share(text).await?;
///         } else {
///             Clipboard.copy_to_clipboard(text).await?;
///             // say "Link copied"
///         }
///         Ok::<_, String>(())
///     }
///     .await;
///     if let Err(error) = result {
///         dioxus::logger::tracing::warn!("{error}");
///     }
/// });
/// ```
///
/// Android and iOS use their own clipboard and share sheet. Desktop copies on
/// Windows, macOS and Linux, and shares through Windows' Share sheet; macOS and
/// Linux have no sheet here, so `share` copies. A hosted page uses its host's.
#[derive(Debug, Clone, Copy, Default)]
pub struct Clipboard;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<ClipboardHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static ClipboardHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return ClipboardHandle::new(CLIPBOARD_CLASS);

        #[cfg(target_os = "ios")]
        ClipboardPlugin::new()
            .map_err(|error| format!("Failed to create ClipboardPlugin: {error:?}"))
    })
}

// Opened on first use rather than at startup: a server has no clipboard to
// open. On Linux the copied text is served from this process for as long as
// the clipboard object lives, so it is kept for the life of the process, not
// reopened for each copy.
#[cfg(desktop)]
static SYSTEM: std::sync::Mutex<Option<arboard::Clipboard>> = std::sync::Mutex::new(None);

impl Clipboard {
    /// A handle on the process-wide plugin, which is made on first use. Make
    /// one wherever it is needed (a component, a handler, `main`, a `#[host]`
    /// function): every handle reaches the same plugin.
    pub const fn new() -> Self {
        Self
    }

    /// Whether copying works here: everywhere. Whether `share` opens a sheet or
    /// copies is [`has_share_sheet`](Self::has_share_sheet).
    pub const fn is_supported(&self) -> bool {
        cfg!(any(
            target_arch = "wasm32",
            target_os = "android",
            target_os = "ios",
            desktop
        ))
    }

    /// Copies `text` to the system clipboard. On the web, an error if the
    /// browser refuses (no permission, or not in answer to a user gesture).
    pub async fn copy_to_clipboard(&self, text: String) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit_str("copyToClipboardFromRust", &text)?;
            #[cfg(target_os = "ios")]
            copyToClipboardFromRust(plugin, text)?;
            Ok(())
        }

        #[cfg(desktop)]
        {
            let mut system = SYSTEM
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if system.is_none() {
                let opened = arboard::Clipboard::new()
                    .map_err(|error| format!("The clipboard is not available: {error}"))?;
                *system = Some(opened);
            }
            system
                .as_mut()
                .expect("opened above")
                .set_text(text)
                .map_err(|error| format!("Unable to write to the clipboard: {error}"))
        }

        #[cfg(target_arch = "wasm32")]
        {
            crate::forward_to_host!("clipboard", "copy", { "text": text });
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            web::copy(text).await
        }
    }

    /// Opens the platform share sheet with `text`, or copies it where there is
    /// none: see [`Self::has_share_sheet`]. On the web, an error if the browser
    /// refuses or the user dismisses the sheet.
    pub async fn share(&self, text: String) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit_str("shareFromRust", &text)?;
            #[cfg(target_os = "ios")]
            shareFromRust(plugin, text)?;
            Ok(())
        }

        #[cfg(all(desktop, windows))]
        {
            windows_share::show(text)
        }

        #[cfg(all(desktop, not(windows)))]
        {
            self.copy_to_clipboard(text).await
        }

        #[cfg(target_arch = "wasm32")]
        {
            crate::forward_to_host!("clipboard", "share", { "text": text });
            #[allow(unreachable_code, reason = "A hosted page has already returned.")]
            web::share(text).await
        }
    }

    /// Whether [`Self::share`] opens a share sheet rather than copying, so an
    /// app can say "copied" when it did not share. True on both phones, in a
    /// hosted page, on Windows, and in a browser with the Web Share API
    /// (desktop Firefox, for one, has none).
    pub fn has_share_sheet(&self) -> bool {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        return true;

        #[cfg(desktop)]
        return cfg!(windows);

        #[cfg(target_arch = "wasm32")]
        {
            if cfg!(feature = "hosted-page") {
                return true;
            }
            web_sys::window()
                .and_then(|window| js_sys::Reflect::get(&window.navigator(), &"share".into()).ok())
                .is_some_and(|share| share.is_function())
        }
    }
}

/// The browser's Clipboard and Web Share APIs, awaited: both answer with a
/// promise, and only its rejection says the browser refused.
#[cfg(target_arch = "wasm32")]
mod web;

/// Windows' Share sheet, through the interop Win32 apps use to reach it.
///
/// The sheet asks for its data with an event once it opens, so the handler is
/// registered just before each share. The previous one is removed first, or a
/// share would answer with every earlier text as well.
#[cfg(windows)]
mod windows_share;

#[cfg(test)]
#[cfg(desktop)]
mod tests {
    use super::Clipboard;

    /// Desktop calls finish on their first poll, so a test needs no executor.
    fn now<F: std::future::Future>(future: F) -> F::Output {
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        match std::pin::pin!(future).poll(&mut context) {
            std::task::Poll::Ready(output) => output,
            std::task::Poll::Pending => panic!("a desktop clipboard call waited"),
        }
    }

    /// Touches the real clipboard, so it is opt-in:
    /// `cargo test --features clipboard -- --ignored clipboard::tests`.
    #[test]
    #[ignore = "writes the system clipboard"]
    fn desktop_copy_reaches_the_system_clipboard() {
        let mut reader = arboard::Clipboard::new().expect("a desktop session has a clipboard");
        let before = reader.get_text().ok();

        let clipboard = Clipboard::new();
        let text = "g3-native-plugins clipboard test".to_string();
        now(clipboard.copy_to_clipboard(text.clone())).expect("copied");
        assert_eq!(reader.get_text().expect("readable"), text);

        if let Some(before) = before {
            let _ = reader.set_text(before);
        }
    }

    /// Opens Windows' share sheet over a real window and keeps it up for a few
    /// seconds, long enough to see that it holds the text.
    #[cfg(windows)]
    #[test]
    #[ignore = "opens the share sheet on screen"]
    fn windows_share_sheet_opens_from_the_active_window() {
        share_sheet_opens(false);
    }

    /// The same from a thread without a window, as a hosted page's calls are.
    #[cfg(windows)]
    #[test]
    #[ignore = "opens the share sheet on screen"]
    fn windows_share_sheet_opens_from_another_thread() {
        share_sheet_opens(true);
    }

    #[cfg(windows)]
    fn share_sheet_opens(from_another_thread: bool) {
        use std::time::{Duration, Instant};
        use windows::{
            Win32::{
                Foundation::{HWND, LPARAM, LRESULT, WPARAM},
                System::LibraryLoader::GetModuleHandleW,
                UI::WindowsAndMessaging::{
                    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG,
                    PM_REMOVE, PeekMessageW, RegisterClassW, SW_SHOW, SetForegroundWindow,
                    ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
                },
            },
            core::w,
        };

        unsafe extern "system" fn procedure(
            window: HWND,
            message: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }

        // SAFETY: a window class and window owned by this test's thread, and
        // destroyed before it returns.
        unsafe {
            // The apartment a UI thread has: tao's OleInitialize gives the
            // app's main thread the same.
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            );
            let instance = GetModuleHandleW(None).expect("module handle");
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: w!("G3ShareSheetTest"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("G3ShareSheetTest"),
                w!("Share sheet test"),
                WS_OVERLAPPEDWINDOW,
                200,
                200,
                640,
                400,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .expect("window");
            let _ = ShowWindow(window, SW_SHOW);
            // The sheet opens only over the foreground window, and Windows
            // lets a process take the foreground only after its own input. In
            // an app the click is that input; here a tap of Alt stands in.
            {
                use windows::Win32::UI::Input::KeyboardAndMouse::{
                    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_MENU,
                };
                let key = |flags| INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_MENU,
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                };
                let taps = [key(Default::default()), key(KEYEVENTF_KEYUP)];
                SendInput(&taps, size_of::<INPUT>() as i32);
            }
            let _ = SetForegroundWindow(window);
            assert_eq!(
                windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow(),
                window,
                "the test window could not take the foreground; run it from a terminal on the desktop",
            );

            let clipboard = Clipboard::new();
            let text = "A video\nhttps://youtu.be/dQw4w9WgXcQ".to_string();
            let mut elsewhere = None;
            let mut shared = Ok(());
            if from_another_thread {
                elsewhere = Some(std::thread::spawn(move || now(clipboard.share(text))));
            } else {
                shared = now(clipboard.share(text));
            }

            // The sheet asks for its data through the message loop.
            let until = Instant::now() + Duration::from_secs(8);
            let mut message = MSG::default();
            while Instant::now() < until {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            let _ = DestroyWindow(window);
            if let Some(elsewhere) = elsewhere {
                shared = elsewhere.join().expect("the sharing thread");
            }
            shared.expect("the share sheet opened");
            // Windows asks for the data only once the sheet is on screen.
            assert!(
                super::windows_share::SHEET
                    .with_borrow(|sheet| sheet.answered.load(std::sync::atomic::Ordering::SeqCst)),
                "the sheet never asked for the text",
            );
        }
    }
}

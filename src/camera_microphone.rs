use crate::permissions::PermissionState;
use serde::{Deserialize, Serialize};

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. The calls go through [`crate::android_bridge`] instead,
/// because the macro's own bindings resolve classes against the calling
/// thread's loader and Dioxus does not call from a thread that has one.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/camera_microphone")]
unsafe extern "Kotlin" {
    pub type CameraMicrophonePlugin;
}

#[cfg(target_os = "android")]
const CAMERA_MICROPHONE_CLASS: &str =
    "net.g3tech.native_plugins.camera_microphone.CameraMicrophonePlugin";

#[cfg(target_os = "android")]
type CameraMicrophoneHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type CameraMicrophoneHandle = CameraMicrophonePlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type CameraMicrophonePlugin;

    pub fn checkPermissionsFromRust(this: &CameraMicrophonePlugin) -> Option<String>;

    pub fn requestCameraFromRust(this: &CameraMicrophonePlugin);

    pub fn requestMicrophoneFromRust(this: &CameraMicrophonePlugin);

    pub fn openSettingsFromRust(this: &CameraMicrophonePlugin);

    pub fn setCapturingFromRust(this: &CameraMicrophonePlugin, capturing: bool);

    pub fn setNotifyFromRust(this: &CameraMicrophonePlugin, address: u64);
}

/// Whether the app may use the camera and the microphone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturePermissions {
    /// `CAMERA` on Android, `NSCameraUsageDescription` on iOS.
    pub camera: PermissionState,
    /// `RECORD_AUDIO` on Android, `NSMicrophoneUsageDescription` on iOS.
    pub microphone: PermissionState,
}

/// The permission state around `getUserMedia`, not a capture API of its own.
///
/// Camera and microphone capture in a Dioxus app is ordinary web code: call
/// `navigator.mediaDevices.getUserMedia` from the page and it works. wry
/// already bridges the WebView's permission callbacks on both platforms — its
/// `WebChromeClient` asks Android for `CAMERA` and `RECORD_AUDIO` when the page
/// requests capture, and its `WKUIDelegate` grants WebKit's request so iOS
/// raises the system prompt. This plugin does not touch either, because
/// replacing those delegates would take the file chooser and JS dialogs with
/// it.
///
/// What it adds is the part JavaScript cannot reach:
///
/// - reading permission state **before** calling `getUserMedia`, so the app can
///   show something better than a failed camera,
/// - prompting at a moment of the app's choosing rather than mid-flow,
/// - opening the app's Settings page, which is the only route back once the
///   user has refused for good,
/// - keeping the iOS audio session usable when the app both plays and records.
///
/// Declare the permissions in `Dioxus.toml`, which is what actually makes
/// capture possible; without these the OS refuses before any prompt appears:
///
/// ```toml
/// [permissions]
/// camera = { description = "Show your swing to your partner" }
/// microphone = { description = "Talk to your partner" }
/// ```
///
/// A prompt is answered whenever the user gets to it, so the requests are
/// `async fn`s: the native side tells Rust when the answer is in
/// (`docs/callbacks.md`), and the future wakes then with the new state.
///
/// ```rust,ignore
/// let capture = CameraMicrophone::new();
/// spawn(async move {
///     let result = async {
///         // Ask before the page calls getUserMedia, so a refusal is not a dead end.
///         let state = match capture.check_permissions()?.camera {
///             PermissionState::Prompt | PermissionState::PromptWithRationale => {
///                 capture.request_camera().await?.camera
///             }
///             state => state,
///         };
///         if state == PermissionState::Denied {
///             // Only Settings can undo this.
///             capture.open_settings()?;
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
/// The same calls work in a browser: the state comes from the Permissions API,
/// and a request asks for a stream (`getUserMedia`), which is what raises the
/// browser's prompt, then stops it at once. On desktop a WebView's capture is
/// not behind an app permission the app can read or ask for: the WebView asks
/// for itself when the page calls `getUserMedia`. There every state reads
/// [`PermissionState::Granted`] and a request answers with that at once, so
/// the same code goes straight on to start the stream.
#[derive(Debug, Clone, Copy, Default)]
pub struct CameraMicrophone;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<CameraMicrophoneHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static CameraMicrophoneHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return CameraMicrophoneHandle::new(CAMERA_MICROPHONE_CLASS);

        #[cfg(target_os = "ios")]
        {
            let created = CameraMicrophonePlugin::new()
                .map_err(|error| format!("Failed to create CameraMicrophonePlugin: {error:?}"))?;
            setNotifyFromRust(&created, crate::notify::swift_address())?;
            Ok(created)
        }
    })
}

/// Which prompt a request raises.
#[cfg(any(target_os = "android", target_os = "ios"))]
#[derive(Clone, Copy)]
enum Prompt {
    Camera,
    Microphone,
}

impl CameraMicrophone {
    /// A handle on the process-wide plugin, which is made on first use. Make
    /// one wherever it is needed (a component, a handler, `main`, a `#[host]`
    /// function): every handle reaches the same plugin.
    pub const fn new() -> Self {
        Self
    }

    /// Construct the native plugin without asking for anything yet.
    pub fn prepare(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        plugin()?;
        Ok(())
    }

    /// Whether the platform has permission state to report: always, as the
    /// docs above describe for each one.
    pub const fn is_supported(&self) -> bool {
        true
    }

    /// What the app is allowed to capture right now. Cheap: it asks the
    /// platform, which answers at once.
    ///
    /// A browser answers the Permissions API with a promise, so there the first
    /// read says [`PermissionState::Prompt`] until it has answered (and stays
    /// so in a browser without a `camera` permission name, such as Firefox);
    /// a request always ends with the real state.
    pub fn check_permissions(&self) -> Result<CapturePermissions, String> {
        #[cfg(target_arch = "wasm32")]
        return Ok(CapturePermissions {
            camera: crate::web::permission("camera"),
            microphone: crate::web::permission("microphone"),
        });

        #[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
        return Ok(CapturePermissions {
            camera: PermissionState::Granted,
            microphone: PermissionState::Granted,
        });

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            let reported = plugin.call_string("checkPermissionsFromRust")?;
            #[cfg(target_os = "ios")]
            let reported = checkPermissionsFromRust(plugin)?;
            let json =
                reported.ok_or_else(|| "Capture permissions were not reported".to_string())?;
            serde_json::from_str(&json)
                .map_err(|error| format!("Failed to read capture permissions: {error}"))
        }
    }

    /// Show the system camera prompt, and return the state once the user has
    /// answered.
    ///
    /// When there is nothing to ask this answers at once with the state as it
    /// is: already granted, or [`PermissionState::Denied`], after which
    /// neither platform shows the dialog again. Send the user to
    /// [`open_settings`](CameraMicrophone::open_settings) then.
    pub async fn request_camera(&self) -> Result<CapturePermissions, String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        return self.ask(Prompt::Camera).await;

        #[cfg(target_arch = "wasm32")]
        {
            web::request("camera").await?;
            self.check_permissions()
        }

        #[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
        self.check_permissions()
    }

    /// Show the system microphone prompt, and return the state once the user
    /// has answered. Same caveat as
    /// [`request_camera`](CameraMicrophone::request_camera).
    pub async fn request_microphone(&self) -> Result<CapturePermissions, String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        return self.ask(Prompt::Microphone).await;

        #[cfg(target_arch = "wasm32")]
        {
            web::request("microphone").await?;
            self.check_permissions()
        }

        #[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
        self.check_permissions()
    }

    /// Open this app's page in the Settings app.
    ///
    /// The only way back from a permanent refusal, and not reachable from the
    /// page. Leaves the app, so ask before calling it.
    ///
    /// A browser has no settings page a site can open: there this answers
    /// `Err`, and the user changes it from the site's controls in the address
    /// bar. Desktop has nothing to open either, since it never refuses.
    pub fn open_settings(&self) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        return Err(
            "A browser has no settings page a site can open; the site's permissions are in the address bar".to_string(),
        );

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit("openSettingsFromRust")?;
            #[cfg(target_os = "ios")]
            openSettingsFromRust(plugin)?;
        }
        #[cfg(not(target_arch = "wasm32"))]
        Ok(())
    }

    /// Tell iOS the app is recording, so playback and capture can share the
    /// audio session.
    ///
    /// Only needed by an app that also uses [`crate::Media`] or otherwise plays
    /// audio: that plugin claims a `.playback` session, which has no input, and
    /// a microphone opened under it gets nothing. This moves the session to
    /// `.playAndRecord` for the duration and back to `.playback` afterwards.
    ///
    /// A no-op on Android, which has no such notion, and unnecessary on iOS for
    /// an app that only captures — WebKit configures the session itself when
    /// nothing else has claimed it.
    pub fn set_capturing(&self, capturing: bool) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit_bool("setCapturingFromRust", capturing)?;
            #[cfg(target_os = "ios")]
            setCapturingFromRust(plugin, capturing)?;
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let _ = capturing;
        Ok(())
    }

    /// Raise one prompt and wait for its answer.
    ///
    /// One prompt at a time, process-wide. Both answers notify the same
    /// `("camera_microphone", "permissions")`, so two prompts in flight would
    /// each wake on the other's answer; and Android answers a second request
    /// made while a dialog is open with an empty result at once, which would
    /// read as the user dismissing a dialog they have not seen yet. A request
    /// made during another waits for it, then asks.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    async fn ask(&self, prompt: Prompt) -> Result<CapturePermissions, String> {
        use std::sync::atomic::{AtomicBool, Ordering};

        static ASKING: AtomicBool = AtomicBool::new(false);

        /// Lets the next request in, however this one ends (answered, failed,
        /// or its future dropped).
        struct Turn;

        impl Drop for Turn {
            fn drop(&mut self) {
                ASKING.store(false, Ordering::SeqCst);
                crate::notify::wake("camera_microphone", "permissions");
            }
        }

        let _turn = loop {
            let mut finished = crate::notify::listen("camera_microphone", "permissions");
            if ASKING
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                break Turn;
            }
            finished.changed().await;
        };

        // Checked after taking the turn, so a request that waited sees the
        // answer the one before it got, and does not ask again.
        let current = self.check_permissions()?;
        let state = match prompt {
            Prompt::Camera => &current.camera,
            Prompt::Microphone => &current.microphone,
        };
        if !matches!(
            state,
            PermissionState::Prompt | PermissionState::PromptWithRationale
        ) {
            return Ok(current);
        }
        let mut answered = crate::notify::listen("camera_microphone", "permissions");
        let plugin = plugin()?;
        match prompt {
            #[cfg(target_os = "android")]
            Prompt::Camera => plugin.call_unit("requestCameraFromRust")?,
            #[cfg(target_os = "android")]
            Prompt::Microphone => plugin.call_unit("requestMicrophoneFromRust")?,
            #[cfg(target_os = "ios")]
            Prompt::Camera => requestCameraFromRust(plugin)?,
            #[cfg(target_os = "ios")]
            Prompt::Microphone => requestMicrophoneFromRust(plugin)?,
        }
        answered.changed().await;
        self.check_permissions()
    }
}

/// The browser's prompt, raised the only way a page can: by asking for a
/// stream, which is stopped as soon as it is granted.
#[cfg(target_arch = "wasm32")]
mod web {
    use crate::permissions::PermissionState;
    use wasm_bindgen::JsValue;

    /// `kind` is the Permissions API's name: `"camera"` or `"microphone"`.
    pub(super) async fn request(kind: &'static str) -> Result<(), String> {
        let asked = crate::web::settle(
            "kind",
            "if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
               return Promise.reject(new Error('getUserMedia is unavailable (it needs HTTPS)'));
             }
             const constraints = kind === 'camera' ? { video: true } : { audio: true };
             return navigator.mediaDevices.getUserMedia(constraints).then((stream) => {
               stream.getTracks().forEach((track) => track.stop());
             });",
            &[JsValue::from_str(kind)],
        )
        .await;
        match asked {
            Ok(_) => crate::web::record(kind, PermissionState::Granted),
            Err(error) => match crate::web::error_name(&error).as_deref() {
                // Refused, now or before.
                Some("NotAllowedError" | "SecurityError") => {
                    crate::web::record(kind, PermissionState::Denied)
                }
                // No such device, or it is busy: nothing was decided.
                _ => return Err(crate::web::describe("Capture failed", &error)),
            },
        }
        Ok(())
    }
}

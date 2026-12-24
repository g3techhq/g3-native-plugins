//! Asking the system to check that the person holding the device is its owner.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. Android calls go through [`crate::android_bridge`] so
/// they resolve the class through the app's loader on Dioxus worker threads.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/biometrics")]
unsafe extern "Kotlin" {
    pub type BiometricsPlugin;
}

#[cfg(target_os = "android")]
const BIOMETRICS_CLASS: &str = "net.g3tech.native_plugins.biometrics.BiometricsPlugin";

#[cfg(target_os = "android")]
type BiometricsHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type BiometricsHandle = BiometricsPlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type BiometricsPlugin;

    pub fn availabilityFromRust(this: &BiometricsPlugin, biometricsOnly: String) -> Option<String>;

    pub fn authenticateFromRust(this: &BiometricsPlugin, requestJson: String);

    pub fn takeResultFromRust(this: &BiometricsPlugin, id: String) -> Option<String>;

    pub fn setNotifyFromRust(this: &BiometricsPlugin, address: u64);
}

/// Why the person was not verified. Every variant means **do not let them in**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", content = "message", rename_all = "snake_case")]
pub enum BiometricError {
    /// They closed the prompt, or the system took it away (a call came in).
    Cancelled,
    /// Too many wrong tries. The system refuses more for a while, or until the
    /// device is unlocked with its PIN.
    LockedOut,
    /// The device could, but nothing is set up: no fingerprint or face, or no
    /// screen lock.
    NotEnrolled,
    /// This platform or device cannot do it.
    Unavailable,
    /// Anything else, in the system's words.
    Failed(String),
}

impl fmt::Display for BiometricError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Cancelled => "Cancelled.",
            Self::LockedOut => "Too many tries. Unlock your device and try again.",
            Self::NotEnrolled => "Set up a screen lock, fingerprint or face on this device first.",
            Self::Unavailable => "This device can't check who you are.",
            Self::Failed(message) => message,
        })
    }
}

impl std::error::Error for BiometricError {}

impl From<BiometricError> for String {
    fn from(error: BiometricError) -> Self {
        error.to_string()
    }
}

/// The question [`Biometrics::authenticate`] asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiometricPrompt {
    reason: String,
    biometrics_only: bool,
}

impl BiometricPrompt {
    /// `reason` says what it is for, as the person reads it: "Show your
    /// balances". The device's PIN, pattern or password also counts.
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            biometrics_only: false,
        }
    }

    /// Take only a fingerprint or a face, never the device's PIN: for keeping
    /// out someone who knows the PIN. Whoever cannot use one is locked out, so
    /// offer another way in. Windows Hello always offers its PIN, so there
    /// this answers [`BiometricError::Unavailable`].
    pub fn biometrics_only(mut self) -> Self {
        self.biometrics_only = true;
        self
    }
}

/// Checks that the person holding the device is its owner: a fingerprint, a
/// face, or the device's own PIN or password.
///
/// ```rust,ignore
/// match Biometrics.authenticate(BiometricPrompt::new("Show your balances")).await {
///     Ok(()) => unlocked.set(true),
///     Err(BiometricError::Cancelled) => {}
///     Err(error) => toast(&error.to_string()),
/// }
/// ```
///
/// `Ok` means verified, and nothing else does. A cancel is an `Err`, so a `?`
/// cannot let anyone through by accident.
///
/// **It is a lock on the app's screens, not proof for a server.** The answer
/// is this device's word, which a modified app could fake; a server that must
/// know who is asking needs a passkey.
///
/// Android shows `BiometricPrompt` (Android 9 and later; the PIN counts from
/// Android 10), iOS and macOS Face ID or Touch ID, and Windows, Windows Hello.
/// Linux and a web page have nothing to ask, and answer
/// [`BiometricError::Unavailable`]. A hosted page asks its host.
#[derive(Debug, Clone, Copy, Default)]
pub struct Biometrics;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<BiometricsHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static BiometricsHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return BiometricsHandle::new(BIOMETRICS_CLASS);

        #[cfg(target_os = "ios")]
        {
            let created = BiometricsPlugin::new()
                .map_err(|error| format!("Failed to create BiometricsPlugin: {error:?}"))?;
            setNotifyFromRust(&created, crate::notify::swift_address())?;
            Ok(created)
        }
    })
}

impl Biometrics {
    /// A handle on the process-wide plugin, which is made on first use. Every
    /// handle reaches the same one.
    pub const fn new() -> Self {
        Self
    }

    /// Whether this platform has it: Android, iOS, macOS, Windows, and a page
    /// hosted on one of them. Whether this device is set up for it is
    /// [`check`](Self::check)'s answer.
    pub fn is_supported(&self) -> bool {
        #[cfg(all(target_arch = "wasm32", feature = "hosted-page"))]
        return crate::hosted::page::value("biometrics.supported")
            == Some(serde_json::Value::Bool(true));

        #[cfg(not(all(target_arch = "wasm32", feature = "hosted-page")))]
        cfg!(any(
            target_os = "android",
            target_os = "ios",
            target_os = "macos",
            windows
        ))
    }

    /// Whether `prompt` could be answered on this device now, without showing
    /// anything: `Ok`, or why not.
    pub async fn check(&self, prompt: &BiometricPrompt) -> Result<(), BiometricError> {
        platform::check(prompt).await
    }

    /// Shows the system's prompt, and answers once the person has. `Ok` only
    /// if they were verified.
    pub async fn authenticate(&self, prompt: BiometricPrompt) -> Result<(), BiometricError> {
        platform::authenticate(&prompt).await
    }
}

/// Reads an answer from Kotlin, Swift or the host. Only the exact word
/// `verified` is a yes; anything unknown is a failure.
#[cfg_attr(
    not(any(target_os = "android", target_os = "ios", test)),
    allow(dead_code, reason = "Desktop calls its system directly.")
)]
pub(crate) fn read_answer(answer: &str) -> Result<(), BiometricError> {
    Err(match answer {
        "verified" => return Ok(()),
        "cancelled" => BiometricError::Cancelled,
        "locked_out" => BiometricError::LockedOut,
        "not_enrolled" => BiometricError::NotEnrolled,
        "unavailable" => BiometricError::Unavailable,
        other => BiometricError::Failed(
            other
                .strip_prefix("error:")
                .filter(|message| !message.trim().is_empty())
                .unwrap_or("Couldn't check who you are.")
                .to_owned(),
        ),
    })
}

/// The answer as [`read_answer`] reads it back, for a hosted page.
#[cfg(all(feature = "hosted-host", not(target_arch = "wasm32")))]
pub(crate) fn write_answer(answer: &Result<(), BiometricError>) -> String {
    match answer {
        Ok(()) => "verified".into(),
        Err(BiometricError::Cancelled) => "cancelled".into(),
        Err(BiometricError::LockedOut) => "locked_out".into(),
        Err(BiometricError::NotEnrolled) => "not_enrolled".into(),
        Err(BiometricError::Unavailable) => "unavailable".into(),
        Err(BiometricError::Failed(message)) => format!("error:{message}"),
    }
}

/// The host rebuilds the page's prompt from its two fields.
#[cfg(all(feature = "hosted-host", not(target_arch = "wasm32")))]
pub(crate) fn prompt(reason: String, biometrics_only: bool) -> BiometricPrompt {
    BiometricPrompt {
        reason,
        biometrics_only,
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
#[path = "mobile.rs"]
mod platform;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;

#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

/// A hosted page: the host shows the prompt.
#[cfg(all(target_arch = "wasm32", feature = "hosted-page"))]
mod platform {
    use super::{BiometricError, BiometricPrompt, read_answer};

    pub(super) async fn check(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
        ask("check", prompt).await
    }

    pub(super) async fn authenticate(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
        ask("authenticate", prompt).await
    }

    async fn ask(method: &str, prompt: &BiometricPrompt) -> Result<(), BiometricError> {
        // An app installed before this plugin existed has no route for it.
        if !super::Biometrics.is_supported() {
            return Err(BiometricError::Unavailable);
        }
        let args = serde_json::json!({
            "reason": prompt.reason,
            "biometrics_only": prompt.biometrics_only,
        });
        let answer = crate::hosted::page::ask("biometrics", method, args).await;
        // No answer verifies nobody.
        read_answer(
            answer
                .as_ref()
                .and_then(|word| word.as_str())
                .unwrap_or_default(),
        )
    }
}

/// Linux and a plain web page.
#[cfg(not(any(
    target_os = "android",
    target_os = "ios",
    target_os = "macos",
    windows,
    all(target_arch = "wasm32", feature = "hosted-page")
)))]
mod platform {
    use super::{BiometricError, BiometricPrompt};

    pub(super) async fn check(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
        let _ = (&prompt.reason, prompt.biometrics_only);
        Err(BiometricError::Unavailable)
    }

    pub(super) async fn authenticate(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
        check(prompt).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_word_verifies() {
        assert_eq!(read_answer("verified"), Ok(()));
        for answer in [
            "",
            "Verified",
            "verified ",
            "ok",
            "true",
            "error:",
            "cancelled",
        ] {
            assert!(read_answer(answer).is_err(), "{answer:?}");
        }
        assert_eq!(
            read_answer("error:Sensor is dirty"),
            Err(BiometricError::Failed("Sensor is dirty".into()))
        );
    }

    #[cfg(feature = "hosted-host")]
    #[test]
    fn answers_cross_to_a_hosted_page_unchanged() {
        for answer in [
            Ok(()),
            Err(BiometricError::Cancelled),
            Err(BiometricError::LockedOut),
            Err(BiometricError::NotEnrolled),
            Err(BiometricError::Unavailable),
            Err(BiometricError::Failed("Sensor is dirty".into())),
        ] {
            assert_eq!(read_answer(&write_answer(&answer)), answer);
        }
    }
}

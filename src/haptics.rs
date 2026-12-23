//! Haptic feedback: the short taps a phone gives under a finger.

use serde::{Deserialize, Serialize};

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. Android calls go through [`crate::android_bridge`] so
/// they resolve the class through the app's loader on Dioxus worker threads.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/haptics")]
unsafe extern "Kotlin" {
    pub type HapticsPlugin;
}

#[cfg(target_os = "android")]
const HAPTICS_CLASS: &str = "net.g3tech.native_plugins.haptics.HapticsPlugin";

#[cfg(target_os = "android")]
type HapticsHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type HapticsHandle = HapticsPlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type HapticsPlugin;

    pub fn playHapticFromRust(this: &HapticsPlugin, kind: String);

    pub fn supportsHapticsFromRust(this: &HapticsPlugin) -> Option<String>;
}

/// What the tap is about. Each platform plays its own haptic for it, or its
/// closest one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Haptic {
    /// A light bump: a small control, a card settling.
    Light,
    /// A medium bump: a button that does something.
    Medium,
    /// A heavy bump: something large landing.
    Heavy,
    /// The choice under the finger changed: a picker's tick, a new tab.
    Selection,
    /// A long press was recognised, or something was picked up to drag.
    LongPress,
    /// It worked.
    Success,
    /// It needs attention.
    Warning,
    /// It failed.
    Error,
}

impl Haptic {
    /// Every kind, for a settings screen or a test.
    pub const ALL: [Self; 8] = [
        Self::Light,
        Self::Medium,
        Self::Heavy,
        Self::Selection,
        Self::LongPress,
        Self::Success,
        Self::Warning,
        Self::Error,
    ];

    #[allow(dead_code, reason = "Only a phone or a hosted page names it.")]
    /// The name Kotlin, Swift and a hosted app's host read.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Medium => "medium",
            Self::Heavy => "heavy",
            Self::Selection => "selection",
            Self::LongPress => "long-press",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// Haptic feedback.
///
/// ```rust,ignore
/// let _ = Haptics.play(Haptic::Success);
/// ```
///
/// Android plays its own haptic for each kind (`View.performHapticFeedback`),
/// under the user's touch-feedback setting and with no permission. An iPhone
/// uses UIKit's feedback generators, under its System Haptics setting. A
/// browser vibrates where it can (Chrome on Android, after a tap on the page;
/// never Safari). A Mac plays on a Force Touch trackpad, under the finger.
///
/// It decorates what the screen already says, so where there is nothing to
/// play (an iPad, Windows, Linux) `play` does nothing and answers `Ok`. No
/// call site needs a check first.
#[derive(Debug, Clone, Copy, Default)]
pub struct Haptics;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<HapticsHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static HapticsHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return HapticsHandle::new(HAPTICS_CLASS);

        #[cfg(target_os = "ios")]
        HapticsPlugin::new().map_err(|error| format!("Failed to create HapticsPlugin: {error:?}"))
    })
}

impl Haptics {
    /// A handle on the process-wide plugin, which is made on first use. Every
    /// handle reaches the same one.
    pub const fn new() -> Self {
        Self
    }

    /// Whether this device can be felt, for deciding whether to show a
    /// "Haptics" setting. A Mac answers `true` with any trackpad, though only
    /// a Force Touch one plays.
    pub fn is_supported(&self) -> bool {
        #[cfg(target_os = "android")]
        return plugin()
            .and_then(|plugin| plugin.call_string("supportsHapticsFromRust"))
            .is_ok_and(|answer| answer.as_deref() == Some("true"));

        #[cfg(target_os = "ios")]
        return plugin()
            .and_then(|plugin| Ok(supportsHapticsFromRust(plugin)?))
            .is_ok_and(|answer| answer.as_deref() == Some("true"));

        #[cfg(all(target_arch = "wasm32", feature = "hosted-page"))]
        return crate::hosted::page::value("haptics.supported")
            == Some(serde_json::Value::Bool(true));

        #[cfg(all(target_arch = "wasm32", not(feature = "hosted-page")))]
        return web::is_supported();

        #[cfg(desktop)]
        return cfg!(target_os = "macos");
    }

    /// Plays `haptic`. Answers at once, without saying whether it was felt:
    /// the user may have haptics off, which no platform reports as a failure.
    pub fn play(&self, haptic: Haptic) -> Result<(), String> {
        crate::forward_to_host!("haptics", "play", { "kind": haptic.as_str() });

        #[cfg(target_os = "android")]
        return plugin()?.call_unit_str("playHapticFromRust", haptic.as_str());

        #[cfg(target_os = "ios")]
        {
            playHapticFromRust(plugin()?, haptic.as_str().to_string())?;
            Ok(())
        }

        #[cfg(target_arch = "wasm32")]
        #[allow(unreachable_code, reason = "A hosted page has already returned.")]
        return web::play(haptic);

        #[cfg(target_os = "macos")]
        {
            macos::play(haptic);
            Ok(())
        }

        #[cfg(all(desktop, not(target_os = "macos")))]
        {
            let _ = haptic;
            Ok(())
        }
    }
}

/// `navigator.vibrate`: a motor switched on for some milliseconds, so the
/// kinds differ in length and rhythm rather than in strength.
#[cfg(target_arch = "wasm32")]
mod web {
    use super::Haptic;

    #[cfg_attr(
        feature = "hosted-page",
        allow(dead_code, reason = "A hosted page asks its host.")
    )]
    pub(super) fn is_supported() -> bool {
        // Desktop Chrome has the function, and no motor behind it.
        crate::web::run(
            "",
            "return typeof navigator.vibrate === 'function' && navigator.maxTouchPoints > 0;",
            &[],
        )
        .is_ok_and(|answer| answer.is_truthy())
    }

    pub(super) fn play(haptic: Haptic) -> Result<(), String> {
        let pattern: &[u32] = match haptic {
            Haptic::Light | Haptic::Selection => &[10],
            Haptic::Medium => &[20],
            Haptic::Heavy | Haptic::LongPress => &[35],
            Haptic::Success => &[15, 80, 25],
            Haptic::Warning => &[30, 100, 20],
            Haptic::Error => &[25, 60, 25, 60, 35],
        };
        let pattern: js_sys::Array = pattern.iter().map(|ms| js_sys::Number::from(*ms)).collect();
        // Answers false before the first tap on the page, which is no failure.
        crate::web::run(
            "pattern",
            "if (navigator.vibrate) navigator.vibrate(pattern);",
            &[pattern.into()],
        )
        .map(|_| ())
    }
}

/// `NSHapticFeedbackManager`, on the main thread. AppKit is in every app with
/// a window, so its class is looked up rather than bound by another crate.
#[cfg(target_os = "macos")]
mod macos {
    use super::Haptic;
    use block2::RcBlock;
    use objc2::{msg_send, rc::Retained, runtime::AnyClass, runtime::AnyObject};
    use objc2_foundation::NSOperationQueue;

    pub(super) fn play(haptic: Haptic) {
        // NSHapticFeedbackPattern: generic 0, alignment 1, level change 2.
        let pattern: isize = if haptic == Haptic::Selection { 2 } else { 0 };
        let perform = RcBlock::new(move || {
            let Some(manager) = AnyClass::get(c"NSHapticFeedbackManager") else {
                return;
            };
            // SAFETY: a class method returning an object, then
            // `performFeedbackPattern:performanceTime:` with its two NSInteger
            // enums; 1 is NSHapticFeedbackPerformanceTimeNow.
            unsafe {
                let performer: Option<Retained<AnyObject>> = msg_send![manager, defaultPerformer];
                if let Some(performer) = performer {
                    let _: () = msg_send![
                        &*performer,
                        performFeedbackPattern: pattern,
                        performanceTime: 1usize
                    ];
                }
            }
        });
        // SAFETY: the block captures only an integer.
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&perform) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_the_ones_serde_writes() {
        for haptic in Haptic::ALL {
            assert_eq!(
                serde_json::to_value(haptic).unwrap(),
                serde_json::json!(haptic.as_str())
            );
        }
    }
}

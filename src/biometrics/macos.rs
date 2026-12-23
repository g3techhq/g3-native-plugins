//! LocalAuthentication, as on iOS: Touch ID, an Apple Watch or the account's
//! password.

use super::{BiometricError, BiometricPrompt};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_foundation::{NSError, NSString};
use objc2_local_authentication::{LAContext, LAError, LAPolicy};
use std::sync::{Arc, Mutex, PoisonError};

fn policy(prompt: &BiometricPrompt) -> LAPolicy {
    if prompt.biometrics_only {
        LAPolicy::DeviceOwnerAuthenticationWithBiometrics
    } else {
        LAPolicy::DeviceOwnerAuthentication
    }
}

pub(super) async fn check(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
    // SAFETY: a fresh context, asked a question that shows nothing.
    unsafe { LAContext::new().canEvaluatePolicy_error(policy(prompt)) }
        .map_err(|error| describe(&error))
}

pub(super) async fn authenticate(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
    check(prompt).await?;
    let answer = Arc::new(Mutex::new(None));
    let taken = Arc::clone(&answer);
    crate::notify::request(
        "biometrics",
        "result",
        || {
            // A new context each time: one that has succeeded says yes again
            // without asking. The reply holds it until the person answers.
            // SAFETY: `new` has no preconditions.
            let context: Retained<LAContext> = unsafe { LAContext::new() };
            let kept = context.clone();
            let reply = RcBlock::new(move |verified: Bool, error: *mut NSError| {
                let _ = &kept;
                // SAFETY: the framework passes a valid error or null.
                let result = match unsafe { error.as_ref() } {
                    _ if verified.as_bool() => Ok(()),
                    Some(error) => Err(describe(error)),
                    None => Err(BiometricError::Failed("Couldn't check who you are.".into())),
                };
                *answer.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
                crate::notify::wake("biometrics", "result");
            });
            let reason = NSString::from_str(&prompt.reason);
            // SAFETY: the reply runs on a queue of the framework's own, and
            // captures only what may cross to it.
            unsafe {
                if prompt.biometrics_only {
                    context.setLocalizedFallbackTitle(Some(&NSString::new()));
                }
                context.evaluatePolicy_localizedReason_reply(policy(prompt), &reason, &reply);
            }
            Ok(())
        },
        || Ok(taken.lock().unwrap_or_else(PoisonError::into_inner).take()),
    )
    .await
    .map_err(BiometricError::Failed)?
}

fn describe(error: &NSError) -> BiometricError {
    match LAError(error.code()) {
        LAError::UserCancel
        | LAError::SystemCancel
        | LAError::AppCancel
        | LAError::UserFallback => BiometricError::Cancelled,
        LAError::BiometryLockout => BiometricError::LockedOut,
        LAError::BiometryNotEnrolled | LAError::PasscodeNotSet => BiometricError::NotEnrolled,
        LAError::BiometryNotAvailable => BiometricError::Unavailable,
        _ => BiometricError::Failed(error.localizedDescription().to_string()),
    }
}

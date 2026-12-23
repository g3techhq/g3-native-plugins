//! Windows Hello: a face, a fingerprint or its PIN.

use super::{BiometricError, BiometricPrompt};
use std::sync::{Arc, Mutex, PoisonError};
use windows::Security::Credentials::UI::{
    UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
};
use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
use windows::core::{HSTRING, factory};
use windows_future::IAsyncOperation;

pub(super) async fn check(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
    // Hello offers its PIN whatever the app asks for.
    if prompt.biometrics_only {
        return Err(BiometricError::Unavailable);
    }
    on_a_thread(available).await
}

pub(super) async fn authenticate(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
    if prompt.biometrics_only {
        return Err(BiometricError::Unavailable);
    }
    let reason = HSTRING::from(&prompt.reason);
    on_a_thread(move || {
        // Asked first: a request that cannot be shown may never answer.
        available()?;
        verify(&reason)
    })
    .await
}

/// Runs a call that blocks until Windows or the person answers.
async fn on_a_thread(
    call: impl FnOnce() -> Result<(), BiometricError> + Send + 'static,
) -> Result<(), BiometricError> {
    let answer = Arc::new(Mutex::new(None));
    let taken = Arc::clone(&answer);
    crate::notify::request(
        "biometrics",
        "result",
        move || {
            std::thread::Builder::new()
                .name("g3-biometrics".into())
                .spawn(move || {
                    let result = call();
                    *answer.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
                    crate::notify::wake("biometrics", "result");
                })
                .map(|_| ())
                .map_err(|error| format!("Failed to ask Windows Hello: {error}"))
        },
        move || Ok(taken.lock().unwrap_or_else(PoisonError::into_inner).take()),
    )
    .await
    .map_err(BiometricError::Failed)?
}

fn available() -> Result<(), BiometricError> {
    let answer = UserConsentVerifier::CheckAvailabilityAsync()
        .and_then(|asked| asked.join())
        .map_err(failed)?;
    match answer {
        UserConsentVerifierAvailability::Available => Ok(()),
        UserConsentVerifierAvailability::NotConfiguredForUser => Err(BiometricError::NotEnrolled),
        UserConsentVerifierAvailability::DeviceBusy => Err(BiometricError::Failed(
            "Windows Hello is busy. Try again.".into(),
        )),
        // No device, or switched off by policy.
        _ => Err(BiometricError::Unavailable),
    }
}

/// The prompt belongs to the app's window, so it opens over it with the focus.
fn verify(reason: &HSTRING) -> Result<(), BiometricError> {
    let window = crate::windows_window::main_window()
        .ok_or_else(|| BiometricError::Failed("There is no window to ask from.".into()))?;
    let interop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>().map_err(failed)?;
    // SAFETY: `window` was a live top-level window of this process a moment
    // ago, and Windows refuses one that has closed since.
    let asked: IAsyncOperation<UserConsentVerificationResult> =
        unsafe { interop.RequestVerificationForWindowAsync(window, reason) }.map_err(failed)?;
    match asked.join().map_err(failed)? {
        UserConsentVerificationResult::Verified => Ok(()),
        UserConsentVerificationResult::Canceled => Err(BiometricError::Cancelled),
        UserConsentVerificationResult::RetriesExhausted => Err(BiometricError::LockedOut),
        UserConsentVerificationResult::NotConfiguredForUser => Err(BiometricError::NotEnrolled),
        UserConsentVerificationResult::DeviceBusy => Err(BiometricError::Failed(
            "Windows Hello is busy. Try again.".into(),
        )),
        _ => Err(BiometricError::Unavailable),
    }
}

fn failed(error: windows::core::Error) -> BiometricError {
    BiometricError::Failed(format!("Windows Hello failed: {}", error.message()))
}

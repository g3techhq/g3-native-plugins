//! Android and iOS: Kotlin or Swift shows the prompt and stores the answer
//! under the request's id.

use super::{BiometricError, BiometricPrompt, plugin, read_answer};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) async fn check(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
    let only = prompt.biometrics_only.to_string();
    let answer = plugin()
        .and_then(|plugin| {
            #[cfg(target_os = "android")]
            return plugin.call_string_str("availabilityFromRust", &only);
            #[cfg(target_os = "ios")]
            Ok(availabilityFromRust(plugin, only)?)
        })
        .map_err(BiometricError::Failed)?;
    // The same words as an answer, with `verified` for "could be".
    read_answer(answer.as_deref().unwrap_or_default())
}

pub(super) async fn authenticate(prompt: &BiometricPrompt) -> Result<(), BiometricError> {
    static NEXT: AtomicU64 = AtomicU64::new(1);

    // Where it cannot work the system's own prompt would only flash an error.
    check(prompt).await?;
    let id = NEXT.fetch_add(1, Ordering::Relaxed).to_string();
    let request = serde_json::json!({
        "id": id,
        "reason": prompt.reason,
        "biometricsOnly": prompt.biometrics_only,
    })
    .to_string();
    let plugin = plugin().map_err(BiometricError::Failed)?;
    let answer = crate::notify::request(
        "biometrics",
        "result",
        || {
            #[cfg(target_os = "android")]
            return plugin.call_unit_str("authenticateFromRust", &request);
            #[cfg(target_os = "ios")]
            {
                authenticateFromRust(plugin, request)?;
                Ok(())
            }
        },
        || {
            #[cfg(target_os = "android")]
            return plugin.call_string_str("takeResultFromRust", &id);
            #[cfg(target_os = "ios")]
            Ok(takeResultFromRust(plugin, id.clone())?)
        },
    )
    .await
    .map_err(BiometricError::Failed)?;
    read_answer(&answer)
}

#[cfg(target_os = "ios")]
use super::{authenticateFromRust, availabilityFromRust, takeResultFromRust};

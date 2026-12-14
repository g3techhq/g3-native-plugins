//! One native plugin object per process.
//!
//! Every handle of a plugin reads the same Kotlin or Swift object, so a result
//! one handle asked for is in the slot any other handle reads, and a plugin
//! started from `main` is the one the app's components talk to.

#![allow(
    dead_code,
    reason = "Only the native targets of the enabled plugins use it."
)]

use std::sync::{Mutex, OnceLock, PoisonError};

/// A native object made on first use, kept for the life of the process.
pub(crate) struct Shared<T: 'static> {
    cell: OnceLock<T>,
    making: Mutex<()>,
}

impl<T: 'static> Shared<T> {
    pub(crate) const fn new() -> Self {
        Self {
            cell: OnceLock::new(),
            making: Mutex::new(()),
        }
    }

    /// The object, made by `make` the first time. A `make` that fails (no
    /// Activity yet) leaves nothing behind, so a later call tries again.
    pub(crate) fn get(
        &'static self,
        make: impl FnOnce() -> Result<T, String>,
    ) -> Result<&'static T, String> {
        if let Some(made) = self.cell.get() {
            return Ok(made);
        }
        let _making = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(made) = self.cell.get() {
            return Ok(made);
        }
        let made = make()?;
        Ok(self.cell.get_or_init(|| made))
    }
}

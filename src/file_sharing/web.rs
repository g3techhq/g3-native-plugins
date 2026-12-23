//! The browser: its share sheet where it takes the file, else a download.

use super::FileOutcome;
use wasm_bindgen::JsValue;

const FAILED: &str = "The browser couldn't save the file.";

/// Whether the browser has a sheet that takes files at all. Which types it
/// takes is its own list, asked again for each file.
pub(super) fn has_share_sheet() -> bool {
    crate::web::run(
        "",
        "return typeof navigator.share === 'function' && typeof navigator.canShare === 'function'
            && navigator.canShare({ files: [new File(['.'], 'a.txt', { type: 'text/plain' })] });",
        &[],
    )
    .is_ok_and(|answer| answer.is_truthy())
}

/// The share sheet, or a download where there is none, where it refuses this
/// type (MIDI, MusicXML and JSON, in Chromium) or where the tap it answers is too
/// long ago. Only a dismissed sheet is a cancel.
pub(super) async fn share(name: &str, mime: &str, bytes: &[u8]) -> Result<FileOutcome, String> {
    let answer = crate::web::settle(
        "name, mime, bytes",
        // InvalidStateError: another share is still open.
        "const closed = ['AbortError', 'InvalidStateError'];
         const files = [new File([bytes], name, { type: mime })];
         if (!navigator.canShare || !navigator.canShare({ files })) return 'refused';
         return navigator.share({ files }).then(
            () => 'shared',
            (error) => (closed.includes(error && error.name) ? 'cancelled' : 'refused'),
         );",
        &arguments(name, mime, bytes),
    )
    .await
    .ok()
    .and_then(|answer| answer.as_string());
    match answer.as_deref() {
        Some("shared") => Ok(FileOutcome::Shared),
        Some("cancelled") => Ok(FileOutcome::Cancelled),
        _ => download(name, mime, bytes),
    }
}

/// Starts a download. The browser never says how it ends, so started is saved.
pub(super) fn download(name: &str, mime: &str, bytes: &[u8]) -> Result<FileOutcome, String> {
    // The address lives a minute: a browser that asks where to save reads the
    // file only after that.
    crate::web::run(
        "name, mime, bytes",
        "const link = document.createElement('a');
         link.href = URL.createObjectURL(new Blob([bytes], { type: mime }));
         link.download = name;
         link.style.display = 'none';
         document.body.append(link);
         link.click();
         link.remove();
         setTimeout(() => URL.revokeObjectURL(link.href), 60000);",
        &arguments(name, mime, bytes),
    )
    .map(|_| FileOutcome::Saved)
    .map_err(|_| FAILED.to_string())
}

fn arguments(name: &str, mime: &str, bytes: &[u8]) -> [JsValue; 3] {
    [
        name.into(),
        mime.into(),
        js_sys::Uint8Array::from(bytes).into(),
    ]
}

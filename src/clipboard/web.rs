use wasm_bindgen::{JsCast, JsValue};

pub(super) async fn copy(text: String) -> Result<(), String> {
    let navigator = web_sys::window()
        .ok_or_else(|| "Window is not available".to_string())?
        .navigator();
    // Missing outside a secure context (plain http), not merely refused.
    let clipboard = js_sys::Reflect::get(&navigator, &"clipboard".into())
        .ok()
        .filter(|clipboard| !clipboard.is_undefined())
        .ok_or_else(|| "Clipboard API is not available".to_string())?;
    let write_text = js_sys::Reflect::get(&clipboard, &"writeText".into())
        .map_err(|_| "Clipboard writeText API is not available".to_string())?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "Clipboard writeText API is not callable".to_string())?;
    let promise = write_text
        .call1(&clipboard, &text.into())
        .map_err(|error| refused("Unable to write to the clipboard", &error))?;
    settled(promise, "Unable to write to the clipboard").await
}

/// Falls back to copying where the browser has no Web Share API.
pub(super) async fn share(text: String) -> Result<(), String> {
    let navigator = web_sys::window()
        .ok_or_else(|| "Window is not available".to_string())?
        .navigator();
    let share = js_sys::Reflect::get(&navigator, &"share".into())
        .ok()
        .and_then(|share| share.dyn_into::<js_sys::Function>().ok());
    let Some(share) = share else {
        return copy(text).await;
    };
    let share_data = js_sys::Object::new();
    js_sys::Reflect::set(&share_data, &"title".into(), &"Share".into())
        .map_err(|_| "Unable to prepare share title".to_string())?;
    js_sys::Reflect::set(&share_data, &"text".into(), &text.into())
        .map_err(|_| "Unable to prepare share text".to_string())?;
    let promise = share
        .call1(&navigator, &share_data)
        .map_err(|error| refused("Unable to open the share sheet", &error))?;
    // A dismissed sheet rejects with AbortError, which reads as a refusal
    // too: nothing was shared.
    settled(promise, "Unable to share").await
}

async fn settled(promise: JsValue, failed: &str) -> Result<(), String> {
    let promise = promise
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| format!("{failed}: the browser returned no promise"))?;
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|error| refused(failed, &error))
}

/// The DOMException's name (`NotAllowedError`, `AbortError`) says why,
/// where the browser gives one.
fn refused(failed: &str, error: &JsValue) -> String {
    let name = js_sys::Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string());
    match name {
        Some(name) => format!("{failed}: {name}"),
        None => failed.to_string(),
    }
}

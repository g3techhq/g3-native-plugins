//! The page's half of the hosted bridge: the app's web build, running in the
//! WebView of a native host (the Dioxus fork's `dioxus-hosted`).
//!
//! Calls go to the host as `fetch` requests and are never waited on: a page
//! that blocks on native code is what hosted mode exists to avoid. What the
//! host knows and the page must read synchronously (the system's dark mode,
//! links the app was opened with) arrives two ways: a snapshot in
//! `window.__g3host.app.plugins` when the page loads, and an event stream at
//! `/__g3/events` after that.

use std::{cell::RefCell, collections::VecDeque};

use serde_json::{Map, Value};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::load());
}

struct State {
    values: Map<String, Value>,
    links: VecDeque<String>,
    /// Each sign-in's answer: a credential, `None` for a cancel, or the error.
    auth_results: VecDeque<Result<Option<String>, String>>,
    events: Option<web_sys::EventSource>,
}

impl State {
    /// The snapshot the host put in the page.
    fn load() -> Self {
        let values = web_sys::window()
            .and_then(|window| js_sys::Reflect::get(&window, &"__g3host".into()).ok())
            .filter(|host| host.is_object())
            .and_then(|host| js_sys::JSON::stringify(&host).ok())
            .and_then(|json| json.as_string())
            .and_then(|json| serde_json::from_str::<Value>(&json).ok())
            .and_then(|host| host.get("app")?.get("plugins")?.as_object().cloned())
            .unwrap_or_default();
        Self {
            values,
            links: VecDeque::new(),
            auth_results: VecDeque::new(),
            events: None,
        }
    }
}

/// A value the host reported, such as `appearance.dark`.
#[cfg_attr(
    not(any(
        feature = "appearance",
        feature = "app-info",
        feature = "auth",
        feature = "media",
        feature = "updater"
    )),
    expect(
        dead_code,
        reason = "only the appearance, app-info, auth, media and updater plugins read values"
    )
)]
pub(crate) fn value(key: &str) -> Option<Value> {
    connect();
    STATE.with(|state| state.borrow().values.get(key).cloned())
}

/// The oldest link the app was opened with that the page has not taken yet.
#[cfg_attr(
    not(feature = "deep-links"),
    expect(dead_code, reason = "only the deep-links plugin takes links")
)]
pub(crate) fn take_link() -> Option<String> {
    connect();
    STATE.with(|state| state.borrow_mut().links.pop_front())
}

/// The oldest sign-in result the host sent that the page has not taken yet.
#[cfg_attr(
    not(feature = "auth"),
    expect(dead_code, reason = "only the auth plugin takes them")
)]
pub(crate) fn take_auth_result() -> Option<Result<Option<String>, String>> {
    connect();
    STATE.with(|state| state.borrow_mut().auth_results.pop_front())
}

/// Asks the host to run `plugin`'s `method` with `args`, without waiting.
#[allow(dead_code, reason = "Only the plugins that forward calls use it.")]
pub(crate) fn command(plugin: &str, method: &str, args: Value) {
    let url = format!("/__g3/native/{plugin}/{method}");
    wasm_bindgen_futures::spawn_local(async move {
        let Some(window) = web_sys::window() else {
            return;
        };
        let init = web_sys::RequestInit::new();
        init.set_method("POST");
        init.set_body(&JsValue::from_str(&args.to_string()));
        let headers = web_sys::Headers::new().ok();
        if let Some(headers) = &headers {
            let _ = headers.set("content-type", "application/json");
            init.set_headers(headers);
        }
        let _ =
            wasm_bindgen_futures::JsFuture::from(window.fetch_with_str_and_init(&url, &init)).await;
    });
}

/// Opens the host's event stream, once. The browser reconnects it by itself
/// if the host restarts it.
fn connect() {
    let connected = STATE.with(|state| state.borrow().events.is_some());
    if connected {
        return;
    }
    let Ok(source) = web_sys::EventSource::new("/__g3/events") else {
        return;
    };
    let on_message =
        Closure::<dyn FnMut(web_sys::MessageEvent)>::new(|event: web_sys::MessageEvent| {
            let Some(data) = event.data().as_string() else {
                return;
            };
            let Ok(message) = serde_json::from_str::<Value>(&data) else {
                return;
            };
            // What to wake once the state is updated (`docs/callbacks.md`):
            // after the borrow, since a woken task may read the state at once.
            let mut wakes: Vec<(String, String)> = Vec::new();
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                if let Some(values) = message.get("values").and_then(Value::as_object) {
                    for (key, value) in values {
                        let changed = state.values.get(key) != Some(value);
                        state.values.insert(key.clone(), value.clone());
                        // `updater.state` wakes ("updater", "state").
                        if changed && let Some((plugin, name)) = key.split_once('.') {
                            wakes.push((plugin.to_string(), name.to_string()));
                        }
                    }
                }
                if let Some(results) = message.get("auth").and_then(Value::as_array)
                    && !results.is_empty()
                {
                    wakes.push(("auth".into(), "result".into()));
                    state
                        .auth_results
                        .extend(results.iter().filter_map(|result| match result {
                            Value::String(credential) => Some(Ok(Some(credential.clone()))),
                            Value::Null => Some(Ok(None)),
                            _ => Some(Err(result.get("error")?.as_str()?.to_owned())),
                        }));
                }
                if let Some(links) = message.get("links").and_then(Value::as_array)
                    && !links.is_empty()
                {
                    wakes.push(("deep_links".into(), "link".into()));
                    state.links.extend(
                        links
                            .iter()
                            .filter_map(|link| link.as_str().map(str::to_owned)),
                    );
                }
            });
            for (plugin, kind) in wakes {
                crate::notify::wake(&plugin, &kind);
            }
        });
    source.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    // Lives as long as the page, like the stream it listens to.
    on_message.forget();
    STATE.with(|state| state.borrow_mut().events = Some(source));
}

//! The page's half of the hosted bridge: the app's web build, running in the
//! WebView of a native host (the Dioxus fork's `dioxus-hosted`).
//!
//! Calls go to the host as `fetch` requests and are never waited on: a page
//! that blocks on native code is what hosted mode exists to avoid. What the
//! host knows and the page must read synchronously (the system's dark mode,
//! links the app was opened with) arrives two ways: a snapshot in
//! `window.__g3host.app.plugins` when the page loads, and an event stream at
//! `/__g3/events` after that.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, VecDeque},
};

use serde_json::{Map, Value};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::load());
    /// Each plugin's calls that wait for the one before them. A plugin is
    /// here only while its calls are being sent.
    static WAITING: RefCell<HashMap<String, VecDeque<(String, Value)>>> =
        RefCell::new(HashMap::new());
}

struct State {
    values: Map<String, Value>,
    links: VecDeque<String>,
    /// Each sign-in's answer: a credential, `None` for a cancel, or the error.
    auth_results: VecDeque<Result<Option<String>, String>>,
    /// How each file handed over ended, by request id, for the ones the page
    /// still waits for.
    files: Map<String, Value>,
    /// The same, for each question of the plugins in [`ASKED`].
    answers: BTreeMap<&'static str, Map<String, Value>>,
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
            files: Map::new(),
            answers: BTreeMap::new(),
            events: None,
        }
    }
}

/// The plugins whose answers come down the event stream, each under its name.
const ASKED: [&str; 2] = ["biometrics", "geolocation"];

/// A value the host reported, such as `appearance.dark`.
#[cfg_attr(
    not(any(
        feature = "appearance",
        feature = "app-info",
        feature = "auth",
        feature = "biometrics",
        feature = "file-sharing",
        feature = "geolocation",
        feature = "haptics",
        feature = "media",
        feature = "updater"
    )),
    expect(dead_code, reason = "only some plugins read values")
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
///
/// One plugin's calls reach the host in the order they were made: each is sent
/// once the one before it has run. Sent side by side, as they were, requests
/// overtake each other, and most of these calls set a state, so the last to
/// arrive won. A player that said "stopped, playing" as it loaded left Android
/// believing "stopped" about once in fifteen loads, and the video it no longer
/// protected was paused by the next screen lock.
#[allow(dead_code, reason = "Only the plugins that forward calls use it.")]
pub(crate) fn command(plugin: &str, method: &str, args: Value) {
    let call = (format!("/__g3/native/{plugin}/{method}"), args);
    let sending = WAITING.with(|waiting| {
        let mut waiting = waiting.borrow_mut();
        let sending = waiting.contains_key(plugin);
        waiting
            .entry(plugin.to_owned())
            .or_default()
            .push_back(call);
        sending
    });
    if sending {
        return;
    }

    let plugin = plugin.to_owned();
    wasm_bindgen_futures::spawn_local(async move {
        while let Some((url, args)) = next_call(&plugin) {
            let _ = post(&url, &args).await;
        }
    });
}

/// `plugin`'s next waiting call, or `None` once it has none left.
#[allow(dead_code, reason = "Only the plugins that forward calls use it.")]
fn next_call(plugin: &str) -> Option<(String, Value)> {
    WAITING.with(|waiting| {
        let mut waiting = waiting.borrow_mut();
        let next = waiting.get_mut(plugin).and_then(VecDeque::pop_front);
        if next.is_none() {
            waiting.remove(plugin);
        }
        next
    })
}

/// Posts `args` to the host: its response, or `None` if it was not reached.
#[allow(dead_code, reason = "Only the plugins that forward calls use it.")]
async fn post(url: &str, args: &Value) -> Option<web_sys::Response> {
    let window = web_sys::window()?;
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    init.set_body(&JsValue::from_str(&args.to_string()));
    if let Ok(headers) = web_sys::Headers::new() {
        let _ = headers.set("content-type", "application/json");
        init.set_headers(&headers);
    }
    let request = window.fetch_with_str_and_init(url, &init);
    let response = wasm_bindgen_futures::JsFuture::from(request).await.ok()?;
    response.dyn_into().ok()
}

/// Whether a native host serves this page, rather than a web server.
#[cfg(feature = "file-sharing")]
pub(crate) fn is_hosted() -> bool {
    web_sys::window()
        .and_then(|window| js_sys::Reflect::get(&window, &"__g3host".into()).ok())
        .is_some_and(|host| host.is_object())
}

/// Sends a file to the host to share or save, and waits for how it ended: the
/// outcome's word, or the host's own words for what went wrong (none, if it
/// could not be reached).
///
/// The bytes go as the request's body and the rest in its address, so nothing
/// is encoded. The request ends once the sheet is asked for; the person's
/// answer, which may take minutes, comes by the event stream.
#[cfg(feature = "file-sharing")]
pub(crate) async fn hand_file(
    action: &str,
    name: &str,
    mime: &str,
    bytes: &[u8],
    path: Option<&str>,
) -> Result<String, Option<String>> {
    connect();
    let id = format!("{:x}", (js_sys::Math::random() * 9e15) as u64);
    let encode = |text: &str| String::from(js_sys::encode_uri_component(text));
    let mut url = format!(
        "/__g3/files/{action}?id={id}&name={}&mime={}",
        encode(name),
        encode(mime)
    );
    if let Some(path) = path {
        url += &format!("&path={}", encode(path));
    }

    let mut listener = crate::notify::listen("file_sharing", "result");
    STATE.with(|state| state.borrow_mut().files.insert(id.clone(), Value::Null));
    let forget = || STATE.with(|state| state.borrow_mut().files.remove(&id));
    let sent = async {
        let init = web_sys::RequestInit::new();
        init.set_method("POST");
        init.set_body(&js_sys::Uint8Array::from(bytes));
        let request = web_sys::window()?.fetch_with_str_and_init(&url, &init);
        let response = wasm_bindgen_futures::JsFuture::from(request).await.ok()?;
        let response = response.dyn_into::<web_sys::Response>().ok()?;
        if response.ok() {
            return Some(None);
        }
        // Refused before anything opened: the host says why.
        let text = wasm_bindgen_futures::JsFuture::from(response.text().ok()?).await;
        Some(text.ok()?.as_string())
    }
    .await;
    match sent {
        Some(None) => {}
        refused => {
            forget();
            return Err(refused.flatten());
        }
    }
    loop {
        let answer = STATE.with(|state| state.borrow().files.get(&id).cloned());
        match answer {
            Some(Value::Null) => {}
            Some(Value::String(outcome)) => {
                forget();
                return Ok(outcome);
            }
            other => {
                forget();
                let error = other
                    .as_ref()
                    .and_then(|other| other.get("error")?.as_str());
                return Err(error.map(str::to_owned));
            }
        }
        listener.changed().await;
    }
}

/// Asks the host one of `plugin`'s questions, and waits for its answer: `None`
/// if the host could not be asked. The request itself ends at once; the answer
/// comes down the event stream, since a person may take a minute.
#[cfg(any(feature = "biometrics", feature = "geolocation"))]
pub(crate) async fn ask(plugin: &'static str, method: &str, mut args: Value) -> Option<Value> {
    /// Forgets the question, also when whoever asked stops waiting.
    struct Question(&'static str, String);

    impl Drop for Question {
        fn drop(&mut self) {
            STATE.with(|state| {
                if let Some(answers) = state.borrow_mut().answers.get_mut(self.0) {
                    answers.remove(&self.1);
                }
            });
        }
    }

    connect();
    let id = format!("{:x}", (js_sys::Math::random() * 9e15) as u64);
    args["id"] = Value::String(id.clone());
    let mut listener = crate::notify::listen(plugin, "result");
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let answers = state.answers.entry(plugin).or_default();
        answers.insert(id.clone(), Value::Null);
    });
    let question = Question(plugin, id);
    let accepted = post(&format!("/__g3/native/{plugin}/{method}"), &args)
        .await
        .is_some_and(|response| response.ok());
    if !accepted {
        return None;
    }
    loop {
        let answer = STATE.with(|state| {
            let state = state.borrow();
            state.answers.get(plugin)?.get(&question.1).cloned()
        });
        if !matches!(answer, Some(Value::Null)) {
            return answer;
        }
        listener.changed().await;
    }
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
                for plugin in ASKED {
                    let answers = message.get(plugin).and_then(Value::as_object);
                    for (id, answer) in answers.into_iter().flatten() {
                        if let Some(waiting) = state
                            .answers
                            .get_mut(plugin)
                            .and_then(|asked| asked.get_mut(id))
                            && waiting.is_null()
                        {
                            *waiting = answer.clone();
                            wakes.push((plugin.into(), "result".into()));
                        }
                    }
                }
                if let Some(files) = message.get("files").and_then(Value::as_object) {
                    // The host repeats these, so a page that lost the stream
                    // while the sheet was up still hears.
                    let mut ended = false;
                    for (id, answer) in files {
                        if let Some(waiting) = state.files.get_mut(id)
                            && waiting.is_null()
                        {
                            *waiting = answer.clone();
                            ended = true;
                        }
                    }
                    if ended {
                        wakes.push(("file_sharing".into(), "result".into()));
                    }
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

//! The host's half of the hosted bridge: the native app beside the WebView,
//! answering the page's plugin calls with the same Android or iOS code the
//! native build uses.
//!
//! The host mounts [`router`] and gives the page [`startup`] by itself: both
//! are registered with `dioxus-hosted` here, so an app only turns the
//! `hosted-host` feature on.
//!
//! - `POST /__g3/native/{plugin}/{method}` runs a command. The page never
//!   waits for it, so a slow call on the native side cannot stall the page.
//! - `GET /__g3/events` is a server-sent event stream: the values the page
//!   reads synchronously, whenever they change, and links the app was opened
//!   with. The host watches for those itself, so the page polls nothing.

use std::{
    collections::VecDeque,
    convert::Infallible,
    sync::{Mutex, OnceLock, PoisonError, mpsc},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use serde_json::{Map, Value, json};
use tokio::sync::watch;

/// The plugin handles the host drives for the page.
struct Plugins {
    #[cfg(feature = "appearance")]
    appearance: crate::SystemAppearance,
    #[cfg(feature = "auth")]
    auth: crate::Auth,
    #[cfg(feature = "back-button")]
    back_button: crate::BackButton,
    #[cfg(feature = "clipboard")]
    clipboard: crate::Clipboard,
    #[cfg(feature = "deep-links")]
    deep_links: crate::DeepLinks,
    #[cfg(feature = "external-url")]
    external_url: crate::ExternalUrl,
    #[cfg(feature = "media")]
    media: crate::Media,
    #[cfg(feature = "safe-area")]
    safe_area: crate::SafeArea,
    #[cfg(feature = "updater")]
    updater: crate::Updater,
}

impl Plugins {
    fn new() -> Self {
        Self {
            #[cfg(feature = "appearance")]
            appearance: crate::SystemAppearance::new(),
            #[cfg(feature = "auth")]
            auth: crate::Auth::new(),
            #[cfg(feature = "back-button")]
            back_button: crate::BackButton::new(),
            #[cfg(feature = "clipboard")]
            clipboard: crate::Clipboard::new(),
            #[cfg(feature = "deep-links")]
            deep_links: crate::DeepLinks::new(),
            #[cfg(feature = "external-url")]
            external_url: crate::ExternalUrl::new(),
            #[cfg(feature = "media")]
            media: crate::Media::new(),
            #[cfg(feature = "safe-area")]
            safe_area: crate::SafeArea::new(),
            #[cfg(feature = "updater")]
            updater: crate::Updater::new(),
        }
    }
}

type Job = Box<dyn FnOnce(&mut Plugins) + Send>;

/// Runs `job` on the plugins, on the one thread that owns them. Some plugin
/// handles are bound to the thread that made them (COM objects on Windows), so
/// they never move; calls run one at a time, in order. `None` if that thread
/// is gone. Never call it from inside a job.
fn run<R: Send + 'static>(job: impl FnOnce(&mut Plugins) -> R + Send + 'static) -> Option<R> {
    static JOBS: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
    let jobs = JOBS.get_or_init(|| {
        let (send, receive) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("g3-plugins".into())
            .spawn(move || {
                let mut plugins = Plugins::new();
                for job in receive {
                    job(&mut plugins);
                }
            })
            .expect("the plugin thread starts");
        Mutex::new(send)
    });
    let (answer, answered) = mpsc::channel();
    let job: Job = Box::new(move |plugins| {
        let _ = answer.send(job(plugins));
    });
    jobs.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .send(job)
        .ok()?;
    answered.recv().ok()
}

/// What the page reads synchronously, as the host sees it now.
fn values() -> Map<String, Value> {
    run(|plugins| {
        let _ = &plugins;
        #[allow(
            unused_mut,
            reason = "Empty without the appearance and updater plugins."
        )]
        let mut values = Map::new();
        #[cfg(feature = "appearance")]
        values.insert("appearance.dark".into(), json!(plugins.appearance.dark()));
        #[cfg(feature = "auth")]
        values.insert(
            "auth.awaiting".into(),
            json!(plugins.auth.is_auth_awaiting()),
        );
        // The page polls these as it would the updater itself; the stream carries each change.
        #[cfg(feature = "updater")]
        {
            values.insert("updater.state".into(), json!(plugins.updater.state()));
            values.insert(
                "updater.version".into(),
                json!(plugins.updater.current_version()),
            );
        }
        values
    })
    .unwrap_or_default()
}

/// The page's starting state, under `window.__g3host.app.plugins`.
pub fn startup() -> Value {
    #[allow(unused_mut, reason = "Only app-info adds to the live values.")]
    let mut values = values();
    // The installed app does not change while it runs, so only the page's
    // first snapshot carries it.
    #[cfg(feature = "app-info")]
    if let Ok(Some(info)) = crate::installed_app_info() {
        values.insert("app_info".into(), json!(info));
    }
    Value::Object(values)
}

dioxus::hosted::__private::inventory::submit! {
    dioxus::hosted::HostRoutes(router)
}

dioxus::hosted::__private::inventory::submit! {
    dioxus::hosted::HostStartup { key: "plugins", value: startup }
}

/// The plugin routes. Starts the host's watcher on first use.
pub fn router() -> Router {
    Router::new()
        .route("/__g3/native/{plugin}/{method}", post(command))
        .route("/__g3/events", get(events))
}

async fn command(
    Path((plugin, method)): Path<(String, String)>,
    body: Option<Json<Value>>,
) -> Response {
    let args = body.map(|Json(args)| args).unwrap_or(Value::Null);
    let outcome = tokio::task::spawn_blocking(move || dispatch(&plugin, &method, &args)).await;
    match outcome {
        Ok(Ok(())) => StatusCode::NO_CONTENT.into_response(),
        Ok(Err(error)) => (StatusCode::UNPROCESSABLE_ENTITY, error).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[allow(dead_code, reason = "Each argument kind is read by only some plugins.")]
fn text(args: &Value, key: &str) -> String {
    args.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[allow(dead_code, reason = "Each argument kind is read by only some plugins.")]
fn flag(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or_default()
}

#[allow(dead_code, reason = "Each argument kind is read by only some plugins.")]
fn number(args: &Value, key: &str) -> i32 {
    args.get(key)
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or_default()
}

/// Runs one of the page's calls on the matching native plugin.
fn dispatch(plugin: &str, method: &str, args: &Value) -> Result<(), String> {
    let (plugin, method, args) = (plugin.to_owned(), method.to_owned(), args.clone());
    run(move |plugins| dispatch_on(plugins, &plugin, &method, &args))
        .unwrap_or_else(|| Err("The app's plugins have stopped.".into()))
}

fn dispatch_on(
    plugins: &mut Plugins,
    plugin: &str,
    method: &str,
    args: &Value,
) -> Result<(), String> {
    let _ = (&plugins, method, args);
    match plugin {
        #[cfg(feature = "appearance")]
        "appearance" => match method {
            "set_dark_bar_icons" => plugins.appearance.set_dark_bar_icons(flag(args, "dark")),
            _ => Err(format!("appearance has no {method}")),
        },
        #[cfg(feature = "auth")]
        "auth" => {
            let auth = &mut plugins.auth;
            match method {
                "start_google_auth" => auth.start_google_auth(&text(args, "client_id")),
                "start_google_auth_with_nonce" => auth
                    .start_google_auth_with_nonce(&text(args, "client_id"), &text(args, "nonce")),
                // Each platform has its own Apple flow: the system sheet on
                // iOS, a Custom Tab on Android. Desktop has both, inert.
                #[cfg(any(target_os = "ios", not(target_os = "android")))]
                "start_apple_auth" => {
                    auth.start_apple_auth(&text(args, "state"), &text(args, "nonce"))
                }
                #[cfg(any(target_os = "android", not(target_os = "ios")))]
                "start_apple_auth_in_browser" => auth.start_apple_auth_in_browser(
                    &text(args, "start_url"),
                    &text(args, "return_url"),
                ),
                _ => Err(format!("auth has no {method} here")),
            }
        }
        #[cfg(feature = "back-button")]
        "back_button" => {
            let back = &mut plugins.back_button;
            back.prepare()?;
            match method {
                "set_intercepting" => back.set_intercepting(flag(args, "intercepting")),
                "fall_through" => back.fall_through(),
                _ => Err(format!("back_button has no {method}")),
            }
        }
        #[cfg(feature = "clipboard")]
        "clipboard" => match method {
            "copy" => plugins.clipboard.copy_to_clipboard(text(args, "text")),
            "share" => plugins.clipboard.share(text(args, "text")),
            _ => Err(format!("clipboard has no {method}")),
        },
        #[cfg(feature = "external-url")]
        "external_url" => match method {
            "open" => {
                plugins.external_url.prepare()?;
                plugins.external_url.open(&text(args, "url"))
            }
            _ => Err(format!("external_url has no {method}")),
        },
        #[cfg(feature = "media")]
        "media" => {
            let media = &mut plugins.media;
            media.prepare()?;
            match method {
                "prepare" => Ok(()),
                "enter_picture_in_picture" => {
                    media.enter_picture_in_picture(number(args, "width"), number(args, "height"))
                }
                "set_orientation" => media.set_orientation(text(args, "orientation")),
                "set_system_bars_hidden" => media.set_system_bars_hidden(flag(args, "hidden")),
                "set_playback_active" => {
                    media.set_playback_active(flag(args, "active"), text(args, "title"))
                }
                "clear_playback" => media.clear_playback(),
                _ => Err(format!("media has no {method}")),
            }
        }
        #[cfg(feature = "safe-area")]
        "safe_area" => match method {
            "start" => plugins.safe_area.start(),
            "set_bars_hidden" => plugins.safe_area.set_bars_hidden(flag(args, "hidden")),
            _ => Err(format!("safe_area has no {method}")),
        },
        #[cfg(feature = "updater")]
        "updater" => match method {
            "start_check" => plugins.updater.start_check(),
            "start_download" => plugins.updater.start_download(),
            "install" => plugins.updater.install(),
            _ => Err(format!("updater has no {method}")),
        },
        _ => Err(format!("no hosted plugin {plugin}")),
    }
}

/// What has changed since a page last looked: a version number, bumped on
/// every change, with the links waiting for a page to take them.
struct Watcher {
    changed: watch::Sender<u64>,
    links: Mutex<VecDeque<String>>,
    /// Sign-in results, each for one page to take once.
    auth: Mutex<VecDeque<Value>>,
}

/// Starts watching the native side for what the page should hear about.
fn watcher() -> &'static Watcher {
    static WATCHER: OnceLock<Watcher> = OnceLock::new();
    WATCHER.get_or_init(|| {
        let (changed, _) = watch::channel(0);
        tokio::spawn(async {
            let mut last = Map::new();
            #[cfg(feature = "deep-links")]
            let _ =
                tokio::task::spawn_blocking(|| run(|plugins| plugins.deep_links.prepare())).await;
            loop {
                let (now, links, results) = tokio::task::spawn_blocking(|| {
                    let links = run(|plugins| {
                        let _ = &plugins;
                        #[allow(unused_mut, reason = "Empty without the deep-links plugin.")]
                        let mut links = Vec::new();
                        #[cfg(feature = "deep-links")]
                        while let Ok(Some(link)) = plugins.deep_links.take_link() {
                            links.push(link);
                        }
                        links
                    })
                    .unwrap_or_default();
                    #[allow(unused_mut, reason = "Empty without the auth plugin.")]
                    let mut results = Vec::new();
                    // A failure goes to the page too, so it can tell one from
                    // a cancel: `{"error": …}` beside the credentials' strings.
                    #[cfg(feature = "auth")]
                    match run(|plugins| plugins.auth.poll_auth_result()) {
                        Some(Ok(Some(result))) => results.push(Value::String(result)),
                        Some(Err(error)) => results.push(json!({ "error": error })),
                        _ => {}
                    }
                    (values(), links, results)
                })
                .await
                .unwrap_or_default();
                let watcher = watcher();
                if !links.is_empty() {
                    watcher
                        .links
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .extend(links);
                    watcher.changed.send_modify(|version| *version += 1);
                }
                if !results.is_empty() {
                    watcher
                        .auth
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .extend(results);
                    watcher.changed.send_modify(|version| *version += 1);
                }
                if now != last {
                    last = now;
                    watcher.changed.send_modify(|version| *version += 1);
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        });
        Watcher {
            changed,
            links: Mutex::new(VecDeque::new()),
            auth: Mutex::new(VecDeque::new()),
        }
    })
}

/// The event stream: everything the page needs at once, then each change.
async fn events() -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let watcher = watcher();
    let mut changed = watcher.changed.subscribe();
    let stream = async_stream(move |send| async move {
        loop {
            let links: Vec<String> = watcher
                .links
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .drain(..)
                .collect();
            let auth: Vec<Value> = watcher
                .auth
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .drain(..)
                .collect();
            let message = json!({ "values": values(), "links": links, "auth": auth });
            if !send(Event::default().data(message.to_string())) {
                return;
            }
            if changed.changed().await.is_err() {
                return;
            }
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// A stream fed by `body` through a channel; `send` answers whether anyone
/// is still listening.
fn async_stream<F, Fut>(body: F) -> impl futures_util::Stream<Item = Result<Event, Infallible>>
where
    F: FnOnce(Box<dyn Fn(Event) -> bool + Send>) -> Fut,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(body(Box::new(move |event| sender.send(Ok(event)).is_ok())));
    futures_util::stream::unfold(receiver, |mut receiver| async move {
        receiver.recv().await.map(|event| (event, receiver))
    })
}

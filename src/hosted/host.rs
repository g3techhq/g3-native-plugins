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
//! - `POST /__g3/files/{action}` takes a file to share or save as its body, and
//!   answers once it is ready to be shown.
//! - `POST /__g3/native/biometrics/{method}` asks for the owner, and answers down
//!   the event stream, since a person may take a minute.
//! - `POST /__g3/native/geolocation/{method}` does the same for the location, on
//!   iOS and macOS, where the WebView would ask in the name of the page's own
//!   address after the app has asked in its own.
//! - `GET /__g3/events` is a server-sent event stream: the values the page
//!   reads synchronously, whenever they change, links the app was opened
//!   with, each sign-in's answer, and how each file ended. The host learns of those from the
//!   plugins' own notifications (`docs/callbacks.md`), so nothing polls.

use std::{
    collections::VecDeque,
    convert::Infallible,
    sync::{Mutex, OnceLock, PoisonError, mpsc},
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

#[cfg(feature = "file-sharing")]
mod files;

/// The plugin handles the host drives for the page.
struct Plugins {
    #[cfg(feature = "appearance")]
    appearance: crate::SystemAppearance,
    #[cfg(feature = "back-button")]
    back_button: crate::BackButton,
    #[cfg(feature = "clipboard")]
    clipboard: crate::Clipboard,
    #[cfg(feature = "external-url")]
    external_url: crate::ExternalUrl,
    #[cfg(feature = "haptics")]
    haptics: crate::Haptics,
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
            #[cfg(feature = "back-button")]
            back_button: crate::BackButton::new(),
            #[cfg(feature = "clipboard")]
            clipboard: crate::Clipboard::new(),
            #[cfg(feature = "external-url")]
            external_url: crate::ExternalUrl::new(),
            #[cfg(feature = "haptics")]
            haptics: crate::Haptics::new(),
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
            json!(SIGN_INS.load(std::sync::atomic::Ordering::SeqCst) > 0),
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
    #[allow(
        unused_mut,
        reason = "Only app-info and desktop media add to the live values."
    )]
    let mut values = values();
    // A desktop host's media controls are the page's own Media Session, and
    // the host has no way into the page, so the page runs Media itself.
    #[cfg(all(feature = "media", desktop))]
    values.insert("media.in_page".into(), json!(true));
    #[cfg(feature = "biometrics")]
    values.insert(
        "biometrics.supported".into(),
        json!(crate::Biometrics::new().is_supported()),
    );
    // Elsewhere the WebView's own Geolocation API asks as the app, and once.
    #[cfg(all(feature = "geolocation", any(target_os = "ios", target_os = "macos")))]
    values.insert("geolocation.native".into(), json!(true));
    #[cfg(feature = "haptics")]
    values.insert(
        "haptics.supported".into(),
        json!(crate::Haptics::new().is_supported()),
    );
    // Whether the page hands files to this host, or downloads them itself. A
    // host without the key is older than the plugin.
    #[cfg(feature = "file-sharing")]
    values.insert(
        "file_sharing.native".into(),
        json!(crate::FileSharing::new().can_save()),
    );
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
    let router = Router::new()
        .route("/__g3/native/{plugin}/{method}", post(command))
        .route("/__g3/events", get(events));
    #[cfg(feature = "file-sharing")]
    let router = router.route(
        "/__g3/files/{action}",
        // A file is as large as it is: it streams to disk, not to memory.
        post(files::share_or_save).layer(axum::extract::DefaultBodyLimit::disable()),
    );
    router
}

async fn command(
    Path((plugin, method)): Path<(String, String)>,
    body: Option<Json<Value>>,
) -> Response {
    let args = body.map(|Json(args)| args).unwrap_or(Value::Null);
    #[cfg(feature = "auth")]
    if plugin == "auth" {
        return match sign_in(&method, &args) {
            Ok(()) => StatusCode::NO_CONTENT.into_response(),
            Err(error) => (StatusCode::UNPROCESSABLE_ENTITY, error).into_response(),
        };
    }
    #[cfg(feature = "biometrics")]
    if plugin == "biometrics" {
        return match ask_biometrics(&method, &args) {
            Ok(()) => StatusCode::NO_CONTENT.into_response(),
            Err(error) => (StatusCode::UNPROCESSABLE_ENTITY, error).into_response(),
        };
    }
    #[cfg(feature = "geolocation")]
    if plugin == "geolocation" {
        return match ask_geolocation(&method, &args) {
            Ok(()) => StatusCode::NO_CONTENT.into_response(),
            Err(error) => (StatusCode::UNPROCESSABLE_ENTITY, error).into_response(),
        };
    }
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

/// The Google client ids a page sent: the web one, and the iOS one if any.
#[cfg(feature = "auth")]
fn google_ids(args: &Value) -> crate::GoogleClientIds {
    let ids = crate::GoogleClientIds::new(text(args, "client_id"));
    match args.get("ios_client_id").and_then(Value::as_str) {
        Some(ios) if !ios.trim().is_empty() => ids.ios(ios),
        _ => ids,
    }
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
            // Native copy and share finish on their first poll; only the
            // web's wait on a promise.
            "copy" => futures_util::FutureExt::now_or_never(
                plugins.clipboard.copy_to_clipboard(text(args, "text")),
            )
            .unwrap_or(Ok(())),
            "share" => {
                futures_util::FutureExt::now_or_never(plugins.clipboard.share(text(args, "text")))
                    .unwrap_or(Ok(()))
            }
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
        #[cfg(feature = "haptics")]
        "haptics" => match method {
            "play" => {
                let kind = serde_json::from_value(json!(text(args, "kind")))
                    .map_err(|error| format!("haptics: {error}"))?;
                plugins.haptics.play(kind)
            }
            _ => Err(format!("haptics has no {method}")),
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

/// Sign-ins in flight, for the page's `auth.awaiting`.
#[cfg(feature = "auth")]
static SIGN_INS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Start the page's sign-in, and send its answer down the event stream when
/// it settles: the credential, `null` for a cancel, or `{"error": …}`, so the
/// page's future always ends.
#[cfg(feature = "auth")]
fn sign_in(method: &str, args: &Value) -> Result<(), String> {
    use std::sync::atomic::Ordering;

    let auth = crate::Auth::new();
    let (method, args) = (method.to_owned(), args.clone());
    // The first wire names, kept so a page and a host of different releases
    // agree.
    if !matches!(
        method.as_str(),
        "start_google_auth"
            | "start_google_auth_with_nonce"
            | "start_apple_auth"
            | "start_apple_auth_in_browser"
    ) {
        return Err(format!("auth has no {method}"));
    }
    SIGN_INS.fetch_add(1, Ordering::SeqCst);
    watcher().changed.send_modify(|version| *version += 1);
    tokio::spawn(async move {
        let outcome = match method.as_str() {
            "start_google_auth" => auth.sign_in_with_google(google_ids(&args)).await,
            "start_google_auth_with_nonce" => {
                auth.sign_in_with_google_nonce(google_ids(&args), &text(&args, "nonce"))
                    .await
            }
            "start_apple_auth" => {
                auth.sign_in_with_apple(&text(&args, "state"), &text(&args, "nonce"))
                    .await
            }
            _ => {
                auth.sign_in_with_apple_in_browser(
                    &text(&args, "start_url"),
                    &text(&args, "return_url"),
                )
                .await
            }
        };
        let answer = match outcome {
            Ok(Some(credential)) => Value::String(credential),
            Ok(None) => Value::Null,
            Err(error) => json!({ "error": error }),
        };
        let watcher = watcher();
        watcher
            .auth
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(answer);
        SIGN_INS.fetch_sub(1, Ordering::SeqCst);
        watcher.changed.send_modify(|version| *version += 1);
    });
    Ok(())
}

/// Answers a page may still be missing. One prompt is open at a time.
#[cfg(any(feature = "biometrics", feature = "geolocation"))]
const REPEATED_ANSWERS: usize = 8;

/// Sends `answer` down the event stream under the page's request id. Repeated
/// like the files' answers, since a page can lose the stream behind a prompt.
#[cfg(any(feature = "biometrics", feature = "geolocation"))]
fn answer(plugin: &'static str, id: String, answer: Value) {
    let watcher = watcher();
    {
        let mut answers = watcher
            .answers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let answers = answers.entry(plugin).or_default();
        answers.push_back((id, answer));
        if answers.len() > REPEATED_ANSWERS {
            answers.pop_front();
        }
    }
    watcher.changed.send_modify(|version| *version += 1);
}

/// Read, or ask for, the permission or the position, and [`answer`]: what the
/// plugin returned as JSON, or `{"error"}`.
#[cfg(feature = "geolocation")]
fn ask_geolocation(method: &str, args: &Value) -> Result<(), String> {
    enum Question {
        Check,
        Request,
        Position(crate::PositionOptions),
    }

    let question = match method {
        "check" => Question::Check,
        "request" => Question::Request,
        "position" => Question::Position(
            serde_json::from_value(args["options"].clone())
                .map_err(|error| format!("geolocation: {error}"))?,
        ),
        _ => return Err(format!("geolocation has no {method}")),
    };
    let id = text(args, "id");
    tokio::spawn(async move {
        let geolocation = crate::Geolocation::new();
        let found = match question {
            Question::Check => geolocation.check_permissions().map(|state| json!(state)),
            Question::Request => geolocation
                .request_permissions()
                .await
                .map(|state| json!(state)),
            Question::Position(options) => geolocation
                .current_position(options)
                .await
                .map(|position| json!(position)),
        };
        answer(
            "geolocation",
            id,
            found.unwrap_or_else(|error| json!({ "error": error })),
        );
    });
    Ok(())
}

/// Ask for the device's owner, and [`answer`] with the word for how it went.
#[cfg(feature = "biometrics")]
fn ask_biometrics(method: &str, args: &Value) -> Result<(), String> {
    let authenticate = match method {
        "check" => false,
        "authenticate" => true,
        _ => return Err(format!("biometrics has no {method}")),
    };
    let id = text(args, "id");
    let prompt = crate::biometrics::prompt(text(args, "reason"), flag(args, "biometrics_only"));
    tokio::spawn(async move {
        let biometrics = crate::Biometrics::new();
        let verified = if authenticate {
            biometrics.authenticate(prompt).await
        } else {
            biometrics.check(&prompt).await
        };
        let word = crate::biometrics::write_answer(&verified);
        answer("biometrics", id, Value::String(word));
    });
    Ok(())
}

/// What has changed since a page last looked: a version number, bumped on
/// every change, with the links waiting for a page to take them.
struct Watcher {
    changed: watch::Sender<u64>,
    links: Mutex<VecDeque<String>>,
    /// Sign-in results, each for one page to take once.
    auth: Mutex<VecDeque<Value>>,
    /// The last answers of the plugins the page asks, by plugin and the page's
    /// request id, sent again with every message.
    #[cfg(any(feature = "biometrics", feature = "geolocation"))]
    answers: Mutex<std::collections::BTreeMap<&'static str, VecDeque<(String, Value)>>>,
    /// How the last files ended, by the page's request id. Sent again with
    /// every message, since a page can lose the stream behind a sheet.
    #[cfg(feature = "file-sharing")]
    files: Mutex<VecDeque<(String, Value)>>,
}

/// Starts watching the native side for what the page should hear about.
///
/// Nothing here polls: links come from the deep-links plugin's stream, and
/// the values are read again whenever any plugin notifies (an updater step,
/// a theme change), and sent on only if they differ.
fn watcher() -> &'static Watcher {
    static WATCHER: OnceLock<Watcher> = OnceLock::new();
    let mut started = false;
    let made = WATCHER.get_or_init(|| {
        started = true;
        Watcher {
            changed: watch::channel(0).0,
            links: Mutex::new(VecDeque::new()),
            auth: Mutex::new(VecDeque::new()),
            #[cfg(any(feature = "biometrics", feature = "geolocation"))]
            answers: Mutex::default(),
            #[cfg(feature = "file-sharing")]
            files: Mutex::new(VecDeque::new()),
        }
    });
    if started {
        #[cfg(feature = "deep-links")]
        tokio::spawn(async {
            let links = crate::DeepLinks::new();
            let _ = links.prepare();
            while let Ok(link) = links.next_link().await {
                let watcher = watcher();
                watcher
                    .links
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push_back(link);
                watcher.changed.send_modify(|version| *version += 1);
            }
        });
        tokio::spawn(async {
            // Made before the first read, so a change in between is not lost.
            let mut any = crate::notify::listen_any();
            let mut last = Map::new();
            loop {
                let now = tokio::task::spawn_blocking(values)
                    .await
                    .unwrap_or_default();
                if now != last {
                    last = now;
                    watcher().changed.send_modify(|version| *version += 1);
                }
                any.changed().await;
            }
        });
    }
    made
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
            #[allow(
                unused_mut,
                reason = "Only the biometrics, geolocation and file-sharing plugins add to it."
            )]
            let mut message = json!({ "values": values(), "links": links, "auth": auth });
            #[cfg(any(feature = "biometrics", feature = "geolocation"))]
            {
                let answers = watcher
                    .answers
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                for (plugin, answers) in &*answers {
                    message[*plugin] = Value::Object(answers.iter().cloned().collect());
                }
            }
            #[cfg(feature = "file-sharing")]
            {
                message["files"] = files::ended();
            }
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

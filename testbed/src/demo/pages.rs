//! One component per plugin screen. Each runs exactly the code its `Code`
//! block shows, and puts what came back in an `Outcome`.

use super::{Code, Inbox, Nav, Outcome, PLATFORM, Theme, now_ms};
use dioxus::prelude::*;
use g3_native_plugins::{
    Action, ActionType, Channel, Importance, NativePlugins, Notification, PermissionState,
    PositionOptions, Schedule,
};

/// High importance, so a notification drops down as a banner over the app.
fn demo_channel(notifications: g3_native_plugins::Notifications) -> Result<(), String> {
    notifications.create_channel(&Channel {
        id: "demo".into(),
        name: "Demo".into(),
        importance: Importance::High,
        ..Channel::default()
    })
}

const CODE_0: &str = r#"let p = use_context::<NativePlugins>();

p.clipboard.share(text).await?;
p.clipboard.copy_to_clipboard(text)
    .await?;"#;
const CODE_1: &str = r#"let p = use_context::<NativePlugins>();

// The system browser, not the WebView
p.external_url
    .open("https://dioxuslabs.com")?;"#;
const CODE_2: &str = r#"let n = use_context::<NativePlugins>()
    .notifications;
n.request_permissions().await?;
n.show(&Notification::new(1, title))
    .await?;

while let Ok(e) = n.next_event().await {
    // a tap, a button, a typed reply
}"#;
const CODE_3: &str = r#"// In main, before launch:
DeepLinks::new().prepare()?;

// Then, anywhere:
while let Ok(url) =
    links.next_link().await
{
    nav.push(route_for(&url));
}"#;
const CODE_4: &str = r#"// Only while there is somewhere to go:
back.set_intercepting(
    nav.can_go_back(),
)?;

// Android's back gesture or an iOS
// edge swipe: `g3nativeback` on window"#;
const CODE_5: &str = r#"// From the <video>'s play and pause:
media.set_playback_active(
    playing, "Big Buck Bunny",
)?;

// A floating window with just the video
media.enter_picture_in_picture(16, 9)?;

// Title, artist and artwork come from
// data-* on the [data-g3-media] div."#;
const CODE_6: &str = r#"let geo = use_context::<NativePlugins>()
    .geolocation;
geo.request_permissions().await?;

let fix = geo
    .current_position(options)
    .await?;"#;
const CODE_7: &str = r#"let cam = capture.request_camera()
    .await?.camera;
match cam {
    Granted => start_stream(), // JS
    Denied => capture.open_settings()?,
    _ => {}
}"#;
const CODE_8: &str = r#"// Follow the system theme live:
while let Some(dark) =
    appearance.dark_changed().await
{
    // set color-scheme on <html>, and
    appearance
        .set_dark_bar_icons(!dark)?;
}"#;

/// The last result, as `(text, ok)`.
type Last = Signal<Option<(String, bool)>>;

fn show<T: std::fmt::Debug>(mut last: Last, result: Result<T, String>, started: u64) {
    let took = now_ms().saturating_sub(started);
    let shown = match result {
        Ok(value) => (format!("Ok({value:?})  · {took} ms"), true),
        Err(error) => (format!("Err({error:?})"), false),
    };
    last.set(Some(shown));
}

#[component]
fn Result_(label: &'static str, last: Last) -> Element {
    let (value, ok) = match last() {
        Some((value, ok)) => (Some(value), ok),
        None => (None, true),
    };

    rsx! {
        Outcome { label, value, ok }
    }
}

const SHARE_TEXT: &str = "Native share from a Dioxus app: github.com/g3techhq/g3-native-plugins";

#[component]
pub fn Share() -> Element {
    let clipboard = use_context::<NativePlugins>().clipboard;
    let last: Last = use_signal(|| None);
    // Both calls can answer the same `Ok(())`, so name the one that did.
    let mut call = use_signal(|| "returned");

    rsx! {
        Code { source: CODE_0 }
        div { class: "actions",
            button { class: "primary",
                onclick: move |_| {
                    let started = now_ms();
                    call.set("share() returned");
                    spawn(async move {
                        show(last, clipboard.share(SHARE_TEXT.into()).await, started);
                    });
                },
                "Share"
            }
            button { class: "secondary",
                onclick: move |_| {
                    let started = now_ms();
                    call.set("copy_to_clipboard() returned");
                    spawn(async move {
                        show(last, clipboard.copy_to_clipboard(SHARE_TEXT.into()).await, started);
                    });
                },
                "Copy"
            }
        }
        Result_ { label: call(), last }
    }
}

#[component]
pub fn ExternalUrl() -> Element {
    let external_url = use_context::<NativePlugins>().external_url;
    let last: Last = use_signal(|| None);

    rsx! {
        Code { source: CODE_1 }
        div { class: "actions",
            button { class: "primary",
                onclick: move |_| show(last, external_url.open("https://dioxuslabs.com"), now_ms()),
                "Open dioxuslabs.com"
            }
        }
        Result_ { label: "returned", last }
    }
}

#[component]
pub fn Notifications() -> Element {
    let notifications = use_context::<NativePlugins>().notifications;
    let inbox = use_context::<Inbox>();
    let last: Last = use_signal(|| None);

    rsx! {
        Code { source: CODE_2 }
        div { class: "actions",
            button { class: "secondary",
                onclick: move |_| {
                    let started = now_ms();
                    spawn(async move { show(last, notifications.request_permissions().await, started) });
                },
                "Allow"
            }
            button { class: "primary",
                onclick: move |_| {
                    let started = now_ms();
                    spawn(async move {
                        let shown = match demo_channel(notifications) {
                            Ok(()) => notifications
                                .show(
                                    &Notification::new(1, "Build finished")
                                        .body("Tap to open the app")
                                        .channel("demo"),
                                )
                                .await,
                            Err(error) => Err(error),
                        };
                        show(last, shown, started);
                    });
                },
                "Show now"
            }
            button { class: "secondary",
                onclick: move |_| {
                    let started = now_ms();
                    spawn(async move { show(last, with_reply(notifications).await, started) });
                },
                "In 5 s, with Reply"
            }
        }
        Result_ { label: "returned", last }
        div { class: "outcome",
            div { class: "outcome-label", "next_event()" }
            if inbox.notification_events.read().is_empty() {
                div { class: "outcome-value idle", "waiting…" }
            }
            for (index, event) in inbox.notification_events.read().iter().take(3).enumerate() {
                div { key: "{index}", class: "outcome-value ok", "{event}" }
            }
        }
    }
}

async fn with_reply(notifications: g3_native_plugins::Notifications) -> Result<(), String> {
    demo_channel(notifications)?;
    notifications.register_action_types(&[ActionType {
        id: "message".into(),
        actions: vec![
            Action {
                id: "reply".into(),
                title: "Reply".into(),
                input: true,
                ..Action::default()
            },
            Action {
                id: "done".into(),
                title: "Mark done".into(),
                ..Action::default()
            },
        ],
    }])?;
    notifications
        .show(
            &Notification::new(2, "Alex")
                .body(format!("Is the {PLATFORM} build up?"))
                .action_type("message")
                .channel("demo")
                .schedule(Schedule::At {
                    at_ms: now_ms() as i64 + 5_000,
                    allow_while_idle: false,
                }),
        )
        .await
}

#[component]
pub fn DeepLinks() -> Element {
    let inbox = use_context::<Inbox>();

    rsx! {
        Code { source: CODE_3 }
        div { class: "outcome",
            div { class: "outcome-label", "next_link()" }
            if inbox.links.read().is_empty() {
                div { class: "outcome-value idle", "waiting for a link…" }
            }
            for (index, link) in inbox.links.read().iter().take(4).enumerate() {
                div { key: "{index}", class: "outcome-value ok", "Ok({link:?})" }
            }
        }
        p { class: "note",
            if cfg!(target_os = "ios") {
                "Try g3testbed://open/… or a Universal Link."
            } else if cfg!(target_os = "android") {
                "Try g3testbed://open/… or a verified App Link."
            } else {
                "Try a g3testbed://open/… link."
            }
        }
    }
}

#[component]
pub fn Back() -> Element {
    let nav = use_context::<Nav>();
    let depth = (nav.depth)();

    rsx! {
        Code { source: CODE_4 }
        div { class: "stack",
            for level in 0..=depth {
                div {
                    key: "{level}",
                    class: if level == depth { "stack-card top" } else { "stack-card" },
                    style: "--i: {depth - level}",
                    "Screen {level + 1}"
                }
            }
        }
        div { class: "actions",
            button { class: "primary",
                onclick: move |_| {
                    let mut depth = nav.depth;
                    *depth.write() += 1;
                },
                "Push a screen"
            }
        }
        Outcome {
            label: "back events received",
            value: Some(format!("{}", (nav.back_events)())),
            ok: true,
        }
    }
}

const VIDEO: &str = "https://upload.wikimedia.org/wikipedia/commons/transcoded/c/c0/Big_Buck_Bunny_4K.webm/Big_Buck_Bunny_4K.webm.720p.vp9.webm#t=62";
const POSTER: &str = "https://upload.wikimedia.org/wikipedia/commons/thumb/c/c5/Big_buck_bunny_poster_big.jpg/500px-Big_buck_bunny_poster_big.jpg";

#[component]
pub fn Media() -> Element {
    let media = use_context::<NativePlugins>().media;
    let last: Last = use_signal(|| None);

    // The plugin drives the marked <video>; the page tells it when playback
    // starts and stops.
    use_hook(move || {
        let _ = media.prepare();
    });
    // The outcome of a picture-in-picture request, for the log: the screen
    // shows only what the call returned.
    use_future(|| async {
        let mut changes = document::eval(
            "window.addEventListener('g3mediapictureinpicturechange', (event) => \
             dioxus.send(event.detail.active));",
        );
        while let Ok(active) = changes.recv::<bool>().await {
            dioxus::logger::tracing::info!("G3TESTBED media.pip ok active: {active}");
        }
    });

    rsx! {
        div {
            "data-g3-media": "",
            "data-title": "Big Buck Bunny",
            "data-artist": "Blender Foundation",
            "data-artwork": POSTER,
            video {
                id: "demo-video",
                class: "player",
                src: VIDEO,
                preload: "metadata",
                controls: true,
                playsinline: true,
                onplay: move |_| show(last, media.set_playback_active(true, "Big Buck Bunny"), now_ms()),
                onpause: move |_| show(last, media.set_playback_active(false, "Big Buck Bunny"), now_ms()),
            }
        }
        p { class: "credit", "Big Buck Bunny © Blender Foundation, CC BY 3.0" }
        div { class: "actions",
            button { class: "primary",
                onclick: move |_| {
                    document::eval("document.getElementById('demo-video').play()");
                },
                "Play"
            }
            button { class: "secondary",
                onclick: move |_| show(last, media.enter_picture_in_picture(16, 9), now_ms()),
                "Picture-in-picture"
            }
        }
        Code { source: CODE_5 }
        Result_ { label: "returned", last }
    }
}

#[component]
pub fn Location() -> Element {
    let geolocation = use_context::<NativePlugins>().geolocation;
    let mut last: Last = use_signal(|| None);

    rsx! {
        Code { source: CODE_6 }
        div { class: "actions",
            button { class: "secondary",
                onclick: move |_| {
                    let started = now_ms();
                    spawn(async move {
                        let answer = geolocation.request_permissions().await.map(|status| status.location);
                        show(last, answer, started);
                    });
                },
                "Allow"
            }
            button { class: "primary",
                onclick: move |_| {
                    let started = now_ms();
                    last.set(Some(("locating…".into(), true)));
                    spawn(async move {
                        // Where the phone is stays off the recording: only
                        // the shape of the answer is shown.
                        let answer = geolocation
                            .current_position(PositionOptions::default())
                            .await
                            .map(|fix| format!(
                                "Position {{ lat: ●●.●●●●, lon: ●●.●●●●, accuracy: {:.0} m }}",
                                fix.coords.accuracy
                            ));
                        let took = now_ms().saturating_sub(started);
                        last.set(Some(match answer {
                            Ok(text) => (format!("Ok({text})  · {took} ms"), true),
                            Err(error) => (format!("Err({error:?})"), false),
                        }));
                    });
                },
                "Where am I?"
            }
        }
        Result_ { label: "returned", last }
        p { class: "note", "Coordinates are masked for the video." }
    }
}

const START_PREVIEW: &str = r#"
    const video = document.getElementById('demo-camera');
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: 'environment' }, audio: false
      });
      window.__demoStream = stream;
      video.srcObject = stream;
      video.muted = true;
      video.playsInline = true;
      await video.play();
      dioxus.send('live');
    } catch (error) {
      dioxus.send('ERR ' + error.name);
    }
"#;

#[component]
pub fn Camera() -> Element {
    let capture = use_context::<NativePlugins>().camera_microphone;
    let last: Last = use_signal(|| None);
    let mut live = use_signal(|| false);

    use_drop(move || {
        document::eval(
            "if (window.__demoStream) { window.__demoStream.getTracks().forEach(t => t.stop()); window.__demoStream = null; }",
        );
    });

    rsx! {
        Code { source: CODE_7 }
        div { class: if live() { "camera on" } else { "camera" },
            video { id: "demo-camera", class: "player" }
        }
        div { class: "actions",
            button { class: "primary",
                onclick: move |_| {
                    let started = now_ms();
                    spawn(async move {
                        let answer = capture.request_camera().await.map(|status| status.camera);
                        let granted = answer == Ok(PermissionState::Granted);
                        show(last, answer, started);
                        if granted {
                            let mut preview = document::eval(START_PREVIEW);
                            if let Ok(outcome) = preview.recv::<String>().await {
                                live.set(outcome == "live");
                            }
                        }
                    });
                },
                "Use the camera"
            }
            button { class: "secondary",
                onclick: move |_| show(last, capture.open_settings(), now_ms()),
                "Open settings"
            }
        }
        Result_ { label: "returned", last }
    }
}

#[component]
pub fn Appearance() -> Element {
    let dark = use_context::<Theme>().0;
    let mut webview = use_signal(|| None::<bool>);

    // Live: on iOS this is what follows the system.
    use_future(move || async move {
        let mut query = document::eval(
            "const q = window.matchMedia('(prefers-color-scheme: dark)');
             dioxus.send(q.matches);
             q.addEventListener('change', (e) => dioxus.send(e.matches));
             await new Promise(() => {});",
        );
        while let Ok(matches) = query.recv::<bool>().await {
            webview.set(Some(matches));
        }
    });

    let scheme = |dark: bool| if dark { "dark" } else { "light" };
    // Android's WebView misreports the theme; iOS's reports it truly. Red
    // only where the WebView and the system disagree.
    let webview_true = match (webview(), dark()) {
        (Some(webview), Some(system)) => webview == system,
        _ => true,
    };
    let how = if cfg!(target_os = "ios") {
        "Switch Dark Mode in Control Center or Settings."
    } else if cfg!(target_arch = "wasm32") {
        "Switch the system's dark mode; the browser follows it."
    } else if cfg!(target_os = "android") {
        "Switch the phone's dark theme from quick settings."
    } else if cfg!(windows) {
        "Switch dark mode in Settings > Personalization > Colors."
    } else if cfg!(target_os = "macos") {
        "Switch Dark Mode in System Settings > Appearance."
    } else {
        "Switch the desktop's dark style in its settings."
    };

    rsx! {
        Code { source: CODE_8 }
        Outcome {
            label: "the WebView's prefers-color-scheme",
            value: webview().map(|dark| scheme(dark).to_string()),
            ok: webview_true,
        }
        Outcome {
            label: "appearance.dark()",
            value: Some(format!("{:?}", dark())),
            ok: true,
        }
        p { class: "note", "{how}" }
    }
}

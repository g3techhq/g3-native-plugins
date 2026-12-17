//! The demo screens recorded for the README's videos (`--features demo`).
//!
//! The test cards prove each plugin works; these show what using one looks
//! like. Every screen has the Rust a caller writes, one or two big buttons
//! that run exactly that, and what came back.

mod pages;

mod style;

use dioxus::prelude::*;
use g3_native_plugins::{
    BackButton, DeepLinks, KeyValueStore, NotificationEvent, Notifications, SafeArea,
    SystemAppearance,
};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

/// One screen per plugin, in the order the home list shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Demo {
    Share,
    ExternalUrl,
    Notifications,
    DeepLinks,
    Back,
    Media,
    Location,
    Camera,
    Appearance,
}

impl Demo {
    pub const ALL: [Demo; 9] = [
        Demo::Share,
        Demo::ExternalUrl,
        Demo::Notifications,
        Demo::DeepLinks,
        Demo::Back,
        Demo::Media,
        Demo::Location,
        Demo::Camera,
        Demo::Appearance,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Demo::Share => "Clipboard & share",
            Demo::ExternalUrl => "External URLs",
            Demo::Notifications => "Notifications",
            Demo::DeepLinks => "Deep links",
            Demo::Back => "System back",
            Demo::Media => "Background media",
            Demo::Location => "Geolocation",
            Demo::Camera => "Camera permission",
            Demo::Appearance => "Appearance",
        }
    }

    pub fn tagline(self) -> &'static str {
        match self {
            Demo::Share => "The system share sheet, and copy",
            Demo::ExternalUrl => "Hand a link to the browser",
            Demo::Notifications => "Buttons, replies and schedules",
            Demo::DeepLinks => "The URL that opened the app",
            Demo::Back => "The back gesture, as an app event",
            Demo::Media => "Keep playing, with system controls",
            Demo::Location => "Permission, then a position fix",
            Demo::Camera => "Permission around getUserMedia",
            Demo::Appearance => "Real dark mode under a WebView",
        }
    }

    /// The letter on the home list's tile.
    pub fn glyph(self) -> &'static str {
        match self {
            Demo::Share => "S",
            Demo::ExternalUrl => "U",
            Demo::Notifications => "N",
            Demo::DeepLinks => "L",
            Demo::Back => "B",
            Demo::Media => "M",
            Demo::Location => "G",
            Demo::Camera => "C",
            Demo::Appearance => "A",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Demo::Share => "share",
            Demo::ExternalUrl => "external-url",
            Demo::Notifications => "notifications",
            Demo::DeepLinks => "deep-links",
            Demo::Back => "back",
            Demo::Media => "media",
            Demo::Location => "location",
            Demo::Camera => "camera",
            Demo::Appearance => "appearance",
        }
    }

    fn from_key(key: &str) -> Option<Demo> {
        Demo::ALL.into_iter().find(|demo| demo.key() == key)
    }
}

/// Where the app is, shared with every screen.
#[derive(Clone, Copy)]
pub struct Nav {
    pub page: Signal<Option<Demo>>,
    /// Screens pushed on the System back demo's own little stack.
    pub depth: Signal<u32>,
    /// Back events the page has received, for the System back demo.
    pub back_events: Signal<u32>,
    /// Whether the last move was back, so the page slides in from the left.
    pub went_back: Signal<bool>,
}

impl Nav {
    pub fn open(mut self, demo: Demo) {
        self.went_back.set(false);
        self.depth.set(0);
        self.page.set(Some(demo));
    }

    /// What a back gesture does: pop the back demo's stack, else go home.
    fn back(mut self) {
        self.went_back.set(true);
        let depth = *self.depth.peek();
        if depth > 0 {
            self.depth.set(depth - 1);
        } else {
            self.page.set(None);
        }
    }
}

/// The system theme, as `appearance.dark()` last answered.
#[derive(Clone, Copy)]
pub struct Theme(pub Signal<Option<bool>>);

/// What the streams have delivered, kept here so a screen shows it even if
/// it arrived before the screen was open.
#[derive(Clone, Copy)]
pub struct Inbox {
    pub links: Signal<Vec<String>>,
    pub notification_events: Signal<Vec<String>>,
}

pub fn now_ms() -> u64 {
    // A browser has no system clock for std: ask JavaScript.
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now() as u64;

    #[cfg(not(target_arch = "wasm32"))]
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

const RESUME_KEY: &str = "demo.resume";

const HOME_KEY: &str = "home";

/// The platform named on the home screen.
pub const PLATFORM: &str = if cfg!(target_os = "ios") {
    "iOS"
} else if cfg!(target_os = "android") {
    "Android"
} else if cfg!(target_arch = "wasm32") {
    "Web"
} else if cfg!(windows) {
    "Windows"
} else if cfg!(target_os = "macos") {
    "macOS"
} else {
    "Linux"
};

#[component]
pub fn DemoApp() -> Element {
    rsx! {
        Shell {}
    }
}

#[component]
fn Shell() -> Element {
    // A theme change recreates the Android Activity, which restarts the app.
    // The screen that was open comes back if the restart was just now.
    let page = use_signal(|| {
        let storage = KeyValueStore::new();
        let saved = storage.get(RESUME_KEY).ok().flatten()?;
        let _ = storage.remove(RESUME_KEY);
        let (key, at) = saved.split_once('|')?;
        let at: u64 = at.parse().ok()?;
        (now_ms().saturating_sub(at) < 30_000)
            .then(|| Demo::from_key(key))
            .flatten()
    });
    let nav = Nav {
        page,
        depth: use_signal(|| 0),
        back_events: use_signal(|| 0),
        went_back: use_signal(|| false),
    };
    use_context_provider(|| nav);
    let inbox = Inbox {
        links: use_signal(Vec::new),
        notification_events: use_signal(Vec::new),
    };
    use_context_provider(|| inbox);

    // After the first render, so the page exists to receive the insets.
    use_effect(|| {
        let _ = SafeArea::new().start();
    });

    // The system theme, which the WebView would misreport as light, followed
    // as it changes: the Activity handles a theme change without a restart.
    let mut dark = use_signal(|| SystemAppearance::new().dark());
    use_context_provider(|| Theme(dark));
    use_effect(move || {
        let _ = SystemAppearance::new().set_dark_bar_icons(!dark().unwrap_or(false));
    });
    use_future(move || async move {
        loop {
            let now = SystemAppearance::new().dark_changed().await;
            dark.set(now);
        }
    });

    // Back belongs to the page only while there is somewhere to go back to;
    // at home it leaves the app as usual.
    use_effect(move || {
        let away = nav.page.read().is_some();
        let _ = BackButton::new().set_intercepting(away);
    });
    use_future(move || async move {
        let mut listener = document::eval(
            "window.addEventListener('g3nativeback', () => { dioxus.send('back'); });",
        );
        while listener.recv::<String>().await.is_ok() {
            let mut events = nav.back_events;
            *events.write() += 1;
            nav.back();
        }
    });

    // A link opens its screen, whenever it arrives.
    use_future(move || async move {
        let deep_links = DeepLinks::new();
        while let Ok(url) = deep_links.next_link().await {
            let mut links = inbox.links;
            links.write().insert(0, url);
            nav.open(Demo::DeepLinks);
        }
    });

    // Taps and replies come back as events, and open their screen too.
    use_future(move || async move {
        let notifications = Notifications::new();
        while let Ok(event) = notifications.next_event().await {
            let line = match event {
                NotificationEvent::Received { notification } => {
                    format!("Received {{ title: {:?} }}", notification.title)
                }
                NotificationEvent::Action {
                    action_id, input, ..
                } => match input {
                    Some(text) => format!("Action {{ action_id: {action_id:?}, input: {text:?} }}"),
                    None => format!("Action {{ action_id: {action_id:?} }}"),
                },
            };
            let mut events = inbox.notification_events;
            events.write().insert(0, line);
            nav.open(Demo::Notifications);
        }
    });

    // `None` only where the system did not answer: then the page goes by
    // the WebView's own media query.
    let theme = match dark() {
        Some(true) => "demo dark",
        Some(false) => "demo light",
        None => "demo system",
    };
    let slide = if (nav.went_back)() {
        "slide-back"
    } else {
        "slide"
    };

    rsx! {
        style { {style::STYLE} }
        div { class: "{theme}",
            match (nav.page)() {
                None => rsx! {
                    div { key: "{HOME_KEY}", class: "screen {slide}", Home {} }
                },
                Some(demo) => rsx! {
                    div { key: "{demo.key()}", class: "screen {slide}",
                        Screen { demo }
                    }
                },
            }
        }
    }
}

#[component]
fn Home() -> Element {
    let nav = use_context::<Nav>();

    rsx! {
        header { class: "home-head",
            div { class: "eyebrow", "Dioxus · {PLATFORM}" }
            h1 { "g3-native-plugins" }
            p { class: "lede", "Native APIs for Dioxus apps." }
        }
        ul { class: "list",
            for demo in Demo::ALL {
                li {
                    key: "{demo.key()}",
                    onclick: move |_| nav.open(demo),
                    span { class: "tile", "{demo.glyph()}" }
                    span { class: "row-text",
                        span { class: "row-title", "{demo.title()}" }
                        span { class: "row-sub", "{demo.tagline()}" }
                    }
                    span { class: "chev", "›" }
                }
            }
        }
    }
}

/// A plugin's screen: its title, its code, and its controls.
#[component]
fn Screen(demo: Demo) -> Element {
    let nav = use_context::<Nav>();

    // Remembered for a restart the theme demo causes.
    use_hook(move || {
        let _ = KeyValueStore::new().set(RESUME_KEY, &format!("{}|{}", demo.key(), now_ms()));
    });

    rsx! {
        header { class: "bar",
            button {
                class: "back",
                onclick: move |_| nav.back(),
                "‹"
            }
            div {
                h2 { "{demo.title()}" }
                p { class: "bar-sub", "{demo.tagline()}" }
            }
        }
        div { class: "body",
            match demo {
                Demo::Share => rsx! { pages::Share {} },
                Demo::ExternalUrl => rsx! { pages::ExternalUrl {} },
                Demo::Notifications => rsx! { pages::Notifications {} },
                Demo::DeepLinks => rsx! { pages::DeepLinks {} },
                Demo::Back => rsx! { pages::Back {} },
                Demo::Media => rsx! { pages::Media {} },
                Demo::Location => rsx! { pages::Location {} },
                Demo::Camera => rsx! { pages::Camera {} },
                Demo::Appearance => rsx! { pages::Appearance {} },
            }
        }
    }
}

/// Rust source, lightly highlighted: keywords, strings, comments, calls.
#[component]
pub fn Code(source: &'static str) -> Element {
    rsx! {
        pre { class: "code",
            for (index, line) in source.lines().enumerate() {
                div { key: "{index}", class: "line",
                    for (kind, text) in highlight(line) {
                        span { class: "{kind}", "{text}" }
                    }
                }
            }
        }
    }
}

fn highlight(line: &str) -> Vec<(&'static str, String)> {
    const KEYWORDS: [&str; 13] = [
        "let", "await", "match", "while", "if", "fn", "use", "move", "async", "Some", "Ok", "Err",
        "None",
    ];
    let mut out = Vec::new();
    let mut rest = line;
    while !rest.is_empty() {
        if rest.starts_with("//") {
            out.push(("c", rest.to_string()));
            break;
        }
        if let Some(after) = rest.strip_prefix('"') {
            let end = after.find('"').map(|end| end + 2).unwrap_or(rest.len());
            out.push(("s", rest[..end].to_string()));
            rest = &rest[end..];
            continue;
        }
        let first = rest.chars().next().unwrap_or(' ');
        if first.is_alphanumeric() || first == '_' {
            let end = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            let word = &rest[..end];
            let kind = if KEYWORDS.contains(&word) {
                "k"
            } else if rest[end..].starts_with('(') {
                "f"
            } else if word.chars().next().is_some_and(char::is_uppercase) {
                "t"
            } else {
                "p"
            };
            out.push((kind, word.to_string()));
            rest = &rest[end..];
            continue;
        }
        let end = first.len_utf8();
        out.push(("p", rest[..end].to_string()));
        rest = &rest[end..];
    }
    out
}

/// What the last call returned, as the caller would see it.
#[component]
pub fn Outcome(label: String, value: Option<String>, ok: bool) -> Element {
    rsx! {
        div { class: "outcome",
            div { class: "outcome-label", "{label}" }
            match value {
                Some(value) => rsx! {
                    div { class: if ok { "outcome-value ok" } else { "outcome-value err" }, "{value}" }
                },
                None => rsx! { div { class: "outcome-value idle", "—" } },
            }
        }
    }
}

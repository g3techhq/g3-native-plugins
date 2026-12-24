# g3-native-plugins

[![CI](https://github.com/g3techhq/g3-native-plugins/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/g3techhq/g3-native-plugins/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/g3-native-plugins.svg)](https://crates.io/crates/g3-native-plugins)
[![docs.rs](https://docs.rs/g3-native-plugins/badge.svg)](https://docs.rs/g3-native-plugins)
[![License](https://img.shields.io/crates/l/g3-native-plugins.svg)](#license)

Native plugins for apps built with Dioxus's `dx`: clipboard and share, sharing and saving files, Apple and Google sign-in, external URLs, storage, location, purchases, media, notifications and push, updating the installed app, deep links, and more.

Each plugin is a handle you make where you need it and call directly (`Clipboard.copy_to_clipboard(..)`, `SystemAppearance.dark()`). There is nothing to install and no context to read, so they work in a component, in `main`, on a thread or in a `#[host]` function. No plugin uses Dioxus itself; see [Dioxus](#dioxus).

The Cargo package is `g3-native-plugins`; the Rust crate name is `g3_native_plugins`.

## Demos

Recorded from the test bed's demo screens. Each screen shows the Rust a caller
writes, runs it, and prints what came back. Select a clip for the full-size
video.

### Android

On a OnePlus phone with Android 16 (`dx serve --android --features demo` in
`testbed/`).

<table>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/android/share.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/android/share.webp" width="200" alt="Clipboard and share demo"></a><br><b>Clipboard and share</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/android/external-url.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/android/external-url.webp" width="200" alt="External URLs demo"></a><br><b>External URLs</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/android/notifications.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/android/notifications.webp" width="200" alt="Notifications demo"></a><br><b>Notifications</b></td>
</tr>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/android/deep-links.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/android/deep-links.webp" width="200" alt="Deep links demo"></a><br><b>Deep links</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/android/back.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/android/back.webp" width="200" alt="System Back demo"></a><br><b>System Back</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/android/media.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/android/media.webp" width="200" alt="Background media demo"></a><br><b>Background media</b></td>
</tr>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/android/geolocation.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/android/geolocation.webp" width="200" alt="Geolocation demo"></a><br><b>Geolocation</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/android/camera.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/android/camera.webp" width="200" alt="Camera permission demo"></a><br><b>Camera permission</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/android/appearance.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/android/appearance.webp" width="200" alt="Appearance demo"></a><br><b>Appearance</b></td>
</tr>
</table>

### iOS

In the iOS Simulator on an iPhone 18 Pro with iOS 27.2, from a
`dx build --ios --features demo` build of `testbed/`. Notifications are from an
iPhone 16 Pro with iOS 18.6, because the iOS 27.2 Simulator rejects scheduled
notifications. The Simulator has no camera, so the camera clip shows its test
pattern. There is no background media clip: the Simulator has no
picture-in-picture, and WebKit pauses an inline video as the app leaves the
foreground (see [Media](#media)).

<table>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/ios/share.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/ios/share.webp" width="200" alt="Clipboard and share demo"></a><br><b>Clipboard and share</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/ios/external-url.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/ios/external-url.webp" width="200" alt="External URLs demo"></a><br><b>External URLs</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/ios/notifications.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/ios/notifications.webp" width="200" alt="Notifications demo"></a><br><b>Notifications</b></td>
</tr>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/ios/deep-links.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/ios/deep-links.webp" width="200" alt="Deep links demo"></a><br><b>Deep links</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/ios/back.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/ios/back.webp" width="200" alt="System Back demo"></a><br><b>System Back</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/ios/geolocation.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/ios/geolocation.webp" width="200" alt="Geolocation demo"></a><br><b>Geolocation</b></td>
</tr>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/ios/camera.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/ios/camera.webp" width="200" alt="Camera permission demo"></a><br><b>Camera permission</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/ios/appearance.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/ios/appearance.webp" width="200" alt="Appearance demo"></a><br><b>Appearance</b></td>
</tr>
</table>

### Windows

On Windows 11, from a
`dx build --platform windows --no-default-features --features desktop,demo`
build of `testbed/`. The toasts were recorded before they carried the
app's own name and a reply field (see [Notifications](#notifications)). The media clip shows picture-in-picture rather than Windows'
own media controls. The share sheet's list of installed apps is blurred, and
coordinates are masked.

<table>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/windows/share.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/windows/share.webp" width="200" alt="Clipboard and share demo"></a><br><b>Clipboard and share</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/windows/notifications.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/windows/notifications.webp" width="200" alt="Notifications demo"></a><br><b>Notifications</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/windows/deep-links.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/windows/deep-links.webp" width="200" alt="Deep links demo"></a><br><b>Deep links</b></td>
</tr>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/windows/media.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/windows/media.webp" width="200" alt="Background media demo"></a><br><b>Background media</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/windows/geolocation.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/windows/geolocation.webp" width="200" alt="Geolocation demo"></a><br><b>Geolocation</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/windows/appearance.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/windows/appearance.webp" width="200" alt="Appearance demo"></a><br><b>Appearance</b></td>
</tr>
</table>

### Web

In Chrome on an Android 15 emulator, from `dx serve --web --features web,demo`
in `testbed/`: the same calls, through the browser's Web Share, Clipboard, Media
Session and picture-in-picture APIs and `prefers-color-scheme`. There is no
notifications clip, because Android Chrome refuses page notifications (`show`
answers `Err` there), and no location clip, because the emulator's Chrome got
no position fix. Deep links and Back are the browser's own on the web.

<table>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/web/share.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/web/share.webp" width="200" alt="Clipboard and share demo"></a><br><b>Clipboard and share</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/web/external-url.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/web/external-url.webp" width="200" alt="External URLs demo"></a><br><b>External URLs</b></td>
</tr>
<tr>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/web/media.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/web/media.webp" width="200" alt="Background media demo"></a><br><b>Background media</b></td>
<td align="center" valign="top"><a href="https://github.com/g3techhq/g3-native-plugins/blob/main/docs/demos/web/appearance.mp4"><img src="https://raw.githubusercontent.com/g3techhq/g3-native-plugins/main/docs/demos/web/appearance.webp" width="200" alt="Appearance demo"></a><br><b>Appearance</b></td>
</tr>
</table>

## Platform Support

Every plugin handle exists on every target, and every call compiles
everywhere, so an app writes one call site and needs no `cfg`. Where a
platform has no implementation (yet), the call does nothing, answers `Err`, or
reports a neutral state, as the plugin's docs say. Each handle's
`is_supported()` tells an app which, so it can hide a button instead of
checking the target:

```rust,ignore
if Geolocation.is_supported() {
    // show "Find courses near me"
}
```

| Feature | Android | iOS | Web | Desktop | Notes |
| --- | --- | --- | --- | --- | --- |
| `app-info` | yes | yes | `None` | yes\* | Installed package identifier, version and native build. \*macOS reads the `.app`'s `Info.plist`, Windows the version resource `dx bundle` writes into the executable, Linux a snap's; `None` outside a bundle (`cargo run`), and on Linux outside a Snap. A web page has nothing installed: `None`. |
| `appearance` | yes | yes | yes | yes | The system's dark-mode setting (`dark()`), which an Android WebView reports wrongly, and the system-bar icon color for an edge-to-edge page. iOS answers from the scene's interface style, a browser from `prefers-color-scheme`, Windows, macOS and GNOME from their own settings. `dark_changed()` follows changes everywhere; on Linux it needs `gsettings` (GNOME and most GTK desktops). |
| `camera-microphone` | yes | yes | yes | allowed | Permission state and prompting around `getUserMedia`, and the Settings escape hatch. Not a capture API. A browser reads the Permissions API and prompts through `getUserMedia`; desktop WebViews ask for themselves, so there it reports `Granted`. |
| `clipboard` | yes | yes | yes | yes | Copy plus a share sheet. Windows opens its own Share sheet; macOS and Linux have none here, so `share` copies. `has_share_sheet()` says which happened. On the web a refusal (no permission, no user gesture, a dismissed sheet) is an `Err`. |
| `auth` | yes | yes | g3-auth | g3-auth | Google and Apple, each optionally bound to a server nonce. `GoogleClientIds` carries the web and iOS client ids, and the plugin uses the right one. Android: Google through Credential Manager; Apple's web sign-in in a Custom Tab, handed back by an App Link (`sign_in_with_apple_in_browser`). iOS: the Sign in with Apple sheet; Google in `ASWebAuthenticationSession` (authorization code + PKCE), never the app's WebView. In a browser, sign-in is a redirect through the app's server, which g3-auth's `GoogleSignIn` and `AppleSignIn` run on every platform; this plugin's calls answer `Err` there. |
| `external-url` | yes | yes | yes | yes | Opens the system browser, or the app for the URL's scheme. Windows, macOS and Linux use the desktop's own handler, and refuse paths and `file:` URLs. The web opens a new tab. |
| `file-sharing` | yes | yes | yes | app's own | Hands a file to the person: `share_file` and `save_file`, each answering shared, saved or cancelled. A browser that does not share the type downloads it. A native desktop app uses its own save dialog (`can_save()` says so); a hosted one downloads. No permission. |
| `geolocation` | yes | yes | yes | yes | Permission prompt and an awaited position fix. A browser uses the Geolocation API (HTTPS only); Windows its location service, under "Let desktop apps access your location"; macOS CoreLocation (`dx` writes the usage string from `[permissions] location`); Linux GeoClue2, whose agent asks on the first position request, so there `request_permissions` asks for a position. |
| `biometrics` | yes | yes | host's | macOS, Windows | Asks the system whether the device's owner is holding it: fingerprint, face, or the device's PIN. A lock on the app's screens, not proof for a server. Android 9 and later (`BiometricPrompt`; the PIN from Android 10), Face ID and Touch ID, Windows Hello. A plain web page and Linux answer `Unavailable`; a hosted page asks its host. |
| `haptics` | yes | yes | yes\* | macOS | A tap the person feels: light, medium, heavy, selection, long press, success, warning, error. No permission. \*Vibration, in Chrome on Android; Safari has none. macOS plays on a Force Touch trackpad. Inert where there is nothing to play, so no check is needed. |
| `bluetooth-devices` | yes | no | no | no | Paired Bluetooth devices and the `BLUETOOTH_CONNECT` permission, for picking a device such as a car. See [Location recorder](#location-recorder). |
| `location-recorder` | yes | no | no | no | Records location all day with the app closed, into a SQLite file the app reads: a `location` foreground service with the GPS off while still, woken by significant motion or a chosen Bluetooth device. GPS and passive providers only. Adds background location and a boot receiver to the manifest. For sideloaded apps (Play restricts background location). |
| `back-button` | yes | yes | browser's | no | The back *event*, whatever raises it: Android's system back, an iOS left-edge swipe. A browser keeps its own Back. |
| `deep-links` | yes | yes | router's | yes | Receives the URL a universal link, App Link, or custom scheme opened the app with, through an awaited `next_link()`. In a browser the router already has the URL. On Windows and Linux the OS passes the URL as an argument; a second start hands it to the running app and exits; `register_schemes` registers the app as the handler. macOS sends it as a `GetURL` Apple Event, and the `.app`'s `Info.plist` declares the scheme. |
| `in-app-purchases` | yes | yes | no store | no store | Products, purchases, subscriptions, and restore. Play Billing and StoreKit 2. |
| `safe-area` | yes | `env()` | `env()` | n/a | The status bar, cutout and gesture-bar insets of an edge-to-edge page, as CSS variables g3-ui reads; and hiding the system bars. Started by `start()` after the first render. Only Android needs it; iOS and browsers report `env(safe-area-inset-*)` correctly. |
| `storage` | yes | yes | yes\* | yes\*\* | Key-value storage. Keystore AES-GCM / Keychain. \*Web is `localStorage` and **not** encrypted. \*\*AES-GCM in a file under a key Credential Manager (Windows), the Keychain (macOS) or the Secret Service (Linux: GNOME Keyring, KWallet) keeps; a Linux session without a Secret Service reports an error. |
| `media` | yes | yes | yes | yes\* | Background playback, the system's media controls, and Now Playing metadata, from the player's `data-*` attributes. A browser, and a desktop app's WebView, use the Media Session API and their own picture-in-picture. On iOS a `<video>` plays on after the app leaves the foreground only in picture-in-picture. \*Desktop needs the app's page runner, one line in `main`; see [Media](#media). |
| `notifications` | yes | yes | yes | yes | Local notifications: now or scheduled, buttons and replies, Android channels. A browser uses the Notification API (text only, desktop browsers; Android Chrome refuses page notifications), desktop Windows toasts, macOS's UserNotifications framework (in a signed `.app`) or the freedesktop service, with buttons; Windows and macOS with replies, and with clicks from after the app closed. Off mobile a schedule fires only while the app runs. |
| `foreground-service` | yes | no | no | no | An ongoing notification whose foreground service keeps the app running, so its buttons work from the background. Turns on `notifications`. |
| `push-notifications` | yes | yes | yes | no | Remote push: FCM on Android, APNs on iOS, Web Push in a browser (a service worker this crate ships, and the app's VAPID key from `set_web_push_key`). Turns on `notifications`. |
| `updater` | yes | yes | deploy | yes | Signed updates of the installed app, from a Tauri-style update server, or the store page for a store build. Android installs the APK with `updater-install`; Windows, macOS and Linux install too; iOS opens an ad hoc or enterprise install link. A web build is updated by deploying it. See [App updates](#app-updates). |

Desktop means Windows, macOS and Linux. It also covers a fullstack app's
server build: the handles exist there too, so the same components render
on the server unchanged.

The `deep_links` module's metadata builders are not feature-gated and build
everywhere, including on the server. Only receiving a link needs the
`deep-links` feature.

On iOS only the enabled plugins' Swift is compiled into the app's
`DioxusSwiftPlugins.framework`, so the binary references only the permission
APIs of the features the app turned on, and App Store Connect asks only for
their usage strings (ITMS-90683): `geolocation` needs a location description
and `camera-microphone` camera and microphone ones, `biometrics` a Face ID one (`[permissions]` in
Dioxus.toml). The crate's `build.rs` names the Swift product after the enabled
features and `src/ios/Package.swift` compiles only those sources; nothing is
needed in the app. `scripts/check-swift-subset.sh` builds a feature set the
way `dx` does and checks the framework.

## Hosted mode

An app built with the Dioxus fork's `dx build --hosted` (with `--android`,
`--ios` or `--windows`) runs its web build in the WebView, served by the
native app around it (`dioxus-hosted`). There the page is a web build, so on
its own every plugin would be inert or fall back to the browser. Two features
connect it to the host's native code:

- `hosted-page`, on the web build: System Back, Media, Appearance (`dark`),
  Deep Links, Clipboard, File Sharing, External URL, Haptics, Biometrics, the Updater, App Info and Auth (Google and
  Apple sign-in) send their calls to the host. A call returns at once; the host runs it. What the page reads
  synchronously (dark mode, the updater's state and version) comes from the
  host's snapshot, kept current by its event stream. Under a desktop host,
  Media's calls stay in the page, whose Media Session is the desktop's media
  controls, and File Sharing downloads as in a browser.
- `hosted-host`, on the Android, iOS or desktop app: registers the routes
  and the page's starting state with `dioxus-hosted`, which mounts them; the
  app writes nothing for it beyond turning on the fork's `dioxus/hosted`
  beside it (`hosted-host = ["dioxus/hosted", "g3-native-plugins/hosted-host"]`).
  This crate leaves that to the app, so it still resolves against published
  Dioxus. The host runs every call on one thread
  that owns the plugins, since some (Windows' share sheet) are bound to it. Each call runs the plugin's native code for that
  platform, so it does there what the native build does (on iOS, Appearance
  reports no system theme and the page follows its own
  `prefers-color-scheme`).


g3-route-transitions' `hosted` feature turns its native Back hook on for the
page. Safe Area is bridged: the host's Android WebView reports `env()` insets
as 0 like the native build's, so the page's `start` and `set_bars_hidden` run
on the host. Not bridged yet: Storage (the page keeps `localStorage`; reach the host's store from a
`#[host]` function).

## Install

### Installed app version

Enable `app-info` and call `g3_native_plugins::installed_app_info()` from an
effect or handler. It returns `Result<Option<AppInfo>, String>` with `identifier`,
`version`, and `build` from the installed package. Keep the build as text: Android
uses its full `longVersionCode`, while iOS build numbers may have numeric parts.
Use this metadata for store-update checks.

| Platform | `identifier` | `version` | `build` |
| --- | --- | --- | --- |
| Android | application ID | `versionName` | `longVersionCode` |
| iOS, macOS | `CFBundleIdentifier` | `CFBundleShortVersionString` | `CFBundleVersion` |
| Windows | the executable's name | `ProductVersion` | `FileVersion` |
| Linux, in a Snap | `SNAP_NAME` | `SNAP_VERSION` | `SNAP_REVISION` |

`dx bundle` fills the macOS and Windows ones from `bundle.version` (or the
crate's version) and `bundle.file_version`. An unbundled desktop build
(`cargo run`), a Linux build outside a Snap, and a web page return `Ok(None)`.

Enable only the plugins your app uses:

```toml
[dependencies]
dioxus = "=0.8.0-alpha.4"
g3-native-plugins = { version = "0.7", features = ["clipboard", "auth", "external-url"] }
```

0.5 and later build against Dioxus `=0.8.0-alpha.4`; the 0.4 releases are for
Dioxus 0.7.9. That works with upstream Dioxus 0.8.0-alpha.4 and its `dx`, with
three exceptions that need the [Gateway3B fork](https://github.com/Gateway3B/dioxus)
(upstream `main` plus the g3 commits):

- **Hosted mode** (`hosted-page`, `hosted-host`) exists only in the fork.
- **iOS device installs.** Upstream `dx` leaves the plugins' Swift framework
  unsigned, so a device refuses the app (the simulator runs it). The fork
  signs it (DioxusLabs/dioxus#5864, open upstream).
- **Android background media.** Upstream's WebView pauses with its Activity,
  which pauses the video; the plugin resumes it when the app returns, after a
  gap. The fork's WebView keeps playing while playback is active.

To use the fork, pin Dioxus the same way, patch it into your app's workspace
root, and build with the fork's CLI, since `dx` and the Dioxus crates must
match:

```toml
[patch.crates-io]
dioxus = { git = "https://github.com/Gateway3B/dioxus", branch = "main" }
dioxus-signals = { git = "https://github.com/Gateway3B/dioxus", branch = "main" }
manganis = { git = "https://github.com/Gateway3B/dioxus", branch = "main" }
```

`cargo install --git https://github.com/Gateway3B/dioxus --branch main dioxus-cli --locked`.

### iOS privacy manifest

The Swift package ships no `PrivacyInfo.xcprivacy`, because its sources call no
required-reason API: no `UserDefaults`, file-timestamp, boot-time or disk-space
API. The app's own manifest covers what it links. Two things to put there:

- **File timestamps.** Rust's `std::fs` calls `stat`, one of Apple's
  file-timestamp APIs, whenever a file's metadata is read; `updater` does that
  for what it downloads. Declare `NSPrivacyAccessedAPICategoryFileTimestamp`
  with reason `C617.1` (files inside the app's own container).
- **Collected data.** What an enabled plugin hands the app, for the manifest's
  `NSPrivacyCollectedDataTypes` and the App Store privacy label, if the app
  sends it to its server: precise location (`geolocation`), purchase history
  (`in-app-purchases`), user ID and email (`auth`, from Apple's identity
  token), and a device ID (`push-notifications`, the APNs token).

The usage-description strings come from `Dioxus.toml`'s `[permissions]`; see
the camera, microphone and geolocation sections.

## Using the plugins

Each plugin is a handle: a `Copy` value whose methods reach one process-wide
native object, made the first time any handle uses it. A handle holds
nothing, so its name is the value, as with the standard library's
`std::alloc::System`; use it wherever it is needed, and every use reaches the
same plugin:

```rust,ignore
use g3_native_plugins::{Clipboard, SystemAppearance};

let dark = SystemAppearance.dark();
Clipboard.copy_to_clipboard("Invite copied".to_string()).await?;
```

`Clipboard::new()` and `Clipboard::default()` give the same handle, for code
that wants a constructor. There is nothing to install first. A few plugins
have a `prepare()` worth calling early in `main`, because what they receive can arrive during launch
(the link or notification that opened the app); their sections say which.

### Dioxus

The plugins reach Kotlin and Swift through manganis, which is how `dx` builds
and bundles them, so the Android and iOS plugins need an app built with `dx`.
No plugin uses Dioxus itself: only `hosted-host` depends on it, since hosted
mode is Dioxus's. The one place a plugin needs the app's UI framework, desktop
Media's page, the app hands it over; see [Media](#media).

## Clipboard and Share

```rust,ignore
use dioxus::prelude::*;
use g3_native_plugins::Clipboard;

spawn(async move {
    let result = async {
        Clipboard.copy_to_clipboard("Invite copied".to_string()).await?;
        Clipboard.share("Join my game".to_string()).await?;
        Ok::<_, String>(())
    }
    .await;
    if let Err(error) = result {
        dioxus::logger::tracing::warn!("{error}");
    }
});
```

Both are `async fn`s because the browser's Clipboard and Web Share APIs answer
with a promise, and a refusal only shows when it settles: no clipboard
permission, a call that did not come from a user gesture, or a share sheet the
user dismissed is an `Err` naming the browser's reason (`NotAllowedError`,
`AbortError`). Everywhere else they finish at once. Every handle is the same
process-wide clipboard, so the handle is `Copy`: take it out of the context and
move it into the task.

The web implementation uses the browser Clipboard and Web Share APIs. Android and iOS use the bundled Manganis FFI plugin sources under `src/android` and `src/ios`. Desktop copies through [arboard](https://crates.io/crates/arboard), and on Windows shares through the system Share sheet for the active window.

Where there is no share sheet (a browser without Web Share, such as desktop Firefox, and macOS and Linux desktop), `share` copies the text instead. Check `has_share_sheet()` to tell the user it was copied:

```rust,ignore
spawn(async move {
    let result = async {
        if clipboard.has_share_sheet() {
            clipboard.share(text).await?;
        } else {
            clipboard.copy_to_clipboard(link).await?;
            // say "Link copied"
        }
        Ok::<_, String>(())
    }
    .await;
    if let Err(error) = result {
        dioxus::logger::tracing::warn!("{error}");
    }
});
```

## File sharing

```toml
g3-native-plugins = { version = "0.7", features = ["file-sharing"] }
```

```rust
use g3_native_plugins::{FileOutcome, FileSharing, SharedFile};

#[component]
fn ExportButton(title: ReadSignal<String>, pdf: ReadSignal<Vec<u8>>) -> Element {
    rsx! {
        button {
            onclick: move |_| async move {
                let name = format!("{title}.pdf");
                let file = SharedFile::from_bytes(name, "application/pdf", pdf());
                match FileSharing.share_file(file).await {
                    Ok(FileOutcome::Saved) => toast("Saved to your downloads"),
                    Ok(FileOutcome::Shared | FileOutcome::Cancelled) => {}
                    Err(error) => toast(&error),
                }
            },
            "Share"
        }
    }
}
```

`share_file` opens the system share sheet and `save_file` lets the person pick
a folder. Both wait for the person and answer how it ended; an `Err` is a
failure, in words to show as they are.

| | `share_file` | `save_file` |
| --- | --- | --- |
| Android | The share sheet, with read access to that one file | The system's save dialog (`ACTION_CREATE_DOCUMENT`) |
| iOS, iPadOS | `UIActivityViewController`; needs `NSPhotoLibraryAddUsageDescription` only if you share images and want "Save Image" | The document picker, exporting a copy |
| Browser | The Web Share API; a download where there is none, where the browser does not share that type (Chromium: MIDI, MusicXML, JSON), or without a tap | A download |
| Desktop, hosted | As in a browser | As in a browser |
| Desktop, native | An error | An error |

- **In a native desktop app**, `is_supported()` is false: use the app's own
  dialog ([rfd](https://crates.io/crates/rfd)). Windows' Share sheet is left out:
  closed without a choice, it told the app nothing when tried.
- **`Shared` means an app was picked,** not that it kept the file: no platform
  tells more. Android does not report the sheet's own actions (Copy), which
  read as `Cancelled`, so do not show "Not shared" on a cancel.
- **A double press opens one sheet:** the second answers `Cancelled` at once.
- **Any title makes a file name.** Slashes and what Windows refuses become `-`,
  every script stays, a long name is cut before its extension, and
  `SharedFile::name()` tells the result. Give the real MIME type: apps in the
  sheet are picked by it.
- **Large files:** a hosted page sends the bytes to the host as they are, so
  20 MB is fine. For a file the host already has, `SharedFile::from_path`
  sends only the path.
- **Copies are cleaned up:** the file waits in the app's cache, and is removed
  after a save or a cancel, or a day after it was shared.
- Android adds an `Activity`, a receiver and a `FileProvider` of the crate's
  own (`<application id>.g3_shared_files`), beside any the app has.

## Auth

Enable the `auth` feature to expose platform auth helpers:

```rust,ignore

// Both client ids from your own Google Cloud project; the plugin uses the web
// one on Android and the iOS one on iOS.
let google = GoogleClientIds::new(GOOGLE_WEB_CLIENT_ID).ios(GOOGLE_IOS_CLIENT_ID);

spawn(async move {
    let outcome = Auth.sign_in_with_google(&google).await;

    // Or Apple: the sheet on iOS, a Custom Tab on Android (see below).
    // let outcome = Auth.sign_in_with_apple(&server_state, &server_nonce).await;
    // let outcome = Auth.sign_in_with_apple_in_browser(&start_url, &return_url).await;

    match outcome {
        Ok(Some(credential)) => {
            // Send the Google ID token or Apple credential to your server.
        }
        Ok(None) => {
            // The user cancelled.
        }
        Err(error) => {
            // A real failure, or a flow this platform does not have.
        }
    }
});
```

Each sign-in is an `async fn` that ends when the attempt does: the native side
tells Rust when it has settled, so nothing polls. `Ok(Some(credential))` is a
sign-in, `Ok(None)` the user backing out, and `Err` a failure with the
platform's reason. Every target has all four functions, so call sites build
everywhere; a flow a platform does not have answers `Err` at once saying so
(`sign_in_with_apple` is iOS only, `sign_in_with_apple_in_browser` Android
only, and desktop and a plain browser have none). A hosted page forwards each
call to its host. Starting a sign-in while another is open replaces it.

**For sign-in on every platform, use g3-auth's `GoogleSignIn` and
`AppleSignIn`.** In a browser, sign-in is a redirect through the app's own
server: Google's rendered button and Apple's web sign-in post their token to
a callback route, which g3-auth serves, and only those flows show Google's
real button and survive the browser suppressing One Tap. This plugin is the
native half those components use on Android and iOS; `is_supported()` is
`false` where it has no flow.

Google sign-in yields the ID token directly, on both platforms. Apple on iOS
requires a fresh state and nonce issued and stored by your server before every
request. Its result JSON contains `identity_token`, `authorization_code`,
returned `state`, and, on the first authorization, any email and display name
Apple supplied. Consume the stored challenge once, compare state, validate the
token nonce, and exchange the authorization code with Apple before creating a
local session. g3-auth's `GoogleSignIn` and `AppleSignIn` do all of this.

Sign in with Apple on iOS needs the `com.apple.developer.applesignin`
entitlement (`["Default"]`): the Sign in with Apple capability on the App ID,
in the provisioning profile, and in the entitlements the app is signed with.
Without it no sheet appears and iOS answers the request at once with an
unknown error (`com.apple.AuthenticationServices.AuthorizationError` 1000).
The plugin reports that, and any other real failure such as a refused Google
token exchange, as an error carrying the error's domain and code. Only the
user backing out of the sheet ends a flow with `Ok(None)`.

`sign_in_with_google` takes the **web** client id on Android, from your own
Google Cloud project — the one ending `.apps.googleusercontent.com`, not the
Android client id. It is a parameter rather than a crate constant because it
names one project: Credential Manager checks it against an Android client
registered in that same project for your package name and signing
certificate, so an id belonging to another app cannot work however well formed
it is. A wrong or unregistered id fails exactly like a missing account — an
`Err` from Credential Manager that says nothing about the id — so check the
registration first when sign-in fails unexpectedly.

On iOS it takes the **iOS** client id from the same project instead. Google
refuses OAuth inside an embedded WKWebView, which is what a Dioxus app's UI
is, so the plugin runs Google's authorization-code flow with PKCE in an
`ASWebAuthenticationSession` (the system's authentication browser, which shares
Safari's cookies) and exchanges the code on the device. Google lets an iOS
client redirect only to its reversed id,
`com.googleusercontent.apps.<id>:/oauth2redirect`; the session catches that
redirect itself, so the app need not declare the URL scheme. The ID token's
audience is the iOS client, so your server must accept it beside the web one.
The system shows its own "wants to use google.com to sign in" prompt first.
App Store guideline 4.8 asks for Sign in with Apple wherever Google sign-in is
offered.

To close the replay window on a Google ID token, issue a fresh nonce on the
server, store it with the sign-in attempt, and start with
`sign_in_with_google_nonce(client_id, &nonce)`. Credential Manager on
Android, and Google's authorization endpoint on iOS, write the nonce as given
into the token's `nonce` claim; the server checks it and consumes it once, as
for Apple. `sign_in_with_google` is unchanged, for a server that does not issue
nonces. Both answer `Err` on macOS.

### Sign in with Apple on Android

Android has no Apple account to ask, so Apple's own web sign-in runs in a
Custom Tab (the browser, never the app's WebView), and your server sends the
app back with an App Link. `sign_in_with_apple_in_browser(start_url,
return_url)` opens `start_url` and ends the attempt when the app is in front
again: with `Ok(Some(link))`, the link the app came back with, when it is
`return_url` with a query, or `Ok(None)` when the user came back any other way
(closing the tab, Back). Hand the code in that link back to your
server together with a secret the app kept, never the code alone: anything can
open a link. g3-auth's `AppleSignIn` does this with `/open` links.

The app must claim `return_url` as a verified App Link (`[deep_links]` in
`Dioxus.toml`, and an `assetlinks.json` Android has fetched): an unverified one
opens as a web page and the attempt ends with `Ok(None)`. The Activity must reuse
its instance for links (`dx` uses `singleTask`). If Android recreates the
Activity while the tab is open, the attempt ends with `Ok(None)`.

## Appearance

An Android WebView tells the page `prefers-color-scheme: light` whenever the
app's theme is a light one, which it is in a `dx` build, whatever the phone
is set to. `dark()` asks the system instead. It answers the same question
everywhere, so Rust code can read the theme without a target check: from
`prefers-color-scheme` in a browser, and from the desktop's own setting on
Windows, macOS and GNOME, and from the scene's interface style on iOS (whose
WebView reports it correctly too). Make the page follow it with
`color-scheme`, which is what CSS `light-dark()` resolves against:

```rust,ignore
if let Some(dark) = SystemAppearance.dark() {
    // e.g. set `color-scheme: dark` or `light` on the root element
}
```

The Activity `dx` generates handles a theme change itself rather than
restarting, so follow the setting as it changes:

```rust,ignore
use_future(move || async move {
    while let Some(dark) = appearance.dark_changed().await {
        // set `color-scheme` again, then `set_dark_bar_icons(!dark)`
    }
});
```

`dark_changed()` answers on Android, iOS, Windows, macOS, in a browser and in
a hosted page, and on Linux through `gsettings` (GNOME and most GTK
desktops). Where the system cannot say, it never resolves, so the loop simply
waits.

On Android 15 the app is drawn edge to edge, so the page sits under the
status and navigation bars while their icons still follow the Activity's
theme. Tell the system which icons the page needs, now and whenever the
scheme the page draws changes:

```rust,ignore
// Dark icons on a light page, light icons on a dark one.
let _ = appearance.set_dark_bar_icons(!page_is_dark);
```

## Safe Area

Android 15 draws every app edge to edge, so the status bar, a camera cutout
and the gesture or button bar sit over the page. `env(safe-area-inset-*)` is
how a page avoids them, but Android WebViews before Chrome's edge-to-edge
support report all four as 0. With `safe-area` enabled, `SafeArea::start()`
reads the insets from the window and keeps `--g3-safe-area-top`, `-right`,
`-bottom` and `-left` up to date on the root element, in CSS pixels. g3-ui
uses those ahead of `env()`, so its header, tab bar, sheets and toasts clear
the bars. Call `start()` once the page has rendered:

```rust,ignore
use_effect(|| {
    let _ = SafeArea.start();
});
```

In a Dioxus app, put that in the root component. iOS and browsers report
`env()` correctly already, so the feature is inert there: **the `--g3-safe-area-*` variables are never
set on iOS or the web**, and `set_bars_hidden` does nothing. Read them with
`env()` as the fallback, as g3-ui does, so one rule works everywhere:

```css
.my-footer {
  padding-bottom: var(--g3-safe-area-bottom, env(safe-area-inset-bottom, 0px));
}
```

Hidden bars report no inset, so hiding them gives the page the whole screen:

```rust,ignore
// A swipe from the edge shows the bars for a moment.
SafeArea.set_bars_hidden(true)?;
```

## External URLs

```rust,ignore
ExternalUrl.open("https://example.com")?;
```

Android and iOS hand the URL to the system. Windows, macOS and Linux hand it
to the desktop's handler (`url.dll`, `open`, `xdg-open`), and only a URL with
a scheme other than `file:`: those handlers also open a bare path, and on
Windows run an executable they are pointed at. A browser opens it in a new tab
(`noopener`), so the app stays where it was. A hosted page asks its host. The
call answers at once; the app does not hear what became of the URL.

## Storage

```rust,ignore

KeyValueStore.set("session", &token)?;
let token = KeyValueStore.get("session")?;
KeyValueStore.remove("session")?;
```

### Clearing it when an account is deleted

Call `g3_native_plugins::clear_storage()` once the server has deleted the
account (and wherever else the app forgets a user). It needs no handle,
so it works straight from the handler that confirms the deletion:

```rust,ignore
// After the delete-account server function succeeds:
if let Err(error) = g3_native_plugins::clear_storage() {
    tracing::warn!("could not clear local storage after account deletion: {error}");
}
```

On iOS this matters more than it looks: **Keychain items outlive the app**, so
values left behind come back after a reinstall. On the web it clears
`localStorage` for the whole origin. With a context at hand,
`storage.clear()` does the same.

The type is `KeyValueStore`, not `Storage`, because `dioxus::prelude` already
exports a `Storage` trait — an app glob-importing both would otherwise find the
name ambiguous and fail to compile.

Synchronous, unlike most plugins here, because every store is: a Keychain
lookup and a `SharedPreferences` read are ordinary in-process work and there is
nothing to wait for. `KeyValueStore` works before `dioxus::launch`, and
every use reads the same store.

For a small retry checkpoint that must be written before acknowledging external
work, use `set_durable(key, value)`. Android waits for the encrypted preferences
commit and reports disk-write failure; iOS uses the Keychain write result. This
can block the caller. The method returns an error on the web, so it cannot
silently persist a private checkpoint in browser storage; Windows and macOS
write their file as `set` does, which already replaces it whole before
answering. Ordinary `set` keeps
Android's asynchronous disk write. Use `remove_durable(key)` for the matching
encrypted deletion checkpoint; Android waits for its commit and iOS uses the
Keychain deletion result. It also refuses web calls. Ordinary `remove`
keeps its asynchronous Android behavior. No storage API protects against app removal,
device loss or unavailable device keys.

Values are held by the platform's own secret store — the Keychain on iOS, and
on Android AES-GCM under a key generated in the hardware-backed Keystore, which
will perform operations with it but never export it. That is what
`EncryptedSharedPreferences` does underneath; doing it directly avoids pulling
Tink in behind a library Google no longer maintains, and this module has no
dependencies at all.

An iOS Keychain app must be signed with an application identifier supplied by
its provisioning profile. A Dioxus 0.7.9 `dx serve --ios` simulator bundle is
ad-hoc signed without that identifier, so Keychain calls fail with
`errSecMissingEntitlement` (`-34018`) even though the same API is available in
the simulator. Validate storage in a provisioned device build. Adding a
Keychain access group to an ad-hoc simulator bundle after it is built is not a
substitute for provisioning and can make iOS reject the app at launch.

Three things to know:

- **Key names are stored in the clear** on both platforms. Only values are
  encrypted, so a key name is a label, not a hiding place.
- **The web build encrypts nothing.** `localStorage` is plain text readable by
  any script on the origin. It is there so one call site works everywhere, not
  because it is equivalent — anything that would matter if it leaked does not
  belong in a web build of this.
- **Without a key store, every call returns an error**, rather than an
  inert no-op: a Linux session with no Secret Service running (a server, a
  bare window manager) and the BSDs. On Linux the key lives in the Secret
  Service (GNOME Keyring, KWallet), the values in an AES-GCM file beside it. A `set` that silently discarded and a
  `get` that always answered `None` would look like a working cache while
  losing data.

On Android a value can stop decrypting if the user adds or removes a device
lock, which can invalidate the Keystore key. That surfaces as an error from
`get()` rather than as a missing key, so the app can tell "signed out" from
"something went wrong".

### Leaving it out of Android backups

Android's Auto Backup copies an app's preferences to the user's Google account
and restores them on a new install, but never the Keystore key the values are
encrypted with. A restored store therefore cannot be decrypted, and every
`get()` fails. Exclude it: the plugin ships the rules as resources, and the app
points its `<application>` at them, for example in the manifest that Dioxus.toml's
`[android] manifest` merges:

```xml
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application
        android:fullBackupContent="@xml/g3_native_plugins_backup_rules"
        android:dataExtractionRules="@xml/g3_native_plugins_data_extraction_rules" />
</manifest>
```

An app that has its own rules adds the same line to each of them instead:
`<exclude domain="sharedpref" path="g3_native_plugins.storage.xml" />`
(inside both `<cloud-backup>` and `<device-transfer>` in data-extraction
rules). The library does not set the attributes itself, because only one
set of rules can apply to an app and it would collide with the app's own.

## Camera and Microphone

**Capture is ordinary web code.** Call `navigator.mediaDevices.getUserMedia`
from the page and it works on both platforms — wry already bridges the WebView
permission callbacks. Its `WebChromeClient` asks Android for `CAMERA` and
`RECORD_AUDIO` when the page requests capture, and its `WKUIDelegate` grants
WebKit's request so iOS raises the system prompt. This plugin does not touch
either, and neither should you: replacing those delegates takes wry's file
chooser and JS dialogs with it.

What actually makes capture possible is declaring the permissions, which the
Dioxus CLI writes into the manifest and Info.plist:

```toml
[permissions]
camera = { description = "Show your swing to your partner" }
microphone = { description = "Talk to your partner" }

# Required on Android for audio capture, and easy to miss.
[android.permissions]
"android.permission.MODIFY_AUDIO_SETTINGS" = { description = "Audio capture" }
```

Without those, Android refuses before any prompt appears and iOS terminates the
app outright. If `getUserMedia` is failing, check this first — it is almost
always the answer.

**That last line is not optional, and its absence fails in a confusing way.**
wry's `WebChromeClient` asks Android for `MODIFY_AUDIO_SETTINGS` *alongside*
`RECORD_AUDIO` when a page requests audio. Requesting a permission the manifest
does not declare is denied instantly, and wry then denies the whole request — so
`getUserMedia` fails with `NotAllowedError` even though `RECORD_AUDIO` shows as
granted and the app never sees a prompt. It is an install-time permission, so no
amount of asking at runtime substitutes for the manifest entry. Verified on an
API 35 emulator: without the line, `NotAllowedError`; with it, two tracks.

The plugin covers what JavaScript cannot reach:

```rust,ignore
use g3_native_plugins::{CameraMicrophone, PermissionState};


spawn(async move {
    let result = async {
        let state = match CameraMicrophone.check_permissions()?.camera {
            // Ask at a moment you chose, not mid-stream.
            PermissionState::Prompt | PermissionState::PromptWithRationale => {
                CameraMicrophone.request_camera().await?.camera
            }
            state => state,
        };
        match state {
            // Neither platform will prompt again. Settings is the only way back.
            PermissionState::Denied => CameraMicrophone.open_settings()?,
            PermissionState::Granted => { /* start the stream from JS */ }
            // Dismissed without an answer.
            _ => {}
        }
        Ok::<_, String>(())
    }
    .await;
    if let Err(error) = result {
        dioxus::logger::tracing::warn!("{error}");
    }
});
```

`request_camera` and `request_microphone` are `async fn`s that end when the
user answers: the native side tells Rust, and they return the state then. With
nothing to ask (already granted, or refused for good) they return at once. One
prompt shows at a time; a request made while another is open waits for it. On
Android the request goes through the Activity's result registry, so while the
dialog is open the state stays `Prompt`, and a refusal is remembered (across
launches) only once the user has answered.

The same code runs in a browser. There the state comes from the Permissions
API (Firefox has no `camera` name in it, so it reads `Prompt` until a request
finds out), and a request asks for a stream, which is what raises the
browser's prompt, then stops it at once. `open_settings` answers `Err` there:
a site's permissions are in the browser's address bar, not a page it can
open. On desktop a WebView asks for itself when the page calls
`getUserMedia`, so there every state reads `Granted` and the same code goes
straight on to the stream.

One interaction worth knowing: if the app also uses the `media` feature, that
plugin claims a `.playback` audio session, which has **no input** — a microphone
opened under it returns silence. Call `set_capturing(true)` around capture to
move the session to `.playAndRecord`, and `set_capturing(false)` after. It is a
no-op on Android and unnecessary on iOS for an app that only captures, since
WebKit configures the session itself when nothing else has claimed it.

## Biometrics

Declare it in `Dioxus.toml`; `dx` writes `NSFaceIDUsageDescription`, without
which iOS ends the app at the first Face ID prompt:

```toml
[permissions]
biometrics = { description = "Unlock your balances" }
```

```rust,ignore
use g3_native_plugins::{BiometricError, BiometricPrompt, Biometrics};

match Biometrics.authenticate(BiometricPrompt::new("Show your balances")).await {
    Ok(()) => unlocked.set(true),
    Err(BiometricError::Cancelled) => {}
    Err(error) => toast(&error.to_string()),
}
```

- **Only `Ok` means verified.** A cancel is an `Err`, so `?` lets nobody
  through by accident.
- **It locks the app's screens; it proves nothing to a server.** A modified
  app can fake the answer. A server that must know needs a passkey.
- The device's PIN, pattern or password counts, so nobody is locked out by a
  wet finger. `BiometricPrompt::biometrics_only()` refuses it, for keeping out
  someone who knows the PIN; Windows Hello always offers its PIN, so there it
  answers `Unavailable`.
- `Biometrics.check(&prompt)` says whether it could be answered now, without
  showing anything: `NotEnrolled` where no lock is set up, `Unavailable` where
  the device cannot. Use it to decide whether to offer the setting.
- Android takes any biometric the system calls weak or better, which includes
  face unlock on phones whose camera does the work.

## Haptics

```rust,ignore
use g3_native_plugins::{Haptic, Haptics};

let _ = Haptics.play(Haptic::Success);
```

Each platform plays its own haptic for each kind, under the person's own touch
feedback setting, and answers `Ok` where there is nothing to play. Android 10
and older have no success or error haptic, and play the nearest click or long
press. `is_supported()` is for deciding whether to show a "Haptics" setting.
Windows is left out: its haptics reach only a few touchpads, mice and pens.

## In-App Purchases

```rust,ignore

// At startup. Not at the point of sale — see below.
InAppPurchases.prepare()?;

// For the life of the app: ownership that no request asked for.
spawn(async move {
    loop {
        match InAppPurchases.next_entitlements().await {
            Ok(entitlements) => { /* verify, grant, finish */ }
            Err(error) => { /* a background refresh failed; the next batch still comes */ }
        }
    }
});

// At the point of sale.
spawn(async move {
    let result = async {
        let products = InAppPurchases.products(&["pro.monthly".to_string()]).await?;
        let entitlements = InAppPurchases.purchase(&products[0].id, None).await?;
        for entitlement in entitlements {
            // Verify entitlement.purchase_token on your server, then grant.
            if entitlement.needs_finishing {
                InAppPurchases.finish(&entitlement.transaction_id, false)?;
            }
        }
        Ok::<_, String>(())
    }
    .await;
    if let Err(error) = result {
        dioxus::logger::tracing::warn!("{error}");
    }
});
```

`products`, `purchase`, `purchase_for_account`, `restore`,
`external_content_link_token` and `launch_external_content_link` are `async`:
the store tells Rust when the answer is stored, and the future wakes then.
`purchase` settles with everything the user owns once the sheet closes.
Cancelling is not an error, and a purchase left pending on someone's approval
settles with the picture as it stands. Android shows one checkout at a time and
refuses a second purchase while one is up.

`next_entitlements()` is where ownership with no request behind it arrives,
and every batch a purchase, restore or finish produces arrives there too, so
one loop can handle all of it. Run it for the life of the app: both stores
deliver transactions that completed while the app was closed or in the
background — an interrupted payment, a family-shared buy, a renewal, a purchase
a parent approved hours later — and only a listener already running catches
them. That is why `prepare()` belongs at startup. A batch is the whole picture,
not a delta, and only the latest is kept. `finish()` answers at once; its
outcome is the next batch, or an `Err` from the stream if the store refused.

Apps with accounts should use `purchase_for_account(product, offer, account_token)`
and `next_attributed_entitlements()`. Supply a stable opaque UUID issued by your
backend for the reviewed app account; use neither an email nor a raw database ID.
iOS sends it as StoreKit's `appAccountToken`, Android as Play's obfuscated account
ID. The attributed and ordinary streams take from the same slot; choose one.
Older purchases have `app_account_token: None`; never assign them automatically
to whoever is currently signed in. Confirm attribution against Apple's/Google's
server response and your original ownership records before granting or finishing.
Transfers and legacy assistance are host policy. `Debug` output redacts purchase
proofs, transaction IDs and account tokens; serialization preserves backend proofs.
The testbed buy control uses a fixed synthetic UUID, not a production account.

Google Play's external content links are Android only: call
`external_content_link_token()` immediately before every link-out (the token is
single use), then `launch_external_content_link(url)`. Both fail at once
elsewhere.

On the web and desktop the plugin is inert: requests fail at once with an error
saying so, and `next_entitlements()` never yields.

**Finish every purchase.** `finish()` is the store's record that the user got
what they paid for. Android refunds anything left unacknowledged for three
days. Pass `consume: true` only for a consumable, so it can be bought again.

**Verify server-side.** `purchase_token` carries the signed JWS on iOS and the
purchase token on Android, both meant to be checked against Apple's or Google's
servers. Everything else on an `Entitlement` is display state read off a device,
and a device is not a thing to take financial claims from. This crate
deliberately does no verification.

Three places the platforms genuinely differ, none of which are papered over:

| | iOS | Android |
| --- | --- | --- |
| `expires_at_ms` | filled in | **always `None`** — Play does not tell the device, so subscription expiry has to come from the Play Developer API server-side |
| `ProductKind` | real, from StoreKit | one-time products always report `NonConsumable`; Play doesn't distinguish, the app decides by passing `consume` |
| `offer_id` | ignored — StoreKit applies an introductory offer itself, and a promotional one needs a signature this crate can't produce | selects a base plan or offer; a subscription can't be bought without one |

Play Billing is a real `implementation` dependency, unlike the `compileOnly`
androidx ones elsewhere here: the host app already carries androidx but has no
reason to carry billing, and unlike the location case there is no alternative
to weigh — Play billing is only reachable through that library. It is pinned to
8.2.1 (Google requires 8 or later for apps updated after 2026-08-31); check the
deadline before shipping, because they move it.

On iOS a consumable is never among StoreKit's current entitlements, so an
unfinished one is added to the batch with `needs_finishing` set, and leaves it
once finished — the same as an unconsumed purchase on Play.

## Geolocation

Declare the permission in `Dioxus.toml` — the Dioxus CLI maps it to
`ACCESS_FINE_LOCATION` and `NSLocationWhenInUseUsageDescription`:

```toml
[permissions]
location = { precision = "fine", description = "Find courses near you" }
```

Then ask at runtime, which Android requires separately from declaring it:

```rust,ignore
use g3_native_plugins::{Geolocation, PermissionState, PositionOptions};


spawn(async move {
    let result = async {
        // Resolves once the user has answered the prompt.
        let permissions = Geolocation.request_permissions().await?;
        if permissions.location == PermissionState::Granted
            || permissions.coarse_location == PermissionState::Granted
        {
            // Resolves with a fix, or an error once `timeout` passes.
            let position = Geolocation.current_position(PositionOptions::default()).await?;
            println!("{}, {}", position.coords.latitude, position.coords.longitude);
        }
        Ok::<_, String>(())
    }
    .await;
    if let Err(error) = result {
        dioxus::logger::tracing::warn!("{error}");
    }
});
```

`request_permissions` and `current_position` are `async fn`s that end when the
platform answers: the native side tells Rust when it has stored the result, so
nothing blocks a thread and nothing polls. With nothing to ask (already
granted, or refused for good) `request_permissions` answers at once with the
state as it is; `check_permissions()` reads it without prompting. A cached fix
no older than `maximum_age` answers at once; otherwise the platform is asked
for a fresh one, for up to `timeout` milliseconds. A position request made
while another is in flight replaces it, and both futures get the newer answer.
`location_state()` says whether one is in flight. On Android 12+ the user can
grant approximate location alone, which `coarse_location` reports.

Android fixes come from the platform `LocationManager`, not Google's fused
provider. The fused provider gives better results for less battery, but only by
forcing `play-services-location` on everyone depending on this crate, which is
not a trade a library should make for its consumers. An app that wants it can
still use it directly.

The same code runs in a browser, on the Geolocation API. The browser asks its
own question, and only on an HTTPS page (or `localhost`). It has no prompt
apart from a position request, so there `request_permissions` asks for a
position (a cached one will do) and answers as soon as the user picks, without
waiting for the fix; when the browser already has an answer it returns at once.
`check_permissions` reads the Permissions API, which answers with a promise:
its first read says `Prompt` until the browser has answered. Each request
there runs on its own rather than replacing the one in flight.

A page hosted by an iOS or macOS app asks the app, through this same plugin.
`navigator.geolocation` works in that page too, but its WebView asks a second
question in the name of the page's address ("127.0.0.1").

On Windows the same calls use the Windows location service. Windows does not
prompt a desktop app: the answer is the "Let desktop apps access your
location" switch in Settings > Privacy & security > Location, which
`check_permissions` reads and a refusal names.

On macOS the calls use CoreLocation, as on iOS. The prompt needs the usage
string `dx` writes into the `.app`'s `Info.plist` from `[permissions]
location`, so it works in a bundled app, not from `cargo run`.

On Linux the calls use GeoClue2, which GNOME, KDE and most desktops run. Its
agent asks the user when an app first wants a position, so there is no prompt
on its own: `request_permissions` asks for a position, and `check_permissions`
reads `Prompt` until one was asked for. Without GeoClue, `current_position`
answers `Err` saying so.

## Location recorder

`location-recorder` keeps a log of where the device has been, for apps that
work out trips, visits or travel times on the device. Android only;
elsewhere `is_supported()` is `false` and the calls answer `Err`.

```rust,ignore
use g3_native_plugins::{LocationRecorder, RecorderConfig, RecorderPermission};

// One at a time: Android shows "Allow all the time" on a settings page, and
// only after precise location is granted.
for permission in [
    RecorderPermission::Location,
    RecorderPermission::BackgroundLocation,
    RecorderPermission::Notifications,
    RecorderPermission::BatteryUnrestricted,
] {
    LocationRecorder.request_permission(permission).await?;
}
LocationRecorder.start(&RecorderConfig {
    trigger_devices: vec!["AA:BB:CC:DD:EE:FF".into()],
    ..RecorderConfig::default()
})?;
let status = LocationRecorder.next_status().await?; // after the next change
```

A foreground service of type `location`, behind a quiet notification, writes
rows to SQLite (`RecorderConfig::database`; by default
`location-recorder.db` in the app's files directory). The schema is
`LOCATION_RECORDER_SCHEMA`: `point` (one row per fix) and `event` (state
changes, motion, safety checks, device connections). The app reads it with its
own SQLite while the service writes (write-ahead logging), and keeps what it
derives elsewhere.

- **Still**, the GPS is off. The significant-motion sensor, a trigger device
  connecting, a passive fix farther than `depart_radius_m`, or a single GPS
  fix every `safety_check_ms` starts moving.
- **Moving**, the GPS samples every `moving_interval_ms` (every
  `boost_interval_ms` for a minute after a trigger device connects), until
  every fix for `still_after_ms` lies within `still_radius_m`, or fixes stop
  coming for that long (indoors).
- Only the `gps` and `passive` providers. On a phone with Google services the
  `network` provider sends Wi-Fi and cell scans to Google.
- Started once, it restarts after a reboot and an app update until `stop()`.
- Hearing a trigger device needs `bluetooth-devices` and its permission;
  `BluetoothDevices.bonded_devices()` lists the paired devices to pick from.
- An emulator has no Bluetooth: in a debuggable build, fake a connection with
  `adb shell am broadcast -a <application id>.LOCATION_RECORDER_DEBUG_DEVICE
  --es address AA:BB:CC:DD:EE:FF --ez connected true`.
- Google Play restricts background location and the battery-optimisation
  request, so this plugin is meant for sideloaded apps.

## Deep Links

Deep linking takes three pieces, and this crate is two of them.

1. **Declaring the links.** The Dioxus CLI already does this — `[deep_links]` in
   `Dioxus.toml` writes `CFBundleURLTypes` and the associated-domains entitlement
   on iOS, and the intent filters on Android. Nothing here duplicates it.
2. **Proving the claim.** Both platforms fetch a file from the site the app says
   it owns. The `deep_links` builders below generate them.
3. **Receiving the URL.** The `deep-links` feature. Neither platform hands the
   link to the WebView, so without this the app opens and the URL is lost.

### Receiving

```rust,ignore
use g3_native_plugins::DeepLinks;

fn main() {
    // As early as possible: see the cold-start note below.
    let _ = DeepLinks.prepare();
    dioxus::launch(App);
}
```

Then await links wherever routing decisions are made:

```rust,ignore

use_future(move || async move {
    while let Ok(url) = DeepLinks.next_link().await {
        // Route on the URL however the app wants to.
    }
});
```

Links are queued rather than pushed at a listener, which is the opposite of the
back-button contract above and deliberately so: a back press is a live gesture
that is meaningless once missed, while a deep link is a value that arrives
before the app has rendered anything able to receive it. The queue lives on the
native side and is shared by every handle, so preparing early in `main` and reading
later from a component see the same links. The native side tells Rust when it
queues one, and `next_link()` answers with the oldest waiting link: at once for
a link queued before anything asked (a cold start), otherwise when the next one
arrives. It prepares the receiver itself if `prepare()` has not run.

**Shared text on Android.** An app that also declares an `ACTION_SEND`
intent filter for `text/plain` gets what is shared to it through the same
queue: the `EXTRA_TEXT` as it came, which is often a sentence around a link
rather than a URL, so parse it rather than route on it directly.

**Cold start on iOS is the one timing-sensitive case.** A link that starts the
app is delivered before any plugin exists. Under the UIScene life cycle (which
the Dioxus fork's `dx` turns on for every app) it arrives only in the first
scene's connection options, so the plugin has to hook the scene delegate
before that scene connects; without scenes it is in the launch options. Both
are done from `UIApplication.didFinishLaunchingNotification`, which only works
if `prepare()` ran before launching finished. Preparing from a component
effect is usually too late for that one case; preparing in `main` is not. Android has no
such constraint: the launch Intent stays readable on the Activity, so timing
does not matter there.

**Android needs `singleTask` or `singleTop`** as the host Activity's launch
mode for links to arrive while the app is already running. Under the default
`standard` mode Android starts a second Activity rather than calling
`onNewIntent`, and the link shows up as that Activity's launch Intent instead.
Observed on an emulator: a link sent to a running app restarted it under a new
pid and arrived through the launch-Intent path, which is the fallback working
as designed rather than the `onNewIntent` path. The Dioxus fork's generated
manifest already declares `singleTask`; CLI 0.7.9 had no `launch_mode` key, so
an app still on it needs `[android.raw]` manifest injection.

**Windows and Linux** start the app with the URL as an argument, which
`prepare()` reads. A link opened while the app runs starts a second copy:
its `prepare()` hands the URL to the running app over a local socket (a
named pipe on Windows) and exits, so call `prepare()` first thing in `main`,
as above. Tell the desktop which schemes the app handles once at startup:

```rust,ignore
DeepLinks.register_schemes(&["myapp"])?; // per-user registry, or a .desktop entry
DeepLinks.prepare()?;
```

`register_schemes` does nothing on the other platforms, where the build
declares the schemes, so the same `main` serves all of them.

**macOS** never starts a second copy: it sends the URL to the app as a
`GetURL` Apple Event, at launch and later, and `prepare()` installs the
handler for it. Call it in `main`, before `dioxus::launch`, so the link that
started the app is caught. `dx` declares the schemes from `[deep_links]` in
the `.app`'s `Info.plist`, so they work once the bundled app is on disk, not
from `cargo run`.

On the web the browser hands the app its URL directly and the router already
routes it. There `is_supported()` is `false`, `prepare()` does nothing and
`next_link()` waits forever, so the loop above waits rather than spins, and
callers need no `cfg` of their own. A hosted page gets the links its host was
opened with.

The iOS implementation hooks the delegates' classes at runtime, because both
belong to tao, the windowing layer Dioxus runs on, which takes links only to
raise an event Dioxus ignores. On the app delegate it hooks
`application(_:continue:restorationHandler:)` and
`application(_:open:options:)`; on the scene delegate
`scene(_:willConnectTo:options:)`, `scene(_:openURLContexts:)` and
`scene(_:continue:)`. A method the class already implements is wrapped rather
than replaced: the link is queued and the original still runs. A method it
lacks is added.

### Serving the well-known files

The `deep_links` module is always available — including on the server — and
builds the `.well-known` files. `to_file()` gives the path, content type and
body, for any server:

```rust,ignore
use g3_native_plugins::deep_links::{AndroidAssetLinks, AppleAppSiteAssociation};

let apple = AppleAppSiteAssociation::new("TEAMID", "com.example.App", ["/games/*/join"]).to_file();
let android = AndroidAssetLinks::new("com.example.app", ["AA:BB:CC"]).to_file();
// Serve `body` at `path` with `content_type`.
```

With the `axum` feature a file is an axum response, and `router()` mounts it.
Turn it on for the server build only, so the app's own builds stay free of a
web server: `server = ["dioxus/server", "g3-native-plugins/axum"]`. A Dioxus
fullstack server is axum, so it merges them into its router:

```rust,ignore
#[cfg(feature = "server")]
dioxus::serve(|| async move {
    Ok(dioxus::server::router(App)
        .merge(apple.router())
        .merge(android.router()))
});
```

## System Back

This is about the back *event*, not the button. What raises it differs by
platform — Android's system back gesture or hardware key, an iOS swipe in from
the left screen edge — and neither reaches a WebView-hosted web app on its own.
Android delivers back to the Activity, never to the WebView, so the app exits on
the first press however it is written. iOS gives the edge swipe meaning only
inside a `UINavigationController`, which a bare `WKWebView` is not, so the swipe
lands on nothing.

Both plugins take the gesture and dispatch the same cancelable `g3nativeback`
event on the WebView's `window`, so one web-side listener serves both. Neither
calls browser `history.back()`: Dioxus keeps native-app route history in Rust
rather than in WebView history.

`g3-route-transitions` provides the standard integration. Enable its
`native-back` feature and call `use_native_back_navigation::<Route>()` once in
a routed layout; it manages interception and invokes the animated Dioxus pop.
No application-specific event bridge is needed.

Interception is off until asked for, because only the app knows whether there
is anywhere to go back to. Leaving it on at the root of the stack means the
user cannot leave on Android, and swallows edge swipes that should do nothing
on iOS. Higher-level integrations can call `fall_through()` to pass one
intercepted press to Android's next Back handler without recursion; on iOS
there is no default handler to pass it to — an app may not exit itself — so the
call is accepted and the gesture dropped.

For lower-level use without `g3-route-transitions`, interception remains
available directly:

```rust,ignore
use dioxus::prelude::*;
use g3_native_plugins::BackButton;

let navigator = use_navigator();

// Re-run wherever the route changes.
use_effect(move || {
    let _ = BackButton.set_intercepting(navigator.can_go_back());
});
```

There is one Back per process: every `BackButton` handle drives the same
native plugin, and `is_intercepting()` is the same on all of them.

On the web the browser owns back, and macOS has no equivalent gesture, so both
are inert — callers need no `cfg` of their own.

The Android implementation resolves its Kotlin bridge through the Activity's
application class loader. This matters because Dioxus effects run on a native
thread, where JNI's default `FindClass` otherwise sees only the system loader.

The iOS implementation attaches a `UIScreenEdgePanGestureRecognizer` to the
`WKWebView` and requires the WebView's scroll pan to fail before it, the way
UIKit gives a navigation controller's pop gesture priority over content. It
commits on release, past a short distance or a throw, so a stray touch near the
bezel does not navigate. WebKit's own back/forward swipes are turned off for the
same reason the plugin avoids `history.back()`.

## Media

```rust,ignore
Media.prepare()?;
Media.set_playback_active(true, "Episode 4")?;
Media.enter_picture_in_picture(16, 9)?;
Media.set_orientation("landscape")?;
```

The plugins find the player through the page: mark the `<video>` itself, or an
element around it, with `data-g3-media`. The marked element's data attributes
give the system controls their text and picture:

```html
<div data-g3-media data-title="Episode 4" data-artist="The Channel" data-artwork="/thumbs/4.jpg">
  <video src="..."></video>
</div>
```

What the plugins tell the page:

- `window` gets `g3mediapictureinpicturechange` (`detail.active`) as
  picture-in-picture starts and ends, on Android, iOS and in a browser. It is
  how a page learns the outcome of `enter_picture_in_picture`, whose `Ok`
  only means the request was made. On Android `window` also gets
  `g3mediaplaybackresume` when the app comes back to the foreground, so a
  page can resume a player the system paused; iOS doesn't send that, since
  WebKit resumes a player it paused on its own. On Android `<html data-android-pip>` is set for the
  duration (to `"true"`), and the plugin's own stylesheet uses it to draw
  only the `data-g3-media` element, on black, with its video filling the
  picture-in-picture window. What the page hides inside it with
  `display: none` stays hidden; to change the rest, a page needs `!important`
  rules of higher specificity. The event fires once per change, however
  often `prepare` is called. On iOS `<html data-ios-app>` is set by
  `prepare`.
- A system control that plays or pauses sets `video.__g3PlaybackIntent` to
  `true` or `false` first, so the page can tell the user's choice from a
  pause the browser made on its own.
- In a browser the same calls use the Media Session API: the system's media
  controls (a phone's lock screen and notification shade, a desktop's media
  keys and overlay) show the same `data-*` metadata and drive the same
  player. `enter_picture_in_picture` asks the browser's own
  picture-in-picture, which shows only the video and needs a user gesture
  (call it from a click), and the page gets the same
  `g3mediapictureinpicturechange` event. `set_orientation` locks through
  Screen Orientation, which browsers allow only in fullscreen, and
  `set_system_bars_hidden(true)` enters fullscreen.

Background audio on iOS needs `audio` in the app's `UIBackgroundModes`. On
Android, a WebView built by the Gateway3B fork's `dx` keeps running while
playback is active; with upstream `dx` the WebView pauses with its Activity,
and the page resumes on `g3mediaplaybackresume` after a short gap.

Both native implementations give the player system controls and keep it
alive in the background as far as the platform lets them: a foreground service
and picture-in-picture actions on Android, a `.playback` `AVAudioSession` with
remote commands and the page's Media Session on iOS. Controls on either
platform drive the same player element the same way.

On iOS, WebKit itself pauses an inline `<video>` with sound as the app leaves
the foreground, and resumes it on return; only picture-in-picture (or
AirPlay) keeps it playing, and no plugin can lift that. What the lock screen
shows also comes from WebKit, which publishes its own Now Playing entry for the
WebView: the plugin fills the page's `navigator.mediaSession` from the
`data-*` attributes above (with the `set_playback_active` title as the
fallback), and without that the entry carries the page's `<title>`.

On desktop the player and its Media Session live in the app's WebView, so
each call runs a line of JavaScript in the page. On Android and iOS the
plugin's Kotlin and Swift find the WebView themselves; desktop Rust cannot
(Windows' WebView2 cannot be found from its window), so the app hands Media a
page runner once, in `main`:

```rust,ignore
// A Dioxus app. Media is called from components and handlers, which is
// where `eval` finds the page.
Media.set_page_runner(|script| {
    dioxus::document::eval(script);
    Ok(())
});

// wry, through the thread that owns the WebView:
Media.set_page_runner(move |script| {
    proxy
        .send_event(AppEvent::Evaluate(script.to_string()))
        .map_err(|error| error.to_string())
});
```

Until one is set, the desktop calls answer `Err`. A hosted app needs no
runner: under a desktop host the page runs Media itself.

Android holds CPU and Wi-Fi wake locks while playback is active, including
buffering. Pause releases the locks immediately, even while the foreground
service keeps the media controls available during its grace period. Clearing
playback or destroying the service also releases them.

Two things iOS can only ask for, not enforce, so the host app has to allow them:
picture-in-picture needs the `WKWebView` built with
`allowsPictureInPictureMediaPlayback` (the configuration is immutable once the
WebView exists), and `set_orientation` is honored only within the orientations
the `Info.plist` and root view controller permit. The `enter_picture_in_picture`
dimensions are ignored on iOS, where AVKit takes the aspect ratio from the video
track itself; they are kept in the signature for a call site shared with
Android.

## Notifications

```rust,ignore
use g3_native_plugins::{Notification, NotificationEvent, Notifications, PermissionState, Schedule};

fn main() {
    // Early: a tap that launched the app is delivered during launch, and only
    // to a listener already in place.
    let _ = Notifications.prepare();
    dioxus::launch(App);
}

spawn(async move {
    let result = async {
        if Notifications.check_permissions().await? != PermissionState::Granted {
            // Resolves once the user has answered.
            Notifications.request_permissions().await?;
        }
        Notifications.show(&Notification::new(1, "Round saved").body("18 holes, 72")).await?;
        Notifications
            .show(
                &Notification::new(2, "Tee time in 30 minutes")
                    .extra("route", "/games/7")
                    .schedule(Schedule::At { at_ms: tee_time_ms - 1_800_000, allow_while_idle: true }),
            )
            .await?;
        Ok::<_, String>(())
    }
    .await;
    if let Err(error) = result {
        dioxus::logger::tracing::warn!("{error}");
    }
});

// Taps, button presses and foreground deliveries, as they happen:
spawn(async move {
    while let Ok(event) = Notifications.next_event().await {
        if let NotificationEvent::Action { action_id, notification, .. } = event {
            // action_id is "tap" for the notification itself, else a button id.
        }
    }
});
```

The counterpart of Tauri's notification plugin: permission, immediate and
scheduled notifications (once, or every N minutes/hours/days/weeks), pending
and delivered lists, buttons with optional text replies (`ActionType`), and
Android channels. Taps and foreground deliveries are queued natively, so
nothing is lost for want of a listener, and the native side wakes
`next_event()` when one is stored: it answers at once while events wait.

`check_permissions`, `show`, `pending` and `active` are `async fn`s because
iOS answers them only through completion handlers; Android answers at once.
Cancelling, removing, channels and action types answer at once on both and
stay synchronous.

The same code runs in a browser and on desktop, where the app shows the
notifications itself: the browser's Notification API; on macOS the
UserNotifications framework, as on iOS; and Windows toasts or the freedesktop
notification service through `notify-rust`. A click comes back through
`next_event()` as the same `tap` action, and a delivery as `Received`. What
differs there:

- **A schedule fires only while the app runs.** There is no system alarm to
  hand it to, so the app keeps the timer.
- **A browser page shows text only.** Buttons and replies need a service
  worker, and Android Chrome refuses page notifications altogether, so there
  `show` answers `Err`. `request_permissions` raises the browser's prompt.
- **macOS needs a signed `.app`**; ad-hoc signing is enough. The fork's
  `dx bundle` signs ad-hoc when no signing identity is set (since
  Gateway3B/dioxus `247b1fb22`). Upstream `dx bundle`, and `dx build` or
  `dx serve` without `--codesign`, leave the bundle unsigned, and macOS then
  refuses to ask: `request_permissions` answers `Err` with macOS's reason.
  Sign such a bundle with `codesign --force --deep --sign - <App>.app`. In a
  signed `.app` notifications carry the app's own name and icon,
  `request_permissions` raises macOS's prompt (a first `show` raises it too),
  buttons and replies work, and `Received` means macOS delivered it while the
  app was in front. A bare binary, as under `cargo run`, falls back to
  `notify-rust`, which macOS no longer reliably displays.
- **Windows shows buttons and reply fields**, under the app's own name and
  icon, and needs no permission. A click on a toast in the notification centre
  arrives after the app has closed too: Windows starts the app, and the click
  is waiting in `next_event()`. Call `prepare()` early in `main` for that, as
  on the phones. A click, or a button with `foreground`, brings a running app
  to the front; without `foreground` it is only reported. If the app is
  closed, any button has to start it, window and all.

  For this the app registers itself for the current user
  (`HKCU\Software\Classes`, under `AppUserModelId` and `CLSID`) when it
  prepares or shows its first toast. Its id is its company and executable
  name, and the last build to run is the one Windows starts. Windows adds
  `-Embedding` to the command line when it does, so an app that parses its
  arguments must let that through. An uninstaller may remove the keys. An app
  running as administrator gets clicks only while it runs.
- **Linux shows buttons** and reports which was pressed, but has no reply
  field, and needs no permission.
- Channels and the foreground service are Android's own, and do nothing
  elsewhere.

Things each platform imposes:

- **Android 13+** asks for `POST_NOTIFICATIONS` at run time, which is what
  `request_permissions()` raises. The plugin's manifest declares it.
- **Android 8+** takes sound and importance from the *channel*, not the
  notification. Create channels with `create_channel` and post to them with
  `Notification::channel`. A `default` channel is created on first use.
- **Android scheduling** uses `AlarmManager`, re-armed after reboot and app
  update. Alarms are exact only if the app holds `SCHEDULE_EXACT_ALARM`, which
  this crate deliberately does not declare — Play restricts it to alarm and
  calendar apps. Without it Android may deliver a few minutes late.
- **Android's status-bar icon** must be a white silhouette. Name a drawable
  with `Notification::icon`; the app icon fallback renders as a white square.
- **iOS** refuses repeats more often than once a minute, and has no channels —
  the channel calls do nothing there.
- The plugin sets the host Activity's launch mode to `singleTask`, as the
  `media` feature does, because a notification tap otherwise starts a second
  Activity, which wry cannot host.

### Buttons that work from the background (`foreground-service`)

A button that does not open the app is queued, and a background app is frozen
within seconds, so the press waits until the user returns. For a notification
whose buttons must act at once (a remote control, a timer), show it as the
notification of a foreground service, which keeps the app running, so
`next_event()` wakes for the press at once:

```rust,ignore
// From something the user did in the app: Android 12+ refuses to start a
// foreground service from the background.
Notifications.create_channel(&Channel {
    id: "session".into(),
    name: "Session".into(),
    importance: Importance::Low,
    ..Channel::default()
})?;
let ongoing = Notification::new(1, "Living room TV").body("Ad break, 1:42").channel("session").action_type("remote");
Notifications.start_foreground(&ongoing)?;
// Later, from the background too: the same id updates it in place.
Notifications.start_foreground(&ongoing.clone().body("Show"))?;
Notifications.stop_foreground()?;
```

The notification cannot be swiped away, and its buttons leave it up. iOS has no
foreground services, and the calls are inert there.

**Swiping the app out of recents ends it, service and all.** The service stops
in `onTaskRemoved`, but it is not what ends the app: the swipe destroys the
Activity, Dioxus's event loop ends with its last window, and tao exits the
process, one to three seconds after the swipe on an API 35 emulator. A hosted
page is gone by then; tasks in the host process run until the exit. An app with
something it must not leave undone (a file half written, a device it holds) does
it, briefly, in the host when the event loop ends (`Event::LoopDestroyed`), just
before the exit. "Force stop" and a kill give no such moment: write down what must be
undone before doing it, and look at the next start.

On Android 14 and later every foreground service needs a type. The service is
declared `specialUse` (with `FOREGROUND_SERVICE_SPECIAL_USE` and a
`PROPERTY_SPECIAL_USE_FGS_SUBTYPE` explaining it), since keeping the app awake
for a notification's buttons fits none of the specific types, and Google Play
rejects a specific type the app's work does not match. Play still asks for a
justification of `specialUse` in the Play Console. An app whose work is one of
the specific kinds (`mediaPlayback`, `connectedDevice`, `location`, …) should
declare that instead, replacing the type with the manifest merger and
declaring that type's permission, and removing the special-use one:

```xml
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:tools="http://schemas.android.com/tools">
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE" />
    <uses-permission android:name="android.permission.CHANGE_NETWORK_STATE" />
    <uses-permission
        android:name="android.permission.FOREGROUND_SERVICE_SPECIAL_USE"
        tools:node="remove" />
    <application>
        <service
            android:name="net.g3tech.native_plugins.notifications.OngoingService"
            android:foregroundServiceType="connectedDevice"
            tools:replace="android:foregroundServiceType" />
    </application>
</manifest>
```

The service reads its type back from the merged manifest when it starts, so
nothing else changes.

## Push Notifications

```rust,ignore
use g3_native_plugins::{FirebaseOptions, Notifications, PushEvent, PushNotifications};

fn main() {
    let _ = Notifications.prepare();
    let _ = PushNotifications.prepare();
    dioxus::launch(App);
}

// From the Firebase console, or the app's google-services.json.
let firebase = FirebaseOptions {
    application_id: "1:1234567890:android:abc123".into(),
    api_key: "AIza...".into(),
    project_id: "my-project".into(),
    sender_id: "1234567890".into(),
};

spawn(async move {
    let result = async {
        Notifications.request_permissions().await?;
        // Resolves once APNs or FCM hands the token over, or with the refusal.
        let token = PushNotifications.register(Some(&firebase)).await?;
        /* send token.service + token.token to your server */
        while let Ok(event) = PushNotifications.next_event().await {
            match event {
                PushEvent::Token(token) => { /* it changed: send it again */ }
                PushEvent::Message { data, title, body } => { /* arrived in the foreground, or data-only */ }
                PushEvent::Opened { data, .. } => { /* the user tapped a push */ }
                PushEvent::RegistrationFailed(error) => { /* also returned by register() */ }
            }
        }
        Ok::<_, String>(())
    }
    .await;
    if let Err(error) = result {
        dioxus::logger::tracing::warn!("{error}");
    }
});
```

Remote push through Firebase Cloud Messaging on Android and APNs on iOS. The
token is tagged with the service it belongs to, so the server knows which API
to send through. `token()` answers at once with the last one stored. Token
changes and pushes are queued natively, persisted on Android since FCM can
start the process before any Rust runs, and the native side wakes
`next_event()` when one is stored.

In a browser the same calls use Web Push. Set the app's VAPID public key once
at startup with `set_web_push_key` (it does nothing on the other platforms),
and `register` installs the service worker this crate ships (a `dx` asset, so
the app adds no file), asks for notification permission, and subscribes. The
token's service is `PushService::WebPush` and the token is the
`PushSubscription` as JSON (`endpoint` and `keys`), which the server sends to
with the private half of the key. A push's JSON may carry `title`, `body` and
`data` (or Firebase's `notification`). Every open page gets it as
`PushEvent::Message`; when none is in front the worker also shows it, since
browsers require a visible notification for every push. A click focuses or
opens the app and arrives as `PushEvent::Opened`. Desktop has no push
service: there `register` answers `Err` and `next_event` waits.

- **Android** needs a Firebase project with the app registered. Firebase is
  normally configured by the `google-services` Gradle plugin, which a
  generated Dioxus Gradle project cannot run, so the four values are passed to
  `register()` and Firebase is initialized from them at run time. They are
  also saved, so when FCM starts the app's process on its own to deliver a
  message or a new token, Firebase is initialized there before any app code
  runs; a message that arrives before the first `register()` cannot be. The
  `firebase-messaging` dependency lives in its own Gradle module, which is why
  push is a separate feature: an app with only local notifications does not
  carry Firebase.
- **iOS** needs the Push Notifications capability: an `aps-environment`
  entitlement from a provisioning profile that has push enabled, plus the
  `remote-notification` background mode for data-only pushes. Without the
  entitlement, APNs refuses, and `register()` returns the refusal. If the app
  delegate already implements the registration callbacks, `register()` fails
  at once: APNs answers that delegate, never the plugin.
  The token callbacks are added to the app delegate at run time, the same
  technique as deep links, and only where the delegate has none of its own.
- **Neither platform displays a push that arrives while the app is in the
  foreground** — Android never does, and iOS is told not to so the two match.
  It arrives as `PushEvent::Message`; show it with `Notifications::show` if it
  should be seen.
- Seeing a push needs the notification permission; receiving a data-only push
  does not.

## App updates

The `updater` feature updates the installed app the way Tauri's updater does:
it asks an update server for the latest release, downloads the build for this
platform, checks it against a minisign public key compiled into the app, and
installs it: a sideloaded APK, a desktop installer, an ad hoc or enterprise
iOS build. A build from a store, which may not install itself, still learns
that an update is out: its release entry names the store page, and
`install()` opens it. An app that uses g3-brand already gets store-update prompts
from its catalog, with snooze and required updates; use this store mode only
for an app without it.

| Platform | Release file | Installed by | What the user sees |
| --- | --- | --- | --- |
| Android | `.apk` (with `updater-install`) | `PackageInstaller` | Nothing on Android 12+ once the app may install apps; otherwise the system's install dialog |
| Any, from a store | The store page (Google Play, the App Store, TestFlight, the Microsoft Store, Flathub) | The store | The store opens on the app |
| Windows | NSIS `-setup.exe` or `.msi`, bare or in dx's `.zip` | The installer, silently, after the app exits | The app closes and reopens; UAC for a per-machine install |
| macOS | `.app.tar.gz` | The `.app` is replaced in place | The app closes and reopens |
| Linux | `.AppImage` (bare or `.tar.gz`), or `.deb` | Renaming over `$APPIMAGE`; `pkexec dpkg -i` | The app closes and reopens; a password prompt for a `.deb` |
| iOS | An HTTPS `manifest.plist`, or an App Store / TestFlight link | iOS, through `itms-services://` | iOS's install prompt, or the store |
| Web | — | — | Inert: a deploy already is the update |

### Setup

```toml
# A sideloaded Android build: add `updater-install`, which lets it install
# the APK. A Play build leaves it off and never declares that permission.
g3-native-plugins = { version = "0.7", features = ["updater", "updater-install"] }
```

```rust,ignore
use g3_native_plugins::{Updater, UpdaterConfig, UpdaterState};

// The public half of the release key. Not a secret.
const UPDATER_PUBLIC_KEY: &str = "RWQ...";

fn main() {
    let _ = Updater.configure(
        UpdaterConfig::new(UPDATER_PUBLIC_KEY, env!("CARGO_PKG_VERSION"))
            .endpoint("https://updates.example.com/latest.json"),
    );
    dioxus::launch(App);
}

// In a component: follow the state as it changes.
let mut state = use_signal(|| Updater.state());
use_future(move || async move {
    loop {
        let seen = state.peek().clone();
        state.set(Updater.state_changed(&seen).await);
    }
});

// From a handler: start a step. Each returns at once and reports through
// the state.
let _ = Updater.start_check();

// And render from `state()`:
match state() {
    UpdaterState::Available(update) => { /* offer it, then */ let _ = Updater.start_download(); }
    UpdaterState::Downloading { progress, .. } => { /* progress.bytes_done / bytes_total */ }
    UpdaterState::Ready(update) => { /* offer to install, then */ let _ = Updater.install(); }
    UpdaterState::NeedsPermission(_) => { /* Android settings are open; install() again on return */ }
    UpdaterState::Installing(_) => { /* the system has it */ }
    UpdaterState::Failed(error) => { /* nothing was installed */ }
    _ => {}
}
```

`state_changed(&seen)` returns the state once it differs from the one you
last saw, so loop on it and no change is missed; nothing polls. Every step reports there: the check's answer,
download progress a few times a second, the result, and on Android the system
installer's answer. In a hosted page the state is the host's, delivered by its
event stream; in a browser it never changes.

Every `Updater` handle shares one process-wide state, so `Updater` used
anywhere is the same updater.

`install()` on Windows, macOS and Linux **ends the process** once the new
version is on its way: save what needs saving before calling it.

`current_version` is semver, and only a newer release is offered. `dx` derives
every platform's version from the crate version (Android's `versionCode` is
`major * 1000000 + minor * 1000 + patch`), so `env!("CARGO_PKG_VERSION")`
matches what is installed.

### Publishing a release

1. **A key pair, once.** `minisign -G -p updater.pub -s updater.key`, or
   `tauri signer generate`. Compile the public key into the app; keep the
   secret key out of the repository (a CI secret).
2. **The builds.** `dx bundle --package-types nsis --package-types updater`
   (Windows; likewise `macos`, `appimage` or `deb`) writes the update archives
   to `bundle/updater/`. For Android, the release `.apk`; for iOS, an ad hoc
   or enterprise `.ipa` with its `manifest.plist`.
3. **Sign each file** the app downloads: `minisign -S -s updater.key -m
   Tawny_1.1.0_x64-setup.zip` writes a `.minisig` beside it. On iOS, sign the
   `manifest.plist`, not the IPA: the app checks the manifest and iOS fetches
   the IPA it names.
4. **Publish the release JSON** at the endpoint, with each `.minisig`'s
   contents as its `signature`:

```json
{
  "version": "1.1.0",
  "notes": "Faster startup.",
  "pub_date": "2026-11-10T12:00:00Z",
  "platforms": {
    "android": { "url": "https://updates.example.com/1.1.0/Tawny.apk", "signature": "untrusted comment: ..." },
    "windows-x86_64-nsis": { "url": "https://updates.example.com/1.1.0/Tawny_1.1.0_x64-setup.zip", "signature": "..." },
    "darwin-aarch64": { "url": "https://updates.example.com/1.1.0/Tawny_1.1.0.app.tar.gz", "signature": "..." },
    "linux-x86_64-appimage": { "url": "https://updates.example.com/1.1.0/Tawny_1.1.0_amd64.AppImage.tar.gz", "signature": "..." },
    "ios": { "url": "https://updates.example.com/1.1.0/manifest.plist", "signature": "..." }
  }
}
```

A build looks itself up as `{target}-{arch}-{installer}`, then
`{target}-{installer}`, then `{target}-{arch}`, then `{target}`, and a store
entry (`{target}-store`) last. Targets are Tauri's (`android`, `ios`,
`windows`, `darwin`, `linux`), architectures `aarch64`, `x86_64`, `armv7`,
`i686`, and installers `apk`, `ipa`, `nsis`, `msi`, `app`, `appimage`, `deb`
and `store`. A store entry needs only a `url`: nothing is downloaded, so
nothing is signed. An Android build without `updater-install` looks only for
`android-store`, never at an APK; publish one entry of each and a sideloaded
build and a Play build of the same app each find theirs.
A server that picks the build itself can answer with a top-level `url` and
`signature` instead of `platforms`, or `204 No Content` for "nothing new".
Endpoints may use `{{target}}`, `{{arch}}` and `{{current_version}}`.
Signatures from `minisign` and from `tauri signer sign` (base64-wrapped) both
work.

### Per platform

- **Android.** `updater-install` adds a Kotlin module declaring
  `REQUEST_INSTALL_PACKAGES`, which Google Play restricts: **do not enable
  `updater-install` in a build that goes to Play.** `updater` alone declares
  nothing beyond `INTERNET`, and opens the Play page. The first install asks the user to let the app install apps
  (`NeedsPermission` opens that screen). From Android 12, an app updating
  itself skips the confirmation dialog when it targets a recent SDK (34 or
  higher on Android 16; the floor rises each release) and declares `UPDATE_PACKAGES_WITHOUT_USER_ACTION`, which the
  plugin does; the system may still ask, and then shows its dialog. Android
  refuses an APK signed with a different key or with a lower `versionCode`,
  so every release must be signed with the same key. A cancelled dialog goes
  back to `Ready`.
- **Windows.** A hidden PowerShell waits for the app to exit, runs the
  installer (`/S /D=<this app's folder>` for NSIS, since dx's installer does
  not remember its folder; `msiexec /i … /passive` for MSI), then starts the
  app again. A per-machine install shows UAC. Set
  `webview_install_mode = { EmbedBootstrapper = { silent = true } }` under
  `[bundle.windows]` in Dioxus.toml: dx's default embeds Microsoft's 183 MB
  offline WebView2 installer and runs it with a window on every install, so
  each update would download it and interrupt the silent install.
- **macOS.** The running `.app` is moved aside, the new one renamed into its
  place, and the old one deleted; if the swap fails the old one goes back.
  The app needs write access to its own folder, which an administrator has
  in `/Applications`; there is no elevation prompt.
- **Linux.** An AppImage replaces the file `$APPIMAGE` names. A `.deb` goes
  through `pkexec dpkg -i`, which asks for an administrator's password.
- **iOS.** No app can install an IPA, but iOS installs an ad hoc or
  enterprise build from an `itms-services://` link to its `manifest.plist`,
  which `install()` opens after checking the manifest's signature; the
  device must be in the build's provisioning profile. A release may instead
  name an App Store or TestFlight link, which is opened as is: there is
  nothing to download, so nothing is signed. iOS reports nothing back, so the
  state returns to `Ready` in case the user comes back without installing.
  EU Web Distribution is not supported.

### What is checked

- The release JSON is not signed and is not trusted: it only says where to
  look. Its version must be newer than `current_version`.
- Every downloaded file must match its minisign signature from the
  configured key before anything opens it; a file that does not is deleted.
  An entry without a signature is refused before it is downloaded (iOS store
  links excepted, since nothing is downloaded).
- Each platform then applies its own checks on top: Android the APK's
  signing key and `versionCode`, macOS Gatekeeper, iOS the provisioning
  profile.
- Downloads go to the user's cache folder (`%LOCALAPPDATA%`,
  `~/Library/Caches`, `$XDG_CACHE_HOME`; the app's cache on mobile), never a
  shared temporary folder, and are removed at the next `configure`.


### Over-the-air pages (hosted apps)

A hosted app's page (the web build its host serves) updates over the air
through the Dioxus fork's hosted mode, not this updater: turn it on with
`dioxus::hosted::pages::configure` (see `dioxus::hosted::pages`). It reads
`pages` from a manifest, so the same release feed can serve both: the
updater ignores `pages`, and the host ignores `platforms`.

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.

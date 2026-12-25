# Changelog

All notable changes to `g3-native-plugins` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.7.2] - 2026-12-25

### Added

- `location-recorder`: an always-on location recorder for Android
  (`LocationRecorder`). A foreground service of type `location` writes GPS
  fixes and events to a SQLite file the app reads (`LOCATION_RECORDER_SCHEMA`),
  keeps the GPS off while the device is still, wakes on significant motion or
  a chosen Bluetooth device connecting, and restarts after a reboot. GPS and
  passive providers only, never Google's network location. Inert elsewhere.
- `file-sharing`: hands a file to the person (`FileSharing`). `share_file`
  opens the share sheet on Android and iOS and in browsers that share files,
  and downloads it in the others; `save_file` opens the phone's own
  save dialog, or downloads. The answer is `Shared`, `Saved` or `Cancelled`, or
  an `Err` an app can show. File names are made safe in any script. It works in
  hosted pages, needs no permission, and leaves saving on desktop to the app.
- `biometrics`: asks whether the device's owner is holding it (`Biometrics`),
  by fingerprint, face or the device's PIN: `BiometricPrompt` on Android 9 and
  later, Face ID and Touch ID on iOS and macOS, Windows Hello. Hosted pages ask
  their host. Only `Ok` means verified; a cancel is an `Err`.
- `haptics`: eight kinds of haptic feedback (`Haptics.play(Haptic::Success)`)
  on Android, iOS, macOS and in browsers that vibrate, hosted pages included.
  Inert elsewhere. No permission.
- `notifications` (Windows): reply fields, `silent`, and clicks that arrive
  after the app has closed. Windows starts the app and the click waits in
  `next_event()`; call `prepare()` early in `main`.
- `bluetooth-devices`: the phone's paired Bluetooth devices and the
  `BLUETOOTH_CONNECT` permission on Android (`BluetoothDevices`), for picking
  the recorder's trigger device. Inert elsewhere.

### Changed

- `notifications` (Windows): toasts go out under the app's own name and icon
  rather than "Windows PowerShell", for which the app registers itself in the
  current user's registry. A click brings the app to the front, showing an id
  again replaces its toast, one that timed out stays in `active()` while it is
  in the notification centre, and `remove_active` takes it out of there.
- The docs name each handle directly (`Clipboard.copy_to_clipboard(..)`,
  `SystemAppearance.dark()`), since a handle holds nothing. `new()` and
  `Default` still give the same handle.

### Fixed

- `geolocation` in a page hosted by an iOS or macOS app: the page asks the app,
  so the person sees the app's own question and nothing else. The WebView asked
  a second time, in the name of the page's address ("127.0.0.1 would like to use
  your current location"). Use `Geolocation` there, not `navigator.geolocation`.
- `file-sharing` (iOS): the share sheet's file was gone before anyone had
  chosen. iOS puts the sheet up some time after it is asked to, which was taken
  for a refusal, so `share_file` answered `Err` and removed the file; "Save to
  Files" then did nothing.
- `media` (iOS): `set_orientation` waits while the page enters or leaves full
  screen. Asked for on `fullscreenchange`, as pages do, the turn came in the
  middle of WebKit's animation and left a landscape screen with an upright page,
  most of the video off the screen.
- `back-button` (iOS): the swipe from the left edge did nothing where something
  that scrolls sideways reaches that edge, such as a strip of cards. The strip
  took the swipe; now it waits, as iOS lists do.
- `clipboard`: `share` in a hosted Windows app. It failed with "There is no window
  to share from", because a page's calls run on a thread without one; the Share
  sheet now opens over the app's window, on that window's thread.
- Hosted pages: one plugin's calls reach the host in the order they were made.
  Each was its own request, and they overtook each other. A player that
  reported "stopped, playing" could leave Android on "stopped", and the video
  was paused as soon as the screen went off or another app came to the front.
- `media` (Android): `set_playback_active(true, ..)` starts the foreground
  service and the media session at once, shown as loading, even before the page
  has a player to read. They used to wait for one, so leaving the app while a
  video loaded left playback without either, and Android may refuse the service
  from the background.
- `media` (Android): the page is told when the Activity is in the background,
  as `html[data-g3-app-background="true"]` from its pause to its resume. While
  media plays the WebView stays visible, so the page could not tell, and a
  OnePlus left it focused too.

## [0.7.1] - 2026-12-17

### Fixed

- Media in a hosted desktop app. The calls went to the host, which has no way
  into the page, so they answered `Err`; a desktop host now has the page run
  them itself, through its own Media Session. Android and iOS hosts are
  unchanged.

## [0.7.0] - 2026-12-17

Each plugin is now just its handle (`Geolocation::new()`,
`SystemAppearance.dark()`): nothing to install, no context to read. No plugin
depends on Dioxus any more; only `hosted-host` does, since hosted mode is
Dioxus's.

### Added

- `Media::set_page_runner`: how desktop Media reaches the app's WebView,
  which desktop Rust cannot find on its own.
- `WellKnownFile`, from `AppleAppSiteAssociation::to_file` and
  `AndroidAssetLinks::to_file`: the deep-link file's path, content type and
  body, for any server. With the new `axum` feature it is an axum response,
  and `router()` mounts it, in a Dioxus fullstack server too.

### Changed

- The Android plugins' Kotlin package is `net.g3tech.native_plugins`, no
  longer `dev.dioxus.g3_native_plugins`, which borrowed Dioxus's namespace.
  Nothing stored on a device is named after it, so no data moves. An app's
  manifest entry or ProGuard rule naming a plugin class needs the new name.
  Notifications scheduled before the update are scheduled again when it
  installs; the buttons of one already on screen stop working.

### Removed

- **Breaking:** `NativePlugins` and `NativePluginsProvider`. Make each handle
  where it is used: `use_context::<NativePlugins>().geolocation` becomes
  `Geolocation::new()`, the same handle over the same native object. Drop the
  provider from the root component, and on Android start Safe Area there
  yourself: `use_effect(|| { let _ = SafeArea::new().start(); })`.
- **Breaking:** desktop Media no longer runs its script through Dioxus by
  itself: until the app sets a page runner its calls answer `Err`. A Dioxus
  app sets one in `main`: `Media::new().set_page_runner(|script| {
  dioxus::document::eval(script); Ok(()) })`.
- **Breaking:** the `ios_app_site_association_route!` and
  `android_asset_links_route!` macros. Merge `to_file().router()` (the `axum`
  feature) into the server's router instead.

## [0.6.0] - 2026-12-16

Plugins aim to run everywhere from one call site, with no `cfg` in the app.

### Added

- `geolocation` in a browser: the Geolocation API and the Permissions API
  behind the same calls. `request_permissions` asks for a position, which is
  the only prompt a browser has, and answers as soon as the user picks,
  without waiting for the fix.
- `camera-microphone` in a browser: the Permissions API for the state, and
  `getUserMedia` (stopped at once) to prompt. `open_settings` answers `Err`
  there, since a site has no settings page to open. On desktop every state
  reads `Granted`, because the WebView asks for itself when the page starts
  capture, so the same code goes straight on to the stream.
- `appearance` everywhere: `dark()` answers from iOS's scene interface style,
  `prefers-color-scheme` in a browser, Windows' `AppsUseLightTheme`, macOS's
  `AppleInterfaceStyle`, or GNOME's `color-scheme`, so it no longer answers
  `None` on iOS. `dark_changed()` follows changes on iOS (a trait change in
  the key window), in a browser, a hosted page, on Windows (a registry change
  notification on one thread), macOS (the system's
  `AppleInterfaceThemeChangedNotification`) and Linux (`gsettings monitor`).
  None of them polls. The iOS and macOS parts were type-checked, not run.
- `media` in a browser: the Media Session API fills the system's media
  controls from the same `data-*` attributes and drives the same player,
  `enter_picture_in_picture` asks the browser's picture-in-picture, and the
  page gets the same `g3mediapictureinpicturechange` event.
  `set_orientation` and `set_system_bars_hidden` use Screen Orientation and
  fullscreen.
- `notifications` in a browser and on desktop. The browser uses the
  Notification API (text only; Android Chrome refuses page notifications),
  Windows toasts and the freedesktop service go through `notify-rust`, with
  buttons. A click comes back through `next_event()` as the same `tap`
  action. Off mobile a schedule is a timer the app keeps, so it fires only
  while the app runs.
- `notifications` on macOS: the UserNotifications framework, as on iOS,
  under the app's own name and icon (through `notify-rust` they went out as
  Finder over a deprecated API, and current macOS dropped them silently).
  `check_permissions` and `request_permissions` answer for the app, a first
  `show` raises the prompt, buttons and replies work, a click reaches
  `next_event()`, and `Received` means macOS delivered it while the app was
  in front. It needs a signed `.app` (ad-hoc is enough); where macOS refuses
  to ask, as for an unsigned bundle, `request_permissions` answers `Err` with
  its reason. A bare binary (`cargo run`) keeps `notify-rust`.
- `geolocation` on desktop. Windows uses its location service, and a
  refusal names the "Let desktop apps access your location" setting. macOS
  uses CoreLocation, with a delegate on the main thread's run loop and the
  usage string `dx` writes from `[permissions] location`. Linux uses GeoClue2
  over the system D-Bus (zbus, which `notify-rust` already brings); its agent
  asks the user on the first position request, so `request_permissions`
  asks for a position there. The macOS and Linux parts were type-checked,
  not run.
- `storage` on Linux: the same AES-GCM file as Windows and macOS, under a key
  the Secret Service (GNOME Keyring, KWallet) keeps, reached over D-Bus in
  pure Rust. A session without a Secret Service reports an error, as before.
- `media` on desktop: the calls run the browser's Media Session script inside
  the app's WebView (WebView2, WKWebView, WebKitGTK), which reaches the
  desktop's media controls. Checked on Windows: the session shows the
  page's title and artist.
- `deep-links` on Windows and Linux: `prepare` reads the URL the OS started
  the app with, and a second start hands its URL to the running app over a
  local socket, then exits. `DeepLinks::register_schemes` registers the app
  as the scheme's handler (the per-user registry, or a `.desktop` entry);
  elsewhere it does nothing.
- `deep-links` on macOS: `prepare` handles the `GetURL` Apple Event
  LaunchServices sends with each link, at launch and while the app runs. It
  installs the handler again as the app finishes launching, since AppKit
  points the event at its own handler then. Type-checked, not run.
- `push-notifications` in a browser: Web Push, with a service worker this
  crate ships as a `dx` asset. `set_web_push_key` takes the app's VAPID public
  key; the token is the `PushSubscription` JSON; pushes arrive as
  `PushEvent::Message`, clicks as `PushEvent::Opened`.
- `app-info` on desktop: macOS reads the `.app`'s `Info.plist`, Windows the
  version resource `dx bundle` writes into the executable (`ProductVersion`,
  `FileVersion`, and the executable's name as the identifier), Linux a snap's
  `SNAP_*` variables. An unbundled build answers `None`, as a web page does.
- `is_supported()` on every plugin handle, so an app can hide what a
  platform lacks without checking the target.
- `auth`: `GoogleClientIds`, the web and iOS client ids in one value.
  `sign_in_with_google` and `sign_in_with_google_nonce` take
  `impl Into<GoogleClientIds>` and use the id for the platform they run on; a
  plain `&str` still works as before. A hosted page sends both to its host.
- `appearance`: `SystemAppearance::dark_changed()`, an `async fn` that
  answers when Android switches between light and dark. The manifest `dx`
  generates handles `uiMode` itself, so a theme change no longer restarts the
  app, and a value read at startup went stale with no way to follow it. The
  module docs said the opposite; they are corrected.

### Changed

- **Breaking:** `PushService` gains `WebPush`, and is `#[non_exhaustive]` so
  a later service is not breaking again. A `match` on it needs a `_` arm.
- `deep-links`: `next_link` waits forever where nothing delivers links (a
  browser); the docs said it answered `Err`.
- The README points browser and desktop sign-in to g3-auth's `GoogleSignIn`
  and `AppleSignIn`, which run a server redirect there; this plugin's
  sign-in calls stay Android and iOS (and a hosted page's host).
- The README's examples and the support matrix no longer use `cfg`: every
  handle and call already existed on every target, the server included. The
  matrix gains a desktop column.
- The README has Windows and web demo videos beside the Android and iOS ones.

### Fixed

- The README's and docs' `spawn` examples did not compile: `spawn` takes a
  future that returns `()`, and they returned a `Result` to use `?`. They now
  run the fallible part in an inner `async` block and log its error.

- `media`: the iOS lock screen showed the page's `<title>` with no artist
  or artwork. WebKit publishes its own Now Playing entry for the WebView,
  which wins over the app's, so the plugin now fills the page's Media Session
  from `data-title`, `data-artist` and `data-artwork` (the title passed to
  `set_playback_active` as the fallback), with play, pause and ten-second skip
  handlers that set `__g3PlaybackIntent`. The README no longer claims an inline
  `<video>` plays on in the background on iOS: WebKit pauses it as the app
  leaves the foreground, and only picture-in-picture keeps it playing. It also
  said iOS sends `g3mediaplaybackresume` and `g3mediapictureinpicturechange`;
  only Android does.

- `media`: Android picture-in-picture showed the whole page scaled down
  instead of the video. While `<html data-android-pip>` is set, the plugin's
  own stylesheet now draws only the `data-g3-media` element, on black, with
  its video filling the window, so an app no longer needs CSS of its own.
  Entering picture-in-picture with the video paused also left the window
  showing the page as it was, because wry had paused the WebView with the
  Activity; the plugin resumes it for the window and pauses it again if the
  window is closed with nothing playing. Back to full screen, the page no
  longer shows its last picture-in-picture frame in the top left of a white
  window: the window stays black until the page has drawn, then fades it in,
  and a paused video keeps its picture instead of turning black. Entering,
  Android grows the window from the player's video, which the plugin now
  passes as the source rectangle, instead of showing the app's icon on a
  white card.
- `media`: `g3mediapictureinpicturechange` fires once per change. `prepare`
  sent it again on every call, and a hosted app's host calls `prepare` before
  each media call, so a page's handler ran again on every play or pause.
- `media` on iOS: the page now gets `g3mediapictureinpicturechange` as
  picture-in-picture starts and ends, as on Android and in a browser, and
  `enter_picture_in_picture` answers `Err` on a device without
  picture-in-picture instead of `Ok`. Its docs say what `Ok` means
  everywhere: the request was made, and the event tells the outcome.
- `geolocation` on iOS and macOS: `current_position` keeps looking until its
  timeout when CoreLocation has no fix yet (`kCLErrorLocationUnknown`), as
  just after location is switched on, instead of failing at once.

## [0.5.1] - 2026-12-15

### Fixed

- `deep-links` on iOS: an app no longer crashes at launch when UIKit connects
  its scene with options whose URL contexts or user activities are nil.
  The scene hook read them as non-optional and trapped.

## [0.5.0] - 2026-12-14

### Added

- `safe-area` in a hosted page: `start` and `set_bars_hidden` run on the
  host, so the page gets the `--g3-safe-area-*` insets and can hide the
  system bars as a native build does.

- Every plugin handle has a public `new()` (and `Default`), so code outside a
  component can hold one: a `#[host]` function in a hosted app, which has no
  Dioxus runtime for `NativePlugins`' signals. Each still opens its platform
  plugin on first use.

- `app-info` in a hosted page: `installed_app_info()` answers with the
  host's installed version and build, from the snapshot the page loads with.

- `auth` in a hosted page: Google and Apple sign-in start on the host, which
  runs the platform's native flow, and the credential comes back once over
  the host's event stream to `poll_auth_result`. `NativePlugins::auth` is
  now on wasm builds too, inert in a browser.

- The updater in a hosted page: `state()` and `current_version()` read the
  host's, and `start_check`, `start_download` and `install` run there, so
  g3-brand's update prompt works in a hosted app. `Update`,
  `DownloadProgress` and `UpdaterState` are now `Serialize` and
  `Deserialize`.

- `hosted-host` registers the bridge's routes and the page's starting state
  with `dioxus-hosted` itself (it turns on `dioxus/hosted`): an app no
  longer mounts `hosted::router` or passes `hosted::startup`.

- `storage` on Windows and macOS: values in a file in the app's local data
  folder (`<local data>/<exe name>/g3-storage.json`), each AES-256-GCM
  encrypted under a key Credential Manager or the Keychain keeps. Linux still
  reports an error.

- `hosted-host` on desktop: the hosted bridge builds for a Windows, macOS or
  Linux host. Plugin calls now run on one thread that owns the plugins,
  rather than under a lock from any thread.

- `hosted-host` on iOS: the hosted bridge's routes and starting state build
  for an iOS host as well as an Android one, running each call on the iOS
  plugin.

- Hosted mode, for an app whose web build runs in the WebView of a native host
  (the Dioxus fork's `dioxus-hosted`). `hosted-page` makes the web build's
  System Back, Media, Appearance, Deep Links, Clipboard and External URL
  plugins call the host instead of being inert; `hosted-host` gives the
  Android host the routes they call (`hosted::router`) and the page's starting
  state (`hosted::startup`). Calls never wait for an answer; what the page
  reads synchronously (dark mode, links the app was opened with) comes from a
  snapshot at load and an event stream after it.

- `auth`: Google sign-in on iOS. `start_google_auth` and
  `start_google_auth_with_nonce` take the app's **iOS** OAuth client id there
  and run Google's authorization code + PKCE flow in
  `ASWebAuthenticationSession`, outside the app's WebView, where Google refuses
  OAuth. The poll returns the ID token, as on Android; its audience is the iOS
  client.
- `auth`: Sign in with Apple on Android. `start_apple_auth_in_browser(start_url,
  return_url)` opens Apple's web sign-in in a Custom Tab and returns the App
  Link the server sends the app back with. The Kotlin module now depends on
  `androidx.browser`.

- `foreground-service` feature: `Notifications::start_foreground` shows a
  notification as a foreground service's on Android, keeping the app running
  so its buttons are acted on from the background, and updates it in place;
  `stop_foreground` ends it. The service is declared `connectedDevice` by the
  feature's own module, so other apps gain no service or permissions. Inert on
  iOS.
- Desktop gets `NativePlugins`: Windows and Linux had none, so a call site
  shared with mobile did not compile there, and macOS had inert stubs. Every
  desktop now has the same struct; its plugins stay inert apart from those
  below.
- `clipboard` works on desktop. `copy_to_clipboard` copies on Windows, macOS
  and Linux (through arboard), where the macOS build used to report success
  without copying. `share` opens the Windows Share sheet for the active
  window, and copies on macOS and Linux.
- `deep_links` on Android also queues text shared to an app that declares an
  `ACTION_SEND` filter for `text/plain`: the `EXTRA_TEXT` as it came, often a
  sentence around a link, for the app to parse.
- `Clipboard::has_share_sheet()`, on every target, says whether `share`
  opens a sheet or copies, so an app can tell the user the text was copied.
  The web answers from the Web Share API, which desktop Firefox lacks.

### Fixed

- Android: a Kotlin exception thrown inside a plugin call is cleared and
  becomes that call's error. It was left pending on a thread attached for
  good, which made every later JNI call on it illegal.
- Android: no plugin is built before there is an Activity. Manganis hands
  over the Application until then, which the plugins cannot take.
- `auth`: a sign-in that fails (a missing entitlement, a failed token
  exchange, no browser) is an `Err` from `poll_auth_result`, on Android, iOS
  and in a hosted page. A cancelled one still ends with no result.
- `deep-links` on iOS: links reach the app again. tao's app delegate already
  has the link methods, so adding them did nothing; they are now wrapped, and
  the scene delegate's are too, for apps on the UIScene life cycle that `dx`
  now sets up.
- `deep-links`, `notifications` and `push-notifications` on Android: a launch
  Intent is read once per Intent rather than once per process, and one
  replayed from Recents is skipped.
- `geolocation` (both platforms) and `in-app-purchases` (iOS): a state check
  right after a start reports the request as running.
- `in-app-purchases` on Android: one Play Billing client per process, so a
  recreated Activity no longer leaks one or loses a purchase.
- `camera-microphone` and `notifications` on Android: a permission reports
  `prompt` while its dialog is open, and a refusal is remembered across
  launches.
- `foreground-service`: the service is declared `specialUse` rather than
  `connectedDevice`, which Play rejects for a service that only keeps the
  app running.
- `push-notifications` on Android: Firebase is set up from the saved options
  when a push starts the app cold.
- `push-notifications` on iOS: the app delegate is set again after methods
  are added to it, since UIKit only asks it what it implements when it is set.
- `updater` on Android: a failure to open the install screen or a link is
  reported rather than crashing the app.
- `updater` on desktop: only a real store page is opened for an entry marked
  as one, and endpoints and downloads must be HTTPS.

- Android media: hold CPU and Wi-Fi playback locks through buffering so
  screen-off streaming can refill its buffer. Explicit pause releases them
  immediately, independently of the foreground-service grace period; stopping
  or destroying the service releases them too.

### Changed

- `hosted-host` no longer turns on `dioxus/hosted`, which only the Dioxus fork
  has: the app turns it on beside `hosted-host`, as every g3 app already does.
  Naming it here stopped Cargo resolving the crate against published Dioxus,
  so `cargo package` failed; it now passes against Dioxus 0.8.0-alpha.4. The
  crate's own all-feature checks add `--features dioxus/hosted`, and docs.rs
  builds every feature but `hosted-host`.

- **Breaking:** results reach Rust through callbacks, not polling
  (`docs/callbacks.md`). Kotlin and Swift notify Rust when they store a
  result (`RegisterNatives` on Android, a function pointer handed to Swift),
  and the waiting future wakes. Every `poll_…`/`take_…` is gone: requests are
  `async fn`s returning their result (`Geolocation::current_position`,
  `request_permissions`, sign-in, purchases), and streams are
  `async fn next_…()` (links, notification and push events).
- **Breaking:** every plugin handle is `Copy`, with `&self` methods, over one
  native object per process, so any handle reads the results another asked
  for.

- **Breaking** for pages using `media`: the plugins find the player through a
  `data-g3-media` marker (on the `<video>` or an element around it) instead
  of Tawny's `#tawny-player video`, and read `data-title`, `data-artist`
  (or `data-channel`) and `data-artwork` (or `data-thumbnail`) from it. The
  page events are `g3mediaplaybackresume` and `g3mediapictureinpicturechange`
  (were `tawnynative…`), and the playback flag is `__g3PlaybackIntent`. The
  Android notification channel is `g3_media_playback`; the old one is
  removed.
- README: `main` works from git with upstream Dioxus 0.8.0-alpha.4, except
  hosted mode, iOS device installs and Android background media, which need
  the fork.

- **Breaking:** `updater` now updates the installed app instead of the files
  the WebView loads. It checks a Tauri-style update server, downloads this
  platform's build, verifies its minisign signature, and installs it: the APK
  through `PackageInstaller` on Android (silently on Android 12+ where the
  system allows it), the NSIS or MSI installer on Windows, the `.app` on
  macOS, an AppImage or `.deb` on Linux, and an ad hoc or enterprise
  `itms-services://` link (or a store link) on iOS. `Updater` exists on every
  target, Windows and Linux included. Removed with the content updater:
  `Updater::launch`, `notify_ready`, `apply_now`, `reset`, `bundle_dir`,
  `resolve_asset`, `bundle_content_type`, `UpdaterConfig::embedded_version`
  and `runtime_version`; `configure` and `install` are new. A release entry
  may name a store page instead (`{target}-store`): a store build learns the
  update is out and `install()` opens the store, with nothing downloaded.
  Installing an APK on Android is the new `updater-install` feature, whose own
  Kotlin module declares `REQUEST_INSTALL_PACKAGES` and
  `UPDATE_PACKAGES_WITHOUT_USER_ACTION`; leave it off in a Google Play build.

- Safe area: the README and matrix say plainly that the `--g3-safe-area-*`
  variables are set only on Android; iOS and the web leave them unset and
  report `env(safe-area-inset-*)`, so CSS reads them with `env()` as the
  fallback.

- docs.rs documents every feature, on the Android, iOS and wasm targets: on
  its default Linux target most plugins have no API to show.

- **Breaking:** builds against Dioxus `=0.8.0-alpha.3` from the Gateway3B fork
  (upstream `main` plus the g3 commits) instead of 0.7.9. Apps patch `dioxus`,
  `dioxus-signals` and `manganis` to the fork and build with its `dx`; see the
  README. Nothing is published to crates.io until Dioxus 0.8.0 is.

- Android: plugins take the Activity from `manganis::android::with_activity`,
  since the fork's `ndk_context` holds the Application. Back button and media
  now share the other plugins' bridge.

- Android: `media.set_orientation` with anything but `portrait` or
  `landscape` returns to the app's own orientation (its manifest's on a phone,
  free on a tablet) instead of unlocking it. An app that keeps phones in
  portrait no longer turns sideways after leaving a landscape video.

- Android: media keeps playing without a gap when the app is switched away
  from or the screen is turned off. wry 0.57 pauses its WebView with the
  Activity, which made Chromium pause the video until the plugin resumed it
  a few hundred milliseconds later. While playback is active the plugin sets
  the `dioxus.webview.keep_running` system property, and the WebView that
  the Gateway3B fork's `dx` generates skips that pause.

### Added

- Android: `Auth::start_google_auth_with_nonce(server_client_id, nonce)` sets
  the server's nonce on the Credential Manager request, so the Google ID token
  carries it in its `nonce` claim and the server can refuse a replayed token.
  `start_google_auth` is unchanged. Inert on iOS and macOS, which have no
  native Google flow.

- Storage: `clear_storage()` deletes everything the app stored, without a
  `NativePlugins` context, for the account-deletion path. The README says why
  it matters on iOS, where Keychain items outlive the app.

- Android: the storage plugin ships Auto Backup and data-extraction rules
  that leave its encrypted preferences out of backups (a restored copy cannot
  be decrypted without the Keystore key, which is never backed up). Apps point
  `<application>` at them; see the README.

- Storage: `remove_durable` waits for native encrypted deletion, including Android
  commit failure. Browser/macOS calls report an error. Privacy cleanup can verify
  removal without relying on Android's asynchronous `remove` behavior.

- Storage: `set_durable` waits for the native encrypted checkpoint write before
  reporting success, including Android disk-write failure. Browser and macOS
  calls report an error, so sensitive retry data cannot fall into localStorage.

- In-app purchases: `start_purchase_for_account` supplies an opaque UUID to
  StoreKit/Play account attribution. `poll_attributed_entitlements` keeps optional
  original-account hints without changing existing `Entitlement` wire fields or
  the legacy purchase API. Missing metadata stays absent. Purchase `Debug` output
  now redacts proofs, transaction identifiers and account tokens.

- `app-info`: read the installed iOS/Android identifier, display version and native
  build through `installed_app_info()`. Returns `None` on other platforms.

- `safe-area`: publishes the Android system-bar and cutout insets as
  `--g3-safe-area-*` CSS variables, which g3-ui reads ahead of
  `env(safe-area-inset-*)`. Android WebViews before Chrome's edge-to-edge
  support report `env()` as 0, so pages slid under the status bar and the
  gesture bar. `NativePluginsProvider` starts it. `SafeArea::set_bars_hidden`
  hides the system bars (immersive), after which the insets are 0.

- `appearance`: `SystemAppearance::set_dark_bar_icons` sets the Android
  status- and navigation-bar icon color to match the page. Under Android 15's
  edge-to-edge drawing the icons otherwise follow the Activity theme, which can
  leave white icons on a light page. Inert on iOS and the web.

### Fixed

- iOS: an app's `DioxusSwiftPlugins.framework` holds only the Swift of the
  plugins it enabled. All of it was one Swift target, so every app shipped the
  location, camera and microphone permission, notification, Sign in with Apple
  and StoreKit calls whatever its features, and App Store Connect rejects a
  binary that references a permission API without its usage string
  (ITMS-90683). `build.rs` now names the Swift product after the enabled
  features, and `src/ios/Package.swift` compiles and links only those. Nothing
  changes in apps; `scripts/check-swift-subset.sh` checks a feature set. The
  per-plugin Swift products (`ClipboardPlugin`...) are now empty static
  libraries that only `dx` asks for; outside `dx`, build `G3NativePlugins`.

- iOS: in-app purchases guard their state with `NSLock.withLock`, which
  Swift 6 allows in the async tasks that `lock()` and `unlock()` are refused
  in, and the plugin compiles clean in Swift 6 language mode. The package's
  iOS minimum stays 15.

- Android: a plugin built for an Activity that Android has since recreated is
  rebuilt for the new one, and what was set up on the old one (deep-link,
  notification and push listeners, Back interception, media session, safe-area
  insets, bar icons and hidden bars) is set up again. Before, it kept acting on
  the destroyed Activity, and warm links and notification taps went unheard.

- Android: every plugin module now ships an R8 keep rule for the class the Rust
  side loads by name. Twelve modules carried an empty `consumer-rules.pro`, so
  an app built with minification enabled could have the class stripped or
  renamed and fail with a `loadClass` error on a device. Debug builds never
  showed it, because the failure was release-only.

- Android media: a headset's Play/Pause asks the page whether the video is
  paused instead of trusting the session's last state, which could stick on
  "playing" and keep sending Pause. A paused player keeps its foreground
  service for 20 minutes, so a resume from the background with the screen off
  is no longer refused and a cached, frozen app can still answer the headset.

- iOS auth: `start_apple_auth` marks the attempt as awaiting before it
  returns, as Android does. It was set only once the main queue opened the
  sheet, so a caller checking `is_auth_awaiting` straight away read "idle" and
  took the sign-in as cancelled while the sheet was still opening.

- iOS in-app purchases: an unfinished consumable is published with the
  entitlements, with `needs_finishing` set. StoreKit never lists a consumable
  among the current entitlements, so a bought consumable reached the app
  nowhere and could be neither delivered nor finished. Play already listed an
  unconsumed one.

## [0.4.5] - 2026-10-18

### Fixed

- Android media: a video that hid the system bars keeps them hidden after the
  device rotates. Rotating re-delivered the window insets with the bars shown,
  which left the status bar over a wide video.

## [0.4.4] - 2026-10-11

### Changed

- Reject staged local shared-library dependencies in the commit hook.

### Fixed

- Report Android catalogue, restore, consumption and acknowledgement failures through the error envelope, preserving the last successful catalogue on partial query failure.
- Fix WASM strict lint and add browser checks and packaged Android/iOS testbed builds to CI.

## [0.4.3] - 2026-10-08

### Added

- `appearance` feature: `NativePlugins::appearance.dark()` asks Android for
  the system's dark-mode setting. An Android WebView reports
  `prefers-color-scheme: light` whenever the app's theme is a light one, which
  the Activity `dx` generates always is. Everywhere else it answers `None`,
  because the page's own media query is right.

### Fixed

- Android media: playback that began while the screen was off no longer
  stutters until the screen comes back on. The host had paused the WebView
  before there was any playback to keep alive, and nothing resumed it.

## [0.4.2] - 2026-09-28

### Added

- `updater` feature: signed over-the-air updates of the files the WebView
  loads, for iOS and Android. Update servers answer in the Tauri updater's
  format and bundles are signed with minisign or `tauri signer`. Each bundle
  is a signed manifest of SHA-256-checked files, gated on a runtime version so
  it only runs on the native build it was made for, staged and installed at
  the next launch, and rolled back automatically if that launch never calls
  `Updater::notify_ready`. The Rust binary itself is not updatable, and the
  documentation says why.
- `notifications` feature: local notifications on iOS and Android, shown now
  or scheduled once or repeating, with buttons, text replies, Android channels,
  pending and delivered lists, and a polled queue of taps and foreground
  deliveries. Android schedules survive reboots and app updates.
- `push-notifications` feature: remote push through APNs on iOS and Firebase
  Cloud Messaging on Android, with tokens, foreground and data messages, and
  taps as polled events. Firebase is initialized from options passed at run
  time, since a generated Dioxus Gradle project cannot run the
  `google-services` plugin.

## [0.4.1] - 2026-09-24

### Added

- `Media::set_system_bars_hidden` hides or restores Android's status and
  navigation bars for fullscreen playback, which a WebView's own fullscreen
  cannot cover. It does nothing on iOS, whose fullscreen already covers them.
- `Media::clear_playback` removes the media session and its notification once
  the player is gone. An inactive `set_playback_active` only pauses them, so
  the system player and a headset can still resume playback.

### Fixed

- Android background playback stopped when the app left the foreground. The
  playback service now stays in the foreground while playing, keeps its
  notification when paused, and the media session is created against the
  activity so the system player controls it.

## [0.4.0] - 2026-09-21

### Changed

- **Breaking.** Sign in with Apple now requires a server-issued state and nonce, hashes the
  nonce on iOS, returns Apple's authorization code and state with the identity
  token, and no longer writes names, email addresses, or credential payloads to
  the device log.

### Fixed

- An Android in-app purchase request made while the billing connection was
  still being set up was lost. Play refuses a second `startConnection` while
  one is in flight and never answers it, so a request issued right after
  `prepare` never completed and its poller waited forever. Requests now queue
  behind the connection in progress, and a setup failure or a disconnect
  during setup fails the queued requests instead of stranding them.

## [0.3.0] - 2026-09-13

### Added

- Android in-app purchases now expose Google Play's external content-link
  flow: request a short-lived external transaction token, launch an approved
  checkout URL, and poll both asynchronous results for server-side reporting.
- `KeyValueStore::new()` is public so mobile and web apps can load persisted
  configuration before `dioxus::launch` creates component context.

### Changed

- The Android billing client is updated to 8.2.1 for the Billing Program and
  external-link APIs.

## [0.2.0] - 2026-09-08

### Changed

- **Breaking.** Native auth now uses one non-blocking start-and-poll shape on
  both platforms. `start_google_auth` and `start_apple_auth` return
  `Result<(), String>`, `poll_auth_result` returns
  `Result<Option<String>, String>`, and `is_auth_awaiting` is available on both.
  Android previously blocked the calling thread on a `CountDownLatch` for up to
  two minutes while Credential Manager's UI was open. `start_google_auth` also
  now takes the caller's Google server client id:
  `start_google_auth(&mut self, server_client_id: &str)`. It was hardcoded in
  the Kotlin plugin, which meant the crate shipped one app's credential and
  could only ever authenticate that app — a client id names a Google Cloud
  project, and Credential Manager checks it against an Android client
  registered there for the calling package and signing certificate. An empty
  id is now rejected up front, because Credential Manager's own failure for a
  bad one is indistinguishable from having no account signed in.
- `back-button` and `media` are no longer documented as Android-only. iOS
  `fall_through()` is accepted and drops the gesture: iOS has no default back
  handler to pass it to, and an app may not exit itself.

### Fixed

- Apple builds now compile with Dioxus 0.7.9 on both macOS and iOS. Swift
  bridges with multiple arguments use a single JSON payload, avoiding invalid
  Objective-C selector generation, and the direct Dioxus/Manganis dependencies
  are pinned to the CLI's matching patch release.
- macOS no longer tries to compile UIKit-based iOS auth and clipboard sources.
  Auth, clipboard, external URLs, media, and back-button expose documented
  inert facades for the desktop smoke-test build; storage continues to return
  an explicit unsupported-platform error.
- Public platform facades and plugin handles now satisfy strict rustdoc builds,
  and `BackButton` implements `Default` consistently with its constructor.

- Android geolocation timed out when the best-looking provider was enabled but
  silent. A provider can report itself enabled and never produce a fix — network
  location with nothing to work from, or an emulator where only GPS is fed — so
  betting a request on one provider turned that into a timeout while another had
  an answer ready. Requests now register on every enabled provider and take the
  first fix; a high-accuracy request still listens to GPS alone, since returning
  a coarse fix because it arrived first is not what was asked for. Found by
  running the test bed against `adb emu geo fix`.
- Android plugins crashed with `ClassNotFoundException` the moment a Dioxus
  effect called them. JNI's `FindClass` resolves against the calling thread's
  class loader, and a thread attached from native code gets the system loader,
  which does not know the app's classes. The `#[manganis::ffi]` macro's
  generated bindings use `FindClass`, so every Android call now goes through a
  new internal `android_bridge` that asks the Activity for its loader — the
  approach `back_button` and `media` already used by hand. Each plugin keeps a
  function-less `extern "Kotlin"` block, which is what makes `dx` build and
  bundle the Kotlin module. Found by running the test bed on a device.
- Renamed the storage plugin's type from `Storage` to `KeyValueStore`.
  `dioxus::prelude` exports a `Storage` trait, so an app glob-importing both
  would have found the name ambiguous and failed to compile. The field on
  `NativePlugins` is still `storage`.

### Added

- A `testbed/` Dioxus app exercising every plugin, built to be driven from adb:
  it self-tests on launch and reports to logcat under a `G3TESTBED` tag. It is
  a standalone package, so the library's own `cargo test` and `cargo package`
  ignore it.

- New `storage` feature: key-value storage encrypted by the platform's own
  secret store — the Keychain on iOS, AES-GCM under a hardware-backed Keystore
  key on Android, `localStorage` (unencrypted) on the web. Calls are
  synchronous because both native stores are. The Android side has no
  dependencies: doing the Keystore work directly avoids Tink and the
  unmaintained `androidx.security:security-crypto`. Key names are stored in the
  clear on both platforms; only values are encrypted. Alone among these
  plugins, the macOS build returns an error from every call instead of
  compiling to an inert no-op, because a store that silently discards is worse
  than one that says it cannot help.
- New `camera-microphone` feature. Deliberately not a capture API: wry already
  bridges the WebView permission callbacks on both platforms, so
  `getUserMedia` works from the page once `[permissions]` in `Dioxus.toml`
  declares camera and microphone, and installing a `WebChromeClient` or
  `WKUIDelegate` here would displace wry's file chooser and JS dialogs. What it
  adds is what the page cannot reach: reading permission state before capture
  is attempted, prompting at a chosen moment, opening the app's Settings page
  after a permanent refusal, and moving the iOS audio session to
  `.playAndRecord` so a microphone still works under the `media` plugin's
  `.playback` session.
- `PermissionState` moved to a new always-compiled `permissions` module and is
  now shared by `geolocation` and `camera-microphone`. Both glob-export at the
  crate root, so a second definition would have collided there.
  `g3_native_plugins::PermissionState` is unchanged.
- New `in-app-purchases` feature covering both stores, including
  subscriptions: products with offers and billing periods, purchases, restore,
  and the transaction listeners that catch purchases completing outside the
  app. StoreKit 2 on iOS, Play Billing 7 on Android. Nothing is verified on
  device — `Entitlement::purchase_token` carries the signed JWS or purchase
  token for server-side checking, and the rest is display state.
  Three platform differences are surfaced rather than hidden: Play does not
  report subscription expiry to the device, does not distinguish consumable
  from non-consumable products, and needs an offer named to buy a subscription
  where StoreKit does not.
- New `geolocation` feature, ported from the Dioxus repo's
  `geolocation-native-plugin` example with two deliberate departures. Requests
  are started and polled instead of blocking the caller, because the call
  arrives on a Dioxus effect thread and because the example's iOS wait spins a
  run loop that `CLLocationManager` never delivers to. And Android fixes come
  from the platform `LocationManager` rather than the fused provider, so the
  crate does not force `play-services-location` on its consumers.
- New `deep-links` feature: receives the URL a universal link, App Link, or
  custom scheme opened the app with, completing the half of deep linking the
  `deep_links` metadata builders and the Dioxus CLI's `[deep_links]` config do
  not cover. Links are queued natively and drained with `take_link()`, because
  one usually arrives before the app has rendered anything able to receive it.
  Android reads the launch Intent and registers a new-intent listener; iOS reads
  the launch options and adds the two delegate callbacks to the host's app
  delegate class at runtime.
- iOS `back-button`: a left-edge swipe recognizer on the `WKWebView` now raises
  the same cancelable `g3nativeback` event as Android, so one web-side listener
  serves both platforms. The plugin is about the back event, not about which
  button produced it.
- iOS `media`: background playback through a `.playback` `AVAudioSession`, lock
  screen and Control Center metadata through `MPNowPlayingInfoCenter`, and
  play/pause and ten-second skip commands through `MPRemoteCommandCenter`,
  wired into the same player element the Android picture-in-picture actions
  drive. Picture-in-picture and orientation requests are also implemented.

## [0.1.0] - 2026-09-06

Initial release.

- Standardized Android system Back as the cancelable `g3nativeback` DOM event
  so route libraries and higher-priority UI layers can share one event
  contract without app-specific bridge code.
- Made `BackButton::new` public for integration crates that need to own the
  plugin outside `NativePluginsProvider`.
- Added one-press Android fallthrough so a router integration can preserve the
  operating system's normal Back behavior if transient UI and route history
  both decline an intercepted request.
- Feature-gated native plugins: `clipboard` (copy and share sheet), `auth`
  (Sign in with Apple, Google Sign-In), `external-url`, `back-button`, and
  `media` (background playback).
- `deep_links` builders for `apple-app-site-association` and
  `assetlinks.json`, plus route macros that serve them.
- Platform coverage is uneven; see the support matrix in the README. Notably,
  `media` and `back-button` are Android-only.

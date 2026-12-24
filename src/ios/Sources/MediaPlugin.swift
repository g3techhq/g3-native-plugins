import AVFoundation
import AVKit
import Foundation
import MediaPlayer
import UIKit
import WebKit

/**
 * Keeps WebView playback alive when the app is not on screen, and puts it on
 * the lock screen.
 *
 * iOS suspends an app's audio the moment it stops being frontmost unless the
 * app has claimed a playback audio session, and it shows nothing on the lock
 * screen unless the app publishes Now Playing metadata. Neither happens for a
 * `<video>` inside a `WKWebView` on its own, so a web app hosted this way goes
 * silent on the home gesture and offers no controls when the screen locks.
 *
 * This plugin claims the session, publishes the metadata, and wires the
 * resulting remote commands back into the page — the same commands Android
 * puts on its picture-in-picture window, driving the same element with the
 * same script, so both platforms share one player contract.
 */
@objc(MediaPlugin)
public class MediaPlugin: NSObject {
    /// The element the host app plays through: a `<video>` marked
    /// `data-g3-media`, or the first one inside an element marked so. The same
    /// selector as the Android plugin's, so a single player serves both.
    private static let videoSelector = "[data-g3-media] video, video[data-g3-media]"

    /// Android's picture-in-picture actions use ten-second steps; the lock
    /// screen and Control Center use the same ones here.
    private static let skipInterval: TimeInterval = 10

    private var commandsRegistered = false
    private var sessionConfigured = false
    private var playbackActive = false
    private var playbackTitle = ""
    private var fullscreenObservation: NSKeyValueObservation?

    /// Claim the audio session and mark the DOM as running inside the iOS app.
    ///
    /// The session is configured but not activated: activating it here would
    /// interrupt whatever the user is already listening to, before this app
    /// has anything of its own to play.
    @objc
    public func prepareFromRust() {
        DispatchQueue.main.async {
            self.configureAudioSession()
            // Android reports its status-bar inset through a CSS variable
            // because it has no other way to publish one. iOS already exposes
            // `env(safe-area-inset-*)` to the WebView, so the page only needs
            // to know which platform it is on.
            Self.findWebView()?.evaluateJavaScript(
                "document.documentElement.dataset.iosApp='true';" + Self.pictureInPictureEventsScript,
                completionHandler: nil
            )
        }
    }

    /// Hand the video to the system picture-in-picture window.
    ///
    /// `width` and `height` are accepted for a call site shared with Android
    /// and ignored: AVKit takes the aspect ratio from the video track itself
    /// rather than from a caller-supplied hint.
    ///
    /// Returns an error when the device has no picture-in-picture, and nil
    /// once the request is made. Whether it starts is the page's
    /// `g3mediapictureinpicturechange` event, as on Android: WebKit decides
    /// later, and can still refuse (the Simulator always does).
    ///
    /// The host must build its `WKWebView` with
    /// `allowsPictureInPictureMediaPlayback` enabled; that configuration is
    /// immutable once the WebView exists, so the plugin cannot set it.
    @objc
    public func enterPictureInPictureFromRust(_ dimensionsJson: String) -> String? {
        guard AVPictureInPictureController.isPictureInPictureSupported() else {
            return "This device has no picture-in-picture"
        }
        let dimensions = dimensionsJson.data(using: .utf8)
            .flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }
        let width = dimensions?["width"] as? NSNumber
        let height = dimensions?["height"] as? NSNumber
        NSLog("[MediaPlugin] enterPictureInPictureFromRust \(width?.intValue ?? 0)x\(height?.intValue ?? 0), ratio taken from the track")
        DispatchQueue.main.async {
            let script = Self.pictureInPictureEventsScript + """
            (() => { const v = document.querySelector('\(Self.videoSelector)');
            if (!v || typeof v.webkitSetPresentationMode !== 'function') return 'missing';
            v.webkitSetPresentationMode('picture-in-picture'); return 'requested'; })()
            """
            Self.findWebView()?.evaluateJavaScript(script) { result, _ in
                NSLog("[MediaPlugin] picture-in-picture request: \(result ?? "no result")")
            }
        }
        return nil
    }

    /// Tells the page as picture-in-picture starts and ends, with the same
    /// `g3mediapictureinpicturechange` event (`detail.active`) Android and a
    /// browser send. WebKit reports it on the `<video>` as
    /// `webkitpresentationmodechanged`, which a capturing listener on the
    /// document hears whichever element it is. Installed once per page, and
    /// fires once per change.
    static let pictureInPictureEventsScript = """
    (() => { if (window.__g3PipEvents) return; window.__g3PipEvents = true;
    let active = false;
    document.addEventListener('webkitpresentationmodechanged', (event) => {
      const v = event.target;
      if (!(v instanceof HTMLVideoElement) || !v.matches('\(videoSelector)')) return;
      const now = v.webkitPresentationMode === 'picture-in-picture';
      if (now === active) return;
      active = now;
      window.dispatchEvent(new CustomEvent('g3mediapictureinpicturechange', { detail: { active: now } }));
    }, true); })();

    """

    /// Ask the window to rotate.
    ///
    /// iOS only honors this within the orientations the host allows, so the
    /// app's `Info.plist` and root view controller must permit the orientation
    /// being requested; the request is otherwise refused with no effect.
    @objc
    public func setOrientationFromRust(_ orientation: String) {
        DispatchQueue.main.async {
            if #available(iOS 16.0, *) {
                let mask: UIInterfaceOrientationMask
                switch orientation {
                case "landscape": mask = .landscape
                case "portrait": mask = .portrait
                default: mask = .all
                }
                self.afterFullscreenChange {
                    Self.topViewController()?.setNeedsUpdateOfSupportedInterfaceOrientations()
                    Self.activeScene()?.requestGeometryUpdate(.iOS(interfaceOrientations: mask)) { error in
                        NSLog("[MediaPlugin] orientation request refused: \(error.localizedDescription)")
                    }
                }
            } else {
                let value: Int
                switch orientation {
                case "landscape": value = UIInterfaceOrientation.landscapeRight.rawValue
                case "portrait": value = UIInterfaceOrientation.portrait.rawValue
                default: return
                }
                UIDevice.current.setValue(value, forKey: "orientation")
                UIViewController.attemptRotationToDeviceOrientation()
            }
        }
    }

    /// Run `action` once the page is neither entering nor leaving full screen,
    /// in place of an earlier one still waiting.
    ///
    /// A page asks for landscape on `fullscreenchange`, while WebKit still
    /// animates its full-screen window. A rotation then leaves the page at a
    /// wrong size, most of it off the screen, until full screen ends.
    @available(iOS 16.0, *)
    private func afterFullscreenChange(_ action: @escaping () -> Void) {
        fullscreenObservation = nil
        guard let webView = Self.findWebView(), Self.isChangingFullscreen(webView) else {
            action()
            return
        }
        fullscreenObservation = webView.observe(\.fullscreenState) { [weak self] webView, _ in
            DispatchQueue.main.async {
                guard let self, self.fullscreenObservation != nil,
                      !Self.isChangingFullscreen(webView) else { return }
                self.fullscreenObservation = nil
                action()
            }
        }
    }

    @available(iOS 16.0, *)
    private static func isChangingFullscreen(_ webView: WKWebView) -> Bool {
        webView.fullscreenState == .enteringFullscreen || webView.fullscreenState == .exitingFullscreen
    }

    /// Start or stop background playback and its lock-screen presence.
    @objc
    public func setPlaybackActiveFromRust(_ playbackJson: String) {
        guard let data = playbackJson.data(using: .utf8),
              let playback = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let active = playback["active"] as? Bool,
              let title = playback["title"] as? String else {
            NSLog("[MediaPlugin] playback state could not be decoded")
            return
        }
        DispatchQueue.main.async {
            let wasActive = self.playbackActive
            let titleChanged = active && title != self.playbackTitle
            self.playbackActive = active
            self.playbackTitle = active ? title : ""

            if active {
                // Re-activating a live session and re-registering commands on
                // every duplicate `play` event is audible as a stutter, so do
                // it only when the state or the metadata actually changed.
                if !wasActive || titleChanged {
                    self.configureAudioSession()
                    self.activateAudioSession(true)
                    self.registerRemoteCommands()
                    self.updateNowPlaying()
                    self.publishMediaSession(title: title)
                }
            } else if wasActive {
                MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
                self.activateAudioSession(false)
            }
        }
    }

    // MARK: - Audio session

    private func configureAudioSession() {
        if sessionConfigured { return }
        do {
            try AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
            sessionConfigured = true
            NSLog("[MediaPlugin] audio session category set to playback")
        } catch {
            NSLog("[MediaPlugin] failed to set audio session category: \(error.localizedDescription)")
        }
    }

    private func activateAudioSession(_ active: Bool) {
        do {
            // Telling other apps on the way out lets whatever was playing
            // before resume instead of staying ducked.
            try AVAudioSession.sharedInstance().setActive(
                active,
                options: active ? [] : [.notifyOthersOnDeactivation]
            )
        } catch {
            NSLog("[MediaPlugin] failed to set audio session active=\(active): \(error.localizedDescription)")
        }
    }

    // MARK: - Remote commands

    private func registerRemoteCommands() {
        if commandsRegistered { return }
        // Without this the command center is registered but never delivered to.
        UIApplication.shared.beginReceivingRemoteControlEvents()

        let center = MPRemoteCommandCenter.shared()
        _ = center.playCommand.addTarget { [weak self] _ in
            self?.run(script: Self.playScript) ?? .commandFailed
        }
        _ = center.pauseCommand.addTarget { [weak self] _ in
            self?.run(script: Self.pauseScript) ?? .commandFailed
        }
        _ = center.togglePlayPauseCommand.addTarget { [weak self] _ in
            self?.run(script: Self.toggleScript) ?? .commandFailed
        }
        center.skipBackwardCommand.preferredIntervals = [NSNumber(value: Self.skipInterval)]
        _ = center.skipBackwardCommand.addTarget { [weak self] _ in
            self?.run(script: Self.seekScript(by: -Self.skipInterval)) ?? .commandFailed
        }
        center.skipForwardCommand.preferredIntervals = [NSNumber(value: Self.skipInterval)]
        _ = center.skipForwardCommand.addTarget { [weak self] _ in
            self?.run(script: Self.seekScript(by: Self.skipInterval)) ?? .commandFailed
        }
        commandsRegistered = true
        NSLog("[MediaPlugin] remote commands registered")
    }

    private func run(script: String) -> MPRemoteCommandHandlerStatus {
        guard playbackActive, let webView = Self.findWebView() else {
            return .noSuchContent
        }
        webView.evaluateJavaScript(script) { [weak self] _, _ in
            self?.updateNowPlaying()
        }
        return .success
    }

    // The `__g3PlaybackIntent` flag mirrors the Android plugin: it records
    // that the user, not the page, asked for this state change.
    private static let playScript = """
    (() => { const v = document.querySelector('\(videoSelector)'); if (!v) return 'missing';
    v.__g3PlaybackIntent = true; v.play().catch(() => {}); return 'playing'; })()
    """

    private static let pauseScript = """
    (() => { const v = document.querySelector('\(videoSelector)'); if (!v) return 'missing';
    v.__g3PlaybackIntent = false; v.pause(); return 'paused'; })()
    """

    private static let toggleScript = """
    (() => { const v = document.querySelector('\(videoSelector)'); if (!v) return 'missing';
    if (v.paused) { v.__g3PlaybackIntent = true; v.play().catch(() => {}); return 'playing'; }
    v.__g3PlaybackIntent = false; v.pause(); return 'paused'; })()
    """

    private static func seekScript(by seconds: TimeInterval) -> String {
        // A live or still-loading stream reports a non-finite duration, so
        // clamp against it only once there is one to clamp against.
        let outcome = seconds < 0 ? "rewound" : "forwarded"
        return """
        (() => { const v = document.querySelector('\(videoSelector)'); if (!v) return 'missing';
        const target = Math.max(0, v.currentTime + \(seconds));
        v.currentTime = Number.isFinite(v.duration) ? Math.min(v.duration, target) : target;
        return '\(outcome)'; })()
        """
    }

    // MARK: - Media Session

    /// Give WebKit the lock screen's text, picture and controls.
    ///
    /// A `<video>` in a `WKWebView` gets a Now Playing entry of WebKit's own,
    /// published from the WebView's media process. It wins over the app's
    /// `MPNowPlayingInfoCenter` entry, and without Media Session metadata it
    /// shows the page's `<title>` with no artwork. So the page's Media Session
    /// is filled from the same data attributes Android reads (`data-title`,
    /// `data-artist`, `data-artwork`, and the older `data-channel` and
    /// `data-thumbnail`), falling back to the title Rust passed. Its handlers
    /// set `__g3PlaybackIntent` as the remote commands below do, and step ten
    /// seconds, matching Android.
    private func publishMediaSession(title: String) {
        guard let webView = Self.findWebView() else { return }
        webView.evaluateJavaScript(Self.mediaSessionScript(title: title)) { result, _ in
            NSLog("[MediaPlugin] media session: \(result ?? "no result")")
        }
    }

    static func mediaSessionScript(title: String) -> String {
        let fallback = (try? JSONSerialization.data(withJSONObject: [title]))
            .flatMap { String(data: $0, encoding: .utf8) } ?? "[\"\"]"
        return """
        (() => { if (!('mediaSession' in navigator) || typeof MediaMetadata !== 'function') return 'unsupported';
        const v = document.querySelector('\(videoSelector)');
        const s = document.querySelector('[data-g3-media]'); const d = (s && s.dataset) || {};
        let art = []; const a = d.artwork || d.thumbnail;
        try { if (a) art = [{ src: new URL(a, location.href).href }]; } catch (e) {}
        navigator.mediaSession.metadata = new MediaMetadata({ title: d.title || \(fallback)[0],
          artist: d.artist || d.channel || '', artwork: art });
        if (!window.__g3MediaSessionHandlers) {
          window.__g3MediaSessionHandlers = true;
          const player = () => document.querySelector('\(videoSelector)');
          const step = (by) => { const p = player(); if (!p) return;
            const target = Math.max(0, p.currentTime + by);
            p.currentTime = Number.isFinite(p.duration) ? Math.min(p.duration, target) : target; };
          const on = (action, handler) => { try { navigator.mediaSession.setActionHandler(action, handler); } catch (e) {} };
          on('play', () => { const p = player(); if (p) { p.__g3PlaybackIntent = true; p.play().catch(() => {}); } });
          on('pause', () => { const p = player(); if (p) { p.__g3PlaybackIntent = false; p.pause(); } });
          on('seekbackward', (e) => step(-((e && e.seekOffset) || \(Int(skipInterval)))));
          on('seekforward', (e) => step((e && e.seekOffset) || \(Int(skipInterval))));
        }
        return v ? 'set' : 'set, no player yet'; })()
        """
    }

    // MARK: - Now Playing

    private static let progressScript = """
    (() => { const v = document.querySelector('\(videoSelector)'); if (!v) return '';
    return JSON.stringify({ position: v.currentTime,
    duration: Number.isFinite(v.duration) ? v.duration : 0, paused: v.paused }); })()
    """

    /// Publish the lock-screen entry, reading position from the page.
    ///
    /// The times come from the video element rather than being tracked here:
    /// the page owns playback, and a scrubber fed by a guess drifts out of
    /// step with what the user hears.
    private func updateNowPlaying() {
        guard playbackActive else { return }
        let title = playbackTitle
        guard let webView = Self.findWebView() else {
            MPNowPlayingInfoCenter.default().nowPlayingInfo = [MPMediaItemPropertyTitle: title]
            return
        }
        webView.evaluateJavaScript(Self.progressScript) { result, _ in
            var info: [String: Any] = [MPMediaItemPropertyTitle: title]
            if let json = result as? String,
               let data = json.data(using: .utf8),
               let parsed = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] {
                let paused = parsed["paused"] as? Bool ?? false
                info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = parsed["position"] as? Double ?? 0
                info[MPMediaItemPropertyPlaybackDuration] = parsed["duration"] as? Double ?? 0
                info[MPNowPlayingInfoPropertyPlaybackRate] = paused ? 0.0 : 1.0
            }
            MPNowPlayingInfoCenter.default().nowPlayingInfo = info
        }
    }

    // MARK: - View lookup

    private static func activeScene() -> UIWindowScene? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        return scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
    }

    private static func keyWindow() -> UIWindow? {
        let scene = activeScene()
        return scene?.windows.first(where: { $0.isKeyWindow }) ?? scene?.windows.first
    }

    private static func topViewController() -> UIViewController? {
        var current = keyWindow()?.rootViewController
        while let presented = current?.presentedViewController {
            current = presented
        }
        return current
    }

    /// The page's WebView, which WebKit moves to a window of its own while an
    /// element is full screen.
    private static func findWebView() -> WKWebView? {
        let windows = [keyWindow()].compactMap { $0 } + (activeScene()?.windows ?? [])
        return windows.lazy.compactMap { findWebView(in: $0) }.first
    }

    private static func findWebView(in view: UIView) -> WKWebView? {
        if let webView = view as? WKWebView {
            return webView
        }
        for subview in view.subviews {
            if let found = findWebView(in: subview) {
                return found
            }
        }
        return nil
    }
}

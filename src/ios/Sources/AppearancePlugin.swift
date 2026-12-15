import Foundation
import UIKit

/// The system's light or dark setting, for `SystemAppearance::dark` and
/// `dark_changed`. A WKWebView already tells the page through
/// `prefers-color-scheme`; this answers Rust the same thing, so an app asks one
/// way on every platform.
@objc(AppearancePlugin)
public class AppearancePlugin: NSObject {
    private var watcher: TraitWatcher?

    public override init() {
        super.init()
        DispatchQueue.main.async { [weak self] in self?.attach() }
    }

    /// `"true"` in dark mode, `"false"` in light, nil before there is a scene
    /// to ask.
    @objc
    public func isDarkFromRust() -> String? {
        let style = Thread.isMainThread ? Self.style() : DispatchQueue.main.sync { Self.style() }
        switch style {
        case .dark: return "true"
        case .light: return "false"
        default: return nil
        }
    }

    /// Hands Swift the function `RustNotify` calls when the setting flips.
    @objc
    public func setNotifyFromRust(_ address: UInt64) {
        RustNotify.set(address)
    }

    /// The foreground scene's style, which is what its windows (and the web
    /// view in them) inherit unless the app overrides it.
    private static func style() -> UIUserInterfaceStyle {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        return scene?.traitCollection.userInterfaceStyle ?? UITraitCollection.current.userInterfaceStyle
    }

    /// Puts an invisible view in the key window, whose trait changes say when
    /// the setting flips. Waits for a window if there is none yet.
    private func attach() {
        guard watcher == nil else { return }
        let window = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .flatMap(\.windows)
            .first { $0.isKeyWindow }
        guard let window else {
            var token: NSObjectProtocol?
            token = NotificationCenter.default.addObserver(
                forName: UIWindow.didBecomeKeyNotification, object: nil, queue: .main
            ) { [weak self] _ in
                if let token { NotificationCenter.default.removeObserver(token) }
                self?.attach()
            }
            return
        }
        let view = TraitWatcher(frame: .zero)
        view.isUserInteractionEnabled = false
        view.alpha = 0
        window.addSubview(view)
        watcher = view
    }
}

/// A zero-size view that wakes Rust when the interface style changes.
private final class TraitWatcher: UIView {
    override func traitCollectionDidChange(_ previous: UITraitCollection?) {
        super.traitCollectionDidChange(previous)
        // Joining the window moves it from nil or `.unspecified`, which is not
        // a change of setting.
        guard let previous, previous.userInterfaceStyle != .unspecified else { return }
        if previous.userInterfaceStyle != traitCollection.userInterfaceStyle {
            RustNotify.send("appearance", "dark")
        }
    }
}

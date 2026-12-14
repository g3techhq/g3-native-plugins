import Foundation
import ObjectiveC
import UIKit
import UserNotifications

/**
 * Remote push from APNs.
 *
 * APNs answers a registration by calling the app delegate —
 * `application(_:didRegisterForRemoteNotificationsWithDeviceToken:)` or its
 * failure twin — and delivers data-only pushes to
 * `application(_:didReceiveRemoteNotification:fetchCompletionHandler:)`. The
 * delegate belongs to the windowing layer Dioxus runs on and implements none
 * of them, so, like the deep-links plugin, this adds them to the live
 * delegate's class at runtime. It only ever adds: a delegate that already
 * implements one keeps it, and the plugin logs instead.
 *
 * Taps and foreground deliveries come through the notification center
 * delegate shared with the local plugin, which sorts pushes into this
 * plugin's queue. Every event queued, and the answer to a registration, is
 * followed by `RustNotify` (see the crate's `docs/callbacks.md`).
 *
 * Registration needs the Push Notifications capability — an `aps-environment`
 * entitlement from the provisioning profile. Without it APNs refuses, and the
 * refusal is the registration's answer (and a `registrationFailed` event)
 * rather than silence.
 */
@objc(PushNotificationsPlugin)
public class PushNotificationsPlugin: NSObject {
    private static let lock = NSLock()
    private static var token: String?
    private static var hooksInstalled = false
    /// Whether the registration callbacks are this plugin's. When the app
    /// delegate already had its own, APNs answers that one and never this
    /// plugin, so a registration is refused at once rather than left waiting.
    private static var registrationHooked = false
    /// The answer to the registration in flight, `{"token": …}` or
    /// `{"error": …}`, until Rust takes it.
    private static var registration: String?
    private static var launchObserver: NSObjectProtocol?
    private static var keptDelegate: UIApplicationDelegate?

    /// Rust hands over the function `RustNotify` calls when a result is stored.
    @objc
    public func setNotifyFromRust(_ address: UInt64) {
        RustNotify.set(address)
    }

    @objc
    public func prepareFromRust() {
        // The notification center delegate has to be in place before
        // launching finishes to hear about a tap that launched the app.
        NotificationCenterRelay.install()
        // Always deferred, even from the main thread: `prepare` is meant to be
        // called from `main`, before UIApplicationMain has created the
        // application, and touching `UIApplication.shared` then would crash.
        // A main-queue block first runs once the run loop does, by which
        // point the application exists.
        DispatchQueue.main.async { Self.prepareOnMain() }
    }

    private static func prepareOnMain() {
        installDelegateHooks()
        if hooksInstalled || launchObserver != nil { return }
        // Before launch there is no delegate to add the hooks to yet.
        launchObserver = NotificationCenter.default.addObserver(
            forName: UIApplication.didFinishLaunchingNotification,
            object: nil,
            queue: .main
        ) { _ in installDelegateHooks() }
    }

    /// Ask APNs for the token. The answer arrives on the app delegate, and is
    /// stored for `takeRegistrationFromRust`.
    @objc
    public func registerFromRust(_ configJson: String) -> String? {
        // Cleared now, not on the main queue, so Rust cannot take an earlier
        // registration's answer for this one.
        Self.lock.lock()
        Self.registration = nil
        Self.lock.unlock()
        DispatchQueue.main.async {
            Self.installDelegateHooks()
            guard Self.registrationHooked else {
                Self.finishRegistration([
                    "error": "The app delegate handles the APNs registration callbacks itself, so the token cannot reach this plugin.",
                ])
                return
            }
            UIApplication.shared.registerForRemoteNotifications()
        }
        return nil
    }

    @objc
    public func takeRegistrationFromRust() -> String? {
        Self.lock.lock()
        defer { Self.lock.unlock() }
        let taken = Self.registration
        Self.registration = nil
        return taken
    }

    /// Store a registration's answer, success or failure, and tell Rust.
    fileprivate static func finishRegistration(_ answer: [String: String]) {
        guard let data = try? JSONSerialization.data(withJSONObject: answer),
              let text = String(data: data, encoding: .utf8) else { return }
        lock.lock()
        registration = text
        lock.unlock()
        RustNotify.send("push_notifications", "token")
    }

    @objc
    public func unregisterFromRust() -> String? {
        DispatchQueue.main.async {
            UIApplication.shared.unregisterForRemoteNotifications()
        }
        Self.lock.lock()
        Self.token = nil
        Self.lock.unlock()
        return nil
    }

    @objc
    public func tokenFromRust() -> String? {
        Self.lock.lock()
        defer { Self.lock.unlock() }
        return Self.token
    }

    @objc
    public func takeEventFromRust() -> String? {
        NotificationCenterRelay.takePush()
    }

    fileprivate static func received(token data: Data) {
        let hex = data.map { String(format: "%02x", $0) }.joined()
        lock.lock()
        let changed = token != hex
        token = hex
        lock.unlock()
        // iOS answers every registration, usually with the same token. Only a
        // change is news for the server.
        if changed {
            NotificationCenterRelay.enqueuePush(["type": "token", "token": hex])
        }
        finishRegistration(["token": hex])
    }

    private static func installDelegateHooks() {
        if hooksInstalled { return }
        guard let delegate = UIApplication.shared.delegate else { return }
        let cls: AnyClass = type(of: delegate)

        // Blocks used as an IMP take the receiver as their first argument and,
        // unlike a C function IMP, no selector argument.
        let registered: @convention(block) (AnyObject, UIApplication, Data) -> Void = { _, _, token in
            received(token: token)
        }
        let failed: @convention(block) (AnyObject, UIApplication, NSError) -> Void = { _, _, error in
            NotificationCenterRelay.enqueuePush([
                "type": "registrationFailed",
                "error": error.localizedDescription,
            ])
            finishRegistration(["error": error.localizedDescription])
        }
        // A push with an alert is reported by the notification center delegate
        // when it arrives in the foreground, and iOS may call this one for it
        // as well. Only a push with nothing to display is reported from here,
        // so no push is reported twice.
        let data: @convention(block) (
            AnyObject, UIApplication, [AnyHashable: Any], (UIBackgroundFetchResult) -> Void
        ) -> Void = { _, _, payload, completion in
            let aps = payload["aps"] as? [AnyHashable: Any]
            if aps?["alert"] == nil {
                NotificationCenterRelay.enqueuePush([
                    "type": "message",
                    "title": NSNull(),
                    "body": NSNull(),
                    "data": NotificationCenterRelay.jsonSafe(payload),
                ])
            }
            completion(.newData)
        }

        // Added one at a time with the block's own type: a block passed on as
        // `Any` is not guaranteed to reach the runtime as a block.
        let tokenAdded = add(
            cls,
            #selector(UIApplicationDelegate.application(_:didRegisterForRemoteNotificationsWithDeviceToken:)),
            imp_implementationWithBlock(registered),
            "v@:@@"
        )
        let failureAdded = add(
            cls,
            #selector(UIApplicationDelegate.application(_:didFailToRegisterForRemoteNotificationsWithError:)),
            imp_implementationWithBlock(failed),
            "v@:@@"
        )
        let dataAdded = add(
            cls,
            #selector(UIApplicationDelegate.application(_:didReceiveRemoteNotification:fetchCompletionHandler:)),
            imp_implementationWithBlock(data),
            "v@:@@@?"
        )
        // Both, or a registration could end on a callback nobody hears.
        registrationHooked = tokenAdded && failureAdded
        let added = tokenAdded || failureAdded || dataAdded
        if added {
            refreshDelegate()
        }
        hooksInstalled = true
        NSLog("[PushNotificationsPlugin] delegate hooks installed on \(cls)")
    }

    private static func add(_ cls: AnyClass, _ selector: Selector, _ imp: IMP, _ types: String) -> Bool {
        if !class_addMethod(cls, selector, imp, types) {
            NSLog("[PushNotificationsPlugin] \(cls) already implements \(selector); leaving it alone")
            return false
        }
        return true
    }

    /// UIKit reads which optional methods the app delegate implements when the
    /// delegate is assigned and caches the answers, so a method added since is
    /// never called: the token would never arrive. Assigning the same delegate
    /// again makes it ask again. Only reached from the main queue or the launch
    /// notification, both after UIApplicationMain has created the application.
    private static func refreshDelegate() {
        let app = UIApplication.shared
        guard let delegate = app.delegate else { return }
        // UIKit owns the delegate UIApplicationMain created and lets go of it
        // when the property is set; without this reference the delegate would
        // be freed once this function returns, leaving the app pointing at it.
        keptDelegate = delegate
        app.delegate = nil
        app.delegate = delegate
    }
}

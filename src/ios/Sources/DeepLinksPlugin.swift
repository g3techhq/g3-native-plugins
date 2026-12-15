import Foundation
import ObjectiveC
import UIKit

/**
 * Collects the URLs a universal link or custom scheme launches the app with.
 *
 * Where iOS delivers a link depends on the app's life cycle. Without a
 * `UIApplicationSceneManifest` it goes to the app delegate: a universal link
 * as an `NSUserActivity` to `application(_:continue:restorationHandler:)`, a
 * custom scheme to `application(_:open:options:)`, and a cold-start link in
 * the launch options. With one (the Dioxus fork's `dx` writes it into every
 * app's Info.plist) the app delegate hears none of that: a running app's links
 * go to the scene delegate's `scene(_:openURLContexts:)` and
 * `scene(_:continue:)`, and a cold-start link only to
 * `scene(_:willConnectTo:options:)`, in its connection options.
 *
 * Both delegates belong to tao, the windowing layer Dioxus runs on. tao
 * implements every one of those methods, but only to raise an `Opened` event
 * that Dioxus ignores, so the link is dropped on the floor. Rather than require
 * the host to own the delegates, this plugin hooks their classes at runtime.
 * A method the class already implements is wrapped, not replaced: the link is
 * queued and the original implementation still runs, so the windowing layer
 * keeps whatever it does with the scene. A method it lacks is added.
 *
 * The cold-start link is the timing-sensitive one. Under scenes it exists only
 * as an argument to `scene(_:willConnectTo:options:)`: `UIScene`'s
 * `willConnectNotification` carries the scene but not its connection options,
 * and no API reads them afterwards. So that method has to be hooked before the
 * first scene connects, and the plugin does it from
 * `UIApplication.didFinishLaunchingNotification`, which UIKit posts after the
 * app delegate's launch and before it asks for the first scene. tao registers
 * its scene delegate class before the app launches, so the class can be found
 * by name then, with no scene to read it from. Catching that notification
 * depends on observing it before it is posted, which is why the observers are
 * added as soon as `prepare()` is called, on the caller's thread, and why the
 * Rust side documents calling it as early as it can — ideally before the app
 * launches rather than from a component effect. Without scenes the same
 * notification carries the launch options.
 *
 * Links are queued rather than pushed. A link can arrive before the app has
 * rendered anything that could receive it, and unlike a back gesture it is a
 * value that must not be dropped, so the link waits here and Rust is told it
 * is queued (`RustNotify`, see the crate's `docs/callbacks.md`); Rust takes it
 * when it is ready.
 *
 * The queue is static: a link belongs to the app, not to whichever instance of
 * this plugin happened to exist when it arrived.
 */
@objc(DeepLinksPlugin)
public class DeepLinksPlugin: NSObject {

    private static let lock = NSLock()
    private static var pending: [String] = []
    private static var lastEnqueued: (url: String, at: Date)?
    private static var observers: [NSObjectProtocol] = []

    // Only touched on the main thread, where every hook is installed.
    private static var appDelegateHooked = false
    private static var hookedSceneClasses = Set<ObjectIdentifier>()
    private static var keptDelegate: UIApplicationDelegate?

    /// A cold-start link can be reported twice — in the launch options and
    /// again through the delegate callback that follows. They are the same
    /// arrival, so the second one is dropped. Two genuine opens of one URL
    /// within a second is not something a person can do.
    private static let duplicateWindow: TimeInterval = 1

    @objc
    public func prepareFromRust() {
        // Observed here rather than on the main queue: a main-queue block may
        // first run after launching has finished and the first scene has
        // connected, which is too late for a cold-start link. Adding an
        // observer touches no UIKit state, so any thread will do.
        Self.observeLaunch()
        // The delegates and the scenes are UIKit state; Rust effects run on a
        // native worker thread. Always deferred, even from the main thread:
        // before UIApplicationMain has created the application, touching
        // `UIApplication.shared` would crash, and a main-queue block first
        // runs once the run loop does, by which point the application exists.
        DispatchQueue.main.async {
            Self.installAppDelegateHooks()
            Self.installSceneHooks(on: Self.knownSceneDelegateClasses())
        }
    }

    /// Rust hands over the function `RustNotify` calls when a link is queued.
    @objc
    public func setNotifyFromRust(_ address: UInt64) {
        RustNotify.set(address)
    }

    /// The oldest link not yet handed to Rust, or nil when the queue is empty.
    @objc
    public func takeLinkFromRust() -> String? {
        Self.lock.lock()
        defer { Self.lock.unlock() }
        return Self.pending.isEmpty ? nil : Self.pending.removeFirst()
    }

    fileprivate static func enqueue(_ url: String) {
        lock.lock()
        if let last = lastEnqueued, last.url == url,
           Date().timeIntervalSince(last.at) < duplicateWindow {
            lock.unlock()
            NSLog("[DeepLinksPlugin] dropping duplicate arrival of the same link")
            return
        }
        lastEnqueued = (url, Date())
        pending.append(url)
        let waiting = pending.count
        lock.unlock()
        NSLog("[DeepLinksPlugin] queued a link, \(waiting) waiting")
        // After the unlock: Rust may take the link straight away.
        RustNotify.send("deep_links", "link")
    }

    /// Queues a universal link. Other activity types (Handoff, Spotlight) are
    /// not links and are left to whoever else handles them.
    @discardableResult
    private static func enqueue(activity: NSUserActivity) -> Bool {
        guard activity.activityType == NSUserActivityTypeBrowsingWeb,
              let url = activity.webpageURL else { return false }
        enqueue(url.absoluteString)
        return true
    }

    private static func enqueue(urlContexts: AnyObject?) {
        guard let contexts = urlContexts as? NSSet else { return }
        for case let context as UIOpenURLContext in contexts {
            enqueue(context.url.absoluteString)
        }
    }

    // MARK: - Launch

    private static func observeLaunch() {
        lock.lock()
        defer { lock.unlock() }
        if !observers.isEmpty { return }
        // Both are posted on the main thread, and a nil queue runs the block
        // there before the post returns: queued for later, the hook could land
        // after the scene it was meant for had connected.
        observers.append(NotificationCenter.default.addObserver(
            forName: UIApplication.didFinishLaunchingNotification,
            object: nil,
            queue: nil
        ) { note in
            readLaunchOptions(note.userInfo)
            // The delegates exist by now even if they did not when the host
            // first asked, and no scene has connected yet.
            installAppDelegateHooks()
            installSceneHooks(on: knownSceneDelegateClasses())
        })
        // A backstop for a scene delegate class not known by name. It may be
        // too late for that scene's own cold-start link, but catches the links
        // that follow.
        observers.append(NotificationCenter.default.addObserver(
            forName: UIScene.willConnectNotification,
            object: nil,
            queue: nil
        ) { note in
            guard let delegate = (note.object as? UIScene)?.delegate else { return }
            installSceneHooks(on: [type(of: delegate)])
        })
    }

    private static func readLaunchOptions(_ userInfo: [AnyHashable: Any]?) {
        guard let userInfo = userInfo else { return }
        if let url = userInfo[UIApplication.LaunchOptionsKey.url] as? URL {
            enqueue(url.absoluteString)
        }
        guard let activities = userInfo[UIApplication.LaunchOptionsKey.userActivityDictionary]
            as? [AnyHashable: Any] else { return }
        for value in activities.values {
            if let activity = value as? NSUserActivity {
                enqueue(activity: activity)
            }
        }
    }

    // MARK: - Hooking

    /// Runs the IMP `make` builds in place of `selector` on `cls`, handing
    /// `make` the implementation it displaces (the class's own or an
    /// inherited one), or nil when the class had none. Returns true when the
    /// class did not respond to `selector` before.
    @discardableResult
    private static func hook(
        _ cls: AnyClass, _ selector: Selector, _ types: String, _ make: (IMP?) -> IMP
    ) -> Bool {
        let existing = class_getInstanceMethod(cls, selector)
        let imp = make(existing.map(method_getImplementation))
        // Adds the method when only a superclass has it, so the original is
        // still reached through the IMP captured above; replaces it when the
        // class has its own, keeping that method's type encoding.
        class_replaceMethod(cls, selector, imp, types)
        return existing == nil
    }

    // MARK: - App delegate

    private static func installAppDelegateHooks() {
        if appDelegateHooked { return }
        guard let delegate = UIApplication.shared.delegate else { return }
        let cls: AnyClass = type(of: delegate)
        appDelegateHooked = true

        // Blocks used as an IMP take the receiver as their first argument and,
        // unlike a C function IMP, no selector argument. Arguments are taken
        // as plain objects so they reach the original exactly as UIKit sent
        // them, the restoration handler block included.
        typealias Continue = @convention(c) (AnyObject, Selector, AnyObject, AnyObject, AnyObject?) -> Bool
        let continueSelector = NSSelectorFromString("application:continueUserActivity:restorationHandler:")
        let continueAdded = hook(cls, continueSelector, "B@:@@@?") { original in
            let originalFn = original.map { unsafeBitCast($0, to: Continue.self) }
            let block: @convention(block) (AnyObject, AnyObject, AnyObject, AnyObject?) -> Bool = {
                receiver, app, activity, handler in
                let queued = (activity as? NSUserActivity).map { enqueue(activity: $0) } ?? false
                let handled = originalFn?(receiver, continueSelector, app, activity, handler) ?? false
                return queued || handled
            }
            return imp_implementationWithBlock(block)
        }

        typealias Open = @convention(c) (AnyObject, Selector, AnyObject, AnyObject, AnyObject?) -> Bool
        let openSelector = NSSelectorFromString("application:openURL:options:")
        let openAdded = hook(cls, openSelector, "B@:@@@") { original in
            let originalFn = original.map { unsafeBitCast($0, to: Open.self) }
            let block: @convention(block) (AnyObject, AnyObject, AnyObject, AnyObject?) -> Bool = {
                receiver, app, url, options in
                var queued = false
                if let url = url as? URL {
                    enqueue(url.absoluteString)
                    queued = true
                }
                let handled = originalFn?(receiver, openSelector, app, url, options) ?? false
                return queued || handled
            }
            return imp_implementationWithBlock(block)
        }

        if continueAdded || openAdded {
            refreshDelegate()
        }
        NSLog("[DeepLinksPlugin] app delegate hooks installed on \(cls)")
    }

    /// UIKit reads which optional methods the app delegate implements when the
    /// delegate is assigned and caches the answers, so a method added since is
    /// never called. Assigning the same delegate again makes it ask again.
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

    // MARK: - Scene delegate

    /// Scene delegate classes that can be found before any scene exists, and
    /// those of the scenes already connected.
    private static func knownSceneDelegateClasses() -> [AnyClass] {
        var classes: [AnyClass] = []
        // tao assigns its delegate class in code, not in the Info.plist.
        if let tao = NSClassFromString("TaoSceneDelegate") {
            classes.append(tao)
        }
        let manifest = Bundle.main.object(forInfoDictionaryKey: "UIApplicationSceneManifest") as? [String: Any]
        let configurations = manifest?["UISceneConfigurations"] as? [String: Any] ?? [:]
        for case let roles as [[String: Any]] in configurations.values {
            for role in roles {
                if let name = role["UISceneDelegateClassName"] as? String,
                   let cls = NSClassFromString(name) {
                    classes.append(cls)
                }
            }
        }
        for scene in UIApplication.shared.connectedScenes {
            if let delegate = scene.delegate {
                classes.append(type(of: delegate))
            }
        }
        return classes
    }

    private static func installSceneHooks(on classes: [AnyClass]) {
        for cls in classes where !hookedSceneClasses.contains(ObjectIdentifier(cls)) {
            hookedSceneClasses.insert(ObjectIdentifier(cls))
            hookScene(cls)
        }
    }

    private static func hookScene(_ cls: AnyClass) {
        // Only a running app's links: a cold start's arrive in the connection
        // options instead.
        typealias OpenContexts = @convention(c) (AnyObject, Selector, AnyObject, AnyObject) -> Void
        let openSelector = NSSelectorFromString("scene:openURLContexts:")
        hook(cls, openSelector, "v@:@@") { original in
            let originalFn = original.map { unsafeBitCast($0, to: OpenContexts.self) }
            let block: @convention(block) (AnyObject, AnyObject, AnyObject) -> Void = {
                receiver, scene, contexts in
                enqueue(urlContexts: contexts)
                originalFn?(receiver, openSelector, scene, contexts)
            }
            return imp_implementationWithBlock(block)
        }

        typealias Continue = @convention(c) (AnyObject, Selector, AnyObject, AnyObject) -> Void
        let continueSelector = NSSelectorFromString("scene:continueUserActivity:")
        hook(cls, continueSelector, "v@:@@") { original in
            let originalFn = original.map { unsafeBitCast($0, to: Continue.self) }
            let block: @convention(block) (AnyObject, AnyObject, AnyObject) -> Void = {
                receiver, scene, activity in
                if let activity = activity as? NSUserActivity {
                    enqueue(activity: activity)
                }
                originalFn?(receiver, continueSelector, scene, activity)
            }
            return imp_implementationWithBlock(block)
        }

        typealias Connect = @convention(c) (AnyObject, Selector, AnyObject?, AnyObject?, AnyObject?) -> Void
        let connectSelector = NSSelectorFromString("scene:willConnectToSession:options:")
        hook(cls, connectSelector, "v@:@@@") { original in
            let originalFn = original.map { unsafeBitCast($0, to: Connect.self) }
            let block: @convention(block) (AnyObject, AnyObject?, AnyObject?, AnyObject?) -> Void = {
                receiver, scene, session, options in
                // Read through KVC: UIKit can hand over options whose sets
                // are nil though Swift imports them as non-optional, and
                // reading `userActivities` directly then traps at launch.
                if let options = options as? UIScene.ConnectionOptions {
                    if let contexts = options.value(forKey: "URLContexts") as? NSSet {
                        enqueue(urlContexts: contexts)
                    }
                    if let activities = options.value(forKey: "userActivities") as? Set<NSUserActivity> {
                        for activity in activities {
                            enqueue(activity: activity)
                        }
                    }
                }
                // The windowing layer attaches its window to the scene here;
                // the app has nothing on screen without it.
                originalFn?(receiver, connectSelector, scene, session, options)
            }
            return imp_implementationWithBlock(block)
        }

        // UIKit asks the scene delegate what it implements as each scene
        // connects, so unlike the app delegate's, these need no refresh for
        // scenes that connect later. A scene already connected keeps the
        // answers it had; tao implements all three, so for it nothing changes.
        NSLog("[DeepLinksPlugin] scene delegate hooks installed on \(cls)")
    }
}

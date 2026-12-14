import Foundation
import UIKit
import UserNotifications

/**
 * Local notifications through `UNUserNotificationCenter`: shown now or on a
 * trigger, with buttons and text replies.
 *
 * Several of the center's queries only answer through a completion handler:
 * the settings, adding a request, and the pending and delivered lists. Rust
 * starts those with an id and awaits them; the completion stores its answer
 * under that id and tells Rust (`RustNotify`, see the crate's
 * `docs/callbacks.md`), which takes it with `takeAnswerFromRust`. Nothing here
 * waits on the calling thread. Commands answer nil, or a JSON object carrying
 * `error`.
 */
@objc(NotificationsPlugin)
public class NotificationsPlugin: NSObject {
    /// Where a notification's `extra` rides in its `userInfo`.
    static let extraKey = "g3.extra"
    /// Where its schedule rides, so `pending()` can report it back as given.
    static let scheduleKey = "g3.schedule"

    private var center: UNUserNotificationCenter { UNUserNotificationCenter.current() }

    private let lock = NSLock()
    /// Answers to started queries, by the id Rust gave them, until taken.
    private var answers: [String: String] = [:]

    private static func json(_ object: Any) -> String {
        guard JSONSerialization.isValidJSONObject(object),
              let data = try? JSONSerialization.data(withJSONObject: object),
              let text = String(data: data, encoding: .utf8) else {
            return errorJson("The notification answer could not be encoded.")
        }
        return text
    }

    private static func errorJson(_ message: String) -> String {
        guard let data = try? JSONSerialization.data(withJSONObject: ["error": message]),
              let text = String(data: data, encoding: .utf8) else {
            return "{\"error\":\"The notification request failed.\"}"
        }
        return text
    }

    private static func decode(_ text: String) -> Any? {
        guard let data = text.data(using: .utf8) else { return nil }
        return try? JSONSerialization.jsonObject(with: data)
    }

    /// Store the answer to query `id`, then tell Rust. From any thread.
    private func answer(_ id: String, _ text: String) {
        lock.lock()
        answers[id] = text
        lock.unlock()
        RustNotify.send("notifications", "answer")
    }

    /// Rust hands over the function `RustNotify` calls when a result is stored.
    @objc
    public func setNotifyFromRust(_ address: UInt64) {
        RustNotify.set(address)
    }

    @objc
    public func takeAnswerFromRust(_ id: String) -> String? {
        lock.lock()
        defer { lock.unlock() }
        return answers.removeValue(forKey: id)
    }

    @objc
    public func prepareFromRust() {
        NotificationCenterRelay.install()
    }

    @objc
    public func takeEventFromRust() -> String? {
        NotificationCenterRelay.takeLocal()
    }

    /// Answers the bare state name: `prompt`, `denied` or `granted`.
    @objc
    public func startCheckPermissionsFromRust(_ id: String) {
        center.getNotificationSettings { settings in
            let state: String
            switch settings.authorizationStatus {
            case .notDetermined:
                state = "prompt"
            case .denied:
                state = "denied"
            default:
                // Authorized, provisional, and ephemeral all let the app post.
                state = "granted"
            }
            self.answer(id, state)
        }
    }

    /// iOS prompts once per install; after that the completion runs at once
    /// with no dialog. Either way it is the answer Rust waits for, failures
    /// included.
    @objc
    public func requestPermissionsFromRust() {
        center.requestAuthorization(options: [.alert, .sound, .badge]) { _, error in
            if let error = error {
                NSLog("[NotificationsPlugin] permission request failed: \(error)")
            }
            RustNotify.send("notifications", "permissions")
        }
    }

    @objc
    public func openSettingsFromRust() {
        DispatchQueue.main.async {
            let target: String
            if #available(iOS 16.0, *) {
                target = UIApplication.openNotificationSettingsURLString
            } else {
                target = UIApplication.openSettingsURLString
            }
            guard let url = URL(string: target) else { return }
            UIApplication.shared.open(url)
        }
    }

    private static func seconds(_ interval: String) -> TimeInterval {
        switch interval {
        case "minute": return 60
        case "hour": return 3_600
        case "day": return 86_400
        default: return 604_800
        }
    }

    /// Nil for "now"; a trigger otherwise. Throws for a schedule iOS refuses.
    private static func trigger(_ schedule: [String: Any]?) throws -> UNNotificationTrigger? {
        guard let schedule = schedule else { return nil }
        if schedule["kind"] as? String == "every" {
            let count = max(1, schedule["count"] as? Int ?? 1)
            let every = seconds(schedule["interval"] as? String ?? "day") * Double(count)
            guard every >= 60 else {
                throw PluginError("iOS will not repeat a notification more often than once a minute.")
            }
            return UNTimeIntervalNotificationTrigger(timeInterval: every, repeats: true)
        }
        let at = (schedule["atMs"] as? Double ?? 0) / 1000
        let delay = at - Date().timeIntervalSince1970
        // A moment already past fires now. Zero is not a valid interval.
        guard delay >= 1 else { return nil }
        return UNTimeIntervalNotificationTrigger(timeInterval: delay, repeats: false)
    }

    /// `requestJson` is `{"id": …, "notification": {…}}`. Answers `{}`, or
    /// an object carrying `error`.
    @objc
    public func startShowFromRust(_ requestJson: String) {
        guard let request = Self.decode(requestJson) as? [String: Any],
              let id = request["id"] as? String else {
            NSLog("[NotificationsPlugin] show request without an id: \(requestJson)")
            return
        }
        guard let notification = request["notification"] as? [String: Any],
              let number = notification["id"] as? Int else {
            answer(id, Self.errorJson("Could not read the notification."))
            return
        }
        let content = UNMutableNotificationContent()
        content.title = notification["title"] as? String ?? ""
        if let body = notification["body"] as? String { content.body = body }
        if let group = notification["group"] as? String { content.threadIdentifier = group }
        if let type = notification["actionTypeId"] as? String { content.categoryIdentifier = type }
        if let badge = notification["badge"] as? Int { content.badge = NSNumber(value: badge) }
        if notification["silent"] as? Bool != true {
            if let sound = notification["sound"] as? String {
                content.sound = UNNotificationSound(named: UNNotificationSoundName(sound))
            } else {
                content.sound = .default
            }
        }
        var userInfo: [String: Any] = [Self.extraKey: notification["extra"] ?? [String: Any]()]
        let schedule = notification["schedule"] as? [String: Any]
        if let schedule = schedule { userInfo[Self.scheduleKey] = schedule }
        content.userInfo = userInfo

        let trigger: UNNotificationTrigger?
        do {
            trigger = try Self.trigger(schedule)
        } catch {
            answer(id, Self.errorJson("\(error)"))
            return
        }
        let added = UNNotificationRequest(
            identifier: String(number),
            content: content,
            trigger: trigger
        )
        center.add(added) { error in
            if let error = error {
                self.answer(id, Self.errorJson("Could not show the notification: \(error.localizedDescription)"))
            } else {
                self.answer(id, "{}")
            }
        }
    }

    @objc
    public func startPendingFromRust(_ id: String) {
        center.getPendingNotificationRequests { requests in
            let pending: [[String: Any]] = requests.compactMap { request -> [String: Any]? in
                guard let number = Int(request.identifier) else { return nil }
                return [
                    "id": number,
                    "title": request.content.title,
                    "body": NotificationCenterRelay.nullIfEmpty(request.content.body),
                    "schedule": request.content.userInfo[Self.scheduleKey] ?? NSNull(),
                ]
            }
            self.answer(id, Self.json(pending))
        }
    }

    private static func identifiers(_ idsJson: String) -> [String]? {
        (decode(idsJson) as? [Int])?.map(String.init)
    }

    @objc
    public func cancelFromRust(_ idsJson: String) -> String? {
        guard let ids = Self.identifiers(idsJson) else {
            return Self.errorJson("Could not read the notification ids.")
        }
        center.removePendingNotificationRequests(withIdentifiers: ids)
        return nil
    }

    @objc
    public func cancelAllFromRust() -> String? {
        center.removeAllPendingNotificationRequests()
        return nil
    }

    /// Only this plugin's: a push the system displayed has no numeric id.
    @objc
    public func startActiveFromRust(_ id: String) {
        center.getDeliveredNotifications { delivered in
            let active = delivered
                .filter { !NotificationCenterRelay.isRemote($0) && Int($0.request.identifier) != nil }
                .map { NotificationCenterRelay.jsonSafe(NotificationCenterRelay.summary($0.request)) }
            self.answer(id, Self.json(active))
        }
    }

    @objc
    public func removeActiveFromRust(_ idsJson: String) -> String? {
        guard let ids = Self.identifiers(idsJson) else {
            return Self.errorJson("Could not read the notification ids.")
        }
        center.removeDeliveredNotifications(withIdentifiers: ids)
        return nil
    }

    @objc
    public func removeAllActiveFromRust() -> String? {
        center.removeAllDeliveredNotifications()
        return nil
    }

    /// iOS has no channels: sound and interruption are per notification.
    @objc
    public func createChannelFromRust(_ channelJson: String) -> String? { nil }

    @objc
    public func deleteChannelFromRust(_ id: String) -> String? { nil }

    @objc
    public func channelsFromRust() -> String? { "[]" }

    @objc
    public func registerActionTypesFromRust(_ typesJson: String) -> String? {
        guard let types = Self.decode(typesJson) as? [[String: Any]] else {
            return Self.errorJson("Could not read the action types.")
        }
        var categories = Set<UNNotificationCategory>()
        for type in types {
            guard let id = type["id"] as? String else { continue }
            let specs = type["actions"] as? [[String: Any]] ?? []
            let actions: [UNNotificationAction] = specs.compactMap { action -> UNNotificationAction? in
                guard let actionId = action["id"] as? String,
                      let title = action["title"] as? String else { return nil }
                var options: UNNotificationActionOptions = []
                if action["foreground"] as? Bool == true { options.insert(.foreground) }
                if action["destructive"] as? Bool == true { options.insert(.destructive) }
                if action["requiresAuthentication"] as? Bool == true {
                    options.insert(.authenticationRequired)
                }
                if action["input"] as? Bool == true {
                    return UNTextInputNotificationAction(
                        identifier: actionId,
                        title: title,
                        options: options,
                        textInputButtonTitle: action["inputButtonTitle"] as? String ?? "Send",
                        textInputPlaceholder: action["inputPlaceholder"] as? String ?? ""
                    )
                }
                return UNNotificationAction(identifier: actionId, title: title, options: options)
            }
            categories.insert(UNNotificationCategory(
                identifier: id,
                actions: actions,
                intentIdentifiers: [],
                options: []
            ))
        }
        center.setNotificationCategories(categories)
        return nil
    }
}

private struct PluginError: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

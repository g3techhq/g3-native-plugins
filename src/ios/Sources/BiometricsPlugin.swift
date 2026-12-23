import Foundation
import LocalAuthentication

/// Face ID, Touch ID or the device's passcode.
///
/// Every answer is one of the words `src/biometrics/mod.rs` reads, and waits
/// under the request's id until Rust takes it.
@objc(BiometricsPlugin)
public class BiometricsPlugin: NSObject {
    private struct Request: Decodable {
        let id: String
        let reason: String
        let biometricsOnly: Bool
    }

    private let lock = NSLock()
    private var results: [String: String] = [:]

    /// Rust hands over the function `RustNotify` calls when a result is stored.
    @objc
    public func setNotifyFromRust(_ address: UInt64) {
        RustNotify.set(address)
    }

    /// `verified` when the prompt could be answered now, else why not.
    @objc
    public func availabilityFromRust(_ biometricsOnly: String) -> String? {
        var error: NSError?
        if LAContext().canEvaluatePolicy(Self.policy(biometricsOnly == "true"), error: &error) {
            return "verified"
        }
        return Self.describe(error)
    }

    @objc
    public func authenticateFromRust(_ requestJson: String) {
        guard let request = try? JSONDecoder().decode(Request.self, from: Data(requestJson.utf8)) else {
            NSLog("[BiometricsPlugin] unreadable request")
            return
        }
        // A new context each time: one that has succeeded says yes again
        // without asking.
        let context = LAContext()
        if request.biometricsOnly {
            // Hides the "Enter Password" button, which would only answer
            // `userFallback` here.
            context.localizedFallbackTitle = ""
        }
        context.evaluatePolicy(Self.policy(request.biometricsOnly), localizedReason: request.reason) { verified, error in
            self.store(request.id, verified ? "verified" : Self.describe(error as NSError?))
        }
    }

    @objc
    public func takeResultFromRust(_ id: String) -> String? {
        lock.lock()
        defer { lock.unlock() }
        return results.removeValue(forKey: id)
    }

    private func store(_ id: String, _ result: String) {
        lock.lock()
        results[id] = result
        lock.unlock()
        RustNotify.send("biometrics", "result")
    }

    private static func policy(_ biometricsOnly: Bool) -> LAPolicy {
        biometricsOnly ? .deviceOwnerAuthenticationWithBiometrics : .deviceOwnerAuthentication
    }

    private static func describe(_ error: NSError?) -> String {
        guard let error, error.domain == LAErrorDomain, let code = LAError.Code(rawValue: error.code) else {
            return "error:\(error?.localizedDescription ?? "")"
        }
        switch code {
        case .userCancel, .systemCancel, .appCancel, .userFallback: return "cancelled"
        case .biometryLockout: return "locked_out"
        case .biometryNotEnrolled, .passcodeNotSet: return "not_enrolled"
        case .biometryNotAvailable: return "unavailable"
        default: return "error:\(error.localizedDescription)"
        }
    }
}

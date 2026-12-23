import CoreHaptics
import Foundation
import UIKit

/// UIKit's feedback generator for each kind Rust names.
@objc(HapticsPlugin)
public class HapticsPlugin: NSObject {
    @objc
    public func playHapticFromRust(_ kind: String) {
        DispatchQueue.main.async {
            switch kind {
            case "light": UIImpactFeedbackGenerator(style: .light).impactOccurred()
            case "medium", "long-press": UIImpactFeedbackGenerator(style: .medium).impactOccurred()
            case "heavy": UIImpactFeedbackGenerator(style: .heavy).impactOccurred()
            case "selection": UISelectionFeedbackGenerator().selectionChanged()
            case "success": UINotificationFeedbackGenerator().notificationOccurred(.success)
            case "warning": UINotificationFeedbackGenerator().notificationOccurred(.warning)
            case "error": UINotificationFeedbackGenerator().notificationOccurred(.error)
            default: NSLog("[HapticsPlugin] unknown haptic \(kind)")
            }
        }
    }

    /// "true" on an iPhone with a Taptic Engine; an iPad has none.
    @objc
    public func supportsHapticsFromRust() -> String? {
        CHHapticEngine.capabilitiesForHardware().supportsHaptics ? "true" : "false"
    }
}

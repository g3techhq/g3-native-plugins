import Foundation
import UIKit

/// Hands one file to the person: the system share sheet, or "Save to Files".
///
/// Rust writes the file to a temporary folder and starts a request with an id
/// of its own; the answer waits under that id until Rust takes it. The answers
/// are the ones `src/file_sharing/mod.rs` reads, as on Android.
@objc(FileSharingPlugin)
public class FileSharingPlugin: NSObject {
    private struct Request: Decodable {
        let id: String
        let action: String
        let path: String
    }

    private let lock = NSLock()
    private var results: [String: String] = [:]
    /// The requests without an answer yet. Each gets one.
    private var waiting: Set<String> = []
    /// The document picker holds its delegate weakly.
    private var pickers: [String: PickerDelegate] = [:]

    /// Rust hands over the function `RustNotify` calls when a result is stored.
    @objc
    public func setNotifyFromRust(_ address: UInt64) {
        RustNotify.set(address)
    }

    @objc
    public func startFromRust(_ requestJson: String) {
        guard let request = try? JSONDecoder().decode(Request.self, from: Data(requestJson.utf8)) else {
            NSLog("[FileSharingPlugin] unreadable request")
            return
        }
        lock.lock()
        waiting.insert(request.id)
        lock.unlock()
        DispatchQueue.main.async {
            guard let top = Self.topViewController() else {
                NSLog("[FileSharingPlugin] no view controller to present from")
                self.store(request.id, "error:failed")
                return
            }
            let url = URL(fileURLWithPath: request.path)
            if request.action == "save" {
                self.save(request.id, url, from: top)
            } else {
                self.share(request.id, url, from: top)
            }
        }
    }

    @objc
    public func takeResultFromRust(_ id: String) -> String? {
        lock.lock()
        defer { lock.unlock() }
        return results.removeValue(forKey: id)
    }

    private func share(_ id: String, _ url: URL, from top: UIViewController) {
        let sheet = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        // An iPad shows the sheet as a popover, and stops the app without an anchor.
        if let popover = sheet.popoverPresentationController {
            popover.sourceView = top.view
            popover.sourceRect = CGRect(x: top.view.bounds.midX, y: top.view.bounds.midY, width: 0, height: 0)
            popover.permittedArrowDirections = []
        }
        sheet.completionWithItemsHandler = { [weak self, weak sheet] activity, completed, _, error in
            if let error {
                NSLog("[FileSharingPlugin] share failed: \(error)")
                self?.store(id, Self.failure(error))
            } else if completed || activity == nil {
                self?.store(id, completed ? "shared" : "cancelled")
            } else {
                // Backed out of one app. The sheet normally stays up for
                // another choice, and calls again; if it has gone, this was
                // the last call.
                DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
                    if sheet?.presentingViewController == nil { self?.store(id, "cancelled") }
                }
            }
        }
        present(id, sheet, from: top)
    }

    /// UIKit only logs a refusal to present (another sheet on its way in or
    /// out), and then no handler would ever answer. It is looked for later:
    /// the share sheet is put up some time after `present` returns, and calling
    /// that a failure takes the file away from an open sheet.
    private func present(_ id: String, _ sheet: UIViewController, from top: UIViewController) {
        top.present(sheet, animated: true)
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [weak self, weak sheet] in
            guard let self, sheet?.presentingViewController == nil else { return }
            self.pickers.removeValue(forKey: id)
            self.store(id, "error:failed")
        }
    }

    private func save(_ id: String, _ url: URL, from top: UIViewController) {
        // A copy: the original is ours, and is cleaned up later.
        let picker = UIDocumentPickerViewController(forExporting: [url], asCopy: true)
        let delegate = PickerDelegate { [weak self] result in
            self?.pickers.removeValue(forKey: id)
            self?.store(id, result)
        }
        pickers[id] = delegate
        picker.delegate = delegate
        present(id, picker, from: top)
    }

    private func store(_ id: String, _ result: String) {
        lock.lock()
        let unanswered = waiting.remove(id) != nil
        if unanswered { results[id] = result }
        lock.unlock()
        if unanswered { RustNotify.send("file_sharing", "result") }
    }

    private static func failure(_ error: Error) -> String {
        let error = error as NSError
        let full = error.domain == NSCocoaErrorDomain && error.code == NSFileWriteOutOfSpaceError
        return full ? "error:no_space" : "error:failed"
    }

    private static func topViewController() -> UIViewController? {
        let scene = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .first { $0.activationState == .foregroundActive }
        var top = scene?.windows.first { $0.isKeyWindow }?.rootViewController
        while let presented = top?.presentedViewController { top = presented }
        return top
    }
}

private final class PickerDelegate: NSObject, UIDocumentPickerDelegate {
    private let finished: (String) -> Void

    init(finished: @escaping (String) -> Void) {
        self.finished = finished
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        finished(urls.isEmpty ? "cancelled" : "saved")
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        finished("cancelled")
    }
}

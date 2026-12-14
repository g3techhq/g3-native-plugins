import Foundation

/// Tells Rust that a result is ready (`docs/callbacks.md`). Rust hands over a C
/// function pointer once, through any plugin's `setNotifyFromRust`; until then
/// `send` does nothing, and whatever was stored waits for Rust to read it.
///
/// In every build of the package, whichever plugins it holds.
enum RustNotify {
    typealias Callback = @convention(c) (UnsafePointer<CChar>, UnsafePointer<CChar>) -> Void

    private static let lock = NSLock()
    private static var callback: Callback?

    static func set(_ address: UInt64) {
        guard let pointer = UnsafeRawPointer(bitPattern: UInt(address)) else { return }
        let callback = unsafeBitCast(pointer, to: Callback.self)
        lock.lock()
        defer { lock.unlock() }
        Self.callback = callback
    }

    /// Wake whatever in Rust waits on `(plugin, kind)`. Call it after the value
    /// is stored, from any thread.
    static func send(_ plugin: String, _ kind: String) {
        lock.lock()
        let callback = Self.callback
        lock.unlock()
        guard let callback else { return }
        plugin.withCString { plugin in
            kind.withCString { kind in callback(plugin, kind) }
        }
    }
}

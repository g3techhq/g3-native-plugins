import Foundation
import StoreKit

/**
 * StoreKit 2, as requests you start and results you collect.
 *
 * StoreKit 2 is `async` Swift, and an `async` function cannot be `@objc`, so
 * none of it can be called across the FFI boundary directly. Every entry point
 * here starts a `Task`, files the answer under the id Rust sent with the
 * request, and tells Rust (`RustNotify`, see the crate's `docs/callbacks.md`),
 * whose future then reads it. A purchase involves a sheet, a payment, and
 * sometimes a parent's approval days later, and no call can wait for that.
 *
 * Ownership also arrives with no request behind it: the `Transaction.updates`
 * listener catches everything finished outside the app. So every batch,
 * whoever asked, is published to one entitlements slot as well, which Rust
 * reads as a stream. A background failure has a slot of its own beside it, so
 * neither overwrites the other before Rust reads it.
 *
 * Nothing here is trusted. `purchaseToken` carries the signed JWS for the app's
 * own server to check against Apple; the rest of an entitlement is display
 * state read off the device.
 */
// Sendable because every stored property is read and written only under
// `lock` (through `locked`, which unlike `lock()`/`unlock()` may be called from
// the async tasks below in Swift 6, and unlike `NSLock.withLock` is not limited
// to newer releases than the iOS 15 this deploys to).
@objc(InAppPurchasesPlugin)
public class InAppPurchasesPlugin: NSObject, @unchecked Sendable {

    private static let plugin = "in_app_purchases"
    private static let stateIdle = "idle"
    private static let statePurchasing = "purchasing"

    private let lock = NSLock()
    /// Answers to requests, by the id Rust sent with each.
    private var results: [String: String] = [:]
    private var entitlements: String?
    private var entitlementsError: String?
    private var purchasing = false

    private var updatesTask: Task<Void, Never>?
    /// Products already fetched, so a purchase does not have to round-trip to
    /// the store again for something the app has just shown the user.
    private var loaded: [String: Product] = [:]

    /// Rust hands over the function `RustNotify` calls when a result is stored.
    @objc
    public func setNotifyFromRust(_ address: UInt64) {
        RustNotify.set(address)
    }

    // MARK: - Connection

    @objc
    public func prepareFromRust() {
        let alreadyListening = locked { updatesTask != nil }
        if alreadyListening { return }

        let task = Task.detached { [weak self] in
            // Renewals, interrupted payments, family sharing, and purchases
            // approved after the fact all arrive here and nowhere else. The
            // listener has to be running before they show up, which is why this
            // belongs at startup rather than at the point of sale.
            for await update in Transaction.updates {
                guard let self = self else { return }
                if case .verified = update {
                    _ = await self.publishEntitlements()
                }
            }
        }
        locked { updatesTask = task }

        Task { _ = await publishEntitlements() }
    }

    // MARK: - Products

    /// `{"request": id, "ids": [...]}`; answers on `products`.
    @objc
    public func startProductsRequestFromRust(_ requestJson: String) {
        guard let data = requestJson.data(using: .utf8),
              let payload = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let request = payload["request"] as? String else {
            // Without the id there is no future to answer; Rust always sends one.
            return
        }
        guard let ids = payload["ids"] as? [String] else {
            answer(request, "products", StoreCatalogue.error("Could not read the product ids."))
            return
        }
        if ids.isEmpty {
            answer(request, "products", "[]")
            return
        }
        Task {
            do {
                let fetched = try await Product.products(for: ids)
                locked {
                    for product in fetched { loaded[product.id] = product }
                }
                let encoded = fetched.map { StoreCatalogue.product($0) }
                answer(request, "products", StoreCatalogue.json(encoded) ?? "[]")
            } catch {
                answer(
                    request,
                    "products",
                    StoreCatalogue.error("Could not load products: \(error.localizedDescription)")
                )
            }
        }
    }

    // MARK: - Purchase

    /// `{"request", "productId", "offerId"}`, and `appAccountToken` for an
    /// account purchase; answers on `purchase`.
    @objc
    public func startPurchaseFromRust(_ payloadJson: String) {
        guard let data = payloadJson.data(using: .utf8),
              let payload = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let request = payload["request"] as? String else {
            return
        }
        guard let productId = payload["productId"] as? String,
              payload["offerId"] is String else {
            answer(request, "purchase", StoreCatalogue.error("The purchase request could not be decoded."))
            return
        }
        let accountToken: UUID?
        if let supplied = payload["appAccountToken"] {
            guard let raw = supplied as? String, raw.count == 36,
                  let parsed = UUID(uuidString: raw),
                  parsed.uuidString.lowercased() == raw.lowercased(),
                  parsed.uuidString != "00000000-0000-0000-0000-000000000000" else {
                answer(request, "purchase", StoreCatalogue.error("The purchase account must be a nonzero UUID."))
                return
            }
            accountToken = parsed
        } else {
            accountToken = nil
        }
        // offerId is accepted for a call site shared with Android and ignored:
        // StoreKit applies an introductory offer itself when the user qualifies,
        // and a promotional offer needs a server signature this cannot make.
        //
        // Purchasing from this call on, not from when the product lookup
        // returns, so a buy button reads busy at once. Every way out of the
        // task below clears it before answering.
        setPurchasing(true)
        Task {
            guard let product = await product(for: productId) else {
                failPurchase(request, "No product called \(productId) is available to buy.")
                return
            }
            do {
                var options: Set<Product.PurchaseOption> = []
                if let accountToken = accountToken { options.insert(.appAccountToken(accountToken)) }
                let result = try await product.purchase(options: options)
                switch result {
                case .success(let verification):
                    guard case .verified = verification else {
                        failPurchase(request, "The purchase could not be verified.")
                        return
                    }
                case .userCancelled, .pending:
                    // Backing out is a choice, and a pending purchase is one
                    // waiting on someone else. Neither is a failure; settle
                    // with what the user owns as it stands.
                    break
                @unknown default:
                    break
                }
                let batch = await publishEntitlements()
                setPurchasing(false)
                answer(request, "purchase", batch)
            } catch {
                failPurchase(request, "The purchase failed: \(error.localizedDescription)")
            }
        }
    }

    private func product(for id: String) async -> Product? {
        let cached = locked { loaded[id] }
        if let cached = cached { return cached }
        guard let fetched = try? await Product.products(for: [id]).first else { return nil }
        locked { loaded[id] = fetched }
        return fetched
    }

    private func failPurchase(_ request: String, _ message: String) {
        setPurchasing(false)
        answer(request, "purchase", StoreCatalogue.error(message))
    }

    // MARK: - Entitlements

    /// Answers on `restore` with the batch, which also goes to the stream.
    @objc
    public func startRestoreFromRust(_ request: String) {
        Task {
            // Asking the App Store to re-sync is what can prompt for a password,
            // which is why the Rust side documents putting this behind a button.
            try? await AppStore.sync()
            let batch = await publishEntitlements()
            answer(request, "restore", batch)
        }
    }

    /// Reads what the user owns, publishes it to the stream, and returns it
    /// for a request that is waiting on it.
    private func publishEntitlements() async -> String {
        var unfinished = Set<UInt64>()
        var unfinishedConsumables: [(Transaction, String)] = []
        for await result in Transaction.unfinished {
            if case .verified(let transaction) = result {
                unfinished.insert(transaction.id)
                if transaction.productType == .consumable {
                    unfinishedConsumables.append((transaction, result.jwsRepresentation))
                }
            }
        }

        var encoded: [[String: Any]] = []
        var included = Set<UInt64>()
        for await result in Transaction.currentEntitlements {
            guard case .verified(let transaction) = result else { continue }
            included.insert(transaction.id)
            var willAutoRenew = false
            if transaction.productType == .autoRenewable {
                willAutoRenew = await autoRenews(transaction.productID)
            }
            encoded.append(
                StoreCatalogue.entitlement(
                    transaction,
                    jws: result.jwsRepresentation,
                    needsFinishing: unfinished.contains(transaction.id),
                    willAutoRenew: willAutoRenew
                )
            )
        }
        // A consumable is never a current entitlement, so without this a
        // bought consumable would reach the app nowhere: never delivered and
        // never finished. Play lists an unconsumed one the same way.
        for (transaction, jws) in unfinishedConsumables where !included.contains(transaction.id) {
            encoded.append(
                StoreCatalogue.entitlement(
                    transaction,
                    jws: jws,
                    needsFinishing: true,
                    willAutoRenew: false
                )
            )
        }
        let batch = StoreCatalogue.json(encoded) ?? "[]"
        locked { entitlements = batch }
        RustNotify.send(Self.plugin, "entitlements")
        return batch
    }

    /// Whether a subscription is set to renew, which a transaction alone does
    /// not say — a cancelled subscription keeps a valid transaction until it
    /// actually lapses, so this is the only way to tell the two apart.
    private func autoRenews(_ productID: String) async -> Bool {
        guard let product = await product(for: productID),
              let statuses = try? await product.subscription?.status else { return false }
        for status in statuses {
            if case .verified(let renewal) = status.renewalInfo {
                return renewal.willAutoRenew
            }
        }
        return false
    }

    /// Nothing waits on this; the batch that follows, or the failure, goes to
    /// the stream.
    @objc
    public func finishFromRust(_ payloadJson: String) {
        guard let data = payloadJson.data(using: .utf8),
              let payload = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let transactionId = payload["transactionId"] as? String,
              payload["consume"] is Bool else {
            publishEntitlementsError("The finish request could not be decoded.")
            return
        }
        // consume is accepted for a call site shared with Android and ignored:
        // finishing a consumable is the same call as finishing anything else.
        Task {
            for await result in Transaction.unfinished {
                guard case .verified(let transaction) = result,
                      String(transaction.id) == transactionId else { continue }
                await transaction.finish()
                break
            }
            _ = await publishEntitlements()
        }
    }

    // MARK: - Reads from Rust

    /// The answer filed under `request`, once.
    @objc
    public func takeResultFromRust(_ request: String) -> String? {
        locked { results.removeValue(forKey: request) }
    }

    /// The latest batch, else the latest background failure; each handed over
    /// once.
    @objc
    public func takeEntitlementsFromRust() -> String? {
        locked {
            if let batch = entitlements {
                entitlements = nil
                return batch
            }
            let error = entitlementsError
            entitlementsError = nil
            return error
        }
    }

    @objc
    public func getPurchaseStateFromRust() -> String {
        locked { purchasing ? Self.statePurchasing : Self.stateIdle }
    }

    // MARK: - Internals

    /// Files `json` as `request`'s answer, then wakes the Rust future on `kind`.
    private func answer(_ request: String, _ kind: String, _ json: String) {
        locked { results[request] = json }
        RustNotify.send(Self.plugin, kind)
    }

    private func publishEntitlementsError(_ message: String) {
        locked { entitlementsError = StoreCatalogue.error(message) }
        RustNotify.send(Self.plugin, "entitlements")
    }

    private func setPurchasing(_ value: Bool) {
        locked { purchasing = value }
    }

    private func locked<T>(_ body: () throws -> T) rethrows -> T {
        lock.lock()
        defer { lock.unlock() }
        return try body()
    }
}

use super::production_source;

#[test]
fn in_app_purchases_await_the_store_rather_than_polling() {
    let source = production_source(include_str!("../in_app_purchases.rs"));
    let kotlin = include_str!(
        "../android/in_app_purchases/src/main/kotlin/dev/dioxus/g3_native_plugins/in_app_purchases/InAppPurchasesPlugin.kt",
    );
    let catalogue = include_str!(
        "../android/in_app_purchases/src/main/kotlin/dev/dioxus/g3_native_plugins/in_app_purchases/Catalogue.kt",
    );
    let swift = include_str!("../ios/Sources/InAppPurchasesPlugin.swift");
    let store = include_str!("../ios/Sources/StoreCatalogue.swift");
    let gradle = include_str!("../android/in_app_purchases/build.gradle.kts");
    assert!(!kotlin.contains("queryPurchasesAsync(params) { _,"));
    assert!(!kotlin.contains("queryProductDetailsAsync(params) { _,"));
    assert!(kotlin.contains("known.putAll(details)"));
    // Requests are futures; ownership with no request behind it is a stream.
    assert!(
        source.contains(
            "pub async fn products(&self, ids: &[String]) -> Result<Vec<Product>, String>"
        )
    );
    assert!(source.contains("pub async fn purchase(\n        &self,"));
    assert!(source.contains(") -> Result<Vec<Entitlement>, String> {"));
    assert!(source.contains("pub async fn restore(&self) -> Result<Vec<Entitlement>, String>"));
    assert!(
        source
            .contains("pub async fn next_entitlements(&self) -> Result<Vec<Entitlement>, String>")
    );
    assert!(source.contains(
        "pub async fn external_content_link_token(&self) -> Result<ExternalContentLinkToken, String>"
    ));
    assert!(source.contains(
        "pub async fn launch_external_content_link(&self, url: &str) -> Result<(), String>"
    ));
    assert!(source.contains("pub fn purchase_state(&self) -> PurchaseState"));
    for gone in ["pub fn poll_", "pub fn take_", "pub fn start_"] {
        assert!(!source.contains(gone), "{gone}");
    }
    // Each request's answer is filed under its own id, so concurrent
    // requests cannot read each other's, and each completion notifies its
    // kind, failures included.
    assert!(source.contains("crate::notify::request("));
    assert!(source.contains("crate::notify::next(\"in_app_purchases\", \"entitlements\""));
    assert!(source.contains("call_string_str(\"takeResultFromRust\", request)"));
    assert!(source.contains(
        "pub fn takeResultFromRust(this: &InAppPurchasesPlugin, request: String) -> Option<String>;"
    ));
    assert!(source.contains("setNotifyFromRust(&created, crate::notify::swift_address())"));
    assert!(kotlin.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(kotlin.contains("private const val PLUGIN = \"in_app_purchases\""));
    assert!(kotlin.contains("fun takeResultFromRust(request: String): String?"));
    assert!(kotlin.contains("notify(kind)"));
    assert!(kotlin.contains("notify(\"entitlements\")"));
    for kind in [
        "products",
        "purchase",
        "restore",
        "link_token",
        "link_launch",
    ] {
        assert!(
            kotlin.contains(&format!("answer(request, \"{kind}\"")),
            "{kind}"
        );
        assert!(
            source.contains(&format!("ask(\"{kind}\""))
                || source.contains(&format!("\"{kind}\",\n")),
            "{kind}"
        );
    }
    assert!(swift.contains("public func setNotifyFromRust(_ address: UInt64)"));
    assert!(swift.contains("public func takeResultFromRust(_ request: String) -> String?"));
    assert!(swift.contains("RustNotify.send(Self.plugin, kind)"));
    assert!(swift.contains("RustNotify.send(Self.plugin, \"entitlements\")"));
    assert!(swift.contains("private static let plugin = \"in_app_purchases\""));
    for kind in ["products", "purchase", "restore"] {
        assert!(
            swift.contains(&format!("answer(request, \"{kind}\"")),
            "{kind}"
        );
    }
    // An error and a batch used to share one slot, so either could
    // overwrite the other unread. Background errors now have their own.
    assert!(swift.contains("private var entitlementsError: String?"));
    assert!(kotlin.contains("private var entitlementsError: String? = null"));
    assert!(!swift.contains("isProducts"));
    assert!(!kotlin.contains("isProducts"));
    // Play's listener does not say which launch it answers.
    assert!(kotlin.contains("A purchase is already on screen."));
    assert!(production_source(include_str!("../lib.rs")).contains(
        "pub use in_app_purchases::{AttributedEntitlement, Entitlement, ExternalContentLinkToken"
    ));
    assert!(source.contains("pub fn finish(&self, transaction_id: &str, consume: bool)"),);
    assert!(source.contains("Subscription"));
    assert!(source.contains("pub struct SubscriptionOffer"));
    assert!(source.contains("pub will_auto_renew: bool"));
    // Play billing has no substitute, so it is a real dependency rather
    // than compileOnly like the androidx ones elsewhere.
    assert!(gradle.contains("com.android.billingclient:billing:8.2.1"));
    assert!(gradle.contains("implementation("));
    assert!(kotlin.contains("BillingProgram.EXTERNAL_CONTENT_LINK"));
    assert!(kotlin.contains("createBillingProgramReportingDetailsAsync"));
    assert!(kotlin.contains("launchExternalLink"));
    // A purchase left unacknowledged for three days is refunded by Play.
    assert!(kotlin.contains("acknowledgePurchase"));
    assert!(kotlin.contains("consumeAsync"));
    assert!(kotlin.contains("needsFinishing"));
    // Subscriptions cannot be bought without naming an offer token.
    assert!(kotlin.contains("setOfferToken"));
    assert!(kotlin.contains("queryPurchasesAsync"));
    assert!(catalogue.contains("subscriptionOfferDetails"));
    // StoreKit 2 is async Swift, which cannot cross the FFI boundary.
    assert!(swift.contains("Transaction.updates"));
    assert!(swift.contains("Transaction.currentEntitlements"));
    assert!(swift.contains("Transaction.unfinished"));
    assert!(swift.contains("AppStore.sync()"));
    assert!(swift.contains("jwsRepresentation"));
    assert!(swift.contains("renewal.willAutoRenew"));
    assert!(store.contains("nonRenewable"));
}

#[test]
fn purchase_account_attribution_contract_matches_each_platform() {
    let rust = production_source(include_str!("../in_app_purchases.rs"));
    let kotlin = include_str!(
        "../android/in_app_purchases/src/main/kotlin/dev/dioxus/g3_native_plugins/in_app_purchases/InAppPurchasesPlugin.kt"
    );
    let swift = include_str!("../ios/Sources/InAppPurchasesPlugin.swift");
    let catalogue = include_str!("../ios/Sources/StoreCatalogue.swift");
    assert!(rust.contains("pub async fn purchase_for_account"));
    assert!(rust.contains(") -> Result<Vec<AttributedEntitlement>, String> {"));
    assert!(rust.contains("pub async fn next_attributed_entitlements"));
    assert!(rust.contains("call_unit_str(\"startPurchaseForAccountFromRust\", &payload)"));
    assert!(kotlin.contains("fun startPurchaseForAccountFromRust(payloadJson: String)"));
    assert!(kotlin.contains("setObfuscatedAccountId(accountToken)"));
    assert!(kotlin.contains("accountIdentifiers?.obfuscatedAccountId"));
    assert!(swift.contains("payload[\"appAccountToken\"]"));
    assert!(swift.contains(".appAccountToken(accountToken)"));
    assert!(catalogue.contains("transaction.appAccountToken"));
    for source in [rust, kotlin, catalogue] {
        assert!(source.contains("appAccountToken"));
    }
}

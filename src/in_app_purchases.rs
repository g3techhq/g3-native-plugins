use serde::{Deserialize, Serialize};

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. The calls go through [`crate::android_bridge`] instead,
/// because the macro's own bindings resolve classes against the calling
/// thread's loader and Dioxus does not call from a thread that has one.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/in_app_purchases")]
unsafe extern "Kotlin" {
    pub type InAppPurchasesPlugin;
}

#[cfg(target_os = "android")]
const IN_APP_PURCHASES_CLASS: &str =
    "net.g3tech.native_plugins.in_app_purchases.InAppPurchasesPlugin";

#[cfg(target_os = "android")]
type InAppPurchasesHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type InAppPurchasesHandle = InAppPurchasesPlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type InAppPurchasesPlugin;

    pub fn prepareFromRust(this: &InAppPurchasesPlugin);

    pub fn startProductsRequestFromRust(this: &InAppPurchasesPlugin, requestJson: String);

    pub fn startPurchaseFromRust(this: &InAppPurchasesPlugin, payloadJson: String);

    pub fn startRestoreFromRust(this: &InAppPurchasesPlugin, request: String);

    pub fn takeResultFromRust(this: &InAppPurchasesPlugin, request: String) -> Option<String>;

    pub fn takeEntitlementsFromRust(this: &InAppPurchasesPlugin) -> Option<String>;

    pub fn finishFromRust(this: &InAppPurchasesPlugin, payloadJson: String);

    pub fn getPurchaseStateFromRust(this: &InAppPurchasesPlugin) -> Option<String>;

    pub fn setNotifyFromRust(this: &InAppPurchasesPlugin, address: u64);
}

/// What kind of thing a product is, which decides how it is finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProductKind {
    /// Bought repeatedly and used up. Must be consumed after being granted, or
    /// the store will not sell it again.
    Consumable,
    /// Bought once and owned forever.
    #[default]
    NonConsumable,
    /// Renews until cancelled.
    Subscription,
}

/// A subscription's billing period.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionPeriod {
    /// `day`, `week`, `month`, or `year`.
    pub unit: String,
    /// How many of [`unit`](SubscriptionPeriod::unit) make up one period.
    pub count: u32,
}

/// A specific deal on a subscription: the standard price, an introductory
/// rate, or a free trial.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionOffer {
    /// Pass this to `InAppPurchases::purchase` to buy this deal
    /// specifically. On Android it identifies a base plan and offer; on iOS it
    /// is `introductory` for the introductory offer.
    pub id: String,
    /// Localized, formatted, and ready to show. Never build your own from
    /// [`price_micros`](SubscriptionOffer::price_micros): stores format prices
    /// per storefront and some do not put the symbol where you would.
    pub display_price: String,
    /// The price in millionths of a currency unit, for comparing offers.
    pub price_micros: i64,
    /// How long this rate lasts before the standard price takes over.
    pub period: SubscriptionPeriod,
    /// Whether this offer costs nothing for its period.
    pub is_free_trial: bool,
}

/// Something the app can sell.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    /// The identifier configured in App Store Connect or the Play Console.
    pub id: String,
    /// Whether it is consumable, permanent, or a subscription.
    pub kind: ProductKind,
    /// The store's display name.
    pub title: String,
    /// The store's description.
    pub description: String,
    /// Localized, formatted, and ready to show.
    pub display_price: String,
    /// The price in millionths of a currency unit.
    pub price_micros: i64,
    /// ISO 4217 code for the storefront the price is in.
    pub currency_code: String,
    /// How often a subscription renews. `None` for one-time products.
    pub subscription_period: Option<SubscriptionPeriod>,
    /// Deals available on a subscription. Empty for one-time products.
    pub offers: Vec<SubscriptionOffer>,
}

/// Something the user owns.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entitlement {
    /// Which product was bought.
    pub product_id: String,
    /// Pass this to `InAppPurchases::finish`. StoreKit's transaction id on
    /// iOS; the purchase token on Android, which is what that platform
    /// acknowledges against.
    pub transaction_id: String,
    /// The proof to send to your own server to verify the purchase. The signed
    /// JWS on iOS, the purchase token on Android.
    ///
    /// Treat everything else on this struct as display state. It comes from the
    /// device, and a device is not a thing to take financial claims from — check
    /// this against Apple's or Google's servers before granting anything that
    /// costs you money.
    pub purchase_token: String,
    /// Milliseconds since the Unix epoch.
    pub purchased_at_ms: u64,
    /// When a subscription lapses, in milliseconds since the Unix epoch.
    /// `None` for one-time products.
    pub expires_at_ms: Option<u64>,
    /// Whether it is usable now: not expired, not refunded, not revoked.
    pub is_active: bool,
    /// Whether a subscription is set to renew. `false` once the user cancels,
    /// while [`is_active`](Entitlement::is_active) stays true until it lapses.
    pub will_auto_renew: bool,
    /// Whether `InAppPurchases::finish` still has to be called.
    ///
    /// This matters more than it looks on Android, which refunds any purchase
    /// left unacknowledged for three days.
    pub needs_finishing: bool,
}

impl std::fmt::Debug for Entitlement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entitlement")
            .field("product_id", &self.product_id)
            .field("is_active", &self.is_active)
            .field("will_auto_renew", &self.will_auto_renew)
            .field("needs_finishing", &self.needs_finishing)
            .finish_non_exhaustive()
    }
}

/// Store ownership with the optional app-account UUID supplied at purchase.
/// This is an untrusted routing hint; verify the store's signed/server response
/// and the expected account on your server before granting or finishing.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributedEntitlement {
    /// Existing ownership/proof data, with the same wire fields as `Entitlement`.
    #[serde(flatten)]
    pub entitlement: Entitlement,
    /// The original app account's opaque UUID. `None` for older/unattributed
    /// purchases. Never substitute the currently signed-in account for `None`.
    #[serde(default)]
    pub app_account_token: Option<String>,
}

impl std::fmt::Debug for AttributedEntitlement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AttributedEntitlement")
            .field("entitlement", &self.entitlement)
            .field(
                "app_account_token",
                &self.app_account_token.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

#[cfg(any(target_os = "android", target_os = "ios", test))]
fn account_purchase_payload(
    product: &str,
    offer: Option<&str>,
    account: &str,
) -> Result<serde_json::Value, String> {
    let bytes = account.as_bytes();
    let canonical = bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| {
            if [8, 13, 18, 23].contains(&index) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
        && bytes.iter().any(|byte| *byte != b'-' && *byte != b'0');
    if !canonical {
        return Err("The purchase account must be a nonzero UUID.".into());
    }
    Ok(serde_json::json!({
        "productId": product,
        "offerId": offer.unwrap_or_default(),
        "appAccountToken": account.to_ascii_lowercase(),
    }))
}

/// Google Play's short-lived attribution for one external content-link visit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalContentLinkToken {
    /// Send this to the payment backend and later report it to Google Play.
    pub external_transaction_token: String,
}

/// Whether a purchase is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PurchaseState {
    /// Nothing in flight.
    #[default]
    Idle,
    /// The store's purchase sheet is up, or the result is still settling.
    Purchasing,
}

/// Selling things through the platform's own store.
///
/// A purchase involves a sheet, a payment, and sometimes a parent's approval,
/// so the requests here are `async fn`s: the native side tells Rust when the
/// answer is stored, and the future wakes then (`docs/callbacks.md`).
///
/// ```rust,ignore
/// // Once, at startup: connects the store and starts the transaction listener.
/// InAppPurchases.prepare()?;
///
/// // For the life of the app: ownership that arrives on its own.
/// spawn(async move {
///     loop {
///         match InAppPurchases.next_entitlements().await {
///             Ok(entitlements) => { /* verify, grant, finish */ }
///             Err(error) => { /* show it; the next batch still arrives */ }
///         }
///     }
/// });
///
/// // At the point of sale.
/// spawn(async move {
///     let result = async {
///         let products = InAppPurchases.products(&["pro.monthly".to_string()]).await?;
///         let entitlements = InAppPurchases.purchase(&products[0].id, None).await?;
///         for entitlement in entitlements {
///             // Verify entitlement.purchase_token on your server, then grant.
///             if entitlement.needs_finishing {
///                 InAppPurchases.finish(&entitlement.transaction_id, false)?;
///             }
///         }
///         Ok::<_, String>(())
///     }
///     .await;
///     if let Err(error) = result {
///         dioxus::logger::tracing::warn!("{error}");
///     }
/// });
/// ```
///
/// [`next_entitlements`](InAppPurchases::next_entitlements) is where ownership
/// that no request asked for arrives: Play's purchase listener and StoreKit's
/// `Transaction.updates` deliver renewals, interrupted payments, family-shared
/// buys and purchases a parent approved hours later, at any time. Every batch
/// a purchase, restore or finish produces is delivered there too, so one loop
/// can be the single place ownership is handled.
///
/// Nothing here verifies a purchase. Both platforms hand back a token meant to
/// be checked server-side against the store, and a plugin running on the user's
/// device is not in a position to do that credibly.
///
/// The web and desktop builds are inert: requests fail at once with an error
/// saying so, and [`next_entitlements`](InAppPurchases::next_entitlements)
/// never yields, since nothing will ever be owned there. Callers need no cfg
/// of their own.
#[derive(Debug, Clone, Copy, Default)]
pub struct InAppPurchases;

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<InAppPurchasesHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static InAppPurchasesHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return InAppPurchasesHandle::new(IN_APP_PURCHASES_CLASS);

        #[cfg(target_os = "ios")]
        {
            let created = InAppPurchasesPlugin::new()
                .map_err(|error| format!("Failed to create InAppPurchasesPlugin: {error:?}"))?;
            setNotifyFromRust(&created, crate::notify::swift_address())?;
            Ok(created)
        }
    })
}

/// Every request carries its own id, and the native side files its answer
/// under it. Two product lookups or a purchase and a restore can be in flight
/// at once, and each future reads only its own answer.
#[cfg(any(target_os = "android", target_os = "ios"))]
static NEXT_REQUEST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[cfg(any(target_os = "android", target_os = "ios"))]
fn new_request() -> String {
    NEXT_REQUEST
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        .to_string()
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
const UNAVAILABLE: &str = "In-app purchases are not available here";

impl InAppPurchases {
    /// A handle on the process-wide plugin, which is made on first use. Make
    /// one wherever it is needed (a component, a handler, `main`, a `#[host]`
    /// function): every handle reaches the same plugin.
    pub const fn new() -> Self {
        Self
    }

    /// Whether there is a store to buy from: Android (Play) and iOS (the App
    /// Store). Elsewhere every request answers `Err`.
    pub const fn is_supported(&self) -> bool {
        cfg!(any(target_os = "android", target_os = "ios"))
    }

    /// Connect to the store and start listening for transactions.
    ///
    /// Call this at startup rather than at the point of sale. Both platforms
    /// deliver purchases that completed while the app was closed — an
    /// interrupted payment, a family-shared buy, a subscription renewal — and
    /// only a listener that is already running catches them. They arrive
    /// through [`next_entitlements`](InAppPurchases::next_entitlements).
    pub fn prepare(&self) -> Result<(), String> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit("prepareFromRust")?;
            #[cfg(target_os = "ios")]
            prepareFromRust(plugin)?;
        }
        Ok(())
    }

    /// Look up products by their store identifiers.
    ///
    /// Products the store did not recognize are absent rather than an error, so
    /// compare against what was asked for. An id missing here usually means it
    /// is not approved yet, not that the code is wrong.
    pub async fn products(&self, ids: &[String]) -> Result<Vec<Product>, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = ids;
            Err(UNAVAILABLE.into())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        ask("products", "products", |plugin, request| {
            let payload = serde_json::json!({ "request": request, "ids": ids }).to_string();
            #[cfg(target_os = "android")]
            plugin.call_unit_str("startProductsRequestFromRust", &payload)?;
            #[cfg(target_os = "ios")]
            startProductsRequestFromRust(plugin, payload)?;
            Ok(())
        })
        .await
    }

    /// Put the store's purchase sheet on screen, and return everything the
    /// user owns once the purchase has settled.
    ///
    /// `offer_id` picks a specific [`SubscriptionOffer`]; `None` buys at the
    /// standard price. It is ignored on iOS, where redeeming a promotional
    /// offer needs a signature from your server that this plugin does not
    /// produce — an introductory offer there is applied by StoreKit on its own
    /// if the user qualifies.
    ///
    /// Backing out is a choice, not an error: a cancelled purchase, and one
    /// left pending on someone else's approval, answer with what the user owns
    /// as it stands. A pending one arrives later through
    /// [`next_entitlements`](InAppPurchases::next_entitlements). Android shows
    /// one purchase at a time and refuses a second while the first is up.
    pub async fn purchase(
        &self,
        product_id: &str,
        offer_id: Option<&str>,
    ) -> Result<Vec<Entitlement>, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = (product_id, offer_id);
            Err(UNAVAILABLE.into())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        ask("purchase", "entitlements", |plugin, request| {
            let payload = serde_json::json!({
                "request": request,
                "productId": product_id,
                "offerId": offer_id.unwrap_or_default(),
            })
            .to_string();
            #[cfg(target_os = "android")]
            plugin.call_unit_str("startPurchaseFromRust", &payload)?;
            #[cfg(target_os = "ios")]
            startPurchaseFromRust(plugin, payload)?;
            Ok(())
        })
        .await
    }

    /// [`purchase`](InAppPurchases::purchase), bound to an opaque app-account
    /// UUID from your backend.
    ///
    /// iOS passes it to StoreKit's `appAccountToken`; Android uses the
    /// obfuscated account ID. Do not pass an email or a raw database
    /// identifier. The UUID must be stable for that account and never reused
    /// for a different person. Verify attribution against the provider on
    /// your backend before delivery or finish.
    pub async fn purchase_for_account(
        &self,
        product_id: &str,
        offer_id: Option<&str>,
        account_token: &str,
    ) -> Result<Vec<AttributedEntitlement>, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = (product_id, offer_id, account_token);
            Err(UNAVAILABLE.into())
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let payload = account_purchase_payload(product_id, offer_id, account_token)?;
            ask("purchase", "attributed entitlements", |plugin, request| {
                let mut payload = payload;
                payload["request"] = request.into();
                let payload = payload.to_string();
                #[cfg(target_os = "android")]
                plugin.call_unit_str("startPurchaseForAccountFromRust", &payload)?;
                #[cfg(target_os = "ios")]
                startPurchaseFromRust(plugin, payload)?;
                Ok(())
            })
            .await
        }
    }

    /// Re-read what the user owns from the store.
    ///
    /// Needed on a new device or after a reinstall, and on iOS this is the call
    /// that can prompt for an App Store password, so put it behind a button the
    /// user pressed rather than running it at launch.
    pub async fn restore(&self) -> Result<Vec<Entitlement>, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return Err(UNAVAILABLE.into());

        #[cfg(any(target_os = "android", target_os = "ios"))]
        ask("restore", "entitlements", |plugin, request| {
            #[cfg(target_os = "android")]
            plugin.call_unit_str("startRestoreFromRust", request)?;
            #[cfg(target_os = "ios")]
            startRestoreFromRust(plugin, request.to_string())?;
            Ok(())
        })
        .await
    }

    /// The next batch of everything the user owns, whenever there is news.
    ///
    /// A batch is the complete current picture, not a delta, so it is safe to
    /// treat as the whole truth about what is owned. Only the latest batch is
    /// kept, so a slow reader skips straight to the newest. An `Err` is a
    /// background refresh that failed (Play unreachable, say); the stream
    /// carries on after it.
    ///
    /// Read it from one loop: this and
    /// [`next_attributed_entitlements`](InAppPurchases::next_attributed_entitlements)
    /// take from the same slot, so choose one.
    pub async fn next_entitlements(&self) -> Result<Vec<Entitlement>, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return std::future::pending().await;

        #[cfg(any(target_os = "android", target_os = "ios"))]
        next_batch("entitlements").await
    }

    /// [`next_entitlements`](InAppPurchases::next_entitlements), with each
    /// purchase's original app-account hint. Missing attribution stays `None`;
    /// it never inherits the signed-in account.
    pub async fn next_attributed_entitlements(&self) -> Result<Vec<AttributedEntitlement>, String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return std::future::pending().await;

        #[cfg(any(target_os = "android", target_os = "ios"))]
        next_batch("attributed entitlements").await
    }

    /// Tell the store the purchase has been delivered.
    ///
    /// Call this only after the entitlement is actually granted, because it is
    /// the store's record that the user got what they paid for. Set `consume`
    /// for a [`ProductKind::Consumable`] so it can be bought again; leave it
    /// false for anything else. It has no effect on iOS, where finishing a
    /// consumable is the same call as finishing anything else.
    ///
    /// The batch that follows, or the error if the store refused, arrives
    /// through [`next_entitlements`](InAppPurchases::next_entitlements).
    /// Android refunds purchases left unfinished for three days.
    pub fn finish(&self, transaction_id: &str, consume: bool) -> Result<(), String> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let _ = (transaction_id, consume);

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let plugin = plugin()?;
            #[cfg(target_os = "android")]
            plugin.call_unit_str_bool("finishFromRust", transaction_id, consume)?;
            #[cfg(target_os = "ios")]
            {
                let payload = serde_json::json!({
                    "transactionId": transaction_id,
                    "consume": consume,
                })
                .to_string();
                finishFromRust(plugin, payload)?;
            }
        }
        Ok(())
    }

    /// A fresh Google Play token for one external checkout visit.
    ///
    /// Android only; elsewhere it fails at once. The token must not be cached
    /// or reused: ask for one immediately before every link-out.
    pub async fn external_content_link_token(&self) -> Result<ExternalContentLinkToken, String> {
        #[cfg(not(target_os = "android"))]
        return Err("External content links are a Google Play program, only on Android".into());

        #[cfg(target_os = "android")]
        ask(
            "link_token",
            "external content link token",
            |plugin, request| {
                plugin.call_unit_str("startExternalContentLinkTokenFromRust", request)
            },
        )
        .await
    }

    /// Open the checkout URL through Google Play's external-link flow, and
    /// return once Play has launched it.
    ///
    /// Android only; elsewhere it fails at once.
    pub async fn launch_external_content_link(&self, url: &str) -> Result<(), String> {
        #[cfg(not(target_os = "android"))]
        {
            let _ = url;
            Err("External content links are a Google Play program, only on Android".into())
        }

        #[cfg(target_os = "android")]
        {
            let _: serde_json::Value = ask(
                "link_launch",
                "external content link launch",
                |plugin, request| {
                    let payload = serde_json::json!({ "request": request, "url": url }).to_string();
                    plugin.call_unit_str("launchExternalContentLinkFromRust", &payload)
                },
            )
            .await?;
            Ok(())
        }
    }

    /// Whether a purchase is on screen, for disabling a buy button.
    pub fn purchase_state(&self) -> PurchaseState {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return PurchaseState::Idle;

        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let Ok(plugin) = plugin() else {
                return PurchaseState::Idle;
            };
            #[cfg(target_os = "android")]
            let state = plugin
                .call_string("getPurchaseStateFromRust")
                .ok()
                .flatten();
            #[cfg(target_os = "ios")]
            let state = getPurchaseStateFromRust(plugin).ok().flatten();
            match state.as_deref() {
                Some("purchasing") => PurchaseState::Purchasing,
                _ => PurchaseState::Idle,
            }
        }
    }
}

/// Start a request with `start`, which is handed the request's id to send
/// along, then wait for the native side to file an answer under that id and
/// notify `kind`.
#[cfg(any(target_os = "android", target_os = "ios"))]
async fn ask<T: serde::de::DeserializeOwned>(
    kind: &'static str,
    what: &str,
    start: impl FnOnce(&'static InAppPurchasesHandle, &str) -> Result<(), String>,
) -> Result<T, String> {
    let plugin = plugin()?;
    let request = new_request();
    let json = crate::notify::request(
        "in_app_purchases",
        kind,
        || start(plugin, &request),
        || take_result(plugin, &request),
    )
    .await?;
    decode(&json, what)
}

/// The answer filed under `request`, once.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn take_result(plugin: &InAppPurchasesHandle, request: &str) -> Result<Option<String>, String> {
    #[cfg(target_os = "android")]
    return plugin.call_string_str("takeResultFromRust", request);
    #[cfg(target_os = "ios")]
    return Ok(takeResultFromRust(plugin, request.to_string())?);
}

/// The next ownership batch, or the background error stored beside it.
#[cfg(any(target_os = "android", target_os = "ios"))]
async fn next_batch<T: serde::de::DeserializeOwned>(what: &str) -> Result<T, String> {
    let plugin = plugin()?;
    let json = crate::notify::next("in_app_purchases", "entitlements", || {
        #[cfg(target_os = "android")]
        return plugin.call_string("takeEntitlementsFromRust");
        #[cfg(target_os = "ios")]
        return Ok(takeEntitlementsFromRust(plugin)?);
    })
    .await?;
    decode(&json, what)
}

/// An answer as the native side wrote it: the value, or `{"error": …}`.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn decode<T: serde::de::DeserializeOwned>(json: &str, what: &str) -> Result<T, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|error| format!("Failed to read {what}: {error}"))?;
    if let Some(error) = value.get("error").and_then(|error| error.as_str()) {
        return Err(error.to_string());
    }
    serde_json::from_value(value).map_err(|error| format!("Failed to read {what}: {error}"))
}

#[cfg(test)]
mod account_attribution_tests {
    use super::*;

    #[test]
    fn account_payload_is_opaque_validated_and_serialized_as_data() {
        let account = "B91F6307-5CBE-4145-9042-45ACDB7C2544";
        let value =
            account_purchase_payload("product\"private", Some("offer\\value"), account).unwrap();
        // Serialized and read back, as it crosses to the native side.
        let value: serde_json::Value = serde_json::from_str(&value.to_string()).unwrap();
        assert_eq!(value["appAccountToken"], account.to_ascii_lowercase());
        assert_eq!(value["productId"], "product\"private");
        assert_eq!(value["offerId"], "offer\\value");
        for bad in [
            "",
            "private@example.invalid",
            "user:private",
            "00000000-0000-0000-0000-000000000000",
            "b91f6307-5cbe-4145-9042-45acdb7c254z",
        ] {
            assert!(account_purchase_payload("product", None, bad).is_err());
        }
    }

    #[test]
    fn old_batches_keep_missing_attribution_and_debug_never_prints_proofs_or_ids() {
        let mut item = AttributedEntitlement {
            entitlement: Entitlement {
                transaction_id: "private-transaction-canary".into(),
                purchase_token: "private-proof-canary".into(),
                ..Default::default()
            },
            app_account_token: Some("private-account-canary".into()),
        };
        let json = serde_json::to_string(&item).unwrap();
        assert!(json.contains("private-proof-canary"));
        let decoded: AttributedEntitlement = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, item);
        let old: Entitlement = serde_json::from_str(&json).unwrap();
        assert_eq!(old, item.entitlement);
        let debug = format!("{item:?}");
        for secret in [
            "private-transaction-canary",
            "private-proof-canary",
            "private-account-canary",
        ] {
            assert!(!debug.contains(secret));
        }
        item.app_account_token = None;
        let mut old = serde_json::to_value(&item).unwrap();
        old.as_object_mut().unwrap().remove("appAccountToken");
        assert!(
            serde_json::from_value::<AttributedEntitlement>(old)
                .unwrap()
                .app_account_token
                .is_none()
        );
    }
}

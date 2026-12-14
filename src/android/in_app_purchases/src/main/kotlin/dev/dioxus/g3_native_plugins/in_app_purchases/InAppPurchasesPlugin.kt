package dev.dioxus.g3_native_plugins.in_app_purchases

import android.app.Activity
import android.content.Context
import android.net.Uri
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingProgramReportingDetailsParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.ConsumeParams
import com.android.billingclient.api.LaunchExternalLinkParams
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams
import org.json.JSONArray
import org.json.JSONObject

/**
 * Google Play billing, as requests you start and results you collect.
 *
 * Play answers on listeners rather than returning anything, so nothing here
 * blocks: the Rust side starts a request with an id, this files the answer
 * under that id and tells Rust (`notify`, see the crate's `docs/callbacks.md`),
 * and the Rust future reads it. Ownership also arrives with no request behind
 * it — Play's purchase listener reports purchases finished outside the app —
 * so every batch, whoever asked, is published to one entitlements slot as well,
 * which Rust reads as a stream.
 *
 * Two things differ from StoreKit and are not worth hiding:
 *
 * Play does not say whether a one-time product is consumable. That is decided
 * by whether the app consumes the purchase, so everything one-time reports as
 * non-consumable and the caller says which it meant when finishing.
 *
 * Play does not report a subscription's expiry to the device at all. It comes
 * from the Play Developer API, server side, which is where a subscription's
 * validity should be decided anyway. `expiresAtMs` is therefore always absent
 * here, while iOS fills it in.
 */
class InAppPurchasesPlugin(private val activity: Activity) {
    /**
     * Everything Play-facing is process-wide. Rust builds a new plugin for
     * each Activity Android recreates; a client per plugin would leave the
     * old ones bound to Play's service, and a purchase that finished during
     * the recreation would report to a listener nobody reads. One client on
     * the application context, one set of slots, and the Activity only for
     * the screens Play shows.
     */
    companion object {
        private const val PLUGIN = "in_app_purchases"
        private const val STATE_IDLE = "idle"
        private const val STATE_PURCHASING = "purchasing"

        /** Bound to Rust by the crate's Android bridge when it loads this class. */
        @JvmStatic external fun notifyRust(plugin: String, kind: String)

        /** Wake whatever in Rust waits on `kind`; nothing before Rust is loaded. */
        private fun notify(kind: String) {
            try {
                notifyRust(PLUGIN, kind)
            } catch (_: UnsatisfiedLinkError) {
            }
        }

        private val lock = Object()

        /** Answers to requests, by the id Rust sent with each. */
        private val results = mutableMapOf<String, String>()

        /**
         * The latest ownership batch, and apart from it the latest background
         * failure, so neither can overwrite the other before Rust reads it.
         */
        private var entitlements: String? = null
        private var entitlementsError: String? = null

        /**
         * The request whose checkout is on screen. Play's purchase listener
         * says nothing about which launch it answers, and Play shows one
         * checkout at a time, so a second purchase is refused while this is set.
         */
        private var pendingPurchase: String? = null
        private var purchasing = false
        private var connected = false
        private var connecting = false

        /** Work queued behind a connection that is still being set up. */
        private val waiting = mutableListOf<Pair<() -> Unit, (String) -> Unit>>()

        /** Kept so a purchase can be launched against the details Play gave us. */
        private val known = mutableMapOf<String, ProductDetails>()

        private lateinit var client: BillingClient

        private fun ensureClient(context: Context) {
            synchronized(lock) {
                if (::client.isInitialized) return
                client = BillingClient.newBuilder(context)
                    .setListener { result, purchases -> onPurchasesUpdated(result, purchases) }
                    .enableBillingProgram(BillingClient.BillingProgram.EXTERNAL_CONTENT_LINK)
                    .enablePendingPurchases(
                        // A pending purchase is one the user still has to
                        // complete, by cash at a counter in some markets. Play
                        // requires saying up front that the app can cope with
                        // seeing one.
                        PendingPurchasesParams.newBuilder().enableOneTimeProducts().build(),
                    )
                    .build()
            }
        }

        // ---- Connection ----

        /**
         * Runs [onReady] once Play is connected, connecting first if needed.
         *
         * Calls that arrive while a connection is still being set up wait for it.
         * Play refuses a second `startConnection` in the meantime ("already in the
         * process of connecting") and never answers it, so `prepare` followed at
         * once by a request would otherwise lose the request. [onFailure] lets a
         * request answer with the error, so its future is not left waiting.
         */
        private fun connect(onFailure: (String) -> Unit = {}, onReady: () -> Unit) {
            val (ready, start) = synchronized(lock) {
                val isReady = connected && client.isReady
                val shouldStart = !isReady && !connecting
                if (!isReady) {
                    waiting.add(onReady to onFailure)
                    connecting = true
                }
                isReady to shouldStart
            }
            if (ready) {
                onReady()
                return
            }
            if (!start) return
            client.startConnection(object : BillingClientStateListener {
                override fun onBillingSetupFinished(result: BillingResult) {
                    val ok = result.responseCode == BillingClient.BillingResponseCode.OK
                    val waiters = takeWaiters(connectedNow = ok)
                    if (ok) {
                        // Anything bought while the app was gone is waiting here.
                        refreshEntitlements()
                        waiters.forEach { (run, _) -> run() }
                    } else {
                        failWaiters(waiters, "Could not connect to Play: ${result.debugMessage}")
                    }
                }

                override fun onBillingServiceDisconnected() {
                    // Play reconnects on the next call rather than retrying in a
                    // loop here, which would fight the backoff it already does.
                    // A disconnect during setup would otherwise strand the waiters
                    // and keep every later call queued behind them.
                    failWaiters(takeWaiters(connectedNow = false), "Lost the connection to Play.")
                    // Play may never report a checkout that was up when the
                    // service went, which would strand its future and refuse
                    // every later purchase. A purchase that did go through is
                    // in the refresh that follows the next connection.
                    val stranded = synchronized(lock) { pendingPurchase }
                    if (stranded != null) failPurchase(stranded, "Lost the connection to Play.")
                }
            })
        }

        private fun takeWaiters(connectedNow: Boolean): List<Pair<() -> Unit, (String) -> Unit>> =
            synchronized(lock) {
                connected = connectedNow
                connecting = false
                waiting.toList().also { waiting.clear() }
            }

        private fun failWaiters(waiters: List<Pair<() -> Unit, (String) -> Unit>>, message: String) {
            waiters.forEach { (_, onFailure) -> onFailure(message) }
        }

        // ---- Products ----

        private fun queryProducts(
            ids: List<String>,
            type: String,
            into: JSONArray,
            details: MutableMap<String, ProductDetails>,
            onDone: (String?) -> Unit,
        ) {
            val params = QueryProductDetailsParams.newBuilder()
                .setProductList(
                    ids.map {
                        QueryProductDetailsParams.Product.newBuilder()
                            .setProductId(it)
                            .setProductType(type)
                            .build()
                    },
                )
                .build()
            client.queryProductDetailsAsync(params) { billingResult, result ->
                if (billingResult.responseCode != BillingClient.BillingResponseCode.OK) {
                    onDone("Could not load $type products: ${billingResult.debugMessage}")
                    return@queryProductDetailsAsync
                }
                synchronized(lock) {
                    for (item in result.productDetailsList) {
                        details[item.productId] = item
                        into.put(Catalogue.product(item))
                    }
                }
                onDone(null)
            }
        }

        // ---- Purchase ----

        private fun onPurchasesUpdated(result: BillingResult, purchases: List<Purchase>?) {
            val request = synchronized(lock) {
                purchasing = false
                pendingPurchase.also { pendingPurchase = null }
            }
            // A purchase finished outside the app has no request to answer;
            // its batch, or its failure, goes to the stream alone.
            val reply: ((String) -> Unit)? = request?.let { id -> { json: String -> answer(id, "purchase", json) } }
            when (result.responseCode) {
                BillingClient.BillingResponseCode.OK,
                // Already owned is not a failure worth surfacing: the refresh
                // reports the thing the user owns, which is what was wanted.
                BillingClient.BillingResponseCode.ITEM_ALREADY_OWNED,
                // Backing out is a choice, not an error. Refreshing anyway
                // settles the purchase with what the user owns as it stands.
                BillingClient.BillingResponseCode.USER_CANCELED,
                -> refreshEntitlements(reply)
                else -> {
                    val message = "Purchase failed: ${result.debugMessage}"
                    if (reply != null) reply(Catalogue.error(message)) else publishEntitlementsError(message)
                }
            }
        }

        /** Settle [request]'s purchase with an error, and free the checkout. */
        private fun failPurchase(request: String, message: String) {
            synchronized(lock) {
                if (pendingPurchase == request) {
                    pendingPurchase = null
                    purchasing = false
                }
            }
            answer(request, "purchase", Catalogue.error(message))
        }

        // ---- Entitlements ----

        /**
         * Reads what the user owns and publishes it to the stream. [reply], if
         * a request is waiting on the refresh, gets the batch or the error too;
         * a failure with no one waiting goes to the stream instead.
         */
        private fun refreshEntitlements(reply: ((String) -> Unit)? = null) {
            val collected = JSONArray()
            var failure: String? = null
            var remaining = 2
            for (type in listOf(BillingClient.ProductType.INAPP, BillingClient.ProductType.SUBS)) {
                val params = QueryPurchasesParams.newBuilder().setProductType(type).build()
                client.queryPurchasesAsync(params) { result, purchases ->
                    val done = synchronized(lock) {
                        if (result.responseCode == BillingClient.BillingResponseCode.OK) {
                            for (purchase in purchases) collected.put(entitlement(purchase))
                        } else if (failure == null) {
                            failure = "Could not restore $type purchases: ${result.debugMessage}"
                        }
                        remaining -= 1
                        remaining == 0
                    }
                    if (!done) return@queryPurchasesAsync
                    val errorMessage = failure
                    if (errorMessage == null) {
                        val json = collected.toString()
                        publishEntitlements(json)
                        reply?.invoke(json)
                    } else if (reply != null) {
                        reply(Catalogue.error(errorMessage))
                    } else {
                        publishEntitlementsError(errorMessage)
                    }
                }
            }
        }

        private fun entitlement(purchase: Purchase): JSONObject {
            val owned = purchase.purchaseState == Purchase.PurchaseState.PURCHASED
            val json = JSONObject()
                .put("productId", purchase.products.firstOrNull().orEmpty())
                // Play acknowledges against the token, so it doubles as the id the
                // Rust side hands back to finish the transaction.
                .put("transactionId", purchase.purchaseToken)
                .put("purchaseToken", purchase.purchaseToken)
                .put("appAccountToken", purchase.accountIdentifiers?.obfuscatedAccountId ?: JSONObject.NULL)
                .put("purchasedAtMs", purchase.purchaseTime)
                // Play tells the device nothing about when a subscription lapses.
                // That answer lives in the Play Developer API, server side.
                .put("expiresAtMs", JSONObject.NULL)
                .put("isActive", owned)
                .put("willAutoRenew", purchase.isAutoRenewing)
                .put("needsFinishing", owned && !purchase.isAcknowledged)
            return json
        }

        // ---- Publishing ----

        /** File [json] as [request]'s answer, then wake the Rust future on [kind]. */
        private fun answer(request: String, kind: String, json: String) {
            synchronized(lock) { results[request] = json }
            notify(kind)
        }

        private fun publishEntitlements(json: String) {
            synchronized(lock) { entitlements = json }
            notify("entitlements")
        }

        private fun publishEntitlementsError(message: String) {
            synchronized(lock) { entitlementsError = Catalogue.error(message) }
            notify("entitlements")
        }
    }

    init {
        ensureClient(activity.applicationContext)
    }

    // ---- Connection ----

    fun prepareFromRust() {
        connect(onFailure = { publishEntitlementsError(it) }) { }
    }

    // ---- Products ----

    /** `{"request": id, "ids": [...]}`; answers on `products`. */
    fun startProductsRequestFromRust(requestJson: String) {
        val request: String
        val ids = mutableListOf<String>()
        try {
            val payload = JSONObject(requestJson)
            request = payload.getString("request")
            val array = payload.getJSONArray("ids")
            for (index in 0 until array.length()) ids.add(array.getString(index))
        } catch (_: Exception) {
            // Without the id there is no future to answer; Rust always sends one.
            return
        }
        if (ids.isEmpty()) {
            answer(request, "products", JSONArray().toString())
            return
        }
        connect(onFailure = { answer(request, "products", Catalogue.error(it)) }) {
            // Which ids are subscriptions and which are one-time is not known
            // here, and Play will not say. Ask for both and keep what comes
            // back; an id of the wrong type is simply absent from that answer.
            val collected = JSONArray()
            val details = mutableMapOf<String, ProductDetails>()
            var failure: String? = null
            var remaining = 2
            val onDone = { error: String? ->
                val done = synchronized(lock) {
                    if (error != null && failure == null) failure = error
                    remaining -= 1
                    if (remaining == 0 && failure == null) known.putAll(details)
                    remaining == 0
                }
                if (done) {
                    val errorMessage = failure
                    answer(
                        request,
                        "products",
                        if (errorMessage == null) collected.toString() else Catalogue.error(errorMessage),
                    )
                }
            }
            for (type in listOf(BillingClient.ProductType.INAPP, BillingClient.ProductType.SUBS)) {
                queryProducts(ids, type, collected, details, onDone)
            }
        }
    }

    // ---- Purchase ----

    /** `{"request", "productId", "offerId"}`; answers on `purchase`. */
    fun startPurchaseFromRust(payloadJson: String) {
        val payload: JSONObject
        val request: String
        try {
            payload = JSONObject(payloadJson)
            request = payload.getString("request")
        } catch (_: Exception) {
            return
        }
        val productId = payload.optString("productId")
        if (productId.isEmpty()) {
            answer(request, "purchase", Catalogue.error("The purchase request could not be decoded."))
            return
        }
        startPurchase(request, productId, payload.optString("offerId"), null)
    }

    /** As [startPurchaseFromRust], with an `appAccountToken`. */
    fun startPurchaseForAccountFromRust(payloadJson: String) {
        val payload: JSONObject
        val request: String
        try {
            payload = JSONObject(payloadJson)
            request = payload.getString("request")
        } catch (_: Exception) {
            return
        }
        try {
            val accountToken = payload.getString("appAccountToken").lowercase()
            if (!Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").matches(accountToken)
                || accountToken == "00000000-0000-0000-0000-000000000000") {
                answer(request, "purchase", Catalogue.error("The purchase account must be a nonzero UUID."))
                return
            }
            startPurchase(request, payload.getString("productId"), payload.getString("offerId"), accountToken)
        } catch (_: Exception) {
            answer(request, "purchase", Catalogue.error("The account purchase request could not be decoded."))
        }
    }

    private fun startPurchase(request: String, productId: String, offerId: String, accountToken: String?) {
        // Claimed from the call on, not from when checkout opens, so a second
        // purchase in the meantime is refused rather than answered with this
        // one's result. Every way out below settles it.
        val claimed = synchronized(lock) {
            if (pendingPurchase != null) {
                false
            } else {
                pendingPurchase = request
                purchasing = true
                true
            }
        }
        if (!claimed) {
            answer(request, "purchase", Catalogue.error("A purchase is already on screen."))
            return
        }
        connect(onFailure = { failPurchase(request, it) }) {
            val details = synchronized(lock) { known[productId] }
            if (details == null) {
                failPurchase(request, "Ask for $productId with a products request before buying it.")
                return@connect
            }
            val builder = BillingFlowParams.ProductDetailsParams.newBuilder()
                .setProductDetails(details)
            val offers = details.subscriptionOfferDetails.orEmpty()
            if (offers.isNotEmpty()) {
                // A subscription cannot be bought without naming an offer. Use
                // the one asked for, else the plainest base plan.
                val chosen = offers.firstOrNull { Catalogue.offerId(it) == offerId }
                    ?: offers.firstOrNull { it.offerId.isNullOrEmpty() }
                    ?: offers.first()
                builder.setOfferToken(chosen.offerToken)
            }
            val flow = BillingFlowParams.newBuilder()
                .setProductDetailsParamsList(listOf(builder.build()))
            if (accountToken != null) flow.setObfuscatedAccountId(accountToken)
            val params = flow.build()
            // Play requires the real Activity; this has to be the main thread.
            activity.runOnUiThread {
                val result = client.launchBillingFlow(activity, params)
                if (result.responseCode != BillingClient.BillingResponseCode.OK) {
                    failPurchase(request, "Could not open checkout: ${result.debugMessage}")
                }
            }
        }
    }

    // ---- Entitlements ----

    /** Answers on `restore` with the batch, which also goes to the stream. */
    fun startRestoreFromRust(request: String) {
        connect(onFailure = { answer(request, "restore", Catalogue.error(it)) }) {
            refreshEntitlements { answer(request, "restore", it) }
        }
    }

    /** Nothing waits on this; the batch that follows, or the failure, goes to the stream. */
    fun finishFromRust(transactionId: String, consume: Boolean) {
        connect(onFailure = { publishEntitlementsError(it) }) {
            if (consume) {
                val params = ConsumeParams.newBuilder()
                    .setPurchaseToken(transactionId)
                    .build()
                client.consumeAsync(params) { result, _ ->
                    if (result.responseCode == BillingClient.BillingResponseCode.OK) refreshEntitlements()
                    else publishEntitlementsError("Could not consume purchase: ${result.debugMessage}")
                }
            } else {
                val params = AcknowledgePurchaseParams.newBuilder()
                    .setPurchaseToken(transactionId)
                    .build()
                client.acknowledgePurchase(params) { result ->
                    if (result.responseCode == BillingClient.BillingResponseCode.OK) refreshEntitlements()
                    else publishEntitlementsError("Could not acknowledge purchase: ${result.debugMessage}")
                }
            }
        }
    }

    // ---- External content links ----

    /**
     * Checks eligibility and creates the single-use reporting token Google
     * requires immediately before each external content link visit. Answers
     * on `link_token`.
     */
    fun startExternalContentLinkTokenFromRust(request: String) {
        val fail = { message: String -> answer(request, "link_token", Catalogue.error(message)) }
        connect(onFailure = fail) {
            client.isBillingProgramAvailableAsync(
                BillingClient.BillingProgram.EXTERNAL_CONTENT_LINK,
            ) { availability, _ ->
                if (availability.responseCode != BillingClient.BillingResponseCode.OK) {
                    fail("External checkout is unavailable: ${availability.debugMessage}")
                    return@isBillingProgramAvailableAsync
                }

                val params = BillingProgramReportingDetailsParams.newBuilder()
                    .setBillingProgram(BillingClient.BillingProgram.EXTERNAL_CONTENT_LINK)
                    .build()
                client.createBillingProgramReportingDetailsAsync(params) { result, details ->
                    val token = details?.externalTransactionToken
                    if (result.responseCode != BillingClient.BillingResponseCode.OK || token.isNullOrBlank()) {
                        fail("Could not prepare external checkout: ${result.debugMessage}")
                        return@createBillingProgramReportingDetailsAsync
                    }
                    answer(
                        request,
                        "link_token",
                        JSONObject().put("externalTransactionToken", token).toString(),
                    )
                }
            }
        }
    }

    /**
     * Opens an approved digital-content URL through Google's required UI.
     * `{"request", "url"}`; answers on `link_launch`.
     */
    fun launchExternalContentLinkFromRust(payloadJson: String) {
        val request: String
        val url: String
        try {
            val payload = JSONObject(payloadJson)
            request = payload.getString("request")
            url = payload.getString("url")
        } catch (_: Exception) {
            return
        }
        val fail = { message: String -> answer(request, "link_launch", Catalogue.error(message)) }
        connect(onFailure = fail) {
            val params = LaunchExternalLinkParams.newBuilder()
                .setBillingProgram(BillingClient.BillingProgram.EXTERNAL_CONTENT_LINK)
                .setLinkUri(Uri.parse(url))
                .setLinkType(LaunchExternalLinkParams.LinkType.LINK_TO_DIGITAL_CONTENT_OFFER)
                .setLaunchMode(LaunchExternalLinkParams.LaunchMode.LAUNCH_IN_EXTERNAL_BROWSER_OR_APP)
                .build()
            activity.runOnUiThread {
                // A throw here would leave the Rust future waiting for good.
                try {
                    client.launchExternalLink(activity, params) { result ->
                        if (result.responseCode == BillingClient.BillingResponseCode.OK) {
                            answer(request, "link_launch", JSONObject().put("launched", true).toString())
                        } else {
                            fail("Could not open external checkout: ${result.debugMessage}")
                        }
                    }
                } catch (error: Exception) {
                    fail("Could not open external checkout: ${error.message}")
                }
            }
        }
    }

    // ---- Reads from Rust ----

    /** The answer filed under [request], once. */
    fun takeResultFromRust(request: String): String? = synchronized(lock) { results.remove(request) }

    /** The latest batch, else the latest background failure; each handed over once. */
    fun takeEntitlementsFromRust(): String? = synchronized(lock) {
        val batch = entitlements
        if (batch != null) {
            entitlements = null
            return@synchronized batch
        }
        val error = entitlementsError
        entitlementsError = null
        error
    }

    fun getPurchaseStateFromRust(): String =
        synchronized(lock) { if (purchasing) STATE_PURCHASING else STATE_IDLE }
}

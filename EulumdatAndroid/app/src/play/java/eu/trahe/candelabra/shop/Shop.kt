package eu.trahe.candelabra.shop

import android.app.Activity
import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClient.BillingResponseCode
import com.android.billingclient.api.BillingClient.ProductType
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.PurchasesUpdatedListener
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams
import eu.trahe.candelabra.ui.ProShop

/** The one-time product of Candelabra 2 in the Play Console (`eulumdat_app::tier::PRO_VERSION`). */
const val PRO_PRODUCT = "candelabra_pro_2"

/**
 * Candelabra Pro through Google Play Billing: a one-time product. A purchase
 * counts once Play says it is paid (`PURCHASED`, not `PENDING`); it is then
 * acknowledged, without which Play refunds it after three days. Nothing is
 * kept by the app: Play's own record is asked at start and whenever the app
 * comes to the front, so a refund locks again and a reinstall restores.
 */
private class PlayShop(activity: Activity) : ProShop, PurchasesUpdatedListener {
    override val sells = true
    override var price by mutableStateOf("")
        private set
    override var bought by mutableStateOf(false)
        private set
    private val main = Handler(Looper.getMainLooper())
    private var details: ProductDetails? = null
    /** Who waits for the purchase sheet. */
    private var buying: ((String?) -> Unit)? = null
    private val client = BillingClient.newBuilder(activity.applicationContext)
        .setListener(this)
        .enablePendingPurchases(PendingPurchasesParams.newBuilder().enableOneTimeProducts().build())
        .enableAutoServiceReconnection()
        .build()

    init { connected { refresh {} } }

    /** Run `then` once the service is there (null), or with what Play said went wrong. */
    private fun connected(then: (String?) -> Unit) {
        if (client.isReady) return then(null)
        client.startConnection(object : BillingClientStateListener {
            override fun onBillingSetupFinished(result: BillingResult) =
                then(if (result.responseCode == BillingResponseCode.OK) null else said(result))
            override fun onBillingServiceDisconnected() {}
        })
    }

    /** The product (its price) and the account's purchases. */
    private fun refresh(done: (String?) -> Unit) {
        val product = QueryProductDetailsParams.Product.newBuilder()
            .setProductId(PRO_PRODUCT).setProductType(ProductType.INAPP).build()
        client.queryProductDetailsAsync(
            QueryProductDetailsParams.newBuilder().setProductList(listOf(product)).build()
        ) { _, found ->
            val d = found.productDetailsList.firstOrNull()
            main.post {
                details = d
                d?.oneTimePurchaseOfferDetails?.formattedPrice?.let { price = it }
            }
        }
        client.queryPurchasesAsync(
            QueryPurchasesParams.newBuilder().setProductType(ProductType.INAPP).build()
        ) { result, purchases ->
            if (result.responseCode == BillingResponseCode.OK) {
                take(purchases, complete = true)
                main.post { done(null) }
            } else {
                main.post { done(said(result)) }
            }
        }
    }

    /** What the account holds: `complete` when the list is all of it (then no purchase means not bought). */
    private fun take(purchases: List<Purchase>, complete: Boolean) {
        val mine = purchases.filter { PRO_PRODUCT in it.products }
        val paid = mine.any { it.purchaseState == Purchase.PurchaseState.PURCHASED }
        for (p in mine) {
            if (p.purchaseState == Purchase.PurchaseState.PURCHASED && !p.isAcknowledged) {
                client.acknowledgePurchase(
                    AcknowledgePurchaseParams.newBuilder().setPurchaseToken(p.purchaseToken).build()
                ) { }
            }
        }
        main.post { if (paid) bought = true else if (complete) bought = false }
    }

    override fun onPurchasesUpdated(result: BillingResult, purchases: MutableList<Purchase>?) {
        val waiting = buying
        buying = null
        when (result.responseCode) {
            BillingResponseCode.OK -> {
                take(purchases.orEmpty(), complete = false)
                val pending = purchases.orEmpty().any {
                    PRO_PRODUCT in it.products && it.purchaseState == Purchase.PurchaseState.PENDING
                }
                // (after `take`'s own post: `bought` is set when the screen is told)
                main.post { waiting?.invoke(if (pending) "⏳ Google Play: payment pending" else null) }
            }
            BillingResponseCode.USER_CANCELED -> main.post { waiting?.invoke(null) }
            // bought before (another device, a reinstall): Play's record says so
            BillingResponseCode.ITEM_ALREADY_OWNED -> refresh { waiting?.invoke(it) }
            else -> main.post { waiting?.invoke(said(result)) }
        }
    }

    override fun buy(activity: Activity, done: (String?) -> Unit) {
        connected { problem -> if (problem != null) done(problem) else start(activity, done, again = true) }
    }

    /** Open Play's purchase sheet (asking for the product first when it is not known yet). */
    private fun start(activity: Activity, done: (String?) -> Unit, again: Boolean) {
        val d = details
        if (d == null) {
            if (!again) return done("Google Play: $PRO_PRODUCT")
            // (after `refresh`'s own post of the product)
            refresh { problem -> main.post { if (details == null) done(problem ?: "Google Play: $PRO_PRODUCT") else start(activity, done, again = false) } }
            return
        }
        val params = BillingFlowParams.newBuilder().setProductDetailsParamsList(
            listOf(BillingFlowParams.ProductDetailsParams.newBuilder().setProductDetails(d).build())
        ).build()
        buying = done
        val result = client.launchBillingFlow(activity, params)
        if (result.responseCode != BillingResponseCode.OK) {
            buying = null
            if (result.responseCode == BillingResponseCode.ITEM_ALREADY_OWNED) refresh(done) else done(said(result))
        }
    }

    override fun restore(done: (String?) -> Unit) {
        connected { problem -> if (problem != null) done(problem) else refresh(done) }
    }

    override fun resume() {
        connected { if (it == null) refresh {} }
    }

    override fun close() = client.endConnection()

    private fun said(result: BillingResult): String =
        result.debugMessage.ifEmpty { "Google Play (${result.responseCode})" }
}

fun makeShop(activity: Activity): ProShop = PlayShop(activity)

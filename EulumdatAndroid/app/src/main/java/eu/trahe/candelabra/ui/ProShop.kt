package eu.trahe.candelabra.ui

import android.app.Activity

/**
 * The shop for Candelabra Pro (the Apple shell's `ProShop`): the Play build
 * sells through Google Play Billing, a copy from outside the store shows what
 * is Pro and cannot sell it. `price` and `bought` are Compose state: the app
 * follows them.
 */
interface ProShop {
    /** Pro can be bought here (false: the capability `no_shop`). */
    val sells: Boolean
    /** The shop's price as it writes it ("179,00 €"); empty until it is known. */
    val price: String
    /** Pro is bought with this account. */
    val bought: Boolean
    /** Buy Pro; `done` gets what went wrong, null when nothing did (also when the buyer left the sheet). */
    fun buy(activity: Activity, done: (String?) -> Unit)
    /** Look for an earlier purchase. */
    fun restore(done: (String?) -> Unit)
    /** The app came to the front: purchases made elsewhere (another device, a refund) are looked up. */
    fun resume() {}
    fun close() {}
}

/** The capabilities a shop adds to the shell's (`eulumdat_app::tier`). */
fun ProShop.caps(): List<String> = buildList {
    add("paywall")
    if (!sells) add("no_shop")
    if (bought) add("pro")
}

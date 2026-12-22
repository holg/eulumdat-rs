package eu.trahe.candelabra.shop

import android.app.Activity
import eu.trahe.candelabra.ui.ProShop

/** A copy of the app from outside the store: Pro is shown, not sold. */
private class NoShop : ProShop {
    override val sells = false
    override val price = ""
    override val bought = false
    override fun buy(activity: Activity, done: (String?) -> Unit) = done(null)
    override fun restore(done: (String?) -> Unit) = done(null)
}

fun makeShop(activity: Activity): ProShop = NoShop()

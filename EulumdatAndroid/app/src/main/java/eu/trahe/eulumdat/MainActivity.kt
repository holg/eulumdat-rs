package eu.trahe.eulumdat

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.lifecycleScope
import eu.trahe.candelabra.shop.makeShop
import eu.trahe.candelabra.ui.CandelabraApp
import eu.trahe.candelabra.ui.ProShop
import eu.trahe.candelabra.ui.Services
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.candelabra.appOpenFile

/** The app: the shared screens of Candelabra in the Android shell. A file the system hands the app becomes its luminaire. */
class MainActivity : ComponentActivity() {
    private lateinit var services: Services
    private lateinit var shop: ProShop
    /** A screen an intent asks for (`am start … --es route diagrams --es link view=polar`). */
    private var asked by mutableStateOf<Pair<String, String>?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        services = Services(this)
        shop = makeShop(this)
        handleIntent(intent)
        setContent { CandelabraApp(this, services, isSystemInDarkTheme(), asked, shop) }
    }

    override fun onResume() {
        super.onResume()
        shop.resume()
    }

    override fun onDestroy() {
        shop.close()
        super.onDestroy()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIntent(intent)
    }

    private fun handleIntent(intent: Intent?) {
        intent?.getStringExtra("route")?.let { asked = it to (intent.getStringExtra("link") ?: "") }
        val uri = intent?.data ?: return
        lifecycleScope.launch(Dispatchers.IO) {
            val bytes = try { contentResolver.openInputStream(uri)?.use { it.readBytes() } } catch (e: Exception) { null } ?: return@launch
            val what = try { appOpenFile(displayName(uri), bytes) } catch (e: Exception) { null /* not a file the app reads */ }
            // an L3D model: its editor
            if (what == "model") withContext(Dispatchers.Main) { asked = "l3d" to "" }
        }
    }

    private fun displayName(uri: Uri): String {
        contentResolver.query(uri, null, null, null, null)?.use { c ->
            val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (i >= 0 && c.moveToFirst()) c.getString(i)?.let { return it }
        }
        return uri.lastPathSegment ?: "file"
    }
}

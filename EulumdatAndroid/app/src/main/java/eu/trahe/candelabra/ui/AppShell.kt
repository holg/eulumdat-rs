// The Android app around the shared screens: the tools from the catalogue in
// a drawer, the shared top panel (File and Project menus, appearance, units,
// observer, language, Help), the tool's screen, and the shell's part of every
// effect (file dialogs, saving and sharing, reports, the clipboard, kept
// values). No tool is written here: they are all shared screens.
package eu.trahe.candelabra.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import androidx.lifecycle.lifecycleScope
import eu.trahe.eulumdat.ui.theme.EulumdatTheme
import java.io.File
import java.text.DecimalFormatSymbols
import java.time.LocalDate
import java.util.Locale
import kotlinx.coroutines.launch
import org.json.JSONObject
import uniffi.candelabra.GlobeSession
import uniffi.candelabra.RaySession
import uniffi.candelabra.LightSceneSession
import uniffi.candelabra.appSetLanguage
import uniffi.candelabra.appUseProjectFolder
import uniffi.candelabra.openScreen
import uniffi.candelabra.screenCatalog

/** The languages the app speaks (`Env::new(lang)`). */
private val LANGUAGES = setOf("en", "de", "fr", "es", "it", "ru", "pt-BR", "zh")

/** What this shell can do beyond the screens (`Env::caps`): the Light scene is drawn by it. */
val SHELL_CAPS = listOf("light_scene", "globe", "place_picker", "tm25")

/** The tools the shell draws itself (not shared screens). */
const val LIGHT_SCENE = "light-scene"
const val GLOBE = "globe"
const val TM25 = "tm25"

/** One tool of the catalogue. */
/** A tool of the catalogue; `locked`: its saving and reports are Pro and Pro is not bought. */
data class Tool(val route: String, val title: String, val icon: String, val group: String, val about: String, val locked: Boolean = false)

/** The shell's part of the effects; made by the activity (its file dialogs must be registered at its start). */
class Services(private val activity: ComponentActivity) {
    private val prefs = activity.getSharedPreferences("candelabra.kept", Context.MODE_PRIVATE)
    private var pickFor: Pair<ScreenStore, String>? = null
    private var toSave: Pair<ByteArray, ((Boolean) -> Unit)?>? = null

    private val pickLauncher = activity.registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        val target = pickFor
        pickFor = null
        if (target != null) for (uri in uris) target.first.picked(target.second, uri)
    }
    private val saveLauncher = activity.registerForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri: Uri? ->
        val (bytes, done) = toSave ?: return@registerForActivityResult
        toSave = null
        val ok = uri != null && try {
            activity.contentResolver.openOutputStream(uri)?.use { it.write(bytes) } != null
        } catch (e: Exception) { false }
        done?.invoke(ok)
    }

    /** Where the shell goes for a `navigate` effect; set by the app. */
    var navigate: (String, String) -> Unit = { _, _ -> }
    /** Appearance and language asked by the top panel. */
    var setTheme: (String) -> Unit = {}
    var setLanguage: (String) -> Unit = {}
    /** Intents that are the app's (the Light scene's hand-overs): true when taken. */
    var onIntent: (ScreenStore, ShellEffect) -> Boolean = { _, _ -> false }

    /** The values kept between runs (the `store` effect). */
    val kept: Map<String, String> get() = prefs.all.mapNotNull { (k, v) -> (v as? String)?.let { k to it } }.toMap()

    val picker = FilePicker { store, node, accept, multiple ->
        pickFor = store to node
        pickLauncher.launch(mimeTypes(accept))
    }

    fun handle(store: ScreenStore, effect: ShellEffect) {
        val f = effect.fields
        when (effect.fx) {
            "open_file" -> {
                pickFor = store to f.str("node").ifEmpty { "root" }
                pickLauncher.launch(mimeTypes(f.strings("accept")))
            }
            "save_file" -> {
                val bytes = savedBytes(store, f.str("resource"), f.str("mime")) ?: return toast("✕")
                save(f.str("name"), bytes)
            }
            "share" -> {
                val bytes = store.bytes(f.str("resource")) ?: return
                share(f.str("name"), f.str("mime"), bytes)
            }
            "report" -> report(store, effect)
            "copy_text" -> {
                val clip = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                clip.setPrimaryClip(ClipData.newPlainText("Candelabra", f.str("text")))
            }
            "open_url" -> try {
                activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(f.str("url"))))
            } catch (e: Exception) { toast(f.str("url")) }
            "toast" -> toast(f.str("text"))
            "store" -> prefs.edit().apply {
                if (f.has("value") && !f.isNull("value")) putString(f.str("key"), f.str("value")) else remove(f.str("key"))
            }.apply()
            "navigate" -> {
                val link = f.arr("link").let { a ->
                    (0 until a.length()).mapNotNull { a.optJSONArray(it) }
                        .joinToString("&") { "${it.optString(0)}=${it.optString(1)}" }
                }
                navigate(f.str("route"), link)
            }
            "intent" -> if (!onIntent(store, effect)) when (effect.intent) {
                "set_theme" -> setTheme((effect.arg as? JSONObject)?.str("theme") ?: "")
                "set_language" -> setLanguage((effect.arg as? JSONObject)?.str("lang") ?: "en")
                else -> {}
            }
            // the address bar of the web: nothing here
            "set_link" -> {}
        }
    }

    /** A resource's bytes to save: a picture drawn as SVG saved as PNG when asked so. */
    private fun savedBytes(store: ScreenStore, resource: String, mime: String): ByteArray? {
        if (mime == "image/png") {
            try { return store.session.picturePng(resource, 2f) } catch (e: Exception) { /* not an SVG: its bytes */ }
        }
        return store.bytes(resource)
    }

    private fun save(name: String, bytes: ByteArray, done: ((Boolean) -> Unit)? = null) {
        toSave = bytes to done
        saveLauncher.launch(name)
    }

    private fun share(name: String, mime: String, bytes: ByteArray) {
        val dir = File(activity.cacheDir, "shared").apply { mkdirs() }
        val file = File(dir, name.ifEmpty { "file" })
        file.writeBytes(bytes)
        val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.files", file)
        val send = Intent(Intent.ACTION_SEND).apply {
            type = mime.ifEmpty { "application/octet-stream" }
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        activity.startActivity(Intent.createChooser(send, name))
    }

    /** A PDF made from the Typst source (in Rust, beside the UI); the screen is told when it is done. */
    private fun report(store: ScreenStore, effect: ShellEffect) {
        val f = effect.fields
        activity.lifecycleScope.launch {
            var failure = ""
            val pdf = try {
                store.session.startReport(f.str("typst")).wait().bytes
            } catch (e: Exception) { failure = e.message ?: "$e"; null }
            UIReply.decode(store.session.reportDone(pdf != null, failure))?.let(store::apply)
            if (pdf != null) save(f.str("name"), pdf)
        }
    }

    fun toast(text: String) = Toast.makeText(activity, text, Toast.LENGTH_LONG).show()

    private fun mimeTypes(accept: List<String>): Array<String> {
        // (extensions have no dependable media types here: everything, the screen checks)
        val types = accept.filter { it.contains('/') }
        return if (types.isEmpty() || accept.any { it.startsWith(".") }) arrayOf("*/*") else types.toTypedArray()
    }
}

/** The environment a screen opens in (`docs/ui-protocol.md`). */
fun envJson(lang: String, dark: Boolean, kept: Map<String, String>, caps: List<String> = SHELL_CAPS): String {
    val o = JSONObject()
    o.put("lang", lang)
    o.put("dark", dark)
    o.put("compact", true)
    o.put("decimal_comma", DecimalFormatSymbols.getInstance(Locale.getDefault()).decimalSeparator == ',')
    o.put("today", LocalDate.now().toString())
    o.put("caps", org.json.JSONArray(caps))
    o.put("stored", JSONObject(kept))
    return o.toString()
}

/** The system's language as one the app speaks. */
fun systemLanguage(): String {
    val l = Locale.getDefault()
    return when {
        l.language == "pt" -> "pt-BR"
        l.language == "zh" -> "zh"
        l.language in LANGUAGES -> l.language
        else -> "en"
    }
}

/**
 * What the app shows and keeps: each tool's screen (made when it is first
 * shown, kept while the app runs, as the Mac and desktop shells do), the
 * tools the shell draws itself (the Light scene, the globe), where Back goes,
 * the tool that asked the globe for a place.
 */
class AppState(private val activity: ComponentActivity, private val services: Services, start: String) {
    var route by mutableStateOf(start)
        private set
    /** The environment screens are opened with (set by the app on every change). */
    var env = ""
        private set
    private val history = mutableStateListOf<String>()
    val canGoBack: Boolean get() = history.isNotEmpty()
    private val stores = mutableMapOf<String, ScreenStore>()
    /** Links waiting for their tool's screen to be made. */
    private val links = mutableMapOf<String, String>()
    var lightScene by mutableStateOf<LightSceneParts?>(null)
        private set
    private var pendingPlan: String? = null
    var globe by mutableStateOf<GlobeParts?>(null)
        private set
    var tm25 by mutableStateOf<Tm25Parts?>(null)
        private set
    /** The tool that asked the globe for a place: its route, its screen, its title. */
    private var asker: Triple<String, ScreenStore, String>? = null
    /** A tool's title (the catalogue's), for the globe's "for …". */
    var titleOf: (String) -> String = { it }
    /** The shop for Candelabra Pro (none: everything is open). */
    var shop: ProShop? = null

    /** The shop's price or what is bought changed: the Pro screen is told (the capability goes with the environment). */
    fun proChanged() {
        val shop = shop ?: return
        val pro = stores["pro"] ?: return
        if (shop.price.isNotEmpty()) pro.tell("pro", JSONObject().put("price", shop.price))
        if (shop.bought) pro.tell("pro", JSONObject().put("bought", true))
    }

    /** Buy or restore Pro, as the Pro screen asked. */
    private fun shopping(store: ScreenStore, restore: Boolean) {
        val shop = shop ?: return
        val done = { error: String? ->
            if (shop.bought) store.tell("pro", JSONObject().put("bought", true))
            else store.tell("pro", JSONObject().put("busy", false).put("error", error ?: ""))
        }
        if (restore) shop.restore(done) else shop.buy(activity, done)
    }

    /** Show a tool; a link makes its screen anew in that state. */
    fun go(to: String, link: String = "") {
        if (link.isNotEmpty()) {
            links[to] = link
            when (to) {
                LIGHT_SCENE -> lightScene?.close().also { lightScene = null }
                GLOBE -> globe?.close().also { globe = null }
                TM25 -> tm25?.close().also { tm25 = null }
                else -> stores.remove(to)?.close()
            }
        }
        if (to == route) return
        history.add(route)
        if (history.size > 50) history.removeAt(0)
        route = to
    }

    fun back() {
        if (history.isNotEmpty()) route = history.removeAt(history.lastIndex)
    }

    fun setEnv(next: String) {
        if (next == env) return
        val first = env.isEmpty()
        env = next
        if (first) return
        stores.values.forEach { it.setEnv(next) }
        lightScene?.panel?.setEnv(next)
        globe?.panel?.setEnv(next)
        tm25?.panel?.setEnv(next)
    }

    private fun watched(store: ScreenStore) = store.also { s ->
        s.onEffect = EffectHandler { st, e -> services.handle(st, e) }
    }

    /** A tool's screen (made when first asked for); null when the route is no screen of the library. */
    fun store(of: String): ScreenStore? = stores[of] ?: try {
        watched(ScreenStore(openScreen(of, env, links.remove(of) ?: ""), activity)).also { made ->
            stores[of] = made
            // the Pro screen: the shop's price
            if (of == "pro") shop?.price?.takeIf { it.isNotEmpty() }?.let { made.tell("pro", JSONObject().put("price", it)) }
        }
    } catch (e: Exception) {
        null
    }

    /** The Light scene: made when first shown (with a designer's plan when one asked), kept while the app runs. */
    fun lightSceneParts(): LightSceneParts? {
        lightScene?.let { open ->
            open.session.useAppLuminaire()
            return open
        }
        return try {
            val session = LightSceneSession()
            session.useAppLuminaire()
            val link = links.remove(LIGHT_SCENE) ?: ""
            if (link.isNotEmpty()) session.applyLink(link)
            // phone GPUs differ a lot: Balanced at start, as the web (after the link: a scene in it
            // brings that scene's own settings), unless the link names a quality
            if (!link.contains("quality=")) session.setQuality("balanced")
            pendingPlan?.let { session.setPlan(it) }
            pendingPlan = null
            LightSceneParts(session, watched(ScreenStore(session.panel(env), activity))).also { lightScene = it }
        } catch (e: Exception) {
            null
        }
    }

    /** The TM-25 rays and their panel (it reads the ray file; the view draws what it read). */
    fun tm25Parts(): Tm25Parts? {
        tm25?.let { return it }
        return try {
            val session = RaySession()
            val panel = session.panel(env)
            Tm25Parts(session, watched(ScreenStore(panel, activity))).also { tm25 = it }
        } catch (e: Exception) {
            null
        }
    }

    /** The globe: for itself, or to pick a place for the tool that asked. */
    fun globeParts(): GlobeParts? {
        globe?.let { return it }
        return try {
            val session = GlobeSession()
            val panel = session.panel(env, asker?.third, links.remove(GLOBE) ?: "")
            GlobeParts(session, watched(ScreenStore(panel, activity))).also { globe = it }
        } catch (e: Exception) {
            null
        }
    }

    /** Intents that are the app's: true when taken. */
    fun intent(store: ScreenStore, effect: ShellEffect): Boolean {
        val arg = effect.fields.opt("arg")
        when (effect.intent) {
            // a designer's design in the Light scene
            "open_light_scene", "open_floor_scene" -> {
                val plan = try { store.session.scenePlan(effect.intent, arg?.toString() ?: "null") } catch (e: Exception) { null }
                if (plan != null) {
                    pendingPlan = plan
                    lightScene?.close()
                    lightScene = null
                    go(LIGHT_SCENE)
                }
            }
            "back_to_designer" -> go(when (arg?.toString()) { "street" -> "street"; "outdoor" -> "outdoor"; else -> "interior" })
            // a tool asks for a place: the globe picks it (the tool stays as it is)
            "pick_place", "pick_site" -> {
                val from = if (store === lightScene?.panel) LIGHT_SCENE else route
                asker = Triple(from, store, titleOf(from))
                globe?.close()
                globe = null
                go(GLOBE)
            }
            "globe_use" -> backWith((arg as? JSONObject)?.optJSONObject("place"))
            "globe_cancel" -> backWith(null)
            "buy_pro" -> shopping(store, restore = false)
            "restore_pro" -> shopping(store, restore = true)
            else -> return false
        }
        return true
    }

    /** Back to the tool that asked the globe, with the place when one was chosen. */
    private fun backWith(place: JSONObject?) {
        val (from, store, _) = asker ?: return
        asker = null
        globe?.close()
        globe = null
        if (place != null) store.tell("place", place)
        go(from)
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalComposeUiApi::class)
@Composable
fun CandelabraApp(activity: ComponentActivity, services: Services, systemDark: Boolean, asked: Pair<String, String>? = null, shop: ProShop? = null) {
    val kept = remember { services.kept }
    var lang by remember { mutableStateOf(kept["language"]?.takeIf { it in LANGUAGES } ?: systemLanguage()) }
    var theme by remember { mutableStateOf(kept["theme"] ?: "") }
    val dark = when (theme) { "dark" -> true; "light" -> false; else -> systemDark }
    // (the shop's state is Compose state: bought or refunded, every screen gets the new capabilities)
    val caps = SHELL_CAPS + (shop?.caps() ?: emptyList())
    val env = envJson(lang, dark, services.kept, caps)
    val app = remember { AppState(activity, services, if (kept["welcome_at_start"] == "0") "overview" else "welcome") }
    app.shop = shop
    app.setEnv(env)
    LaunchedEffect(shop?.price, shop?.bought) { app.proChanged() }
    // the projects are kept in the app's folder
    LaunchedEffect(Unit) {
        appUseProjectFolder(File(activity.filesDir, "projects").absolutePath, lang)
    }
    LaunchedEffect(lang) { appSetLanguage(lang) }
    val catalog = remember(lang, caps) {
        try { JSONObject(screenCatalog(envJson(lang, dark, emptyMap(), caps), false)) } catch (e: Exception) { JSONObject() }
    }
    val tools = remember(catalog) {
        catalog.arr("tools").objects().map { Tool(it.str("route"), it.str("title"), it.str("icon"), it.str("group"), it.str("about"), it.optBoolean("locked")) }
    }
    val groups = remember(catalog) { catalog.arr("groups").objects().map { it.str("id") to it.str("title") } }
    app.titleOf = { r -> tools.firstOrNull { it.route == r }?.title ?: r }
    services.navigate = { r, l -> app.go(r, l) }
    services.onIntent = { store, effect -> app.intent(store, effect) }
    services.setTheme = { theme = it }
    services.setLanguage = { if (it in LANGUAGES) lang = it }
    // a screen asked for by the intent (`--es route … --es link …`)
    LaunchedEffect(asked) { asked?.let { (r, l) -> app.go(r, l) } }
    BackHandler(enabled = app.canGoBack) { app.back() }

    EulumdatTheme(darkTheme = dark, dynamicColor = false) {
        val drawer = rememberDrawerState(DrawerValue.Closed)
        val scope = rememberCoroutineScope()
        CompositionLocalProvider(LocalFilePicker provides services.picker) {
            ModalNavigationDrawer(
                drawerState = drawer,
                drawerContent = {
                    ModalDrawerSheet {
                        Column(Modifier.verticalScroll(rememberScrollState()).padding(8.dp)) {
                            Text("Candelabra", style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(12.dp))
                            for ((gid, gtitle) in groups) {
                                val of = tools.filter { it.group == gid }
                                if (of.isEmpty()) continue
                                Text(gtitle, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier.padding(start = 12.dp, top = 12.dp, bottom = 4.dp))
                                for (t in of) {
                                    NavigationDrawerItem(
                                        label = { Text(if (t.locked) "${t.icon} ${t.title} · Pro" else "${t.icon} ${t.title}") },
                                        selected = t.route == app.route,
                                        onClick = { app.go(t.route); scope.launch { drawer.close() } },
                                    )
                                }
                            }
                        }
                    }
                },
            ) {
                // (node ids as resource ids: uiautomator and scripted checks find them)
                Surface(Modifier.fillMaxSize().semantics { testTagsAsResourceId = true }, color = MaterialTheme.colorScheme.background) {
                    // (Android 15 draws apps under the status and navigation bars: keep clear of them)
                    Column(Modifier.fillMaxSize().safeDrawingPadding()) {
                        // the top panel: the drawer, then the shared panel's menus
                        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 4.dp)) {
                            TextButton(onClick = { scope.launch { drawer.open() } }) { Text("☰") }
                            app.store("app-bar")?.let { bar -> Row { NodeView(bar, bar.rootId) } }
                        }
                        Box(Modifier.weight(1f)) {
                            when (val route = app.route) {
                                LIGHT_SCENE -> app.lightSceneParts()?.let { LightSceneTool(it) } ?: NotHere(route)
                                GLOBE -> app.globeParts()?.let { GlobeTool(it) } ?: NotHere(route)
                                TM25 -> app.tm25Parts()?.let { Tm25Tool(it) } ?: NotHere(route)
                                // (each tool's own scroll position: a screen per route)
                                else -> app.store(route)?.let { store -> key(route) { ScreenView(store) } } ?: NotHere(route)
                            }
                        }
                    }
                }
            }
        }
    }
}

/** A route this build cannot show. */
@Composable
private fun NotHere(route: String) {
    Text("“$route”: not on this device", modifier = Modifier.padding(16.dp))
}

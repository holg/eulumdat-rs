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
import uniffi.candelabra.LightSceneSession
import uniffi.candelabra.appSetLanguage
import uniffi.candelabra.appUseProjectFolder
import uniffi.candelabra.openScreen
import uniffi.candelabra.screenCatalog

/** The languages the app speaks (`Env::new(lang)`). */
private val LANGUAGES = setOf("en", "de", "fr", "es", "it", "ru", "pt-BR", "zh")

/** What this shell can do beyond the screens (`Env::caps`): the Light scene is drawn by it. */
val SHELL_CAPS = listOf("light_scene")

/** The tools the shell draws itself (not shared screens). */
const val LIGHT_SCENE = "light-scene"

/** One tool of the catalogue. */
data class Tool(val route: String, val title: String, val icon: String, val group: String, val about: String)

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

@OptIn(ExperimentalMaterial3Api::class, ExperimentalComposeUiApi::class)
@Composable
fun CandelabraApp(activity: ComponentActivity, services: Services, systemDark: Boolean, asked: Pair<String, String>? = null) {
    val kept = remember { services.kept }
    var lang by remember { mutableStateOf(kept["language"]?.takeIf { it in LANGUAGES } ?: systemLanguage()) }
    var theme by remember { mutableStateOf(kept["theme"] ?: "") }
    val dark = when (theme) { "dark" -> true; "light" -> false; else -> systemDark }
    val env = envJson(lang, dark, services.kept)
    // the projects are kept in the app's folder
    LaunchedEffect(Unit) {
        appUseProjectFolder(File(activity.filesDir, "projects").absolutePath, lang)
    }
    LaunchedEffect(lang) { appSetLanguage(lang) }
    val catalog = remember(lang) {
        try { JSONObject(screenCatalog(envJson(lang, dark, emptyMap()), false)) } catch (e: Exception) { JSONObject() }
    }
    val tools = remember(catalog) {
        catalog.arr("tools").objects().map { Tool(it.str("route"), it.str("title"), it.str("icon"), it.str("group"), it.str("about")) }
    }
    val groups = remember(catalog) { catalog.arr("groups").objects().map { it.str("id") to it.str("title") } }
    val startRoute = if (kept["welcome_at_start"] == "0") "overview" else "welcome"
    var route by remember { mutableStateOf(startRoute) }
    var link by remember { mutableStateOf("") }
    // where the back gesture goes
    val history = remember { mutableStateListOf<Pair<String, String>>() }
    fun go(r: String, l: String) {
        if (r == route && l == link) return
        history.add(route to link)
        if (history.size > 50) history.removeAt(0)
        route = r
        link = l
    }
    services.navigate = { r, l -> go(r, l) }
    // a screen asked for by the intent (`--es route … --es link …`)
    LaunchedEffect(asked) { asked?.let { (r, l) -> go(r, l) } }
    BackHandler(enabled = history.isNotEmpty()) {
        val (r, l) = history.removeAt(history.lastIndex)
        route = r
        link = l
    }
    services.setTheme = { theme = it }
    services.setLanguage = { if (it in LANGUAGES) lang = it }
    // the Light scene: made when first shown (with a designer's plan when one asked), kept while the app runs
    var lightScene by remember { mutableStateOf<LightSceneParts?>(null) }
    var pendingPlan by remember { mutableStateOf<String?>(null) }
    fun lightSceneParts(): LightSceneParts? {
        lightScene?.let { open ->
            open.session.useAppLuminaire()
            return open
        }
        return try {
            val session = LightSceneSession()
            session.useAppLuminaire()
            val asked = if (route == LIGHT_SCENE) link else ""
            if (asked.isNotEmpty()) session.applyLink(asked)
            // phone GPUs differ a lot: Balanced at start, as the web (after the link: a scene in it
            // brings that scene's own settings), unless the link names a quality
            if (!asked.contains("quality=")) session.setQuality("balanced")
            pendingPlan?.let { session.setPlan(it) }
            pendingPlan = null
            val panel = ScreenStore(session.panel(env), activity)
            panel.onEffect = EffectHandler { s, e -> services.handle(s, e) }
            LightSceneParts(session, panel).also { lightScene = it }
        } catch (e: Exception) {
            null
        }
    }
    services.onIntent = { store, effect ->
        when (effect.intent) {
            // a designer's design in the Light scene
            "open_light_scene", "open_floor_scene" -> {
                val arg = effect.fields.opt("arg")?.toString() ?: "null"
                val plan = try { store.session.scenePlan(effect.intent, arg) } catch (e: Exception) { null }
                if (plan != null) {
                    pendingPlan = plan
                    lightScene?.panel?.close()
                    lightScene = null
                    go(LIGHT_SCENE, "")
                }
                true
            }
            "back_to_designer" -> {
                go(when (effect.fields.opt("arg")?.toString()) { "street" -> "street"; "outdoor" -> "outdoor"; else -> "interior" }, "")
                true
            }
            else -> false
        }
    }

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
                                        label = { Text("${t.icon} ${t.title}") },
                                        selected = t.route == route,
                                        onClick = { go(t.route, ""); scope.launch { drawer.close() } },
                                    )
                                }
                            }
                        }
                    }
                },
            ) {
                // (node ids as resource ids: uiautomator and scripted checks find them)
                Surface(Modifier.fillMaxSize().semantics { testTagsAsResourceId = true }, color = MaterialTheme.colorScheme.background) {
                    Column(Modifier.fillMaxSize()) {
                        // the top panel: the drawer, then the shared panel's menus
                        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 4.dp)) {
                            TextButton(onClick = { scope.launch { drawer.open() } }) { Text("☰") }
                            HostedScreen("app-bar", "", env, services, scroll = false)
                        }
                        if (route == LIGHT_SCENE) {
                            val parts = lightSceneParts()
                            Box(Modifier.weight(1f)) {
                                if (parts != null) {
                                    LaunchedEffect(env) { parts.panel.setEnv(env) }
                                    LightSceneTool(parts)
                                } else {
                                    Text("The Light scene could not start on this device.", modifier = Modifier.padding(16.dp))
                                }
                            }
                        } else {
                            HostedScreen(route, link, env, services, scroll = true, modifier = Modifier.weight(1f))
                        }
                    }
                }
            }
        }
    }
}

/** A screen by route, made again when the route or the link changes; another language or appearance goes to it. */
@Composable
fun HostedScreen(route: String, link: String, env: String, services: Services, scroll: Boolean, modifier: Modifier = Modifier) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val store = remember(route, link) {
        try { ScreenStore(openScreen(route, env, link), context) } catch (e: Exception) { null }
    }
    DisposableEffect(store) { onDispose { store?.close() } }
    if (store == null) {
        Text("“$route”: not on this device", modifier = Modifier.padding(16.dp))
        return
    }
    store.onEffect = EffectHandler { s, e -> services.handle(s, e) }
    LaunchedEffect(env) { store.setEnv(env) }
    if (scroll) {
        ScreenView(store, modifier)
    } else {
        Row(modifier) { NodeView(store, store.rootId) }
    }
}

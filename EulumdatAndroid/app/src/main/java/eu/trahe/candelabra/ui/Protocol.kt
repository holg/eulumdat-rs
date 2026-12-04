// The protocol of shared screens (Rust: eulumdat_app::ui, docs/ui-protocol.md)
// as Kotlin values. A screen is a flat table of nodes addressed by id; a reply
// from the session carries the nodes that changed. Nothing here knows a tool.
package eu.trahe.candelabra.ui

import org.json.JSONArray
import org.json.JSONObject

/** The protocol this renderer is written for: the library's `screenProtocol()` must say the same. */
const val RENDERER_PROTOCOL: Int = 1

/** The node kinds of protocol v1 (`unknown`: a newer kind, drawn as nothing). */
enum class NodeKind(val wire: String) {
    Screen("screen"), Split("split"), Section("section"), Stack("stack"), Tabs("tabs"),
    ListKind("list"), Divider("divider"),
    Number("number"), Choice("choice"), Toggle("toggle"), Text("text"), TextArea("text_area"),
    Button("button"), FilePick("file_pick"),
    Label("label"), Value("value"), Notice("notice"), Progress("progress"), Table("table"),
    Card("card"), Document("document"),
    Graphic("graphic"), Viewport("viewport"),
    Dialog("dialog"),
    Unknown("");

    companion object {
        private val byWire = entries.associateBy { it.wire }
        fun of(wire: String): NodeKind = byWire[wire]?.takeIf { it != Unknown } ?: Unknown
    }
}

enum class Tone { Normal, Muted, Accent, Good, Warning, Error;
    companion object {
        fun of(s: String): Tone = when (s) {
            "muted" -> Muted; "accent" -> Accent; "good" -> Good
            "warning" -> Warning; "error" -> Error; else -> Normal
        }
    }
}

// ---- reading JSON the way the protocol writes it (defaults left out)

fun JSONObject.str(key: String): String = if (has(key) && !isNull(key)) optString(key, "") else ""
fun JSONObject.bool(key: String, default: Boolean = false): Boolean =
    if (has(key) && !isNull(key)) optBoolean(key, default) else default
fun JSONObject.num(key: String): Double? =
    if (has(key) && !isNull(key)) optDouble(key).takeIf { !it.isNaN() } else null
fun JSONObject.obj(key: String): JSONObject = optJSONObject(key) ?: JSONObject()
fun JSONObject.arr(key: String): JSONArray = optJSONArray(key) ?: JSONArray()
fun JSONObject.strings(key: String): List<String> {
    val a = arr(key)
    return (0 until a.length()).mapNotNull { a.optString(it, null) }
}
fun JSONArray.objects(): List<JSONObject> = (0 until length()).mapNotNull { optJSONObject(it) }

/** A count or a revision (at most 53 bits: exact as a JSON number). */
fun JSONObject.count(key: String): Long = num(key)?.takeIf { it >= 0 }?.toLong() ?: 0L

/** One option of a choice, a tab bar or a menu. */
data class UIOption(
    val key: String, val label: String, val group: String,
    val icon: String, val color: String, val enabled: Boolean,
) {
    constructor(j: JSONObject) : this(
        j.str("key"), j.str("label"), j.str("group"), j.str("icon"), j.str("color"),
        j.bool("enabled", true),
    )
}

/** A small button of a screen, a notice or a dialog. */
data class UIAction(val id: String, val title: String, val icon: String, val enabled: Boolean, val style: String) {
    constructor(j: JSONObject) : this(j.str("id"), j.str("title"), j.str("icon"), j.bool("enabled", true), j.str("style"))
}

/** A resource as a node names it: fetched again when `rev` changes. */
data class ResRef(val id: String, val rev: Long) {
    companion object {
        fun of(j: JSONObject?): ResRef? {
            if (j == null) return null
            val id = j.str("id").ifEmpty { return null }
            return ResRef(id, j.count("rev"))
        }
    }
}

/** One node of a screen. Equality is by its JSON text: a patch that sends the same node changes nothing. */
class UINode(val json: String, j: JSONObject) {
    val id: String = j.str("id")
    val kindName: String = j.str("k")
    val kind: NodeKind = NodeKind.of(kindName)
    /** The kind's own properties. */
    val p: JSONObject = j.obj("p")
    val children: List<String> = j.strings("c")
    val label: String = j.str("label")
    val help: String = j.str("help")
    val enabled: Boolean = j.bool("enabled", true)
    val tone: Tone = Tone.of(j.str("tone"))
    val facts: Map<String, String> = j.optJSONObject("facts")?.let { f ->
        f.keys().asSequence().associateWith { f.optString(it) }
    } ?: emptyMap()
    val hook: String = j.str("hook")

    val options: List<UIOption> get() = p.arr("options").objects().map(::UIOption)
    val actions: List<UIAction> get() = p.arr("actions").objects().map(::UIAction)
    val menu: List<UIOption> get() = p.arr("menu").objects().map(::UIOption)

    override fun equals(other: Any?): Boolean = other is UINode && other.json == json
    override fun hashCode(): Int = json.hashCode()

    companion object {
        /** A node as it is sent; null without an id or a kind. */
        fun of(j: JSONObject): UINode? =
            if (j.str("id").isEmpty() || j.str("k").isEmpty()) null else UINode(j.toString(), j)
    }
}

/** The nodes that changed from one revision of a screen to the next. */
class UIPatch(j: JSONObject) {
    val rev: Long = j.count("rev")
    val ack: Long = j.count("ack")
    val root: String = j.str("root").ifEmpty { "root" }
    val changed: List<UINode> = j.arr("changed").objects().mapNotNull(UINode::of)
    val removed: List<String> = j.strings("removed")
}

/** What a screen asks its shell to do (`fx` says what; the rest as sent). */
class ShellEffect(val fields: JSONObject) {
    val fx: String = fields.str("fx")
    /** An intent's name (`fx == "intent"`), else "". */
    val intent: String get() = if (fx == "intent") fields.str("name") else ""
    val arg: Any? get() = if (fields.has("arg")) fields.opt("arg") else null
    override fun toString(): String = fields.toString()
}

/** What the session answers: the changes and the effects. */
class UIReply(val patch: UIPatch, val effects: List<ShellEffect>) {
    companion object {
        /** A reply as the session writes it; null when it is no JSON object with a patch. */
        fun decode(text: String?): UIReply? {
            if (text.isNullOrEmpty()) return null
            return try {
                val j = JSONObject(text)
                val patch = j.optJSONObject("patch") ?: return null
                UIReply(UIPatch(patch), j.arr("effects").objects().map(::ShellEffect))
            } catch (e: Exception) {
                null
            }
        }
    }
}

/** Events for the screen, as JSON text. */
object UIEvent {
    fun json(fields: Map<String, Any?>): String {
        val o = JSONObject()
        for ((k, v) in fields) {
            o.put(k, when (v) {
                null -> JSONObject.NULL
                is List<*> -> JSONArray(v)
                is Map<*, *> -> JSONObject(v)
                else -> v
            })
        }
        return o.toString()
    }

    /** A control's new value (`live`: more will follow). */
    fun change(seq: Long, node: String, value: Any?, live: Boolean = false): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "change", "value" to value, "phase" to if (live) "live" else "commit"))

    /** A button, a card, an action or a menu item (`item`). */
    fun press(seq: Long, node: String, item: String = ""): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "press", "item" to item))

    fun open(seq: Long, node: String, open: Boolean): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "open", "open" to open))

    fun select(seq: Long, node: String, keys: List<String>): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "select", "keys" to keys))

    fun sort(seq: Long, node: String, column: String, descending: Boolean): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "sort", "column" to column, "descending" to descending))

    fun dismiss(seq: Long, node: String): String = json(mapOf("seq" to seq, "node" to node, "e" to "dismiss"))

    /** A cell of an editable column was changed: what was typed. */
    fun cell(seq: Long, node: String, row: String, column: String, value: String): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "cell", "row" to row, "column" to column, "value" to value))

    /** A handle grabbed, moved, let go or tapped, in the graphic's world. */
    fun handle(seq: Long, node: String, handle: String, phase: String, x: Double, y: Double): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "handle", "handle" to handle, "phase" to phase, "x" to x, "y" to y))

    /** A pointer on a graphic's empty space, in its world. */
    fun pointer(seq: Long, node: String, phase: String, x: Double, y: Double, pxPerUnit: Double): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "pointer", "phase" to phase, "x" to x, "y" to y,
            "px_per_unit" to pxPerUnit, "button" to 0, "mods" to 0))

    /** Where a graphic's camera stands: the world rectangle it shows. */
    fun camera(seq: Long, node: String, world: List<Double>, pxPerUnit: Double): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "camera", "world" to world, "px_per_unit" to pxPerUnit))

    /** A file picked or dropped: its bytes are asked for by the token. */
    fun file(seq: Long, node: String, token: String, name: String, size: Long): String =
        json(mapOf("seq" to seq, "node" to node, "e" to "file", "token" to token, "name" to name, "size" to size))

    /** From the shell to the screen itself (`data` to its root). */
    fun data(seq: Long, name: String, data: Any?): String =
        json(mapOf("seq" to seq, "node" to "root", "e" to "data", "name" to name, "data" to data))
}

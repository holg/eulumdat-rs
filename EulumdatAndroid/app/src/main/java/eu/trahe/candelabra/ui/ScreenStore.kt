// A running screen as Compose sees it: one state entry per node, so a reply
// from the session recomposes only the views of the nodes it names.
package eu.trahe.candelabra.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import java.nio.ByteBuffer
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicReference
import uniffi.candelabra.ScreenSession
import uniffi.candelabra.SessionObserver
import uniffi.candelabra.remoteGeneration

/** What the shell does for the effects a screen asks for (save, share, a file dialog, a report …). */
fun interface EffectHandler {
    fun handle(store: ScreenStore, effect: ShellEffect)
}

/** A picture made of a resource at a size. */
private data class ImageKey(val id: String, val rev: Long, val width: Int, val height: Int, val ink: Int)

/** An event that waits for its turn and may be replaced by a newer one of its kind (a handle's place while dragged). */
private class Slot(json: String) {
    private val json = AtomicReference<String?>(json)
    /** False when the event has gone to the screen already. */
    fun replace(newer: String): Boolean {
        while (true) {
            val now = json.get() ?: return false
            if (json.compareAndSet(now, newer)) return true
        }
    }
    fun take(): String? = json.getAndSet(null)
}

/** The screen: its nodes, the way to send events, its pictures. */
class ScreenStore(val session: ScreenSession, private val context: Context) {
    private val nodes = mutableStateMapOf<String, UINode>()
    var rootId by mutableStateOf("root")
        private set
    /** The highest event the screen has seen. */
    var ack: Long = 0L
        private set
    var rev: Long = 0L
        private set
    /** Counts pictures made (views waiting for one read it). */
    var imageGeneration by mutableIntStateOf(0)
        private set
    /** What the screen asks its shell to do (the shell's part). */
    var onEffect: EffectHandler? = null

    private var seq = 0L
    private val main = Handler(Looper.getMainLooper())
    /** Events go to the session in order, off the main thread. */
    private val queue = Executors.newSingleThreadExecutor { r -> Thread(r, "candelabra-screen").apply { isDaemon = true } }
    /** Pictures are made beside it. */
    private val drawing = Executors.newFixedThreadPool(2) { r -> Thread(r, "candelabra-draw").apply { isDaemon = true } }
    private val slots = mutableMapOf<String, Slot>()
    private val images = mutableMapOf<ImageKey, ImageBitmap?>()
    private val pictures = mutableMapOf<ResRef, ImageBitmap?>()
    /** Files the user picked, by the token the screen knows them by, and their sizes. */
    private val files = mutableMapOf<String, Uri>()
    private val sizes = mutableMapOf<String, Long>()
    private var remoteSeen = remoteGeneration()
    private var closed = false

    private val observer = object : SessionObserver {
        override fun changed() {
            queue.execute {
                val reply = session.takeChanges()
                main.post { if (!closed) UIReply.decode(reply)?.let(::apply) }
            }
        }
    }

    init {
        UIReply.decode(session.snapshot())?.let(::apply)
        session.setObserver(observer)
        tickRemote()
    }

    /** Stop listening to the session (when the screen goes away). */
    fun close() {
        closed = true
        session.setObserver(null)
    }

    /** Map tiles a picture names come after it was drawn: when some came, pictures are drawn again. */
    private fun tickRemote() {
        if (closed) return
        val now = remoteGeneration()
        if (now != remoteSeen) {
            remoteSeen = now
            images.clear()
            imageGeneration++
        }
        main.postDelayed(::tickRemote, 500)
    }

    fun node(id: String): UINode? = nodes[id]
    val nodeCount: Int get() = nodes.size
    /** The kinds this screen uses that the renderer does not know. */
    val unknownKinds: List<String> get() = nodes.values.filter { it.kind == NodeKind.Unknown }.map { it.kindName }.distinct().sorted()

    // ---- events

    private fun nextSeq(): Long = ++seq

    /** Send an event (built with the next sequence number). */
    fun send(event: (Long) -> String) {
        // what comes after this event must not overtake it
        slots.clear()
        val json = event(nextSeq())
        queue.execute {
            val reply = try { session.dispatch(json) } catch (e: Exception) { null }
            main.post { if (!closed) UIReply.decode(reply)?.let(::apply) }
        }
    }

    /** Send an event of which only the newest matters: while one of the same key waits, the new one takes its place. */
    fun sendLatest(key: String, event: (Long) -> String) {
        val json = event(nextSeq())
        slots[key]?.let { if (it.replace(json)) return }
        val slot = Slot(json)
        slots[key] = slot
        queue.execute {
            val taken = slot.take() ?: return@execute
            val reply = try { session.dispatch(taken) } catch (e: Exception) { null }
            main.post {
                if (slots[key] === slot) slots.remove(key)
                if (!closed) UIReply.decode(reply)?.let(::apply)
            }
        }
    }

    fun change(node: String, value: Any?, live: Boolean = false) = send { UIEvent.change(it, node, value, live) }
    fun press(node: String, item: String = "") = send { UIEvent.press(it, node, item) }

    /** Something from the shell for the screen itself (a `data` event to its root). */
    fun tell(name: String, data: Any?) = send { UIEvent.data(it, name, data) }

    /** Another language or appearance. */
    fun setEnv(env: String) {
        queue.execute {
            val reply = try { session.setEnv(env) } catch (e: Exception) { null }
            main.post { if (!closed) UIReply.decode(reply)?.let(::apply) }
        }
    }

    fun apply(reply: UIReply) {
        val patch = reply.patch
        rootId = patch.root
        ack = maxOf(ack, patch.ack)
        rev = maxOf(rev, patch.rev)
        for (node in patch.changed) {
            if (nodes[node.id] != node) nodes[node.id] = node
        }
        for (id in patch.removed) nodes.remove(id)
        for (effect in reply.effects) {
            if (!answer(effect)) onEffect?.handle(this, effect)
        }
    }

    // ---- files

    /** A file the user picked: the screen is told its name and size and a token; its bytes go when it asks. */
    fun picked(node: String, uri: Uri) {
        val token = uri.toString()
        files[token] = uri
        var name = uri.lastPathSegment ?: "file"
        var size = 0L
        context.contentResolver.query(uri, null, null, null, null)?.use { c ->
            val n = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            val s = c.getColumnIndex(OpenableColumns.SIZE)
            if (c.moveToFirst()) {
                if (n >= 0) name = c.getString(n) ?: name
                if (s >= 0) size = c.getLong(s)
            }
        }
        sizes[token] = size
        send { UIEvent.file(it, node, token, name, size) }
    }

    /** Bytes for the screen (`file:<token>` for a picked file, the id of a fetch; empty: they could not be had). */
    fun give(name: String, bytes: ByteArray) {
        queue.execute {
            val reply = session.give(name, bytes)
            main.post { if (!closed) UIReply.decode(reply)?.let(::apply) }
        }
    }

    /** What every shell does the same way: a picked file read, one of the app's own files fetched. */
    private fun answer(effect: ShellEffect): Boolean {
        when (effect.fx) {
            "read_file" -> {
                val token = effect.fields.str("token")
                val uri = files[token] ?: Uri.parse(token)
                // the open file to Rust (it reads it, in pieces where the screen can: a ray file
                // of gigabytes never passes through the app's memory); its bytes where the
                // provider gives no descriptor
                val fd = try {
                    context.contentResolver.openFileDescriptor(uri, "r")
                } catch (e: Exception) { null }
                if (fd != null) {
                    val size = fd.statSize.takeIf { it > 0 } ?: sizes[token] ?: 0L
                    val raw = fd.detachFd()
                    queue.execute {
                        val reply = session.giveFd("file:$token", raw, size.toULong())
                        main.post { if (!closed) UIReply.decode(reply)?.let(::apply) }
                    }
                    return true
                }
                drawing.execute {
                    val bytes = try {
                        context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: ByteArray(0)
                    } catch (e: Exception) { ByteArray(0) }
                    give("file:$token", bytes)
                }
                return true
            }
            "fetch" -> {
                val id = effect.fields.str("id")
                val url = effect.fields.str("url")
                drawing.execute {
                    // (an address without a scheme is one of the app's own files: the APK's assets)
                    val bytes = if (!url.contains("://")) asset(url) else ByteArray(0)
                    give(id, bytes ?: ByteArray(0))
                }
                return true
            }
        }
        return false
    }

    /** One of the app's own files from the APK's assets; a path that leaves them is none. */
    private fun asset(path: String): ByteArray? {
        val parts = path.split("/")
        if (path.startsWith("/") || parts.any { it.isEmpty() || it == "." || it == ".." }) return null
        return try { context.assets.open(path).use { it.readBytes() } } catch (e: Exception) { null }
    }

    // ---- pictures

    /** An SVG resource drawn at `width` × `height` pixels with the theme's `ink`; null until it is made. */
    fun drawn(res: ResRef, width: Int, height: Int, ink: Int): ImageBitmap? {
        if (width <= 0 || height <= 0) return null
        val key = ImageKey(res.id, res.rev, width, height, ink)
        if (images.containsKey(key)) return images[key]
        images[key] = null
        val inkText = String.format("#%06x", ink and 0xFFFFFF)
        drawing.execute {
            val made = try {
                val rgba = session.rasterize(res.id, width.toUInt(), height.toUInt(), inkText)
                rgbaBitmap(rgba.width.toInt(), rgba.height.toInt(), rgba.pixels)
            } catch (e: Exception) { null }
            main.post {
                // (older revisions of the same resource go)
                images.keys.removeAll { it.id == res.id && it.rev != res.rev }
                images[key] = made
                imageGeneration++
            }
        }
        return null
    }

    /** A picture file resource (PNG, JPEG …) decoded; null until it is. */
    fun picture(res: ResRef): ImageBitmap? {
        if (pictures.containsKey(res)) return pictures[res]
        pictures[res] = null
        drawing.execute {
            val made = try {
                val data = session.resource(res.id)
                when {
                    data == null -> null
                    data.mime == "image/x-rgba" -> rgbaBitmap(data.width.toInt(), data.height.toInt(), data.bytes)
                    else -> BitmapFactory.decodeByteArray(data.bytes, 0, data.bytes.size)?.asImageBitmap()
                }
            } catch (e: Exception) { null }
            main.post {
                pictures.keys.removeAll { it.id == res.id && it.rev != res.rev }
                pictures[res] = made
                imageGeneration++
            }
        }
        return null
    }

    /** Whether a resource is an SVG (drawn at the size shown) or a picture file. */
    fun isSvg(res: ResRef): Boolean = try { session.resource(res.id)?.mime == "image/svg+xml" } catch (e: Exception) { false }

    /** A resource's text (SVG source, a Typst report's source, CSV …). */
    fun text(id: String): String? = try { session.resource(id)?.text } catch (e: Exception) { null }

    /** A resource's bytes (its text's bytes when it is text). */
    fun bytes(id: String): ByteArray? = try {
        session.resource(id)?.let { if (it.bytes.isNotEmpty()) it.bytes else it.text.toByteArray() }
    } catch (e: Exception) { null }

    private fun rgbaBitmap(width: Int, height: Int, pixels: ByteArray): ImageBitmap? {
        if (width <= 0 || height <= 0 || pixels.size < width * height * 4) return null
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        // (straight RGBA into ARGB_8888's RGBA byte order; the alpha is premultiplied by the decoder's convention)
        bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(premultiplied(pixels, width * height)))
        return bitmap.asImageBitmap()
    }

    private fun premultiplied(rgba: ByteArray, count: Int): ByteArray {
        val out = ByteArray(count * 4)
        for (i in 0 until count) {
            val a = rgba[i * 4 + 3].toInt() and 0xFF
            for (c in 0 until 3) {
                val v = rgba[i * 4 + c].toInt() and 0xFF
                out[i * 4 + c] = ((v * a + 127) / 255).toByte()
            }
            out[i * 4 + 3] = a.toByte()
        }
        return out
    }
}

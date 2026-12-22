// The `graphic` node: a picture in a world of its own (y down) with things
// drawn over it. The base is what stays while something moves; handles are
// hit-tested here (by distance, a finger's reach), keep their grip and send
// their place in the world. The gestures follow the web renderer's rules
// (crates/eulumdat-wasm/src/screen/graphics.rs): a press on a handle sends
// `down`, its release `up` after a drag or `tap`; on empty space a drawing
// tool (claims drag / all) gets `down`, `move`, `up`, else a press without
// movement is a `tap` (claims tap / all) and a drag pans a zoomed picture;
// two fingers pinch.
package eu.trahe.candelabra.ui

import android.graphics.Paint
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min

/** A world rectangle. */
private data class Rect4(val x: Double, val y: Double, val w: Double, val h: Double)

private fun JSONObject.rect(key: String): Rect4? {
    val a = optJSONArray(key) ?: return null
    if (a.length() < 4) return null
    return Rect4(a.optDouble(0), a.optDouble(1), a.optDouble(2), a.optDouble(3)).takeIf { it.w > 0 && it.h > 0 }
}

private fun JSONArray.point(i: Int): Pair<Double, Double>? {
    val p = optJSONArray(i) ?: return null
    return p.optDouble(0) to p.optDouble(1)
}

private fun JSONObject.at(): Pair<Double, Double>? {
    val a = optJSONArray("at") ?: return null
    return a.optDouble(0) to a.optDouble(1)
}

/** The part of the world shown and its scale (pixels per world unit). */
private class View(val vx: Double, val vy: Double, val sx: Double, val sy: Double) {
    fun screen(x: Double, y: Double) = Offset(((x - vx) * sx).toFloat(), ((y - vy) * sy).toFloat())
    fun world(o: Offset) = (vx + o.x / sx) to (vy + o.y / sy)
}

/** Two taps this close in time and place are a double tap. */
private const val DOUBLE_TAP_MS = 300L

@Composable
fun GraphicNode(store: ScreenStore, node: UINode) {
    val p = node.p
    val world = p.rect("world") ?: Rect4(0.0, 0.0, 1.0, 1.0)
    val camera = p.str("camera")
    val zoomable = camera == "zoom" || camera == "pan_zoom"
    val claims = p.str("claims")
    val overlay = p.arr("overlay").objects()
    val base = ResRef.of(p.optJSONObject("base"))
    // the page's main picture (wheel) fills the window's height; else `height` caps it
    val windowHeight = LocalConfiguration.current.screenHeightDp.dp
    val maxHeight: Dp = when {
        p.bool("wheel") -> (windowHeight - 150.dp).coerceAtLeast(240.dp)
        (p.num("height") ?: 0.0) > 0 -> p.num("height")!!.dp
        else -> Dp.Infinity
    }
    // the camera: how far zoomed and the world point at the middle
    var zoom by remember(node.id) { mutableFloatStateOf(1f) }
    var cx by remember(node.id) { mutableStateOf(world.x + world.w / 2) }
    var cy by remember(node.id) { mutableStateOf(world.y + world.h / 2) }
    // a handle being dragged: its id and where it is drawn
    var held by remember(node.id) { mutableStateOf<Triple<String, Double, Double>?>(null) }
    var lastTap by remember(node.id) { mutableStateOf(0L to Offset.Zero) }
    val ink = MaterialTheme.colorScheme.onSurface
    val accent = MaterialTheme.colorScheme.primary
    val density = LocalDensity.current

    BoxWithConstraints(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
        val aspect = (world.w / world.h).toFloat()
        val boxW = min(maxWidth, maxHeight * aspect)
        val boxH = boxW / aspect
        val widthPx = with(density) { boxW.toPx() }
        val heightPx = with(density) { boxH.toPx() }
        val vw = world.w / zoom
        val vh = world.h / zoom
        val view = View(
            (cx - vw / 2).coerceIn(world.x, maxOf(world.x, world.x + world.w - vw)),
            (cy - vh / 2).coerceIn(world.y, maxOf(world.y, world.y + world.h - vh)),
            widthPx / vw,
            heightPx / vh,
        )
        val handles = overlay.filter { it.str("op") == "handle" }
        // (what the gesture loop reads: always the latest)
        val viewNow by rememberUpdatedState(view)
        val handlesNow by rememberUpdatedState(handles)
        val claimsNow by rememberUpdatedState(claims)
        val zoomableNow by rememberUpdatedState(zoomable)
        val touchReach = with(density) { 22.dp.toPx() }
        val ringReach = with(density) { 6.dp.toPx() }

        fun hit(o: Offset, v: View): JSONObject? {
            var best: JSONObject? = null
            var bestD = Double.MAX_VALUE
            for (h in handlesNow) {
                val at = h.at() ?: continue
                val s = v.screen(at.first, at.second)
                val r = ((h.num("r") ?: 0.0).takeIf { it > 0 } ?: 6.0) * density.density
                val d = hypot((s.x - o.x).toDouble(), (s.y - o.y).toDouble())
                if (d <= max(r + ringReach, touchReach.toDouble()) && d < bestD) { best = h; bestD = d }
            }
            return best
        }
        fun tellCamera() {
            if (camera == "pan_zoom") {
                val v = viewNow
                store.sendLatest("${node.id}:camera") {
                    UIEvent.camera(it, node.id, listOf(v.vx, v.vy, widthPx / v.sx, heightPx / v.sy), v.sx)
                }
            }
        }
        /** Zoom to `to` keeping the world point under `at` (screen) where it is, then move by `pan` pixels. */
        fun zoomAround(at: Offset, to: Float, pan: Offset) {
            val v = viewNow
            val (wx, wy) = v.world(at)
            val z = to.coerceIn(1f, 16f)
            val nsx = widthPx / (world.w / z)
            val nsy = heightPx / (world.h / z)
            // the new view's corner so that (wx, wy) stays under `at`, then the pan
            val nvx = wx - at.x / nsx - pan.x / nsx
            val nvy = wy - at.y / nsy - pan.y / nsy
            zoom = z
            cx = nvx + world.w / z / 2
            cy = nvy + world.h / z / 2
        }

        Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.size(boxW, boxH)) {
            store.imageGeneration
            val baseImage = base?.let {
                if (p.str("base_kind") == "image") store.picture(it)
                else {
                    // finer when zoomed in (up to 3×), held to a texture's size
                    val k = min(zoom, 3f)
                    store.drawn(it, (widthPx * k).toInt().coerceAtMost(4096), (heightPx * k).toInt().coerceAtMost(4096), ink.toArgb())
                }
            }
            Canvas(
                Modifier.fillMaxSize().pointerInput(node.id) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        val start = down.position
                        val v0 = viewNow
                        val h = hit(start, v0)
                        val drawing = claimsNow == "drag" || claimsNow == "all"
                        var mode = when {
                            h != null -> "handle"
                            drawing -> "pointer"
                            else -> "empty"
                        }
                        var moved = false
                        var grip = 0.0 to 0.0
                        var last = start
                        val handleId = h?.str("id") ?: ""
                        val draggable = h?.bool("draggable", true) ?: false
                        if (h != null) {
                            val (px, py) = v0.world(start)
                            val at = h.at() ?: (px to py)
                            grip = (at.first - px) to (at.second - py)
                            if (draggable) held = Triple(handleId, at.first, at.second)
                            store.send { UIEvent.handle(it, node.id, handleId, "down", at.first, at.second) }
                            down.consume()
                        } else if (drawing) {
                            val (x, y) = v0.world(start)
                            store.send { UIEvent.pointer(it, node.id, "down", x, y, v0.sx) }
                            down.consume()
                        }
                        while (true) {
                            val event = awaitPointerEvent()
                            val pressed = event.changes.filter { it.pressed }
                            if (pressed.isEmpty()) {
                                last = event.changes.firstOrNull { it.id == down.id }?.position ?: last
                                break
                            }
                            if (pressed.size >= 2 && zoomableNow && mode == "empty" || mode == "pinch") {
                                if (pressed.size >= 2) {
                                    mode = "pinch"
                                    moved = true
                                    zoomAround(event.calculateCentroid(), zoom * event.calculateZoom(), event.calculatePan())
                                    event.changes.forEach { it.consume() }
                                }
                                continue
                            }
                            val change = event.changes.firstOrNull { it.id == down.id } ?: pressed.first()
                            val pos = change.position
                            last = pos
                            // (a handle or a drawing tool keeps the whole drag: the page does not scroll)
                            if (mode == "handle" || mode == "pointer") change.consume()
                            if (!moved && (pos - start).getDistance() > viewConfiguration.touchSlop) moved = true
                            if (!moved) continue
                            val v = viewNow
                            when (mode) {
                                "handle" -> if (draggable) {
                                    val (x, y) = v.world(pos)
                                    val nx = x + grip.first
                                    val ny = y + grip.second
                                    held = Triple(handleId, nx, ny)
                                    store.sendLatest("${node.id}:$handleId") { UIEvent.handle(it, node.id, handleId, "move", nx, ny) }
                                    change.consume()
                                }
                                "pointer" -> {
                                    val (x, y) = v.world(pos)
                                    store.sendLatest("${node.id}:pointer") { UIEvent.pointer(it, node.id, "move", x, y, v.sx) }
                                    change.consume()
                                }
                                // a drag pans a zoomed picture; else the page scrolls
                                "empty" -> if (zoomableNow && zoom > 1f) {
                                    zoomAround(Offset.Zero, zoom, change.position - change.previousPosition)
                                    change.consume()
                                }
                            }
                        }
                        val v = viewNow
                        val (x, y) = v.world(last)
                        when (mode) {
                            "handle" -> {
                                if (moved && draggable) {
                                    store.send { UIEvent.handle(it, node.id, handleId, "up", x + grip.first, y + grip.second) }
                                } else {
                                    store.send { UIEvent.handle(it, node.id, handleId, "tap", x, y) }
                                }
                                held = null
                            }
                            "pointer" -> store.send { UIEvent.pointer(it, node.id, "up", x, y, v.sx) }
                            "empty" -> if (!moved && (claimsNow == "tap" || claimsNow == "all")) {
                                store.send { UIEvent.pointer(it, node.id, "tap", x, y, v.sx) }
                            } else if (moved) tellCamera()
                            "pinch" -> tellCamera()
                        }
                        // two taps close together: a double tap as well (closing a drawn outline)
                        if (!moved && claimsNow.isNotEmpty() && claimsNow != "none") {
                            val now = System.currentTimeMillis()
                            val (t, at) = lastTap
                            if (now - t < DOUBLE_TAP_MS && (last - at).getDistance() < touchReach) {
                                store.send { UIEvent.pointer(it, node.id, "double_tap", x, y, v.sx) }
                                lastTap = 0L to Offset.Zero
                            } else {
                                lastTap = now to last
                            }
                        }
                    }
                },
            ) {
                // the base: the whole world
                if (baseImage != null) {
                    val tl = view.screen(world.x, world.y)
                    val br = view.screen(world.x + world.w, world.y + world.h)
                    drawImage(
                        baseImage,
                        dstOffset = IntOffset(tl.x.toInt(), tl.y.toInt()),
                        dstSize = IntSize((br.x - tl.x).toInt(), (br.y - tl.y).toInt()),
                    )
                }
                for (op in overlay) {
                    when (op.str("op")) {
                        "path" -> {
                            val pts = op.arr("points")
                            if (pts.length() < 2) continue
                            val path = Path()
                            for (i in 0 until pts.length()) {
                                val (x, y) = pts.point(i) ?: continue
                                val s = view.screen(x, y)
                                if (i == 0) path.moveTo(s.x, s.y) else path.lineTo(s.x, s.y)
                            }
                            if (op.bool("closed")) path.close()
                            // (sizes in the world's units unless `px`; an empty stroke draws no line)
                            val k = if (op.str("width_in") == "px") density.density.toDouble() else view.sx
                            if (op.bool("closed")) colorOf(op.str("fill"))?.let { drawPath(path, it) }
                            val stroke = op.str("stroke")
                            if (stroke.isNotEmpty()) {
                                val w = (((op.num("width") ?: 0.0).takeIf { it > 0 } ?: 1.0) * k).toFloat().coerceAtLeast(0.5f)
                                val dash = op.arr("dash").let { d -> (0 until d.length()).map { (d.optDouble(it) * k).toFloat() } }
                                drawPath(path, colorOf(stroke) ?: ink, style = Stroke(
                                    width = w,
                                    pathEffect = if (dash.size >= 2 && dash[0] > 0 && dash[1] > 0) PathEffect.dashPathEffect(dash.take(2).toFloatArray()) else null,
                                ))
                            }
                        }
                        "circle" -> {
                            val (x, y) = op.at() ?: continue
                            val s = view.screen(x, y)
                            val r = (op.num("r") ?: 0.0).let { if (op.str("r_in") == "px") it * density.density else it * view.sx }.toFloat()
                            colorOf(op.str("fill"))?.let { drawCircle(it, r, s) }
                            colorOf(op.str("stroke"))?.let { drawCircle(it, r, s, style = Stroke(1f * density.density)) }
                        }
                        "text" -> {
                            val (x, y) = op.at() ?: continue
                            val s = view.screen(x, y)
                            val paint = Paint().apply {
                                isAntiAlias = true
                                textSize = (((op.num("size") ?: 0.0).takeIf { it > 0 } ?: 11.0) * density.density).toFloat()
                                color = (colorOf(op.str("color")) ?: ink).toArgb()
                                textAlign = when (op.str("align")) {
                                    "center" -> Paint.Align.CENTER
                                    "end" -> Paint.Align.RIGHT
                                    else -> Paint.Align.LEFT
                                }
                            }
                            drawIntoCanvas { it.nativeCanvas.drawText(op.str("text"), s.x, s.y, paint) }
                        }
                        "image" -> {
                            // (resources; a URL picture, map tiles, is not fetched here yet)
                            val rect = op.rect("rect") ?: continue
                            val res = ResRef.of(op.optJSONObject("resource")) ?: continue
                            val img = store.picture(res) ?: continue
                            val tl = view.screen(rect.x, rect.y)
                            val br = view.screen(rect.x + rect.w, rect.y + rect.h)
                            drawImage(img, dstOffset = IntOffset(tl.x.toInt(), tl.y.toInt()),
                                dstSize = IntSize((br.x - tl.x).toInt(), (br.y - tl.y).toInt()),
                                alpha = (op.num("opacity") ?: 0.0).let { if (it > 0 && it < 1) it else 1.0 }.toFloat())
                        }
                        "handle" -> {
                            val id = op.str("id")
                            val at = held?.takeIf { it.first == id }?.let { it.second to it.third } ?: op.at() ?: continue
                            val s = view.screen(at.first, at.second)
                            val r = (((op.num("r") ?: 0.0).takeIf { it > 0 } ?: 6.0) * density.density).toFloat()
                            val fill = colorOf(op.str("color")) ?: accent
                            if (fill.alpha > 0f) drawCircle(fill, r, s)
                            drawCircle(if (op.bool("active")) accent else Color.White, r, s, style = Stroke(2f * density.density))
                            val label = op.str("label")
                            if (label.isNotEmpty()) {
                                val paint = Paint().apply { isAntiAlias = true; textSize = 11f * density.density; color = ink.toArgb() }
                                drawIntoCanvas { it.nativeCanvas.drawText(label, s.x + r + 3f, s.y + 4f, paint) }
                            }
                        }
                    }
                }
            }
        }
        // (under the picture: over it they would cover its own legend; a touch screen has no hover to hide them)
        if (zoomable) {
            Row(Modifier.width(boxW).padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.End)) {
                ZoomButton("+", true) { zoomAround(Offset(widthPx / 2, heightPx / 2), zoom * 1.5f, Offset.Zero); tellCamera() }
                ZoomButton("−", zoom > 1f) { zoomAround(Offset(widthPx / 2, heightPx / 2), zoom / 1.5f, Offset.Zero); tellCamera() }
                ZoomButton("↺", zoom > 1f) { zoom = 1f; cx = world.x + world.w / 2; cy = world.y + world.h / 2; tellCamera() }
            }
        }
        }
    }
}

/** A small round button over a picture. */
@Composable
private fun ZoomButton(label: String, enabled: Boolean, onClick: () -> Unit) {
    FilledTonalButton(
        onClick = onClick,
        enabled = enabled,
        contentPadding = PaddingValues(0.dp),
        modifier = Modifier.size(34.dp),
    ) { Text(label, fontSize = 16.sp) }
}

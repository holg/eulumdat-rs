// The globe on Android (geodb-rs drawn by Rust into a GPU view): drag turns
// it, a pinch zooms, a tap flies there and lists the cities around, a double
// tap zooms in a step; the city names are drawn over it. Its panel is the
// shared screen `globe-panel` (search, the place, "Use this place" when a
// tool asked for one). As the Mac's GlobeTool.swift.
package eu.trahe.candelabra.ui

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.view.GestureDetector
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.TextureView
import android.view.View
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import uniffi.candelabra.GlobeLabel
import uniffi.candelabra.GlobeSession

/** The globe and its shared panel; made again when another tool asks for a place. */
class GlobeParts(val session: GlobeSession, val panel: ScreenStore) {
    fun close() = panel.close()
}

private class GlobeDrawing(private val session: GlobeSession) : GpuDrawing {
    override fun attach(window: Long, width: Int, height: Int, scale: Float) =
        session.attach(window.toULong(), width.toUInt(), height.toUInt(), scale)
    override fun resize(width: Int, height: Int, scale: Float) = session.resize(width.toUInt(), height.toUInt(), scale)
    override fun frame(dt: Float): Boolean {
        session.frame(dt)
        return true
    }
    override fun detach() = session.detach()
}

/** Drag, pinch, tap and double tap (sizes in points, as the globe takes them). */
private class GlobeTouch(context: Context, private val session: GlobeSession, private val density: Float) : View.OnTouchListener {
    private var lastX = 0f
    private var lastY = 0f
    private var pointers = -1
    private val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(detector: ScaleGestureDetector): Boolean {
            // (the globe's factor multiplies the altitude: < 1 is closer)
            session.zoom(1f / detector.scaleFactor.coerceAtLeast(0.1f))
            return true
        }
    })
    private val taps = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
        override fun onSingleTapConfirmed(e: MotionEvent): Boolean {
            session.tap(e.x / density, e.y / density, false)
            return true
        }

        override fun onDoubleTap(e: MotionEvent): Boolean {
            session.tap(e.x / density, e.y / density, true)
            return true
        }
    })

    override fun onTouch(view: View, e: MotionEvent): Boolean {
        pinch.onTouchEvent(e)
        taps.onTouchEvent(e)
        val (cx, cy) = centroid(e)
        when (e.actionMasked) {
            MotionEvent.ACTION_MOVE -> {
                if (pointers == 1 && e.pointerCount == 1 && !pinch.isInProgress) {
                    session.drag((cx - lastX) / density, (cy - lastY) / density)
                }
                pointers = e.pointerCount
            }
            MotionEvent.ACTION_UP -> {
                pointers = -1
                view.performClick()
            }
            else -> pointers = -1
        }
        lastX = cx
        lastY = cy
        return true
    }
}

@Composable
fun GlobeTool(parts: GlobeParts) {
    val density = LocalDensity.current.density
    var status by remember { mutableStateOf("") }
    var labels by remember { mutableStateOf(emptyList<GlobeLabel>()) }
    val renderer = remember(parts) { GpuRenderer(GlobeDrawing(parts.session), density) }
    DisposableEffect(renderer) { onDispose { renderer.close() } }
    val main = remember { Handler(Looper.getMainLooper()) }
    renderer.onStatus = { s -> main.post { status = s } }
    // the city names, a few times a second (read on the render thread)
    renderer.onTick = {
        val now = parts.session.labels()
        main.post { labels = now }
    }
    PictureAndPanel(parts.panel) { modifier ->
        Box(modifier) {
            AndroidView(
                factory = { ctx ->
                    TextureView(ctx).apply {
                        surfaceTextureListener = renderer
                        setOnTouchListener(GlobeTouch(ctx, parts.session, density))
                    }
                },
                modifier = Modifier.fillMaxSize(),
            )
            for (label in labels) {
                Text(
                    label.text,
                    color = Color.White,
                    style = MaterialTheme.typography.labelSmall.copy(shadow = Shadow(Color.Black, blurRadius = 4f)),
                    modifier = Modifier.offset(label.x.dp, label.y.dp),
                )
            }
            if (status.isNotEmpty() && labels.isEmpty()) {
                Text(status, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.align(Alignment.BottomStart).padding(6.dp))
            }
        }
    }
}

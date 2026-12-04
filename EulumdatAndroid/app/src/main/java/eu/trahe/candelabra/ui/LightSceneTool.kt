// The Light scene on Android: the path tracer (Rust) draws into a GPU view
// (GpuView.kt); its panel (the shared screen `light-scene-panel`) sits beside
// the picture on a wide screen and under it on a phone. As the Mac's
// LightSceneTool.swift: the shell draws this tool itself.
package eu.trahe.candelabra.ui

import android.content.Context
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.TextureView
import android.view.View
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import uniffi.candelabra.LightSceneSession

/** The tracer and the shared panel of one Light scene; kept while the app runs, drawn when shown. */
class LightSceneParts(val session: LightSceneSession, val panel: ScreenStore) {
    fun close() = panel.close()
}

/** The Light scene's session as a GPU view. */
private class LightSceneDrawing(private val session: LightSceneSession) : GpuDrawing {
    override fun attach(window: Long, width: Int, height: Int, scale: Float) =
        session.attach(window.toULong(), width.toUInt(), height.toUInt(), scale)
    override fun resize(width: Int, height: Int, scale: Float) = session.resize(width.toUInt(), height.toUInt(), scale)
    override fun frame(dt: Float) = !session.frame(dt).lost
    override fun detach() = session.detach()
}

/** One finger turns the camera, two move it, a pinch zooms (sizes in points, as the viewer takes them). */
private class SceneTouch(context: Context, private val session: LightSceneSession, private val density: Float) : View.OnTouchListener {
    private var lastX = 0f
    private var lastY = 0f
    private var pointers = -1
    private val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(detector: ScaleGestureDetector): Boolean {
            session.zoom(detector.scaleFactor)
            return true
        }
    })

    override fun onTouch(view: View, e: MotionEvent): Boolean {
        pinch.onTouchEvent(e)
        val (cx, cy) = centroid(e)
        when (e.actionMasked) {
            MotionEvent.ACTION_MOVE -> {
                if (pointers == e.pointerCount) {
                    val dx = (cx - lastX) / density
                    val dy = (cy - lastY) / density
                    if (e.pointerCount == 1) session.orbit(dx, dy) else session.pan(dx, dy, view.height / density)
                }
                pointers = e.pointerCount
            }
            MotionEvent.ACTION_UP -> {
                pointers = -1
                view.performClick()
            }
            // (a finger more or less: start again from where they are)
            else -> pointers = -1
        }
        lastX = cx
        lastY = cy
        return true
    }
}

/** The centre of the fingers on a view. */
internal fun centroid(e: MotionEvent): Pair<Float, Float> {
    var x = 0f
    var y = 0f
    for (i in 0 until e.pointerCount) {
        x += e.getX(i)
        y += e.getY(i)
    }
    return x / e.pointerCount to y / e.pointerCount
}

/** A GPU picture and a panel: beside each other on a wide screen, the picture over the panel on a phone. */
@Composable
internal fun PictureAndPanel(panel: ScreenStore, picture: @Composable (Modifier) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val pictureHeight: Dp = maxHeight * 0.45f
        if (maxWidth > maxHeight && maxWidth > 700.dp) {
            Row(Modifier.fillMaxSize()) {
                picture(Modifier.weight(1f).fillMaxHeight())
                ScreenView(panel, Modifier.width(360.dp).fillMaxHeight())
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                picture(Modifier.fillMaxWidth().height(pictureHeight))
                ScreenView(panel, Modifier.fillMaxWidth().weight(1f))
            }
        }
    }
}

/** The tool: the picture and the panel. */
@Composable
fun LightSceneTool(parts: LightSceneParts) {
    val density = LocalDensity.current.density
    var status by remember { mutableStateOf("") }
    val renderer = remember(parts) { GpuRenderer(LightSceneDrawing(parts.session), density) }
    DisposableEffect(renderer) { onDispose { renderer.close() } }
    val main = remember { android.os.Handler(android.os.Looper.getMainLooper()) }
    renderer.onStatus = { s -> main.post { status = s } }
    PictureAndPanel(parts.panel) { modifier ->
        Box(modifier) {
            AndroidView(
                factory = { ctx ->
                    TextureView(ctx).apply {
                        surfaceTextureListener = renderer
                        setOnTouchListener(SceneTouch(ctx, parts.session, density))
                    }
                },
                modifier = Modifier.fillMaxSize(),
            )
            if (status.isNotEmpty()) {
                Text(status, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.align(Alignment.BottomStart).padding(6.dp))
            }
        }
    }
}

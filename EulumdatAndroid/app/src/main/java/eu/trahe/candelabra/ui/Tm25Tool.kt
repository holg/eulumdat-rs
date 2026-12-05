// The TM-25 rays on Android, drawn by Rust (the Light scene's engine,
// `eulumdat_rt::rays`, wgpu on Vulkan or GL) into a GPU view, only when
// something changed: one finger turns the camera, two move it, a pinch zooms.
// Its panel is the shared screen `tm25-panel`: it reads the ray file (a picked
// document's file descriptor, in pieces) and the view draws what it read.
// As the Mac's Tm25Tool.swift.
package eu.trahe.candelabra.ui

import android.content.Context
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.TextureView
import android.view.View
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.viewinterop.AndroidView
import uniffi.candelabra.RaySession

/** The rays' view and its shared panel. */
class Tm25Parts(val session: RaySession, val panel: ScreenStore) {
    fun close() = panel.close()
}

private class RaysDrawing(private val session: RaySession) : GpuDrawing {
    override fun attach(window: Long, width: Int, height: Int, scale: Float) =
        session.attach(window.toULong(), width.toUInt(), height.toUInt(), scale)
    override fun resize(width: Int, height: Int, scale: Float) = session.resize(width.toUInt(), height.toUInt(), scale)
    override fun frame(dt: Float): Boolean {
        session.frame()
        return true
    }
    override fun detach() = session.detach()
}

/** One finger turns the camera, two move it, a pinch zooms (sizes in points). */
private class RaysTouch(context: Context, private val session: RaySession, private val density: Float) : View.OnTouchListener {
    private var lastX = 0f
    private var lastY = 0f
    private var pointers = -1
    private val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(detector: ScaleGestureDetector): Boolean {
            // (the factor multiplies the camera's distance: < 1 is closer)
            session.zoom(1f / detector.scaleFactor.coerceAtLeast(0.1f))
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
                    if (e.pointerCount == 1) {
                        session.orbit(dx, dy)
                    } else {
                        session.pan(dx, dy)
                    }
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
fun Tm25Tool(parts: Tm25Parts) {
    val density = LocalDensity.current.density
    val renderer = remember(parts) { GpuRenderer(RaysDrawing(parts.session), density) }
    DisposableEffect(renderer) { onDispose { renderer.close() } }
    PictureAndPanel(parts.panel) { modifier ->
        AndroidView(
            factory = { ctx ->
                TextureView(ctx).apply {
                    surfaceTextureListener = renderer
                    setOnTouchListener(RaysTouch(ctx, parts.session, density))
                }
            },
            modifier = modifier,
        )
    }
}

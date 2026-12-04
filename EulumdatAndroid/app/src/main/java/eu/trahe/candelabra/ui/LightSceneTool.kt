// The Light scene on Android: the path tracer (Rust, wgpu on Vulkan or GL)
// draws into a TextureView from a thread of its own, one pass per display
// frame; its panel (the shared screen `light-scene-panel`) sits beside the
// picture on a wide screen and under it on a phone. As the Mac's
// LightSceneTool.swift: the shell draws this tool itself. (A TextureView, not
// a SurfaceView: a SurfaceView punches a hole through the window, and inside
// a Compose layout the views around it were not drawn.)
package eu.trahe.candelabra.ui

import android.content.Context
import android.graphics.SurfaceTexture
import android.os.Handler
import android.os.HandlerThread
import android.view.Choreographer
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.Surface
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import uniffi.candelabra.LightSceneSession

/** Android's native window behind a Surface (a JNI function of the library: uniffi cannot take a Surface). */
object NativeSurface {
    init {
        System.loadLibrary("candelabra")
    }

    /** `ANativeWindow_fromSurface`: 0 when there is none. Give it back with [release]. */
    @JvmStatic
    external fun windowOf(surface: Surface): Long

    @JvmStatic
    external fun release(window: Long)
}

/** The tracer and the shared panel of one Light scene; kept while the app runs, drawn when shown. */
class LightSceneParts(val session: LightSceneSession, val panel: ScreenStore)

/** Draws the scene into a TextureView: attach, a frame per display refresh, detach before the window goes. */
private class SceneRenderer(private val session: LightSceneSession, private val density: Float) : TextureView.SurfaceTextureListener {
    private val thread = HandlerThread("candelabra-light-scene").apply { start() }
    private val handler = Handler(thread.looper)
    @Volatile private var running = false
    private var window = 0L
    private var surface: Surface? = null
    private var last = 0L
    /** The GPU's name, or what went wrong. */
    var onStatus: (String) -> Unit = {}

    private val frame = object : Choreographer.FrameCallback {
        override fun doFrame(now: Long) {
            if (!running) return
            val dt = if (last == 0L) 1f / 60f else ((now - last) / 1e9f).coerceIn(0.001f, 0.25f)
            last = now
            val status = try { session.frame(dt) } catch (e: Exception) { null }
            if (status?.lost == true) {
                running = false
                onStatus("GPU lost: restart the tracer")
                return
            }
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    override fun onSurfaceTextureAvailable(texture: SurfaceTexture, width: Int, height: Int) {
        val s = Surface(texture)
        surface = s
        handler.post {
            window = NativeSurface.windowOf(s)
            if (window == 0L) return@post onStatus("no window for the surface")
            try {
                onStatus(session.attach(window.toULong(), width.toUInt(), height.toUInt(), density))
            } catch (e: Exception) {
                NativeSurface.release(window)
                window = 0L
                return@post onStatus(e.message ?: "$e")
            }
            running = true
            last = 0L
            Choreographer.getInstance().postFrameCallback(frame)
        }
    }

    override fun onSurfaceTextureSizeChanged(texture: SurfaceTexture, width: Int, height: Int) {
        handler.post { if (window != 0L) session.resize(width.toUInt(), height.toUInt(), density) }
    }

    override fun onSurfaceTextureDestroyed(texture: SurfaceTexture): Boolean {
        // the window must outlive the GPU's surface: wait until the render thread let go of it
        val done = CountDownLatch(1)
        handler.post {
            running = false
            session.detach()
            if (window != 0L) NativeSurface.release(window)
            window = 0L
            done.countDown()
        }
        done.await(3, TimeUnit.SECONDS)
        surface?.release()
        surface = null
        return true
    }

    override fun onSurfaceTextureUpdated(texture: SurfaceTexture) {}

    fun close() {
        handler.post { thread.quitSafely() }
    }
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
        val n = e.pointerCount
        var cx = 0f
        var cy = 0f
        for (i in 0 until n) {
            cx += e.getX(i)
            cy += e.getY(i)
        }
        cx /= n
        cy /= n
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN, MotionEvent.ACTION_POINTER_UP -> pointers = -1
            MotionEvent.ACTION_MOVE -> {
                if (pointers != n) {
                    pointers = n
                } else {
                    val dx = (cx - lastX) / density
                    val dy = (cy - lastY) / density
                    if (n == 1) session.orbit(dx, dy) else session.pan(dx, dy, view.height / density)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> pointers = -1
        }
        lastX = cx
        lastY = cy
        if (e.actionMasked == MotionEvent.ACTION_UP) view.performClick()
        return true
    }
}

/** The tool: the picture and the panel. */
@Composable
fun LightSceneTool(parts: LightSceneParts) {
    val context = LocalContext.current
    val density = LocalDensity.current.density
    var status by remember { mutableStateOf("") }
    val renderer = remember(parts) { SceneRenderer(parts.session, density) }
    DisposableEffect(renderer) { onDispose { renderer.close() } }
    renderer.onStatus = { s -> status = s }

    @Composable
    fun Picture(modifier: Modifier) {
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

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val pictureHeight = maxHeight * 0.45f
        if (maxWidth > maxHeight && maxWidth > 700.dp) {
            Row(Modifier.fillMaxSize()) {
                Picture(Modifier.weight(1f).fillMaxHeight())
                ScreenView(parts.panel, Modifier.width(360.dp).fillMaxHeight())
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                Picture(Modifier.fillMaxWidth().height(pictureHeight))
                ScreenView(parts.panel, Modifier.fillMaxWidth().weight(1f))
            }
        }
    }
}

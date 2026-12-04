// A view the library draws with the GPU (the Light scene's tracer, the
// globe): a TextureView whose window goes to Rust (wgpu on Vulkan, GL as
// fallback), drawn from a render thread of its own, one frame per display
// refresh. (A TextureView, not a SurfaceView: a SurfaceView punches a hole
// through the window, and inside a Compose layout the views around it were
// not drawn.)
package eu.trahe.candelabra.ui

import android.graphics.SurfaceTexture
import android.os.Handler
import android.os.HandlerThread
import android.view.Choreographer
import android.view.Surface
import android.view.TextureView
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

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

/** What a GPU view of the library does (sizes in pixels, `scale` pixels per point). */
interface GpuDrawing {
    /** Draw into the window; gives the GPU's name. */
    fun attach(window: Long, width: Int, height: Int, scale: Float): String
    fun resize(width: Int, height: Int, scale: Float)
    /** One display refresh; false when the device was lost. */
    fun frame(dt: Float): Boolean
    /** Stop drawing (before the window goes). */
    fun detach()
}

/** Drives a [GpuDrawing] in a TextureView: attach, a frame per display refresh, detach before the window goes. */
class GpuRenderer(private val drawing: GpuDrawing, private val density: Float) : TextureView.SurfaceTextureListener {
    private val thread = HandlerThread("candelabra-gpu-view").apply { start() }
    private val handler = Handler(thread.looper)
    @Volatile private var running = false
    private var window = 0L
    private var surface: Surface? = null
    private var last = 0L
    private var frames = 0L
    /** The GPU's name, or what went wrong (from the render thread). */
    @Volatile var onStatus: (String) -> Unit = {}
    /** Every few frames, on the render thread (the globe's city names). */
    @Volatile var onTick: (() -> Unit)? = null

    private val frame = object : Choreographer.FrameCallback {
        override fun doFrame(now: Long) {
            if (!running) return
            val dt = if (last == 0L) 1f / 60f else ((now - last) / 1e9f).coerceIn(0.001f, 0.25f)
            last = now
            val ok = try { drawing.frame(dt) } catch (e: Exception) { true }
            if (!ok) {
                running = false
                onStatus("GPU lost: restart the tracer")
                return
            }
            if (++frames % 6 == 0L) onTick?.invoke()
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
                onStatus(drawing.attach(window, width, height, density))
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
        handler.post { if (window != 0L) drawing.resize(width, height, density) }
    }

    override fun onSurfaceTextureDestroyed(texture: SurfaceTexture): Boolean {
        // the window must outlive the GPU's surface: wait until the render thread let go of it
        val done = CountDownLatch(1)
        handler.post {
            running = false
            drawing.detach()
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

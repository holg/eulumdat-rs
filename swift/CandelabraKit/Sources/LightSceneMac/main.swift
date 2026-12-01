// Spike S2: the Light scene natively on macOS. A window whose view is backed
// by a CAMetalLayer; the Rust session (wgpu on Metal) draws into it once per
// display refresh. Prints frames per second, samples and the GPU, and with
// --seconds N quits after N seconds (for scripted runs).
//
//   swift run LightSceneMac [--seconds 8] [--quality quick|balanced|high]
//                             [--link "scene=office&mode=points"] [--size 1280x800]
//
// Drag = orbit, scroll / pinch = zoom.
import AppKit
import CandelabraKit
import QuartzCore

struct Options {
    var seconds: Double? = nil
    var quality: String? = nil
    var link: String? = nil
    var width: CGFloat = 1280
    var height: CGFloat = 800

    init(_ args: [String]) {
        var i = 1
        func next() -> String? {
            i += 1
            return i < args.count ? args[i] : nil
        }
        while i < args.count {
            switch args[i] {
            case "--seconds": seconds = next().flatMap(Double.init)
            case "--quality": quality = next()
            case "--link": link = next()
            case "--size":
                if let s = next()?.split(separator: "x"), s.count == 2,
                   let w = Double(s[0]), let h = Double(s[1]) {
                    width = w
                    height = h
                }
            default: break
            }
            i += 1
        }
    }
}

final class LightSceneView: NSView {
    let session = LightSceneSession()
    let options: Options
    private var link: CADisplayLink?
    private var last: CFTimeInterval = 0
    private var start: CFTimeInterval = 0
    private var secondStart: CFTimeInterval = 0
    private var framesThisSecond = 0
    private var presentedTotal = 0
    private var frameTimes: [Double] = []
    private var attached = false

    init(options: Options) {
        self.options = options
        super.init(frame: NSRect(x: 0, y: 0, width: options.width, height: options.height))
        wantsLayer = true
        layerContentsRedrawPolicy = .never
        if let q = options.quality { session.setQuality(id: q) }
        if let l = options.link, !session.applyLink(query: l) {
            print("link: no known key in \(l)")
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func makeBackingLayer() -> CALayer {
        let layer = CAMetalLayer()
        layer.pixelFormat = .bgra8Unorm_srgb
        return layer
    }

    private var pixelSize: (UInt32, UInt32, Float) {
        let scale = window?.backingScaleFactor ?? 2
        return (UInt32(bounds.width * scale), UInt32(bounds.height * scale), Float(scale))
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        guard let window, !attached, let layer = layer as? CAMetalLayer else { return }
        layer.contentsScale = window.backingScaleFactor
        let ptr = UInt64(UInt(bitPattern: Unmanaged.passUnretained(layer).toOpaque()))
        let (w, h, s) = pixelSize
        do {
            let gpu = try session.attach(layer: ptr, width: w, height: h, scale: s)
            print("GPU: \(gpu), \(w)×\(h) px at \(s)×")
            attached = true
        } catch {
            print("attach failed: \(error)")
            exit(1)
        }
        let link = displayLink(target: self, selector: #selector(tick(_:)))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        guard attached else { return }
        (layer as? CAMetalLayer)?.contentsScale = window?.backingScaleFactor ?? 2
        let (w, h, s) = pixelSize
        session.resize(width: w, height: h, scale: s)
    }

    @objc func tick(_ link: CADisplayLink) {
        let now = CACurrentMediaTime()
        if start == 0 {
            start = now
            secondStart = now
            last = now
        }
        let dt = Float(min(now - last, 1.0))  // the real frame time (Rust clamps the animation step)
        last = now
        let t0 = CACurrentMediaTime()
        let status = session.frame(dt: dt)
        frameTimes.append((CACurrentMediaTime() - t0) * 1000)
        if status.presented {
            framesThisSecond += 1
            presentedTotal += 1
        }
        if now - secondStart >= 1 {
            let fps = Double(framesThisSecond) / (now - secondStart)
            let sorted = frameTimes.sorted()
            let median = sorted.isEmpty ? 0 : sorted[sorted.count / 2]
            print(String(format: "%5.1f fps · frame call median %.1f ms · ", fps, median)
                + session.statusLine() + (status.converged ? " · converged" : ""))
            framesThisSecond = 0
            frameTimes.removeAll()
            secondStart = now
        }
        if let limit = options.seconds, now - start >= limit {
            print(String(format: "done: %d frames in %.1f s (%.1f fps)", presentedTotal, now - start,
                         Double(presentedTotal) / (now - start)))
            session.detach()
            exit(0)
        }
    }

    // drag = orbit, scroll / pinch = zoom
    override func mouseDragged(with event: NSEvent) {
        session.orbit(dx: Float(event.deltaX), dy: Float(event.deltaY))
    }

    override func scrollWheel(with event: NSEvent) {
        session.zoom(factor: Float(pow(1.01, event.scrollingDeltaY)))
    }

    override func magnify(with event: NSEvent) {
        session.zoom(factor: Float(1 + event.magnification))
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    var window: NSWindow?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let options = Options(CommandLine.arguments)
        let view = LightSceneView(options: options)
        let window = NSWindow(
            contentRect: view.frame,
            styleMask: [.titled, .closable, .resizable, .miniaturizable],
            backing: .buffered, defer: false)
        window.title = "Candelabra · Light scene (spike)"
        window.contentView = view
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        print("window \(window.windowNumber)")
        self.window = window
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
}

setvbuf(stdout, nil, _IOLBF, 0)  // lines show at once when piped to a file
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let delegate = AppDelegate()
app.delegate = delegate
app.run()

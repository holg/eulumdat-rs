// Spike S1 on macOS: a Bevy app (the TM-25 ray viewer) inside our own view,
// no winit. Bevy runs on the main thread, one update per display refresh.
// Prints frames per second; --cycles N closes and reopens it N times.
//
//   swift run BevyMac [file.TM25RAY] [--seconds 8] [--cycles 20]
//
// Drag = orbit, right drag = pan, scroll = zoom.
import AppKit
import CandelabraKit
import QuartzCore

setvbuf(stdout, nil, _IOLBF, 0)

struct Options {
    var file: String
    var seconds: Double? = nil
    var cycles = 0

    init(_ args: [String]) {
        let repo = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        file = repo.appendingPathComponent("tmp/s1/coloured.TM25RAY").path
        var i = 1
        while i < args.count {
            switch args[i] {
            case "--seconds": i += 1; seconds = Double(args[i])
            case "--cycles": i += 1; cycles = Int(args[i]) ?? 0
            default: file = args[i]
            }
            i += 1
        }
    }
}

final class BevyHostView: NSView {
    let options: Options
    var bevy: BevyView?
    private var link: CADisplayLink?
    private var start: CFTimeInterval = 0
    private var secondStart: CFTimeInterval = 0
    private var frames = 0
    private var updateMs: [Double] = []
    private var cyclesDone = 0

    init(options: Options) {
        self.options = options
        super.init(frame: NSRect(x: 0, y: 0, width: 1280, height: 800))
        wantsLayer = true
        layerContentsRedrawPolicy = .never
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func makeBackingLayer() -> CALayer { CAMetalLayer() }

    private var pixels: (UInt32, UInt32, Float) {
        let s = window?.backingScaleFactor ?? 2
        return (UInt32(bounds.width * s), UInt32(bounds.height * s), Float(s))
    }

    func open() {
        let (w, h, s) = pixels
        let ptr = UInt64(UInt(bitPattern: Unmanaged.passUnretained(self).toOpaque()))
        let t0 = CACurrentMediaTime()
        do {
            bevy = try BevyView.tm25(view: ptr, width: w, height: h, scale: s, path: options.file, options: "")
            print(String(format: "opened in %.0f ms (%u×%u px)", (CACurrentMediaTime() - t0) * 1000, w, h))
        } catch {
            print("open failed: \(error)")
            exit(1)
        }
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        guard window != nil, link == nil else { return }
        (layer as? CAMetalLayer)?.contentsScale = window?.backingScaleFactor ?? 2
        open()
        let link = displayLink(target: self, selector: #selector(tick(_:)))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        let (w, h, s) = pixels
        bevy?.resize(width: w, height: h, scale: s)
    }

    @objc func tick(_ link: CADisplayLink) {
        let now = CACurrentMediaTime()
        if start == 0 { start = now; secondStart = now }
        guard let bevy else { return }
        let t0 = CACurrentMediaTime()
        bevy.frame()
        updateMs.append((CACurrentMediaTime() - t0) * 1000)
        frames += 1
        if now - secondStart >= 1 {
            let sorted = updateMs.sorted()
            print(String(format: "%5.1f fps · update median %.1f ms, max %.1f ms · ",
                         Double(frames) / (now - secondStart), sorted[sorted.count / 2],
                         sorted.last ?? 0) + bevy.statusLine())
            frames = 0
            updateMs.removeAll()
            secondStart = now
            // open / close cycles: one per second after the first 3 s
            if options.cycles > cyclesDone, now - start > 3 {
                bevy.close()
                self.bevy = nil
                cyclesDone += 1
                print("cycle \(cyclesDone): closed")
                open()
            }
        }
        if let limit = options.seconds, now - start >= limit {
            bevy.close()
            print("done")
            exit(0)
        }
    }

    // input as the viewer expects it
    override func mouseDown(with event: NSEvent) { bevy?.dragBegin(button: 0) }
    override func mouseUp(with event: NSEvent) { bevy?.dragEnd(button: 0) }
    override func rightMouseDown(with event: NSEvent) { bevy?.dragBegin(button: 1) }
    override func rightMouseUp(with event: NSEvent) { bevy?.dragEnd(button: 1) }
    override func mouseDragged(with event: NSEvent) {
        bevy?.drag(dx: Float(event.deltaX), dy: Float(event.deltaY))
    }
    override func rightMouseDragged(with event: NSEvent) {
        bevy?.drag(dx: Float(event.deltaX), dy: Float(event.deltaY))
    }
    override func scrollWheel(with event: NSEvent) {
        bevy?.zoom(amount: Float(event.scrollingDeltaY / 10))
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    var window: NSWindow?
    func applicationDidFinishLaunching(_ notification: Notification) {
        let view = BevyHostView(options: Options(CommandLine.arguments))
        let window = NSWindow(contentRect: view.frame,
                              styleMask: [.titled, .closable, .resizable, .miniaturizable],
                              backing: .buffered, defer: false)
        window.title = "Candelabra · TM-25 ray viewer (Bevy, spike)"
        window.contentView = view
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        print("window \(window.windowNumber)")
        self.window = window
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let delegate = AppDelegate()
app.delegate = delegate
app.run()

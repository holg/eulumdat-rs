// Spike S2: the Light scene natively on macOS. A window whose view is backed
// by a CAMetalLayer; the Rust session (wgpu on Metal) draws into it once per
// display refresh. Prints frames per second, samples and the GPU, and with
// --seconds N quits after N seconds (for scripted runs).
//
//   swift run LightSceneMac [--seconds 8] [--quality quick|balanced|high]
//                             [--link "scene=office&mode=points"] [--size 1280x800]
//                             [--lang de] [--no-panel] [--demo] [--panel-shot out.png]
//   swift run LightSceneMac --screen sensors --link "sensor=demo" [--seconds 6]
//                             [--demo] [--panel-shot out.png] [--out-dir DIR]
//   swift run LightSceneMac --screen picture-colours --file chart.png [--demo]
//                             [--assets DIR]   (DIR/ocr: the text recognition)
//
// --screen <route> shows any shared screen by itself (no Light scene): the
// gallery, the Sensors screen; reports it asks for are written to --out-dir.
//
// Drag = orbit, scroll / pinch = zoom. Left of the picture: the scene's
// control panel, the shared screen `light-scene-panel` drawn by the SwiftUI
// renderer (CandelabraUI). --demo drives the panel (scene, view, a slider
// drag of 60 steps) and prints what the events cost; --panel-shot saves the
// panel's picture before quitting.
import AppKit
import CandelabraKit
import CandelabraUI
import QuartzCore
import SwiftUI

struct Options {
    var seconds: Double? = nil
    var quality: String? = nil
    var link: String? = nil
    var width: CGFloat = 1280
    var height: CGFloat = 800
    var lang = ScreenEnv.systemLanguage
    var panel = true
    var demo = false
    /// A file for the screen (`picture-colours`: the chart picture to open).
    var file: String?
    /// A folder with the app's own files (`ocr/` with the text recognition).
    var assets: String?
    var panelShot: String? = nil
    var screen: String? = nil
    var outDir = NSTemporaryDirectory()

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
            case "--lang": lang = next() ?? lang
            case "--no-panel": panel = false
            case "--demo": demo = true
            case "--panel-shot": panelShot = next()
            case "--screen": screen = next()
            case "--out-dir": outDir = next() ?? outDir
            case "--file": file = next()
            case "--assets": assets = next()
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
    /// Before the scripted run quits.
    var onDone: (() -> Void)?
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
            onDone?()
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

/// The scene's control panel: the shared screen, scrolled.
struct PanelView: View {
    let store: ScreenStore
    var body: some View {
        ScrollView {
            ScreenView(store: store).padding(12)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(nsColor: .windowBackgroundColor))
        .toasts(of: store)
    }
}

let panelWidth: CGFloat = 320

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    var window: NSWindow?
    var store: ScreenStore?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let options = Options(CommandLine.arguments)
        if let route = options.screen {
            showScreen(route, options: options)
            return
        }
        let view = LightSceneView(options: options)
        let content = NSView(frame: NSRect(x: 0, y: 0, width: options.width + (options.panel ? panelWidth : 0), height: options.height))
        view.frame = NSRect(x: options.panel ? panelWidth : 0, y: 0, width: options.width, height: options.height)
        view.autoresizingMask = [.width, .height]
        content.addSubview(view)
        if options.panel {
            addPanel(to: content, scene: view, options: options)
        }
        let window = NSWindow(
            contentRect: content.frame,
            styleMask: [.titled, .closable, .resizable, .miniaturizable],
            backing: .buffered, defer: false)
        window.title = "Candelabra · Light scene (spike)"
        window.contentView = content
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        print("window \(window.windowNumber)")
        self.window = window
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    /// One shared screen as the whole window.
    private func showScreen(_ route: String, options: Options) {
        let dark = NSApp.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        // (a scripted run opens the screen as it opens the first time)
        let kept = options.seconds == nil ? KeptValues().all : [:]
        let env = ScreenEnv(lang: options.lang, dark: dark, compact: false, stored: kept)
        guard let session = try? openScreen(route: route, env: env.json, link: options.link ?? "") else {
            print("no screen \(route); there are: \(screenRoutes())")
            exit(1)
        }
        let store = ScreenStore(session: session)
        self.store = store
        if let assets = options.assets { store.assetFolders.insert(URL(fileURLWithPath: assets), at: 0) }
        store.onEffect = { [weak store] effect in
            print("effect: \(effect.fx) \(effect.intent)")
            guard effect.fx == "report", let store else { return }
            // the report is made in Rust; here it is only written out
            Task { @MainActor in
                guard let (name, pdf) = await store.makeReport(effect) else {
                    print("report: failed")
                    return
                }
                let url = URL(fileURLWithPath: options.outDir).appendingPathComponent(name)
                try? pdf.write(to: url)
                print("report: \(url.path), \(pdf.count) bytes")
            }
        }
        let hosting = NSHostingView(rootView: PanelView(store: store))
        hosting.frame = NSRect(x: 0, y: 0, width: options.width, height: options.height)
        let window = NSWindow(
            contentRect: hosting.frame,
            styleMask: [.titled, .closable, .resizable, .miniaturizable],
            backing: .buffered, defer: false)
        window.title = "Candelabra · \(route)"
        window.contentView = hosting
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        self.window = window
        print("screen \(route): \(store.nodeCount) nodes, unknown kinds \(store.unknownKinds)")
        if options.demo, route == "sensors" {
            let steps: [(Double, () -> Void)] = [
                (1.0, { store.change("view", "polar") }),
                (1.6, { store.change("height", 3.0) }),
                (2.2, { store.press("report") }),
            ]
            for (at, step) in steps {
                DispatchQueue.main.asyncAfter(deadline: .now() + at, execute: step)
            }
        }
        if options.demo, route == "gallery" {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) { store.change("tabs", "graphics") }
        }
        if options.demo, route == "interior-plan" {
            // a luminaire dragged across the room: 120 steps at a display's
            // pace, as a finger sends them (the newest replaces one that waits)
            let after = { (s: Double, work: @escaping () -> Void) in DispatchQueue.main.asyncAfter(deadline: .now() + s, execute: work) }
            after(1.0) {
                store.resetTimings()
                store.send { UIEvent.handle(seq: $0, node: "plan", handle: "l0", phase: "down", x: 1, y: 1) }
            }
            for i in 0..<120 {
                after(1.1 + Double(i) / 120) {
                    let t = Double(i) / 119
                    store.sendLatest("plan/l0") {
                        UIEvent.handle(seq: $0, node: "plan", handle: "l0", phase: "move", x: 1 + 6 * t, y: 1 + 4 * t)
                    }
                }
            }
            after(2.2) { store.send { UIEvent.handle(seq: $0, node: "plan", handle: "l0", phase: "up", x: 7, y: 5) } }
            after(2.7) {
                let t = store.timings
                print(String(format: "plan drag: %d events applied, %d replaced, mean %.2f ms, worst %.2f ms, reply %d bytes",
                             t.events, t.replaced, t.meanMs, t.worstMs, t.meanBytes))
                print("plan: U0 \(store.node("uniformity")?.p.string("text") ?? "?"), \(store.node("moved")?.p.string("text") ?? "nothing moved")")
            }
        }
        if route == "picture-colours", let path = options.file {
            // a chart picture: opened as the file dialog would, a box
            // dragged round it, then the second colour
            let after = { (s: Double, work: @escaping () -> Void) in DispatchQueue.main.asyncAfter(deadline: .now() + s, execute: work) }
            after(0.5) { store.picked("open", url: URL(fileURLWithPath: path)) }
            after(1.5) {
                guard let node = store.node("picture") else {
                    print("picture: not shown (\(store.node("error")?.p.string("text") ?? "no error said"))")
                    return
                }
                let w = node.p["world"].array.compactMap(\.double)
                print("picture: \(store.node("name")?.p.string("text") ?? "?")")
                for (phase, x, y) in [("down", 0.03, 0.03), ("move", 0.5, 0.5), ("up", 0.97, 0.97)] {
                    store.send { UIEvent.pointer(seq: $0, node: "picture", phase: phase, x: w[2] * x, y: w[3] * y, pxPerUnit: 2) }
                }
            }
            after(3.0) {
                let found = store.node("colour")?.options ?? []
                print("picture: \(found.count) colours \(found.map(\.label)), curve of \(store.node("picture")?.facts["curve"] ?? "0") points")
                if options.demo, let other = found.last?.key { store.change("colour", other) }
                // the picture's text, when the recognition's files are at hand
                if options.assets != nil { store.press("read") }
            }
            after((options.seconds ?? 6) - 0.3) {
                let lines = store.node("picture")?.facts["lines"] ?? "0"
                print("picture: \(lines) lines of text. \(store.node("read_done")?.p.string("text") ?? store.node("text_error")?.p.string("text") ?? "")")
            }
        }
        guard let seconds = options.seconds else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) {
            let t = store.timings
            print(String(format: "events: %d, mean %.2f ms, worst %.2f ms, reply %d bytes", t.events, t.meanMs, t.worstMs, t.meanBytes))
            if let path = options.panelShot, let rep = hosting.bitmapImageRepForCachingDisplay(in: hosting.bounds) {
                hosting.cacheDisplay(in: hosting.bounds, to: rep)
                if let png = rep.representation(using: .png, properties: [:]) {
                    try? png.write(to: URL(fileURLWithPath: path))
                    print("shot: \(path)")
                }
            }
            exit(0)
        }
    }

    /// The panel left of the picture, and what a scripted run does with it.
    private func addPanel(to content: NSView, scene: LightSceneView, options: Options) {
        let dark = NSApp.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        let env = ScreenEnv(lang: options.lang, dark: dark, compact: false)
        guard let session = try? scene.session.panel(env: env.json) else {
            print("panel: could not be opened")
            return
        }
        let store = ScreenStore(session: session)
        store.onEffect = { print("panel effect: \($0.fx) \($0.intent)") }
        self.store = store
        let hosting = NSHostingView(rootView: PanelView(store: store))
        hosting.frame = NSRect(x: 0, y: 0, width: panelWidth, height: content.bounds.height)
        hosting.autoresizingMask = [.height]
        content.addSubview(hosting)
        print("panel: \(store.nodeCount) nodes, unknown kinds \(store.unknownKinds)")

        if options.demo {
            // a user's session, scripted: scene, view, then a slider drag
            let steps: [(Double, () -> Void)] = [
                (1.5, { store.change("scene/kind", "office") }),
                (2.5, { store.change("view/mode", "points") }),
                (3.5, { store.resetTimings() }),
            ]
            for (at, step) in steps {
                DispatchQueue.main.asyncAfter(deadline: .now() + at, execute: step)
            }
            for i in 0..<60 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 3.6 + Double(i) * 0.016) {
                    store.change("placement/height", 1.6 + Double(i) * 0.01, live: i < 59)
                }
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 5.2) {
                let t = store.timings
                print(String(format: "panel drag: %d events, mean %.2f ms, worst %.2f ms, reply %d bytes",
                             t.events, t.meanMs, t.worstMs, t.meanBytes))
                print("panel height: \(store.node("placement/height")?.p.string("text") ?? "?")")
            }
        }
        scene.onDone = {
            guard let path = options.panelShot else { return }
            guard let rep = hosting.bitmapImageRepForCachingDisplay(in: hosting.bounds) else { return }
            hosting.cacheDisplay(in: hosting.bounds, to: rep)
            if let png = rep.representation(using: .png, properties: [:]) {
                try? png.write(to: URL(fileURLWithPath: path))
                print("panel shot: \(path)")
            }
        }
    }
}

setvbuf(stdout, nil, _IOLBF, 0)  // lines show at once when piped to a file
MainActor.assumeIsolated {
    let app = NSApplication.shared
    app.setActivationPolicy(.regular)
    let delegate = AppDelegate()
    app.delegate = delegate
    app.run()
}

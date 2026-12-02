// Spike S2 on iPhone / iPad: the Light scene path traced by Rust (wgpu on
// Metal) into the CAMetalLayer of a UIView, frames driven by a CADisplayLink
// on a render thread of its own (so touches never wait for the GPU).
// On screen: frames per second, the frame call's time, samples, GPU.
// Drag = orbit, two fingers = pan, pinch = zoom.
//
// Launched with --auto (xcrun devicectl device process launch --console …
// --auto) it runs every spike by itself and prints the numbers ("S2 …",
// "S3 …", "S4 …") to the console.
import CandelabraKit
import CandelabraUI
import Metal
import QuartzCore
import SwiftUI
import UIKit

@main
struct SpikeApp: App {
    @StateObject private var router = SpikeRouter.shared
    var body: some Scene {
        WindowGroup {
            TabView(selection: $router.tab) {
                SpikeScreen().tabItem { Label("Light scene", systemImage: "lightbulb") }.tag(0)
                ReportSpike().tabItem { Label("PDF report", systemImage: "doc.richtext") }.tag(1)
                TextSpike().tabItem { Label("Text", systemImage: "text.viewfinder") }.tag(2)
                BevySpike().tabItem { Label("TM-25 (Bevy)", systemImage: "rays") }.tag(3)
            }
        }
    }
}

/// The Light scene's starting quality by GPU: A14 and newer High, A11–A13
/// Balanced, older (the A10X iPad Pro) Quick.
enum DeviceTier {
    static let quality: String = {
        guard let gpu = MTLCreateSystemDefaultDevice() else { return "quick" }
        if gpu.supportsFamily(.apple7) { return "high" }
        if gpu.supportsFamily(.apple4) { return "balanced" }
        return "quick"
    }()
}

/// What the overlay shows; written by the render thread once a second.
final class SpikeModel: ObservableObject {
    let session = LightSceneSession()
    @Published var line = "starting…"
    /// The scene's control panel: the shared screen `light-scene-panel`,
    /// bound to the viewer in Rust and drawn by CandelabraUI.
    private(set) var store: ScreenStore?

    init() {
        session.setQuality(id: DeviceTier.quality)
        // made with the screen (on the main thread)
        MainActor.assumeIsolated {
            let dark = UITraitCollection.current.userInterfaceStyle == .dark
            let compact = UIDevice.current.userInterfaceIdiom == .phone
            let env = ScreenEnv(lang: ScreenEnv.systemLanguage, dark: dark, compact: compact)
            guard let panel = try? session.panel(env: env.json) else { return }
            let store = ScreenStore(session: panel)
            // the render loop rests when the picture is done: a change wakes it
            store.onReply = { [weak self] in self?.loop.wake() }
            store.onEffect = { print("U0 effect: \($0.fx) \($0.intent)") }
            self.store = store
        }
    }

    // the scripted runs set these; the panel follows (told by Rust)
    @Published var quality = DeviceTier.quality {
        didSet { session.setQuality(id: quality); loop.wake() }
    }
    @Published var scene = "street" {
        didSet { try? session.setScene(id: scene); loop.wake() }
    }
    lazy var loop = RenderLoop(model: self)
}

struct SpikeScreen: View {
    @StateObject private var model = SpikeModel()
    @Environment(\.scenePhase) private var phase
    @Environment(\.horizontalSizeClass) private var width

    var body: some View {
        Group {
            // the panel beside the picture, below it on a narrow screen
            if width == .regular {
                HStack(spacing: 0) {
                    panel.frame(width: 340)
                    picture
                }
            } else {
                VStack(spacing: 0) {
                    picture
                    panel.frame(height: 330)
                }
            }
        }
        .onChange(of: phase) { _, p in
            // no GPU work in the background (iOS refuses it)
            model.loop.active = (p == .active)
        }
        // one GPU-heavy screen at a time: stop tracing on the other tabs
        .onAppear { model.loop.active = (phase == .active) }
        .onDisappear { model.loop.active = false }
        .task {
            if ProcessInfo.processInfo.arguments.contains("--auto") { await autoRun() }
            if ProcessInfo.processInfo.arguments.contains("--u0") { await panelRun() }
        }
    }

    private var picture: some View {
        ZStack(alignment: .top) {
            LightSceneHost(model: model).ignoresSafeArea(edges: .top)
            Text(model.line)
                .font(.system(.caption2, design: .monospaced))
                .foregroundStyle(.white)
                .padding(8)
                .background(.black.opacity(0.55), in: RoundedRectangle(cornerRadius: 8))
                .padding(8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .allowsHitTesting(false)
        }
    }

    @ViewBuilder
    private var panel: some View {
        if let store = model.store {
            ScrollView {
                ScreenView(store: store).padding(12)
            }
            .background(Color(uiColor: .systemBackground))
        } else {
            Text("The panel could not be opened").padding()
        }
    }

    /// U0: what the panel's events cost on this device, while the tracer
    /// runs. A slider drag of 120 steps at the display's rate, in Quick and
    /// in the device's own quality; then a scene switch and the points view.
    func panelRun() async {
        guard let store = model.store else {
            print("U0 no panel")
            return
        }
        let sleep = { (s: Double) in try? await Task.sleep(nanoseconds: UInt64(s * 1e9)) }
        print("U0 device \(UIDevice.current.model) \(UIDevice.current.systemVersion), tier \(DeviceTier.quality), panel \(store.nodeCount) nodes, unknown kinds \(store.unknownKinds)")
        await sleep(3)
        for quality in ["quick", DeviceTier.quality] {
            store.change("quality", quality)
            await sleep(2)
            store.resetTimings()
            for i in 0..<120 {
                store.change("placement/height", 6.0 + Double(i) * 0.05, live: i < 119)
                await sleep(1.0 / 60.0)
            }
            await sleep(1.5)
            let t = store.timings
            print(String(format: "U0 slider drag (%@): %d events, mean %.2f ms, worst %.2f ms, reply %d bytes, shows %@",
                         quality, t.events, t.meanMs, t.worstMs, t.meanBytes,
                         store.node("placement/height")?.p.string("text") ?? "?"))
        }
        store.resetTimings()
        for (node, value) in [("scene/kind", "office"), ("view/mode", "points"), ("scene/kind", "street"),
                              ("view/mode", "isolux"), ("placement/count", "3"), ("view/mode", "render")] {
            store.change(node, value)
            await sleep(1.2)
        }
        let t = store.timings
        print(String(format: "U0 scene and view changes: %d events, mean %.2f ms, worst %.2f ms, reply %d bytes, %d nodes",
                     t.events, t.meanMs, t.worstMs, t.meanBytes, store.nodeCount))
        print(String(format: "U0 memory %.0f MB", footprintMB()))
        print("U0 done")
    }

    /// Every spike in turn, numbers to the console.
    func autoRun() async {
        let sleep = { (s: Double) in try? await Task.sleep(nanoseconds: UInt64(s * 1e9)) }
        print("SPIKE device \(UIDevice.current.model) \(UIDevice.current.systemVersion), tier \(DeviceTier.quality), memory \(String(format: "%.0f", footprintMB())) MB")
        await sleep(3)
        // cheapest first: a slow GPU still gives the Quick numbers
        for (scene, quality) in [("street", "quick"), ("street", "balanced"), ("street", "high"),
                                 ("office", "quick"), ("office", "high")] {
            print("S2 == \(scene) \(quality)")
            model.scene = scene
            model.quality = quality
            await sleep(12)
        }
        model.loop.active = false
        print("S2 memory after the Light scene \(String(format: "%.0f", footprintMB())) MB")
        for t in ["road_luminaire", "fluorescent_luminaire", "road_luminaire"] {
            print("S3 \(t): " + (await runReport(template: t).1).replacingOccurrences(of: "\n", with: " · "))
        }
        for name in ["sketch_not_to_scale", "flat_100dpi"] {
            let r = await runTextReading(named: name)
            print("S4 \(name): " + r.0.replacingOccurrences(of: "\n", with: " · "))
            print("S4 \(name) lines: " + r.1.split(separator: "\n").map { String($0.dropFirst(10)) }.joined(separator: " | "))
        }
        print("SPIKE done")
        // then S1: the Bevy tab runs its own automatic part
        SpikeRouter.shared.tab = 3
    }
}

struct LightSceneHost: UIViewRepresentable {
    let model: SpikeModel
    func makeUIView(context: Context) -> MetalView { MetalView(model: model) }
    func updateUIView(_ view: MetalView, context: Context) {}
}

final class MetalView: UIView {
    let model: SpikeModel
    private var attached = false

    override class var layerClass: AnyClass { CAMetalLayer.self }
    var metalLayer: CAMetalLayer { layer as! CAMetalLayer }

    init(model: SpikeModel) {
        self.model = model
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        let orbit = UIPanGestureRecognizer(target: self, action: #selector(orbit(_:)))
        orbit.maximumNumberOfTouches = 1
        let pan = UIPanGestureRecognizer(target: self, action: #selector(pan(_:)))
        pan.minimumNumberOfTouches = 2
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinch(_:)))
        for g in [orbit, pan, pinch] as [UIGestureRecognizer] { addGestureRecognizer(g) }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    var layerPointer: UInt64 {
        UInt64(UInt(bitPattern: Unmanaged.passUnretained(metalLayer).toOpaque()))
    }

    var pixelSize: (UInt32, UInt32, Float) {
        let s = window?.screen.scale ?? UIScreen.main.scale
        return (UInt32(bounds.width * s), UInt32(bounds.height * s), Float(s))
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard window != nil, bounds.width > 0, bounds.height > 0 else { return }
        metalLayer.contentsScale = window?.screen.scale ?? 2
        let (w, h, s) = pixelSize
        if !attached {
            attach()
        } else {
            model.session.resize(width: w, height: h, scale: s)
            model.loop.wake()
        }
    }

    func attach() {
        let (w, h, s) = pixelSize
        do {
            let gpu = try model.session.attach(layer: layerPointer, width: w, height: h, scale: s)
            model.line = "\(gpu) · \(w)×\(h) px"
            print("S2 attached: \(gpu) · \(w)×\(h) px")
            attached = true
            model.loop.view = self
            model.loop.start()
        } catch {
            model.line = "attach failed: \(error)"
            print("S2 attach failed: \(error)")
        }
    }

    /// After a lost device: a new surface on the same layer.
    func reattach() {
        model.session.detach()
        let (w, h, s) = pixelSize
        _ = try? model.session.attach(layer: layerPointer, width: w, height: h, scale: s)
        model.loop.wake()
    }

    @objc func orbit(_ g: UIPanGestureRecognizer) {
        let t = g.translation(in: self)
        g.setTranslation(.zero, in: self)
        model.session.orbit(dx: Float(t.x), dy: Float(t.y))
        model.loop.wake()
    }

    @objc func pan(_ g: UIPanGestureRecognizer) {
        let t = g.translation(in: self)
        g.setTranslation(.zero, in: self)
        model.session.pan(dx: Float(t.x), dy: Float(t.y), viewHeight: Float(bounds.height))
        model.loop.wake()
    }

    @objc func pinch(_ g: UIPinchGestureRecognizer) {
        model.session.zoom(factor: Float(g.scale))
        g.scale = 1
        model.loop.wake()
    }
}

/// A CADisplayLink on a thread of its own calls `frame`. Stops tracing when
/// the picture has all its samples, until something changes.
final class RenderLoop: NSObject {
    private weak var model: SpikeModel?
    weak var view: MetalView?
    private var thread: Thread?
    private let lock = NSLock()
    private var _active = true
    private var _dirty = true
    private var last: CFTimeInterval = 0
    private var secondStart: CFTimeInterval = 0
    private var frames = 0
    private var callMs: [Double] = []

    init(model: SpikeModel) { self.model = model }

    var active: Bool {
        get { lock.withLock { _active } }
        set { lock.withLock { _active = newValue; _dirty = true } }
    }

    private var wokeAt: CFTimeInterval = CACurrentMediaTime()

    func wake() { lock.withLock { _dirty = true; wokeAt = CACurrentMediaTime() } }

    func start() {
        guard thread == nil else { return }
        let t = Thread { [weak self] in
            guard let self else { return }
            let link = CADisplayLink(target: self, selector: #selector(self.tick(_:)))
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 20, maximum: 60, preferred: 60)
            link.add(to: .current, forMode: .default)
            RunLoop.current.run()
        }
        t.name = "light scene render"
        t.qualityOfService = .userInteractive
        thread = t
        t.start()
    }

    @objc private func tick(_ link: CADisplayLink) {
        let now = CACurrentMediaTime()
        if secondStart == 0 { secondStart = now; last = now }
        let dt = Float(min(now - last, 1.0))  // the real frame time (Rust clamps the animation step)
        last = now
        let (active, dirty) = lock.withLock { (_active, _dirty) }
        guard active, dirty, let model else { return }
        let t0 = CACurrentMediaTime()
        let status = model.session.frame(dt: dt)
        callMs.append((CACurrentMediaTime() - t0) * 1000)
        if status.presented { frames += 1 }
        if status.lost {
            lock.withLock { _dirty = false }
            DispatchQueue.main.async { [weak self] in self?.view?.reattach() }
            return
        }
        if status.converged {
            let since = lock.withLock { () -> CFTimeInterval in _dirty = false; return wokeAt }
            let text = String(format: "converged after %.1f s · ", now - since) + model.session.statusLine()
            print("S2 " + text)
            DispatchQueue.main.async { model.line = text }
        }
        if now - secondStart >= 1 {
            let fps = Double(frames) / (now - secondStart)
            let sorted = callMs.sorted()
            let median = sorted.isEmpty ? 0 : sorted[sorted.count / 2]
            let text = String(format: "%.1f fps · call %.1f ms · %.0f MB\n", fps, median, footprintMB())
                + model.session.statusLine() + (status.converged ? " · done" : "")
            frames = 0
            callMs.removeAll()
            secondStart = now
            print("S2 " + text.replacingOccurrences(of: "\n", with: " · "))
            DispatchQueue.main.async { model.line = text }
        }
    }
}

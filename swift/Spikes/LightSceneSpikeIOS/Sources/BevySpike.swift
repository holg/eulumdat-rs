// Spike S1 on iPhone / iPad: a Bevy app (the TM-25 ray viewer, the same
// plugin as the web's ?wasm=tm25 bundle) drawn into our own UIView, no
// winit. Bevy runs on the main thread, one update per display refresh.
// One finger = orbit, two fingers = pan, pinch = zoom.
// With --auto: 10 s of frames, then 20 close / open cycles (memory each),
// lines "S1 …" on the console.
import CandelabraKit
import QuartzCore
import SwiftUI
import UIKit

/// Which tab is shown (the automatic run switches to the Bevy tab; --s1
/// starts there).
final class SpikeRouter: ObservableObject {
    static let shared = SpikeRouter()
    @Published var tab = ProcessInfo.processInfo.arguments.contains("--s1") ? 3 : 0
}

func thermalState() -> String {
    switch ProcessInfo.processInfo.thermalState {
    case .nominal: return "nominal"
    case .fair: return "fair"
    case .serious: return "serious"
    case .critical: return "critical"
    @unknown default: return "?"
    }
}

struct BevySpike: View {
    @StateObject private var model = BevyModel()
    @Environment(\.scenePhase) private var phase

    var body: some View {
        ZStack(alignment: .top) {
            BevyHost(model: model).ignoresSafeArea()
            Text(model.line)
                .font(.system(.footnote, design: .monospaced))
                .foregroundStyle(.white)
                .padding(10)
                .background(.black.opacity(0.55), in: RoundedRectangle(cornerRadius: 10))
                .padding()
        }
        .onAppear { model.visible = true }
        .onDisappear { model.visible = false }
        .onChange(of: phase) { _, p in model.active = (p == .active) }
    }
}

final class BevyModel: ObservableObject {
    @Published var line = "TM-25 ray viewer (Bevy)…"
    weak var view: BevyUIView?
    var visible = false { didSet { view?.update() } }
    var active = true { didSet { view?.update() } }
}

struct BevyHost: UIViewRepresentable {
    let model: BevyModel
    func makeUIView(context: Context) -> BevyUIView {
        let v = BevyUIView(model: model)
        model.view = v
        return v
    }
    func updateUIView(_ view: BevyUIView, context: Context) {}
}

final class BevyUIView: UIView {
    let model: BevyModel
    private var bevy: BevyView?
    private var link: CADisplayLink?
    private var secondStart: CFTimeInterval = 0
    private var frames = 0
    private var updateMs: [Double] = []
    private var autoStarted = false

    override class var layerClass: AnyClass { CAMetalLayer.self }

    init(model: BevyModel) {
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

    private var pixels: (UInt32, UInt32, Float) {
        let s = window?.screen.scale ?? 2
        return (UInt32(bounds.width * s), UInt32(bounds.height * s), Float(s))
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        (layer as? CAMetalLayer)?.contentsScale = window?.screen.scale ?? 2
        if let bevy {
            let (w, h, s) = pixels
            bevy.resize(width: w, height: h, scale: s)
        }
        update()
    }

    /// Open when shown (and the app active), close when not.
    func update() {
        let want = model.visible && model.active && window != nil && bounds.width > 0
        if want && bevy == nil {
            open()
            let link = CADisplayLink(target: self, selector: #selector(tick(_:)))
            link.add(to: .main, forMode: .common)
            self.link = link
            let args = ProcessInfo.processInfo.arguments
            if args.contains("--auto") || args.contains("--s1"), !autoStarted {
                autoStarted = true
                Task { @MainActor in await self.autoRun() }
            }
        } else if !want && bevy != nil {
            link?.invalidate()
            link = nil
            close()
        }
    }

    @discardableResult
    func open() -> Double {
        guard let path = Bundle.main.path(forResource: "coloured", ofType: "TM25RAY") else {
            model.line = "ray file missing"
            return 0
        }
        let (w, h, s) = pixels
        let ptr = UInt64(UInt(bitPattern: Unmanaged.passUnretained(self).toOpaque()))
        let t0 = CACurrentMediaTime()
        do {
            // --bevy-options msaa0,webgpu,nogpupre,half (for measuring)
            let args = ProcessInfo.processInfo.arguments
            let options = args.firstIndex(of: "--bevy-options").map { args[$0 + 1] } ?? ""
            bevy = try BevyView.tm25(view: ptr, width: w, height: h, scale: s, path: path,
                                     options: options)
            let ms = (CACurrentMediaTime() - t0) * 1000
            print(String(format: "S1 opened in %.0f ms (%u×%u px) · %.0f MB · options %@", ms, w, h,
                         footprintMB(), options))
            return ms
        } catch {
            model.line = "open failed: \(error)"
            print("S1 open failed: \(error)")
            return 0
        }
    }

    func close() {
        bevy?.close()
        bevy = nil
    }

    @objc func tick(_ link: CADisplayLink) {
        guard let bevy else { return }
        let now = CACurrentMediaTime()
        if secondStart == 0 { secondStart = now }
        let t0 = CACurrentMediaTime()
        bevy.frame()
        updateMs.append((CACurrentMediaTime() - t0) * 1000)
        frames += 1
        if now - secondStart >= 1 {
            let sorted = updateMs.sorted()
            let text = String(format: "%.1f fps · update median %.1f ms, max %.1f ms · %.0f MB · thermal %@",
                              Double(frames) / (now - secondStart), sorted[sorted.count / 2],
                              sorted.last ?? 0, footprintMB(), thermalState())
            print("S1 " + text)
            model.line = text
            frames = 0
            updateMs.removeAll()
            secondStart = now
        }
    }

    /// 10 s of frames, then 20 close / open cycles.
    @MainActor func autoRun() async {
        let sleep = { (s: Double) in try? await Task.sleep(nanoseconds: UInt64(s * 1e9)) }
        print(String(format: "S1 == frames · %.0f MB", footprintMB()))
        await sleep(6)
        // a picture of what Bevy drew: Documents/bevy_tm25.png (copied off with
        // xcrun devicectl device copy from --domain-type appDataContainer)
        let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let shot = docs.appendingPathComponent("bevy_tm25.png").path
        try? FileManager.default.removeItem(atPath: shot)
        bevy?.screenshot(path: shot)
        print("S1 screenshot → \(shot)")
        await sleep(4)
        print(String(format: "S1 == cycles · %.0f MB", footprintMB()))
        for i in 1...20 {
            close()
            let afterClose = footprintMB()
            let ms = open()
            print(String(format: "S1 cycle %d: closed → %.0f MB, reopened in %.0f ms", i, afterClose, ms))
            await sleep(1)
        }
        await sleep(3)
        print(String(format: "S1 done · %.0f MB", footprintMB()))
    }

    // touches → the viewer's mouse input
    @objc func orbit(_ g: UIPanGestureRecognizer) { drag(g, button: 0) }
    @objc func pan(_ g: UIPanGestureRecognizer) { drag(g, button: 1) }

    private func drag(_ g: UIPanGestureRecognizer, button: UInt8) {
        guard let bevy else { return }
        switch g.state {
        case .began: bevy.dragBegin(button: button)
        case .changed:
            let t = g.translation(in: self)
            g.setTranslation(.zero, in: self)
            bevy.drag(dx: Float(t.x), dy: Float(t.y))
        default: bevy.dragEnd(button: button)
        }
    }

    @objc func pinch(_ g: UIPinchGestureRecognizer) {
        bevy?.zoom(amount: Float(log(g.scale) * 8))
        g.scale = 1
    }
}

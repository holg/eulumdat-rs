// The Light scene: the path tracer (Rust, wgpu on Metal) drawing into this
// view's CAMetalLayer once per display refresh, the shared panel
// `light-scene-panel` beside it (under it on a phone). Mac: drag turns the
// camera, a right drag (or shift) moves it, scroll and pinch zoom. iPhone /
// iPad: one finger turns, two fingers move, pinch zooms; the frames run on
// a thread of their own, so a slow pass of the tracer never holds a touch
// (on the A10X a High pass takes about a second).
import CandelabraKit
import QuartzCore
import SwiftUI

#if os(macOS)
import AppKit

/// The traced picture.
public final class LightSceneMetalView: NSView {
    let session: LightSceneSession
    private var link: CADisplayLink?
    private var last: CFTimeInterval = 0
    private var attached = false

    public init(session: LightSceneSession) {
        self.session = session
        super.init(frame: .zero)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    public override func makeBackingLayer() -> CALayer {
        let layer = CAMetalLayer()
        // an sRGB view: the tracer's linear output is encoded on write
        layer.pixelFormat = .bgra8Unorm_srgb
        return layer
    }

    private var pixelSize: (UInt32, UInt32, Float) {
        let scale = window?.backingScaleFactor ?? 2
        return (UInt32(max(bounds.width, 1) * scale), UInt32(max(bounds.height, 1) * scale), Float(scale))
    }

    public override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        guard let window else {
            stop()
            return
        }
        guard !attached, let layer = layer as? CAMetalLayer else { return }
        layer.contentsScale = window.backingScaleFactor
        let pointer = UInt64(UInt(bitPattern: Unmanaged.passUnretained(layer).toOpaque()))
        let (w, h, s) = pixelSize
        guard (try? session.attach(layer: pointer, width: w, height: h, scale: s)) != nil else { return }
        attached = true
        let link = displayLink(target: self, selector: #selector(tick(_:)))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    /// Stop drawing (before the view goes).
    public func stop() {
        link?.invalidate()
        link = nil
        if attached {
            session.detach()
            attached = false
        }
    }

    public override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        guard attached else { return }
        (layer as? CAMetalLayer)?.contentsScale = window?.backingScaleFactor ?? 2
        let (w, h, s) = pixelSize
        session.resize(width: w, height: h, scale: s)
    }

    @objc func tick(_ link: CADisplayLink) {
        let now = CACurrentMediaTime()
        let dt = Float(last == 0 ? 1.0 / 60 : min(now - last, 1.0))
        last = now
        if session.frame(dt: dt).lost {
            // the GPU went away: attach again
            stop()
            viewDidMoveToWindow()
        }
    }

    public override func mouseDragged(with event: NSEvent) {
        if event.modifierFlags.contains(.shift) {
            session.pan(dx: Float(event.deltaX), dy: Float(event.deltaY), viewHeight: Float(bounds.height))
        } else {
            session.orbit(dx: Float(event.deltaX), dy: Float(event.deltaY))
        }
    }

    public override func rightMouseDragged(with event: NSEvent) {
        session.pan(dx: Float(event.deltaX), dy: Float(event.deltaY), viewHeight: Float(bounds.height))
    }

    public override func scrollWheel(with event: NSEvent) {
        session.zoom(factor: Float(pow(1.01, event.scrollingDeltaY)))
    }

    public override func magnify(with event: NSEvent) {
        session.zoom(factor: Float(1 + event.magnification))
    }
}

struct LightScenePicture: NSViewRepresentable {
    let session: LightSceneSession

    func makeNSView(context: Context) -> LightSceneMetalView {
        LightSceneMetalView(session: session)
    }

    func updateNSView(_ view: LightSceneMetalView, context: Context) {}

    static func dismantleNSView(_ view: LightSceneMetalView, coordinator: ()) {
        view.stop()
    }
}
#elseif os(iOS)
import UIKit

/// The traced picture.
public final class LightSceneMetalView: UIView {
    let session: LightSceneSession
    private var attached = false
    private let loop: LightSceneLoop

    public override class var layerClass: AnyClass { CAMetalLayer.self }
    private var metalLayer: CAMetalLayer { layer as! CAMetalLayer }

    public init(session: LightSceneSession) {
        self.session = session
        loop = LightSceneLoop(session: session)
        super.init(frame: .zero)
        // an sRGB view: the tracer's linear output is encoded on write
        metalLayer.pixelFormat = .bgra8Unorm_srgb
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

    private var layerPointer: UInt64 {
        UInt64(UInt(bitPattern: Unmanaged.passUnretained(metalLayer).toOpaque()))
    }

    private var pixelSize: (UInt32, UInt32, Float) {
        let s = traitCollection.displayScale > 0 ? traitCollection.displayScale : 2
        let side = { (points: CGFloat) -> UInt32 in
            let pixels = (max(points, 1) * s).rounded()
            return pixels.isFinite ? UInt32(min(pixels, 16384)) : 1
        }
        return (side(bounds.width), side(bounds.height), Float(s))
    }

    public override func layoutSubviews() {
        super.layoutSubviews()
        guard window != nil, bounds.width > 0, bounds.height > 0 else { return }
        metalLayer.contentsScale = traitCollection.displayScale
        let (w, h, s) = pixelSize
        if !attached {
            guard (try? session.attach(layer: layerPointer, width: w, height: h, scale: s)) != nil else { return }
            attached = true
            loop.view = self
            loop.start()
        } else {
            session.resize(width: w, height: h, scale: s)
        }
    }

    public override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { stop() }
    }

    /// After a lost device: a new surface on the same layer.
    func reattach() {
        guard attached else { return }
        session.detach()
        let (w, h, s) = pixelSize
        _ = try? session.attach(layer: layerPointer, width: w, height: h, scale: s)
    }

    /// Stop drawing (before the view goes).
    public func stop() {
        loop.stop()
        if attached {
            session.detach()
            attached = false
        }
    }

    @objc func orbit(_ g: UIPanGestureRecognizer) {
        let t = g.translation(in: self)
        g.setTranslation(.zero, in: self)
        session.orbit(dx: Float(t.x), dy: Float(t.y))
    }

    @objc func pan(_ g: UIPanGestureRecognizer) {
        let t = g.translation(in: self)
        g.setTranslation(.zero, in: self)
        session.pan(dx: Float(t.x), dy: Float(t.y), viewHeight: Float(bounds.height))
    }

    @objc func pinch(_ g: UIPinchGestureRecognizer) {
        session.zoom(factor: Float(g.scale))
        g.scale = 1
    }
}

/// A CADisplayLink on a thread of its own calls `frame` (the session's two
/// locks keep a touch from waiting for the GPU).
final class LightSceneLoop: NSObject {
    private let session: LightSceneSession
    weak var view: LightSceneMetalView?
    private var thread: Thread?
    private let lock = NSLock()
    private var stopped = false
    private var last: CFTimeInterval = 0

    init(session: LightSceneSession) { self.session = session }

    func start() {
        guard thread == nil else { return }
        lock.withLock { stopped = false }
        let t = Thread { [weak self] in
            guard let self else { return }
            let link = CADisplayLink(target: self, selector: #selector(self.tick(_:)))
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 20, maximum: 60, preferred: 60)
            link.add(to: .current, forMode: .default)
            // (returns once the link is gone: its run loop has nothing left)
            RunLoop.current.run()
        }
        t.name = "light scene"
        t.qualityOfService = .userInteractive
        thread = t
        t.start()
    }

    /// No more frames; the thread ends at its next tick.
    func stop() {
        lock.withLock { stopped = true }
        thread = nil
    }

    @objc private func tick(_ link: CADisplayLink) {
        if lock.withLock({ stopped }) {
            link.invalidate()
            return
        }
        let now = CACurrentMediaTime()
        let dt = Float(last == 0 ? 1.0 / 60 : min(now - last, 1.0))
        last = now
        if session.frame(dt: dt).lost {
            DispatchQueue.main.async { [weak self] in self?.view?.reattach() }
        }
    }
}

struct LightScenePicture: UIViewRepresentable {
    let session: LightSceneSession

    func makeUIView(context: Context) -> LightSceneMetalView {
        LightSceneMetalView(session: session)
    }

    func updateUIView(_ view: LightSceneMetalView, context: Context) {}

    static func dismantleUIView(_ view: LightSceneMetalView, coordinator: ()) {
        view.stop()
    }
}
#endif

/// The Light scene tool: the picture, the shared panel beside it.
public struct LightSceneToolView: View {
    let session: LightSceneSession
    let panel: ScreenStore

    public init(session: LightSceneSession, panel: ScreenStore) {
        self.session = session
        self.panel = panel
    }

    public var body: some View {
        ToolSplit(panel: panel) {
            LightScenePicture(session: session)
                .accessibilityIdentifier("light-scene-picture")
        }
        .onAppear { _ = session.useAppLuminaire() }
    }
}

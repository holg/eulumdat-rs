// The TM-25 ray viewer (Mac, iPhone, iPad) (what tm25.eu shows): the shared panel
// `tm25-panel` reads the ray file; the rays are drawn beside it by the Light
// scene's engine (Rust, wgpu on Metal: `eulumdat_rt::rays`) into this view's
// CAMetalLayer, only when something changed. Drag turns the camera, a right
// drag / two fingers move it, scroll and pinch zoom.
import CandelabraKit
import QuartzCore
import SwiftUI

#if os(macOS)
import AppKit

/// The rays' picture.
public final class RaysMetalView: NSView {
    let session: RaySession
    private var link: CADisplayLink?
    private var attached = false

    public init(session: RaySession) {
        self.session = session
        super.init(frame: .zero)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    public override func makeBackingLayer() -> CALayer {
        let layer = CAMetalLayer()
        layer.pixelFormat = .bgra8Unorm_srgb
        return layer
    }

    /// The layer's size in pixels, held to what a GPU texture can be.
    private var pixelSize: (UInt32, UInt32, Float) {
        let scale = window?.backingScaleFactor ?? 2
        let side = { (points: CGFloat) -> UInt32 in
            let pixels = (max(points, 1) * scale).rounded()
            return pixels.isFinite ? UInt32(min(pixels, 16384)) : 1
        }
        return (side(bounds.width), side(bounds.height), Float(scale))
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
        _ = session.frame()
    }

    public override func mouseDragged(with event: NSEvent) {
        if event.modifierFlags.contains(.shift) {
            session.pan(dx: Float(event.deltaX), dy: Float(event.deltaY))
        } else {
            session.orbit(dx: Float(event.deltaX), dy: Float(event.deltaY))
        }
    }

    public override func rightMouseDragged(with event: NSEvent) {
        session.pan(dx: Float(event.deltaX), dy: Float(event.deltaY))
    }

    public override func scrollWheel(with event: NSEvent) {
        session.zoom(factor: Float(pow(0.997, event.scrollingDeltaY)))
    }

    public override func magnify(with event: NSEvent) {
        session.zoom(factor: Float(1 / max(1 + event.magnification, 0.1)))
    }
}

struct RaysPicture: NSViewRepresentable {
    let session: RaySession

    func makeNSView(context: Context) -> RaysMetalView {
        RaysMetalView(session: session)
    }

    func updateNSView(_ view: RaysMetalView, context: Context) {}

    static func dismantleNSView(_ view: RaysMetalView, coordinator: ()) {
        view.stop()
    }
}
#elseif os(iOS)
import UIKit

/// The rays' picture: one finger turns the camera, two move it, pinch zooms.
public final class RaysMetalView: UIView {
    let session: RaySession
    private var link: CADisplayLink?
    private var attached = false

    public override class var layerClass: AnyClass { CAMetalLayer.self }
    private var metalLayer: CAMetalLayer { layer as! CAMetalLayer }

    public init(session: RaySession) {
        self.session = session
        super.init(frame: .zero)
        metalLayer.pixelFormat = .bgra8Unorm_srgb
        isMultipleTouchEnabled = true
        // (not named `move`: UIResponder has a `move:` action of its own)
        let turn = UIPanGestureRecognizer(target: self, action: #selector(turned(_:)))
        turn.maximumNumberOfTouches = 1
        let shift = UIPanGestureRecognizer(target: self, action: #selector(shifted(_:)))
        shift.minimumNumberOfTouches = 2
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched(_:)))
        for g in [turn, shift, pinch] as [UIGestureRecognizer] { addGestureRecognizer(g) }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    private var layerPointer: UInt64 {
        UInt64(UInt(bitPattern: Unmanaged.passUnretained(metalLayer).toOpaque()))
    }

    /// The layer's size in pixels, held to what a GPU texture can be.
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
            let link = CADisplayLink(target: self, selector: #selector(tick(_:)))
            link.add(to: .main, forMode: .common)
            self.link = link
        } else {
            session.resize(width: w, height: h, scale: s)
        }
    }

    public override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { stop() }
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

    @objc func tick(_ link: CADisplayLink) {
        _ = session.frame()
    }

    @objc func turned(_ g: UIPanGestureRecognizer) {
        let t = g.translation(in: self)
        g.setTranslation(.zero, in: self)
        session.orbit(dx: Float(t.x), dy: Float(t.y))
    }

    @objc func shifted(_ g: UIPanGestureRecognizer) {
        let t = g.translation(in: self)
        g.setTranslation(.zero, in: self)
        session.pan(dx: Float(t.x), dy: Float(t.y))
    }

    @objc func pinched(_ g: UIPinchGestureRecognizer) {
        session.zoom(factor: Float(1 / max(g.scale, 0.1)))
        g.scale = 1
    }
}

struct RaysPicture: UIViewRepresentable {
    let session: RaySession

    func makeUIView(context: Context) -> RaysMetalView {
        RaysMetalView(session: session)
    }

    func updateUIView(_ view: RaysMetalView, context: Context) {}

    static func dismantleUIView(_ view: RaysMetalView, coordinator: ()) {
        view.stop()
    }
}
#endif

/// The TM-25 tool: the rays' picture, the shared panel beside it.
public struct Tm25ToolView: View {
    let session: RaySession
    let panel: ScreenStore

    public init(session: RaySession, panel: ScreenStore) {
        self.session = session
        self.panel = panel
    }

    public var body: some View {
        ToolSplit(panel: panel) {
            RaysPicture(session: session)
                .background(Color(red: 0.05, green: 0.06, blue: 0.08))
                .accessibilityIdentifier("tm25-picture")
        }
    }
}

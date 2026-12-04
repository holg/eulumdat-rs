// The globe of geodb-rs (Mac, iPhone, iPad): drawn by Rust (wgpu on Metal) into this
// view's CAMetalLayer, the shared panel `globe-panel` beside it. Drag turns
// the globe, scroll and pinch zoom, a click flies there and lists the cities
// around, a double click zooms in a step. When a tool asked for a place, the
// panel's "Use this place" hands it back (the shell does that).
import CandelabraKit
import QuartzCore
import SwiftUI

#if os(macOS)
import AppKit

/// The globe's picture.
public final class GlobeMetalView: NSView {
    let session: GlobeSession
    private var link: CADisplayLink?
    private var last: CFTimeInterval = 0
    private var attached = false
    /// A drag since the button went down (no tap then).
    private var dragged = false

    public init(session: GlobeSession) {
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

    /// The layer's size in pixels, held to what a GPU texture can be (a
    /// runaway layout made it billions wide: the conversion trapped).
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
        let now = CACurrentMediaTime()
        let dt = Float(last == 0 ? 1.0 / 60 : min(now - last, 1.0))
        last = now
        _ = session.frame(dt: dt)
    }

    public override func mouseDown(with event: NSEvent) {
        dragged = false
    }

    public override func mouseDragged(with event: NSEvent) {
        dragged = true
        session.drag(dx: Float(event.deltaX), dy: Float(event.deltaY))
    }

    public override func mouseUp(with event: NSEvent) {
        guard !dragged else { return }
        let at = convert(event.locationInWindow, from: nil)
        // (points from the top left)
        session.tap(x: Float(at.x), y: Float(bounds.height - at.y), twice: event.clickCount >= 2)
    }

    public override func scrollWheel(with event: NSEvent) {
        session.zoom(factor: Float(pow(0.997, event.scrollingDeltaY)))
    }

    public override func magnify(with event: NSEvent) {
        session.zoom(factor: Float(1 / max(1 + event.magnification, 0.1)))
    }
}

struct GlobePicture: NSViewRepresentable {
    let session: GlobeSession

    func makeNSView(context: Context) -> GlobeMetalView {
        GlobeMetalView(session: session)
    }

    func updateNSView(_ view: GlobeMetalView, context: Context) {}

    static func dismantleNSView(_ view: GlobeMetalView, coordinator: ()) {
        view.stop()
    }
}
#elseif os(iOS)
import UIKit

/// The globe's picture: one finger turns the globe, pinch zooms, a tap
/// flies there and lists the cities around, a double tap zooms in a step.
public final class GlobeMetalView: UIView {
    let session: GlobeSession
    private var link: CADisplayLink?
    private var last: CFTimeInterval = 0
    private var attached = false

    public override class var layerClass: AnyClass { CAMetalLayer.self }
    private var metalLayer: CAMetalLayer { layer as! CAMetalLayer }

    public init(session: GlobeSession) {
        self.session = session
        super.init(frame: .zero)
        metalLayer.pixelFormat = .bgra8Unorm_srgb
        isMultipleTouchEnabled = true
        let drag = UIPanGestureRecognizer(target: self, action: #selector(drag(_:)))
        drag.maximumNumberOfTouches = 1
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinch(_:)))
        let twice = UITapGestureRecognizer(target: self, action: #selector(tapTwice(_:)))
        twice.numberOfTapsRequired = 2
        let once = UITapGestureRecognizer(target: self, action: #selector(tapOnce(_:)))
        once.require(toFail: twice)
        for g in [drag, pinch, twice, once] as [UIGestureRecognizer] { addGestureRecognizer(g) }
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
        let now = CACurrentMediaTime()
        let dt = Float(last == 0 ? 1.0 / 60 : min(now - last, 1.0))
        last = now
        _ = session.frame(dt: dt)
    }

    @objc func drag(_ g: UIPanGestureRecognizer) {
        let t = g.translation(in: self)
        g.setTranslation(.zero, in: self)
        session.drag(dx: Float(t.x), dy: Float(t.y))
    }

    @objc func pinch(_ g: UIPinchGestureRecognizer) {
        session.zoom(factor: Float(1 / max(g.scale, 0.1)))
        g.scale = 1
    }

    @objc func tapOnce(_ g: UITapGestureRecognizer) {
        let at = g.location(in: self)
        session.tap(x: Float(at.x), y: Float(at.y), twice: false)
    }

    @objc func tapTwice(_ g: UITapGestureRecognizer) {
        let at = g.location(in: self)
        session.tap(x: Float(at.x), y: Float(at.y), twice: true)
    }
}

struct GlobePicture: UIViewRepresentable {
    let session: GlobeSession

    func makeUIView(context: Context) -> GlobeMetalView {
        GlobeMetalView(session: session)
    }

    func updateUIView(_ view: GlobeMetalView, context: Context) {}

    static func dismantleUIView(_ view: GlobeMetalView, coordinator: ()) {
        view.stop()
    }
}
#endif

/// The leading cities' names over the picture, drawn into the size the
/// picture has: they never size anything. (They were views placed by
/// alignment guides in a stack beside the picture: the stack grew to hold
/// them, the picture with it, the names moved out further, and the size
/// ran away until the layer could not be made.)
struct GlobeLabels: View {
    let session: GlobeSession

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30)) { _ in
            Canvas { context, size in
                for label in session.labels() {
                    let at = CGPoint(x: CGFloat(label.x) + 7, y: CGFloat(label.y))
                    guard at.x < size.width, at.y > 0, at.y < size.height else { continue }
                    var shadow = context
                    shadow.opacity = 0.8
                    shadow.draw(
                        Text(label.text).font(.system(size: 12)).foregroundStyle(.black),
                        at: CGPoint(x: at.x + 1, y: at.y + 1), anchor: .leading)
                    context.draw(
                        Text(label.text).font(.system(size: 12))
                            .foregroundStyle(Color(red: 1, green: 0.925, blue: 0.784)),
                        at: at, anchor: .leading)
                }
            }
        }
        .allowsHitTesting(false)
    }
}

/// The globe tool: the picture, the shared panel beside it.
public struct GlobeToolView: View {
    let session: GlobeSession
    let panel: ScreenStore

    public init(session: GlobeSession, panel: ScreenStore) {
        self.session = session
        self.panel = panel
    }

    public var body: some View {
        ToolSplit(panel: panel) {
            GlobePicture(session: session)
                .overlay { GlobeLabels(session: session) }
                .background(Color(red: 0.016, green: 0.024, blue: 0.055))
                .accessibilityIdentifier("globe-picture")
        }
    }
}

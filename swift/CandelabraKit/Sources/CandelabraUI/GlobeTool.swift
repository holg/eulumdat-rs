// The globe of geodb-rs on the Mac: drawn by Rust (wgpu on Metal) into this
// view's CAMetalLayer, the shared panel `globe-panel` beside it. Drag turns
// the globe, scroll and pinch zoom, a click flies there and lists the cities
// around, a double click zooms in a step. When a tool asked for a place, the
// panel's "Use this place" hands it back (the shell does that).
#if os(macOS)
import AppKit
import CandelabraKit
import QuartzCore
import SwiftUI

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

/// The leading cities' names over the picture.
struct GlobeLabels: View {
    let session: GlobeSession

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30)) { _ in
            ZStack(alignment: .topLeading) {
                ForEach(Array(session.labels().enumerated()), id: \.offset) { _, label in
                    Text(label.text)
                        .font(.system(size: 12))
                        .foregroundStyle(Color(red: 1, green: 0.925, blue: 0.784))
                        .shadow(color: .black.opacity(0.8), radius: 1, x: 1, y: 1)
                        .fixedSize()
                        .alignmentGuide(.leading) { _ in -CGFloat(label.x) - 7 }
                        .alignmentGuide(.top) { d in -CGFloat(label.y) + d.height / 2 }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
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
        HStack(spacing: 0) {
            ZStack {
                GlobePicture(session: session)
                GlobeLabels(session: session)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Color(red: 0.016, green: 0.024, blue: 0.055))
            .accessibilityIdentifier("globe-picture")
            Divider()
            ScrollView {
                ScreenView(store: panel).padding(12)
            }
            .frame(width: 340)
            .toasts(of: panel)
        }
    }
}
#endif

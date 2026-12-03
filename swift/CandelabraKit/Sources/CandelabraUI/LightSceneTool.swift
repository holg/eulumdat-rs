// The Light scene on the Mac: the path tracer (Rust, wgpu on Metal) drawing
// into this view's CAMetalLayer once per display refresh, the shared panel
// `light-scene-panel` beside it. Drag turns the camera, a right drag (or
// shift) moves it, scroll and pinch zoom.
#if os(macOS)
import AppKit
import CandelabraKit
import QuartzCore
import SwiftUI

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

/// The Light scene tool: the picture, the shared panel beside it.
public struct LightSceneToolView: View {
    let session: LightSceneSession
    let panel: ScreenStore

    public init(session: LightSceneSession, panel: ScreenStore) {
        self.session = session
        self.panel = panel
    }

    public var body: some View {
        HStack(spacing: 0) {
            LightScenePicture(session: session)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .accessibilityIdentifier("light-scene-picture")
            Divider()
            ScrollView {
                ScreenView(store: panel).padding(12)
            }
            .frame(width: 340)
            .toasts(of: panel)
        }
        .onAppear { _ = session.useAppLuminaire() }
    }
}
#endif

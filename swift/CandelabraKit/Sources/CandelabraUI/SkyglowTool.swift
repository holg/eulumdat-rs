// The Skyglow demo (Mac, iPhone, iPad): eulumdat-bevy's SkyglowPlugin (Rust, Bevy on
// Metal) drawing into this view's CAMetalLayer, driven once per display
// refresh, the shared panel `skyglow-panel` beside it. The demo reads the
// mouse and the keyboard as in its own window: left drag and the arrow
// keys look, W A S D move, Space switches the lighting, its buttons and
// sliders follow the pointer.
import CandelabraKit
import QuartzCore
import SwiftUI

#if os(macOS)
import AppKit

/// The web's `KeyboardEvent.code` of a Mac key (what the demo reads).
func webKeyCode(_ event: NSEvent) -> String? {
    switch event.keyCode {
    case 49: return "Space"
    case 123: return "ArrowLeft"
    case 124: return "ArrowRight"
    case 125: return "ArrowDown"
    case 126: return "ArrowUp"
    case 33: return "BracketLeft"
    case 30: return "BracketRight"
    case 27: return "Minus"
    case 24: return "Equal"
    case 53: return "Escape"
    case 36: return "Enter"
    case 48: return "Tab"
    default: break
    }
    guard let c = event.charactersIgnoringModifiers?.lowercased().first else { return nil }
    if c.isLetter, c.isASCII { return "Key" + String(c).uppercased() }
    if c.isNumber, c.isASCII { return "Digit" + String(c) }
    return nil
}

/// A Bevy app of eulumdat-bevy in the app's window.
public final class BevyHostView: NSView {
    private let make: (UInt64, UInt32, UInt32, Float) throws -> BevyView
    private let onMake: ((BevyView) -> Void)?
    private let onFrame: ((BevyView, Int) -> Void)?
    private(set) var bevy: BevyView?
    private var link: CADisplayLink?
    private var tracking: NSTrackingArea?

    /// `make`: the Bevy app for the view (pointer, pixels, scale);
    /// `onMake`: told the app once it runs; `onFrame`: after each frame
    /// (with the frame's number).
    public init(
        make: @escaping (UInt64, UInt32, UInt32, Float) throws -> BevyView,
        onMake: ((BevyView) -> Void)? = nil,
        onFrame: ((BevyView, Int) -> Void)? = nil
    ) {
        self.make = make
        self.onMake = onMake
        self.onFrame = onFrame
        super.init(frame: .zero)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    public override func makeBackingLayer() -> CALayer { CAMetalLayer() }
    public override var acceptsFirstResponder: Bool { true }
    public override var isFlipped: Bool { true }

    private var pixels: (UInt32, UInt32, Float) {
        let s = window?.backingScaleFactor ?? 2
        return (UInt32(max(bounds.width, 1) * s), UInt32(max(bounds.height, 1) * s), Float(s))
    }

    public override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        guard let window else {
            stop()
            return
        }
        guard bevy == nil else { return }
        (layer as? CAMetalLayer)?.contentsScale = window.backingScaleFactor
        let (w, h, s) = pixels
        let ptr = UInt64(UInt(bitPattern: Unmanaged.passUnretained(self).toOpaque()))
        bevy = try? make(ptr, w, h, s)
        if let bevy { onMake?(bevy) }
        let link = displayLink(target: self, selector: #selector(tick(_:)))
        link.add(to: .main, forMode: .common)
        self.link = link
        window.makeFirstResponder(self)
    }

    /// End the Bevy app (before the view goes).
    public func stop() {
        link?.invalidate()
        link = nil
        bevy?.close()
        bevy = nil
    }

    public override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        let (w, h, s) = pixels
        bevy?.resize(width: w, height: h, scale: s)
    }

    public override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let tracking { removeTrackingArea(tracking) }
        let area = NSTrackingArea(rect: bounds, options: [.mouseMoved, .activeInKeyWindow, .inVisibleRect], owner: self)
        addTrackingArea(area)
        tracking = area
    }

    private var frames = 0

    @objc func tick(_ link: CADisplayLink) {
        bevy?.frame()
        frames += 1
        if let bevy { onFrame?(bevy, frames) }
        // a check: one frame saved (`CANDELABRA_BEVY_SHOT=out.png`)
        if frames == 240, let path = ProcessInfo.processInfo.environment["CANDELABRA_BEVY_SHOT"] {
            bevy?.screenshot(path: path)
        }
    }

    private func point(_ event: NSEvent) {
        let at = convert(event.locationInWindow, from: nil)
        bevy?.pointer(x: Float(at.x), y: Float(at.y))
    }

    public override func mouseMoved(with event: NSEvent) { point(event) }
    public override func mouseDown(with event: NSEvent) {
        window?.makeFirstResponder(self)
        point(event)
        bevy?.dragBegin(button: 0)
    }
    public override func mouseUp(with event: NSEvent) {
        point(event)
        bevy?.dragEnd(button: 0)
    }
    public override func rightMouseDown(with event: NSEvent) {
        point(event)
        bevy?.dragBegin(button: 1)
    }
    public override func rightMouseUp(with event: NSEvent) { bevy?.dragEnd(button: 1) }
    public override func mouseDragged(with event: NSEvent) {
        point(event)
        bevy?.drag(dx: Float(event.deltaX), dy: Float(event.deltaY))
    }
    public override func rightMouseDragged(with event: NSEvent) {
        point(event)
        bevy?.drag(dx: Float(event.deltaX), dy: Float(event.deltaY))
    }
    public override func scrollWheel(with event: NSEvent) {
        bevy?.zoom(amount: Float(event.scrollingDeltaY / 10))
    }
    public override func keyDown(with event: NSEvent) {
        guard !event.isARepeat, let code = webKeyCode(event) else { return }
        bevy?.key(code: code, pressed: true)
    }
    public override func keyUp(with event: NSEvent) {
        guard let code = webKeyCode(event) else { return }
        bevy?.key(code: code, pressed: false)
    }
}

struct BevyPicture: NSViewRepresentable {
    let make: (UInt64, UInt32, UInt32, Float) throws -> BevyView
    var onMake: ((BevyView) -> Void)? = nil
    var onFrame: ((BevyView, Int) -> Void)? = nil

    func makeNSView(context: Context) -> BevyHostView {
        BevyHostView(make: make, onMake: onMake, onFrame: onFrame)
    }
    func updateNSView(_ view: BevyHostView, context: Context) {}
    static func dismantleNSView(_ view: BevyHostView, coordinator: ()) { view.stop() }
}
#elseif os(iOS)
import UIKit

/// The web's `KeyboardEvent.code` of a key of an iPad's keyboard (what the
/// demo reads).
func webKeyCode(_ key: UIKey) -> String? {
    switch key.keyCode {
    case .keyboardSpacebar: return "Space"
    case .keyboardLeftArrow: return "ArrowLeft"
    case .keyboardRightArrow: return "ArrowRight"
    case .keyboardDownArrow: return "ArrowDown"
    case .keyboardUpArrow: return "ArrowUp"
    case .keyboardOpenBracket: return "BracketLeft"
    case .keyboardCloseBracket: return "BracketRight"
    case .keyboardHyphen: return "Minus"
    case .keyboardEqualSign: return "Equal"
    case .keyboardEscape: return "Escape"
    case .keyboardReturnOrEnter: return "Enter"
    case .keyboardTab: return "Tab"
    default: break
    }
    guard let c = key.charactersIgnoringModifiers.lowercased().first else { return nil }
    if c.isLetter, c.isASCII { return "Key" + String(c).uppercased() }
    if c.isNumber, c.isASCII { return "Digit" + String(c) }
    return nil
}

/// A Bevy app of eulumdat-bevy in the app's window: one finger drags (the
/// demo's left button: looks, presses its buttons), two fingers drag with
/// the right button, pinch zooms, an iPad's keyboard is the demo's.
public final class BevyHostView: UIView {
    private let make: (UInt64, UInt32, UInt32, Float) throws -> BevyView
    private let onMake: ((BevyView) -> Void)?
    private let onFrame: ((BevyView, Int) -> Void)?
    private(set) var bevy: BevyView?
    private var link: CADisplayLink?
    private var frames = 0

    public override class var layerClass: AnyClass { CAMetalLayer.self }
    public override var canBecomeFirstResponder: Bool { true }

    /// `make`: the Bevy app for the view (pointer, pixels, scale);
    /// `onMake`: told the app once it runs; `onFrame`: after each frame
    /// (with the frame's number).
    public init(
        make: @escaping (UInt64, UInt32, UInt32, Float) throws -> BevyView,
        onMake: ((BevyView) -> Void)? = nil,
        onFrame: ((BevyView, Int) -> Void)? = nil
    ) {
        self.make = make
        self.onMake = onMake
        self.onFrame = onFrame
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        let one = UIPanGestureRecognizer(target: self, action: #selector(dragOne(_:)))
        one.maximumNumberOfTouches = 1
        let two = UIPanGestureRecognizer(target: self, action: #selector(dragTwo(_:)))
        two.minimumNumberOfTouches = 2
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinch(_:)))
        let tap = UITapGestureRecognizer(target: self, action: #selector(tap(_:)))
        for g in [one, two, pinch, tap] as [UIGestureRecognizer] { addGestureRecognizer(g) }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    private var pixels: (UInt32, UInt32, Float) {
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
        (layer as? CAMetalLayer)?.contentsScale = traitCollection.displayScale
        let (w, h, s) = pixels
        if let bevy {
            bevy.resize(width: w, height: h, scale: s)
            return
        }
        let ptr = UInt64(UInt(bitPattern: Unmanaged.passUnretained(self).toOpaque()))
        bevy = try? make(ptr, w, h, s)
        guard let bevy else { return }
        onMake?(bevy)
        let link = CADisplayLink(target: self, selector: #selector(tick(_:)))
        link.add(to: .main, forMode: .common)
        self.link = link
        becomeFirstResponder()
    }

    public override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { stop() }
    }

    /// End the Bevy app (before the view goes).
    public func stop() {
        link?.invalidate()
        link = nil
        bevy?.close()
        bevy = nil
    }

    @objc func tick(_ link: CADisplayLink) {
        guard let bevy else { return }
        bevy.frame()
        frames += 1
        onFrame?(bevy, frames)
    }

    private func point(_ g: UIGestureRecognizer) {
        let at = g.location(in: self)
        bevy?.pointer(x: Float(at.x), y: Float(at.y))
    }

    private func drag(_ g: UIPanGestureRecognizer, button: UInt8) {
        guard let bevy else { return }
        point(g)
        switch g.state {
        case .began:
            bevy.dragBegin(button: button)
        case .changed:
            let t = g.translation(in: self)
            g.setTranslation(.zero, in: self)
            bevy.drag(dx: Float(t.x), dy: Float(t.y))
        default:
            bevy.dragEnd(button: button)
        }
    }

    @objc func dragOne(_ g: UIPanGestureRecognizer) { drag(g, button: 0) }
    @objc func dragTwo(_ g: UIPanGestureRecognizer) { drag(g, button: 1) }

    @objc func pinch(_ g: UIPinchGestureRecognizer) {
        bevy?.zoom(amount: Float(log(max(g.scale, 0.01)) * 8))
        g.scale = 1
    }

    /// A tap is a click of the left button where it is (the demo's buttons).
    @objc func tap(_ g: UITapGestureRecognizer) {
        point(g)
        bevy?.dragBegin(button: 0)
        bevy?.dragEnd(button: 0)
    }

    public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var other = Set<UIPress>()
        for press in presses {
            if let key = press.key, let code = webKeyCode(key) {
                bevy?.key(code: code, pressed: true)
            } else {
                other.insert(press)
            }
        }
        if !other.isEmpty { super.pressesBegan(other, with: event) }
    }

    public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var other = Set<UIPress>()
        for press in presses {
            if let key = press.key, let code = webKeyCode(key) {
                bevy?.key(code: code, pressed: false)
            } else {
                other.insert(press)
            }
        }
        if !other.isEmpty { super.pressesEnded(other, with: event) }
    }
}

struct BevyPicture: UIViewRepresentable {
    let make: (UInt64, UInt32, UInt32, Float) throws -> BevyView
    var onMake: ((BevyView) -> Void)? = nil
    var onFrame: ((BevyView, Int) -> Void)? = nil

    func makeUIView(context: Context) -> BevyHostView {
        BevyHostView(make: make, onMake: onMake, onFrame: onFrame)
    }
    func updateUIView(_ view: BevyHostView, context: Context) {}
    static func dismantleUIView(_ view: BevyHostView, coordinator: ()) { view.stop() }
}
#endif

/// The Skyglow tool: the demo, the shared panel beside it.
public struct SkyglowToolView: View {
    let panel: ScreenStore
    let scene: String
    let assets: String

    public init(panel: ScreenStore, scene: String, assets: String) {
        self.panel = panel
        self.scene = scene
        self.assets = assets
    }

    public var body: some View {
        ToolSplit(panel: panel) {
            BevyPicture { ptr, w, h, s in
                try BevyView.skyglow(view: ptr, width: w, height: h, scale: s, scene: scene, assets: assets, options: DeviceGPU.bevyOptions)
            }
            .background(.black)
            // (another scene: another Bevy app)
            .id(scene)
            .accessibilityIdentifier("skyglow-picture")
        }
    }
}

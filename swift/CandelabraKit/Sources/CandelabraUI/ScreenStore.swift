// A running screen as SwiftUI sees it: one observable box per node, so a
// reply from the session redraws only the views of the nodes it names.
import CandelabraKit
import CoreGraphics
import Foundation
import Observation

/// One node. Its view observes this box, nothing else.
@Observable
public final class NodeBox: Identifiable {
    public var node: UINode
    public var id: String { node.id }
    init(_ node: UINode) { self.node = node }
}

/// How long events take: sent to applied (the round trip a slider's
/// drag feels), for the spike's read-out and the device measurements.
public struct ScreenTimings: Sendable {
    public var events = 0
    /// Events that never went: a newer one of their kind took their place.
    public var replaced = 0
    public var totalMs = 0.0
    public var worstMs = 0.0
    public var replyBytes = 0
    public var meanMs: Double { events == 0 ? 0 : totalMs / Double(events) }
    public var meanBytes: Int { events == 0 ? 0 : replyBytes / events }
}

/// Tells the store when the screen changed by itself (called on a Rust
/// thread): the changes are fetched on the store's queue and applied on
/// the main thread.
private final class Observer: SessionObserver, @unchecked Sendable {
    let session: ScreenSession
    let queue: DispatchQueue
    weak var store: ScreenStore?

    init(session: ScreenSession, queue: DispatchQueue) {
        self.session = session
        self.queue = queue
    }

    func changed() {
        queue.async { [self] in
            let reply = session.takeChanges()
            DispatchQueue.main.async { [weak store] in
                if let decoded = UIReply.decode(reply) { store?.apply(decoded) }
            }
        }
    }
}

/// An event that waits for its turn and may be replaced by a newer one of
/// its kind meanwhile (a handle's position while it is dragged).
private final class Slot: @unchecked Sendable {
    private let lock = NSLock()
    private var json: String?

    init(_ json: String) { self.json = json }

    /// False when the event has gone to the screen already.
    func replace(_ newer: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        guard json != nil else { return false }
        json = newer
        return true
    }

    func take() -> String? {
        lock.lock()
        defer { lock.unlock() }
        let taken = json
        json = nil
        return taken
    }
}

/// The screen: its nodes, the way to send events, its pictures.
@MainActor
@Observable
public final class ScreenStore {
    public let session: ScreenSession
    @ObservationIgnored private var boxes: [String: NodeBox] = [:]
    /// Changes when a node comes or goes (a view that looks one up by id
    /// and found none reads this, so it draws once the node is there).
    public private(set) var generation = 0
    public private(set) var rootId = "root"
    /// The highest event the screen has seen.
    public private(set) var ack: UInt64 = 0
    public private(set) var rev: UInt64 = 0
    /// What the screen asks its shell to do.
    @ObservationIgnored public var onEffect: ((ShellEffect) -> Void)?
    /// After an event's reply was applied (a host that draws on demand
    /// starts drawing again).
    @ObservationIgnored public var onReply: (() -> Void)?
    @ObservationIgnored public private(set) var timings = ScreenTimings()

    @ObservationIgnored private var seq: UInt64 = 0
    /// Events go to the session in order, off the main thread.
    @ObservationIgnored private let queue = DispatchQueue(label: "eu.trahe.candelabra.screen", qos: .userInteractive)
    @ObservationIgnored private let observer: Observer
    /// Events that wait and may still be replaced, by their key.
    @ObservationIgnored private var slots: [String: Slot] = [:]
    @ObservationIgnored private var images: [ImageKey: CGImage] = [:]
    @ObservationIgnored private var imagesWanted: Set<ImageKey> = []
    /// Counts pictures made (views waiting for one read it).
    public private(set) var imageGeneration = 0

    public init(session: ScreenSession) {
        self.session = session
        observer = Observer(session: session, queue: queue)
        if let reply = UIReply.decode(session.snapshot()) {
            apply(reply)
        }
        observer.store = self
        session.setObserver(observer: observer)
    }

    /// Stop listening to the session (when the screen goes away).
    public func close() {
        session.setObserver(observer: nil)
    }

    public func box(_ id: String) -> NodeBox? { boxes[id] }
    public func node(_ id: String) -> UINode? { boxes[id]?.node }
    public var nodeCount: Int { boxes.count }
    /// The kinds this screen uses that the renderer does not know.
    public var unknownKinds: [String] {
        Array(Set(boxes.values.filter { $0.node.kind == .unknown }.map(\.node.kindName))).sorted()
    }

    // MARK: events

    private func nextSeq() -> UInt64 {
        seq += 1
        return seq
    }

    /// Send an event (built with the next sequence number).
    public func send(_ event: (UInt64) -> String) {
        // what comes after this event must not overtake it
        slots.removeAll()
        let json = event(nextSeq())
        let sent = CFAbsoluteTimeGetCurrent()
        queue.async { [weak self, session] in
            let reply = try? session.dispatch(event: json)
            DispatchQueue.main.async { self?.applied(reply, sent: sent) }
        }
    }

    /// Send an event of which only the newest matters (a handle's place
    /// while it is dragged): while one of the same `key` still waits for
    /// the screen, the new one takes its place. The screen then follows
    /// the pointer as fast as it can, and never falls behind it.
    public func sendLatest(_ key: String, _ event: (UInt64) -> String) {
        let json = event(nextSeq())
        if let waiting = slots[key], waiting.replace(json) {
            timings.replaced += 1
            return
        }
        let slot = Slot(json)
        slots[key] = slot
        let sent = CFAbsoluteTimeGetCurrent()
        queue.async { [weak self, session] in
            guard let json = slot.take() else { return }
            let reply = try? session.dispatch(event: json)
            DispatchQueue.main.async {
                guard let self else { return }
                if self.slots[key] === slot { self.slots[key] = nil }
                self.applied(reply, sent: sent)
            }
        }
    }

    private func applied(_ reply: String?, sent: CFAbsoluteTime) {
        guard let reply, let decoded = UIReply.decode(reply) else { return }
        apply(decoded)
        let ms = (CFAbsoluteTimeGetCurrent() - sent) * 1000
        timings.events += 1
        timings.totalMs += ms
        timings.worstMs = max(timings.worstMs, ms)
        timings.replyBytes += reply.utf8.count
        onReply?()
    }

    public func change(_ node: String, _ value: Any, live: Bool = false) {
        send { UIEvent.change(seq: $0, node: node, value: value, live: live) }
    }

    public func press(_ node: String, item: String = "") {
        send { UIEvent.press(seq: $0, node: node, item: item) }
    }

    public func resetTimings() { timings = ScreenTimings() }

    /// Make the PDF a `report` effect asks for (Typst in Rust, on its own
    /// thread); the screen is told when it is done. Gives the file's name
    /// and the PDF: where it goes (a save panel, a share sheet) is the
    /// shell's.
    public func makeReport(_ effect: ShellEffect) async -> (name: String, pdf: Data)? {
        guard effect.fx == "report" else { return nil }
        var pdf: Data?
        var failure = ""
        do {
            let job = try session.startReport(typst: effect.fields.string("typst"))
            pdf = try await job.wait().bytes
        } catch {
            failure = "\(error)"
        }
        if let reply = UIReply.decode(session.reportDone(ok: pdf != nil, error: failure)) {
            apply(reply)
        }
        return pdf.map { (effect.fields.string("name"), $0) }
    }

    /// Another language or appearance.
    public func setEnv(_ env: ScreenEnv) {
        if let reply = try? session.setEnv(env: env.json), let decoded = UIReply.decode(reply) {
            apply(decoded)
        }
    }

    func apply(_ reply: UIReply) {
        let patch = reply.patch
        rootId = patch.root
        ack = max(ack, patch.ack)
        rev = max(rev, patch.rev)
        var cameOrWent = false
        // new nodes first: a parent that lists them finds them
        for node in patch.changed where boxes[node.id] == nil {
            boxes[node.id] = NodeBox(node)
            cameOrWent = true
        }
        for node in patch.changed {
            if let box = boxes[node.id], box.node != node { box.node = node }
        }
        for id in patch.removed where boxes.removeValue(forKey: id) != nil {
            cameOrWent = true
        }
        if cameOrWent { generation += 1 }
        for effect in reply.effects { onEffect?(effect) }
    }

    // MARK: pictures

    struct ImageKey: Hashable {
        let res: ResRef
        let width: Int
        let height: Int
        let ink: String
    }

    /// An SVG resource as a picture of `width` × `height` pixels, drawn in
    /// `ink`. Nil until it is made (the view reads `imageGeneration` and is
    /// drawn again then).
    public func image(_ res: ResRef, width: Int, height: Int, ink: String) -> CGImage? {
        let key = ImageKey(res: res, width: width, height: height, ink: ink)
        if let made = images[key] { return made }
        guard width > 0, height > 0, !imagesWanted.contains(key) else { return nil }
        imagesWanted.insert(key)
        let session = self.session
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let picture = try? session.rasterize(id: res.id, width: UInt32(width), height: UInt32(height), ink: ink)
            let made = picture.flatMap(Self.cgImage)
            DispatchQueue.main.async {
                guard let self else { return }
                self.imagesWanted.remove(key)
                guard let made else { return }
                // older revisions of the same resource go
                self.images = self.images.filter { $0.key.res.id != res.id || $0.key.res.rev == res.rev }
                self.images[key] = made
                self.imageGeneration += 1
            }
        }
        return nil
    }

    nonisolated static func cgImage(_ picture: RgbaImage) -> CGImage? {
        guard let provider = CGDataProvider(data: Data(picture.pixels) as CFData) else { return nil }
        return CGImage(
            width: Int(picture.width), height: Int(picture.height), bitsPerComponent: 8, bitsPerPixel: 32,
            bytesPerRow: Int(picture.width) * 4, space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
            provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
    }
}

/// Where a screen runs, as the shell says it.
public struct ScreenEnv: Sendable {
    public var lang: String
    public var dark: Bool
    public var compact: Bool
    public var decimalComma = false
    public var caps: [String] = []

    public init(lang: String, dark: Bool, compact: Bool, caps: [String] = []) {
        self.lang = lang
        self.dark = dark
        self.compact = compact
        self.caps = caps
    }

    /// The app's language as the core names it ("pt-BR", "zh", "de" …).
    public static var systemLanguage: String {
        let code = Locale.preferredLanguages.first ?? "en"
        if code.hasPrefix("pt") { return "pt-BR" }
        return String(code.prefix(2))
    }

    public var json: String {
        let day = DateFormatter()
        day.calendar = Calendar(identifier: .gregorian)
        day.locale = Locale(identifier: "en_US_POSIX")
        day.dateFormat = "yyyy-MM-dd"
        return UIEvent.json([
            "lang": lang, "dark": dark, "compact": compact, "decimal_comma": decimalComma,
            "today": day.string(from: Date()), "caps": caps,
        ])
    }
}

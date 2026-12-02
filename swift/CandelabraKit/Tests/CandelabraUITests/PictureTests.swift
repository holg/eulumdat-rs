// Bytes for a screen and work beside the UI, through the SwiftUI renderer's
// store: a picked picture file is read by the store when the screen asks
// for it, decoded and searched on Rust threads, and what they bring arrives
// by itself (the session's observer).
import CandelabraKit
import CoreGraphics
import ImageIO
import XCTest

@testable import CandelabraUI

/// A chart of 300 × 200 pixels as a PNG file: white, an orange and a blue
/// curve, three pixels thick.
func chartPicture(named name: String) throws -> URL {
    let (w, h) = (300, 200)
    let space = CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB()
    guard
        let context = CGContext(
            data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: space,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { throw CocoaError(.fileWriteUnknown) }
    context.setShouldAntialias(false)
    context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: w, height: h))
    for x in 20..<280 {
        let t = Double(x - 20) / 260
        let orange = 30 + 130 * sin(Double.pi * t)
        let blue = 140 - 100 * t
        for (y, colour) in [
            (orange, CGColor(srgbRed: 240 / 255, green: 120 / 255, blue: 20 / 255, alpha: 1)),
            (blue, CGColor(srgbRed: 30 / 255, green: 90 / 255, blue: 220 / 255, alpha: 1)),
        ] {
            context.setFillColor(colour)
            context.fill(CGRect(x: x, y: Int(y), width: 1, height: 3))
        }
    }
    let url = FileManager.default.temporaryDirectory.appendingPathComponent(name)
    guard let image = context.makeImage(),
          let file = CGImageDestinationCreateWithURL(url as CFURL, "public.png" as CFString, 1, nil)
    else { throw CocoaError(.fileWriteUnknown) }
    CGImageDestinationAddImage(file, image, nil)
    guard CGImageDestinationFinalize(file) else { throw CocoaError(.fileWriteUnknown) }
    return url
}

@MainActor
final class PictureTests: XCTestCase {
    private func open() throws -> ScreenStore {
        let env = ScreenEnv(lang: "en", dark: false, compact: false)
        return ScreenStore(session: try openScreen(route: "picture-colours", env: env.json, link: ""))
    }

    private func wait(_ what: String, _ done: @escaping () -> Bool) async {
        for _ in 0..<600 where !done() {
            try? await Task.sleep(nanoseconds: 10_000_000)
        }
        XCTAssertTrue(done(), what)
    }

    func testAPickedPictureIsReadShownAndSearched() async throws {
        let url = try chartPicture(named: "swift-chart.png")
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try open()
        XCTAssertEqual(store.unknownKinds, [])
        XCTAssertNil(store.node("picture"))
        // what is the shell's own still reaches it; reading the file does not
        var asked: [String] = []
        store.onEffect = { asked.append($0.fx) }
        // as the file dialog tells it
        store.picked("open", url: url)
        await wait("the picture is shown") { store.node("picture") != nil }
        XCTAssertEqual(asked, [])
        XCTAssertEqual(store.node("name")?.p.string("text"), "swift-chart.png · 300 × 200")
        let model = GraphicModel(try XCTUnwrap(store.node("picture")))
        XCTAssertEqual(model.baseKind, "image")
        XCTAssertEqual(model.world, CGRect(x: 0, y: 0, width: 300, height: 200))
        XCTAssertTrue(model.takesDrags && model.hasCamera)
        // the file's own pixels, decoded by the system
        let base = try XCTUnwrap(model.base)
        _ = store.picture(base)
        await wait("the file is decoded") { store.picture(base) != nil }
        XCTAssertEqual(store.picture(base)?.width, 300)
        XCTAssertEqual(store.picture(base)?.height, 200)
        // a box dragged round the plot: the colours are looked for on a
        // thread, the first one's curve is traced, and both come by themselves
        for (phase, x, y) in [("down", 10.0, 10.0), ("move", 150.0, 100.0), ("up", 290.0, 190.0)] {
            store.send { UIEvent.pointer(seq: $0, node: "picture", phase: phase, x: x, y: y, pxPerUnit: 2) }
        }
        await wait("the colours are found") { store.node("colour")?.options.count == 2 }
        await wait("a curve is traced") { (Int(store.node("picture")?.facts["curve"] ?? "") ?? 0) > 100 }
        let first = store.node("picture")?.p["overlay"]
        // the other colour
        let other = try XCTUnwrap(store.node("colour")?.options.last?.key)
        store.change("colour", other)
        await wait("the other curve is traced") {
            store.node("colour")?.p.string("value") == other && store.node("picture")?.p["overlay"] != first
                && (Int(store.node("picture")?.facts["curve"] ?? "") ?? 0) > 100
        }
        store.close()
    }

    func testAFileThatIsNoPictureIsSaidSo() async throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("swift-no-picture.png")
        try Data("not a picture".utf8).write(to: url)
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try open()
        store.picked("open", url: url)
        await wait("the screen says what is wrong") { store.node("error") != nil }
        XCTAssertNil(store.node("picture"))
        store.close()
    }
}

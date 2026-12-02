// The graphic node in the SwiftUI renderer: what a screen says is read
// whole (overlay, handles, camera), the camera's arithmetic holds, and a
// handle dragged through the store moves the Rust screen's design, with
// positions that waited replaced by newer ones.
import CandelabraKit
import SwiftUI
import XCTest

@testable import CandelabraUI

@MainActor
final class GraphicTests: XCTestCase {
    private func open(_ route: String, link: String = "") throws -> ScreenStore {
        let env = ScreenEnv(lang: "en", dark: true, compact: false)
        return ScreenStore(session: try openScreen(route: route, env: env.json, link: link))
    }

    private func wait(_ what: String, _ done: @escaping () -> Bool) async {
        for _ in 0..<300 where !done() {
            try? await Task.sleep(nanoseconds: 10_000_000)
        }
        XCTAssertTrue(done(), what)
    }

    private func handles(_ model: GraphicModel) -> [String: CGPoint] {
        var found: [String: CGPoint] = [:]
        for op in model.ops {
            if case let .handle(id, at, _, _, _, _, _) = op { found[id] = at }
        }
        return found
    }

    func testAPictureOfTheOverlayIsMade() async throws {
        let store = try open("gallery", link: "tab=graphics")
        let model = GraphicModel(try XCTUnwrap(store.node("tabs/picture/plan")))
        // the plan's north arrow: a picture of its own, placed in the world
        var arrow: (rect: CGRect, resource: ResRef?, opacity: Double)?
        for op in model.ops {
            if case let .image(rect, resource, url, opacity) = op {
                XCTAssertEqual(url, "")
                arrow = (rect, resource, opacity)
            }
        }
        let found = try XCTUnwrap(arrow)
        XCTAssertEqual(found.rect, CGRect(x: 92, y: 14, width: 14, height: 14))
        XCTAssertEqual(found.opacity, 0.85)
        let resource = try XCTUnwrap(found.resource)
        XCTAssertEqual(resource.id, "tabs/picture/north")
        // an SVG: made at the pixels it is shown in
        XCTAssertNil(store.overlayPicture(resource, width: 56, height: 56, ink: "#5b6472"))
        await wait("the picture is made") { store.overlayPicture(resource, width: 56, height: 56, ink: "#5b6472") != nil }
        XCTAssertEqual(store.overlayPicture(resource, width: 56, height: 56, ink: "#5b6472")?.width, 56)
        store.close()
    }

    func testWhichDroppedFilesAScreenTakes() {
        XCTAssertFalse(ScreenStore.takes([], name: "road.ldt"))
        XCTAssertTrue(ScreenStore.takes([".ldt", ".ies"], name: "Road.LDT"))
        XCTAssertFalse(ScreenStore.takes([".ldt", ".ies"], name: "road.ldt.txt"))
        XCTAssertTrue(ScreenStore.takes(["image/*"], name: "chart.JPG"))
        XCTAssertTrue(ScreenStore.takes(["application/pdf"], name: "sheet.pdf"))
        XCTAssertFalse(ScreenStore.takes(["image/*"], name: "notes.txt"))
    }

    func testTheGallerysGraphicIsReadWhole() throws {
        let store = try open("gallery", link: "tab=graphics")
        XCTAssertEqual(store.unknownKinds, [])
        let node = try XCTUnwrap(store.node("tabs/picture/plan"))
        let model = GraphicModel(node)
        XCTAssertEqual(model.world, CGRect(x: 0, y: 0, width: 120, height: 80))
        XCTAssertEqual(model.camera, "zoom")
        XCTAssertTrue(model.takesTaps && !model.takesDrags && model.interactive)
        XCTAssertNotNil(model.base)
        XCTAssertEqual(handles(model)["lamp"], CGPoint(x: 60, y: 40))
        // every instruction is one the renderer knows
        XCTAssertEqual(model.ops.count, node.p["overlay"].array.count)
        // (the first is the north arrow's picture, the second the dashed frame)
        guard case .image = model.ops[0] else { return XCTFail("the first instruction is a picture") }
        guard case let .path(points, closed, stroke, _, width, widthInPx, dash) = model.ops[1] else {
            return XCTFail("the second instruction is the dashed frame")
        }
        XCTAssertEqual(points.count, 4)
        XCTAssertTrue(closed && widthInPx)
        XCTAssertEqual(width, 2)
        XCTAssertEqual(dash, [6, 4])
        XCTAssertNotNil(protocolColor(stroke))
        // a picture that only shows itself takes no pointer
        let curve = GraphicModel(try XCTUnwrap(store.node("tabs/diagram/curve")))
        XCTAssertTrue(curve.hasCamera && !curve.hasHandles)
        store.close()
    }

    func testColoursAndTheCamera() {
        XCTAssertNotNil(protocolColor("#22c55e"))
        XCTAssertNotNil(protocolColor("#00000000"))
        XCTAssertNil(protocolColor("green"))
        XCTAssertNil(protocolColor(""))
        let world = CGRect(x: -2, y: -1, width: 20, height: 16)
        // all of it unless the camera is closer
        XCTAssertEqual(cameraView(nil, in: world), world)
        XCTAssertEqual(cameraView(CGRect(x: 0, y: 0, width: 40, height: 32), in: world), world)
        // twice as close about a point: that point stays where it is
        let anchor = UnitPoint(x: 0.25, y: 0.75)
        let close = zoomedView(world, in: world, anchor: anchor, factor: 0.5)!
        XCTAssertEqual(close.width, 10, accuracy: 1e-9)
        XCTAssertEqual(close.height, 8, accuracy: 1e-9)
        let before = CGPoint(x: world.minX + anchor.x * world.width, y: world.minY + anchor.y * world.height)
        let after = CGPoint(x: close.minX + anchor.x * close.width, y: close.minY + anchor.y * close.height)
        XCTAssertEqual(before.x, after.x, accuracy: 1e-9)
        XCTAssertEqual(before.y, after.y, accuracy: 1e-9)
        // out again: all of it; and never out of the world
        XCTAssertNil(zoomedView(close, in: world, anchor: .center, factor: 2))
        let far = cameraView(CGRect(x: 100, y: 100, width: 10, height: 8), in: world)
        XCTAssertEqual(far.maxX, world.maxX, accuracy: 1e-9)
        XCTAssertEqual(far.maxY, world.maxY, accuracy: 1e-9)
        // the world and the view, there and back
        let frame = WorldFrame(view: close, size: CGSize(width: 500, height: 400))
        let p = frame.world(frame.point(CGPoint(x: 3, y: 4)))
        XCTAssertEqual(p.x, 3, accuracy: 1e-9)
        XCTAssertEqual(p.y, 4, accuracy: 1e-9)
        XCTAssertEqual(frame.scale, 50, accuracy: 1e-9)
    }

    func testCellsOfATableEdited() async throws {
        // the screen formats for readers of a decimal comma
        let env = ScreenEnv(lang: "de", dark: false, compact: false)
        var comma = env
        comma.decimalComma = true
        let store = ScreenStore(session: try openScreen(route: "intensity-table", env: comma.json, link: "sample=full"))
        let table = try XCTUnwrap(store.node("values"))
        XCTAssertEqual(table.p["rows"].array.count, 73)
        let columns = table.p["columns"].array
        XCTAssertEqual(columns.count, 25)
        XCTAssertFalse(columns[0].bool("editable"))
        XCTAssertTrue(columns[1].bool("editable") && columns[1].bool("numeric"))
        let cell = { (row: Int, column: Int) in store.node("values")?.p["rows"].array[row]["cells"].array[column].string }
        // typed with a comma, shown with a comma
        store.send { UIEvent.cell(seq: $0, node: "values", row: "g2", column: "c1", value: "123,5") }
        await wait("the cell follows") { cell(2, 2) == "123,5" }
        // what is no number is not taken
        store.send { UIEvent.cell(seq: $0, node: "values", row: "g2", column: "c1", value: "hell") }
        store.send { UIEvent.cell(seq: $0, node: "values", row: "g3", column: "c1", value: "7") }
        await wait("the next cell follows") { cell(3, 2) == "7" }
        XCTAssertEqual(cell(2, 2), "123,5")
        XCTAssertLessThan(store.timings.meanMs, 50)
        store.close()
    }

    func testALuminaireDraggedOnThePlan() async throws {
        let store = try open("interior-plan", link: "l=12&w=8")
        let plan = { GraphicModel(store.node("plan")!) }
        let start = try XCTUnwrap(handles(plan())["l0"])
        XCTAssertNil(store.node("moved"))
        let u0 = store.node("uniformity")?.p.string("text")
        let base = plan().base
        store.send { UIEvent.handle(seq: $0, node: "plan", handle: "l0", phase: "down", x: start.x, y: start.y) }
        // a finger's moves, faster than the screen answers: only the newest
        // of those that wait goes
        for i in 1...200 {
            let t = Double(i) / 200
            store.sendLatest("plan/l0") {
                UIEvent.handle(seq: $0, node: "plan", handle: "l0", phase: "move", x: start.x + 3 * t, y: start.y + 2 * t)
            }
        }
        store.send { UIEvent.handle(seq: $0, node: "plan", handle: "l0", phase: "up", x: start.x + 3, y: start.y + 2) }
        await wait("the luminaire is where it was let go") {
            guard let at = self.handles(plan())["l0"] else { return false }
            return abs(at.x - (start.x + 3)) < 1e-6 && abs(at.y - (start.y + 2)) < 1e-6
        }
        XCTAssertEqual(store.ack, 202)
        XCTAssertGreaterThan(store.timings.replaced, 0)
        XCTAssertEqual(store.timings.events + store.timings.replaced, 202)
        XCTAssertNotNil(store.node("moved"))
        XCTAssertNotEqual(store.node("uniformity")?.p.string("text"), u0)
        // the picture under the luminaires changed once (the grid's lines
        // went), not with every step: it is another revision, still an SVG
        let moved = try XCTUnwrap(plan().base)
        XCTAssertNotEqual(moved.rev, base?.rev)
        store.send { UIEvent.handle(seq: $0, node: "plan", handle: "l0", phase: "move", x: start.x + 1, y: start.y + 1) }
        await wait("one more step") { abs((self.handles(plan())["l0"]?.x ?? 0) - (start.x + 1)) < 1e-6 }
        XCTAssertEqual(plan().base?.rev, moved.rev)
        store.close()
    }
}

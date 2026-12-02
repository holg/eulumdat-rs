// The protocol's wire form as the Rust tests keep it
// (crates/eulumdat-app/tests/golden): this renderer reads every node of the
// gallery with no kind unknown, and every answer of the scripted run. A
// change to the protocol that this renderer does not follow fails here.
import CandelabraKit
import XCTest

@testable import CandelabraUI

final class GoldenTests: XCTestCase {
    /// swift/CandelabraKit/Tests/CandelabraUITests/GoldenTests.swift → the repository's golden folder.
    private func golden(_ name: String) throws -> [String: Any] {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { root.deleteLastPathComponent() }
        let file = root.appendingPathComponent("crates/eulumdat-app/tests/golden").appendingPathComponent(name)
        let data = try Data(contentsOf: file)
        return try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
    }


    /// The protocol this renderer is written for.
    private let written = Int(rendererProtocol)

    func testTheLibrarySpeaksTheRenderersProtocol() {
        XCTAssertEqual(screenProtocol(), rendererProtocol)
    }

    func testEveryNodeOfTheGalleryIsRead() throws {
        let file = try golden("gallery.snapshot.json")
        XCTAssertEqual(file["protocol"] as? Int, written, "the renderer is written for another protocol")
        // the kinds of the protocol are this renderer's kinds
        let kinds = try XCTUnwrap(file["kinds"] as? [String])
        XCTAssertEqual(Set(kinds), Set(NodeKind.allCases.filter { $0 != .unknown }.map(\.rawValue)))
        var seen: Set<String> = []
        var count = 0
        let tabs = try XCTUnwrap(file["tabs"] as? [String: Any])
        XCTAssertEqual(tabs.count, 4)
        for (tab, value) in tabs {
            let patch = UIPatch(JSON(read: value))
            XCTAssertEqual(patch.root, "root")
            XCTAssertGreaterThan(patch.changed.count, 15, tab)
            let raw = try XCTUnwrap((value as? [String: Any])?["changed"] as? [[String: Any]])
            XCTAssertEqual(raw.count, patch.changed.count)
            for (node, said) in zip(patch.changed, raw) {
                XCTAssertNotEqual(node.kind, .unknown, "\(tab): \(node.id) is \(node.kindName)")
                XCTAssertEqual(node.kind.rawValue, said["k"] as? String)
                XCTAssertEqual(node.id, said["id"] as? String)
                XCTAssertEqual(node.children, said["c"] as? [String] ?? [])
                seen.insert(node.kind.rawValue)
                count += 1
            }
            // every child a node lists is in the tree
            let ids = Set(patch.changed.map(\.id))
            for node in patch.changed {
                for child in node.children { XCTAssertTrue(ids.contains(child), "\(tab): \(node.id) lists \(child)") }
            }
        }
        let dialog = JSON(read: try XCTUnwrap(file["dialog"])).array.compactMap(UINode.init)
        XCTAssertEqual(dialog.count, 3)
        for node in dialog {
            XCTAssertNotEqual(node.kind, .unknown)
            seen.insert(node.kind.rawValue)
        }
        XCTAssertEqual(seen, Set(kinds), "every kind was read")
        XCTAssertGreaterThan(count, 120)
    }

    func testWhatANodeSaysIsRead() throws {
        let file = try golden("gallery.snapshot.json")
        let tabs = try XCTUnwrap(file["tabs"] as? [String: Any])
        let controls = UIPatch(JSON(read: try XCTUnwrap(tabs["controls"])))
        let node = { (id: String) in try XCTUnwrap(controls.changed.first { $0.id == id }, id) }
        let length = try node("tabs/numbers/length")
        XCTAssertEqual(length.label, "Length")
        XCTAssertEqual(length.p.double("value"), 2.5)
        XCTAssertEqual(length.p.string("text"), "2.5")
        XCTAssertEqual(length.p.string("unit"), "m")
        XCTAssertFalse(length.help.isEmpty)
        let fruit = try node("tabs/choices/fruit")
        XCTAssertEqual(fruit.options.map(\.key), ["apple", "pear", "leek", "kale"])
        XCTAssertEqual(fruit.options.map(\.group), ["Fruit", "Fruit", "Vegetables", "Vegetables"])
        XCTAssertEqual(fruit.options.last?.enabled, false)
        XCTAssertEqual(try node("tabs/toggles/locked").enabled, false)
        let graphics = UIPatch(JSON(read: try XCTUnwrap(tabs["graphics"])))
        let plan = try XCTUnwrap(graphics.changed.first { $0.id == "tabs/picture/plan" })
        let model = GraphicModel(plan)
        XCTAssertEqual(model.world, CGRect(x: 0, y: 0, width: 120, height: 80))
        XCTAssertTrue(model.hasHandles)
        XCTAssertNotNil(model.base)
    }

    func testEveryAnswerOfTheScriptIsRead() throws {
        let file = try golden("gallery.script.json")
        XCTAssertEqual(file["protocol"] as? Int, written)
        let steps = try XCTUnwrap(file["steps"] as? [[String: Any]])
        XCTAssertEqual(steps.count, 24)
        var effects: [String] = []
        var events: Set<String> = []
        for step in steps {
            let what = step["what"] as? String ?? ""
            let reply = UIReply(JSON(read: ["patch": try XCTUnwrap(step["patch"]), "effects": try XCTUnwrap(step["effects"])]))
            let event = try XCTUnwrap(step["event"] as? [String: Any])
            XCTAssertEqual(reply.patch.ack, (event["seq"] as? NSNumber)?.uint64Value, what)
            for node in reply.patch.changed { XCTAssertNotEqual(node.kind, .unknown, what) }
            effects += reply.effects.map(\.fx)
            events.insert(event["e"] as? String ?? "")
        }
        XCTAssertEqual(effects, ["intent", "save_file", "store"])
        // the events this renderer writes are the script's kinds
        XCTAssertEqual(events, ["change", "press", "file", "dismiss", "sort", "select", "cell", "open", "handle", "pointer", "camera", "data"])
    }
}

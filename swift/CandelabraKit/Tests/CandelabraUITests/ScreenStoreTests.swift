// The SwiftUI renderer's store against the real session (the Rust library):
// the tree is decoded whole, events come back as patches, the screen's own
// changes arrive through the observer.
import CandelabraKit
import XCTest

@testable import CandelabraUI

@MainActor
final class ScreenStoreTests: XCTestCase {
    private func open(_ lang: String = "en", link: String = "scene=office&quality=quick") throws -> ScreenStore {
        let env = ScreenEnv(lang: lang, dark: true, compact: false)
        return ScreenStore(session: try openScreen(route: "light-scene-panel", env: env.json, link: link))
    }

    /// Wait until `done` holds (events are answered off the main thread).
    private func wait(_ what: String, _ done: @escaping () -> Bool) async {
        for _ in 0..<200 where !done() {
            try? await Task.sleep(nanoseconds: 10_000_000)
        }
        XCTAssertTrue(done(), what)
    }

    func testTheTreeIsDecodedWithEveryKindKnown() throws {
        XCTAssertTrue(screenRoutes().contains("light-scene-panel"))
        let store = try open()
        XCTAssertGreaterThan(store.nodeCount, 30)
        XCTAssertEqual(store.unknownKinds, [])
        let root = try XCTUnwrap(store.node("root"))
        XCTAssertEqual(root.kind, .screen)
        // every child a node lists is there
        for id in root.children { XCTAssertNotNil(store.node(id), id) }
        let height = try XCTUnwrap(store.node("placement/height"))
        XCTAssertEqual(height.kind, .number)
        XCTAssertEqual(height.p.string("widget"), "slider")
        XCTAssertEqual(height.p.string("unit"), "m")
        XCTAssertTrue(height.p.bool("live"))
        let scene = try XCTUnwrap(store.node("scene/kind"))
        XCTAssertEqual(scene.p.string("value"), "office")
        XCTAssertEqual(scene.options.map(\.key), ["street", "parking", "facade", "office", "greenhouse"])
        store.close()
    }

    func testEventsComeBackAsPatches() async throws {
        let store = try open()
        store.change("placement/height", 2.2, live: true)
        await wait("the slider's node follows") { store.node("placement/height")?.p.string("text") == "2.20" }
        XCTAssertEqual(store.ack, 1)
        // a scene switch: nodes come and go
        XCTAssertNil(store.node("placement/spacing"))
        let before = store.generation
        store.change("scene/kind", "street")
        store.change("placement/count", "3")
        await wait("the spacing slider appears") { store.node("placement/spacing") != nil }
        XCTAssertGreaterThan(store.generation, before)
        XCTAssertEqual(store.node("scene/kind")?.p.string("value"), "street")
        XCTAssertEqual(store.ack, 3)
        XCTAssertEqual(store.timings.events, 3)
        XCTAssertLessThan(store.timings.meanMs, 50)
        // what the screen asks its shell to do
        var asked: [String] = []
        store.onEffect = { asked.append($0.intent) }
        store.press("scene/save")
        await wait("the intent arrives") { asked == ["save_scene"] }
        store.close()
    }

    func testAnotherLanguageAndThePicture() async throws {
        let store = try open("de", link: "scene=street&mode=isolux")
        XCTAssertEqual(store.node("quality")?.label, "Qualität")
        let legend = try XCTUnwrap(store.node("view/legend"))
        let base = try XCTUnwrap(ResRef(legend.p["base"]))
        XCTAssertEqual(base.id, "view/legend")
        XCTAssertNil(store.image(base, width: 472, height: 236, ink: "#9aa4b2"))
        await wait("the legend is drawn") { store.image(base, width: 472, height: 236, ink: "#9aa4b2") != nil }
        XCTAssertEqual(store.image(base, width: 472, height: 236, ink: "#9aa4b2")?.width, 472)
        store.setEnv(ScreenEnv(lang: "en", dark: false, compact: true))
        XCTAssertEqual(store.node("quality")?.label, "Quality")
        store.close()
    }

    func testTheViewerTellsItsPanel() async throws {
        let scene = LightSceneSession()
        let env = ScreenEnv(lang: "en", dark: true, compact: false)
        let store = ScreenStore(session: try scene.panel(env: env.json))
        XCTAssertEqual(store.node("scene/kind")?.p.string("value"), "street")
        XCTAssertEqual(store.node("quality")?.p.string("value"), "high")
        // the shell changes the scene: the panel shows it (told by Rust)
        try scene.setScene(id: "office")
        await wait("the panel follows the viewer") { store.node("scene/kind")?.p.string("value") == "office" }
        // the panel changes the quality: the viewer follows
        store.change("quality", "quick")
        await wait("the viewer follows the panel") { scene.statusLine().contains("quick") }
        store.close()
    }
}

// What a screen asks its shell to do, as the SwiftUI renderer's store does
// it: the gallery's Shell tab. The clipboard and the browser are stand-ins
// here (a test must not touch the user's), the dialogs are answered as the
// system's would.
import CandelabraKit
import XCTest

@testable import CandelabraUI

@MainActor
final class ShellTests: XCTestCase {
    private func wait(_ what: String, _ done: @escaping () -> Bool) async {
        for _ in 0..<300 where !done() {
            try? await Task.sleep(nanoseconds: 10_000_000)
        }
        XCTAssertTrue(done(), what)
    }

    private func gallery(_ kept: KeptValues) throws -> ScreenStore {
        let env = ScreenEnv(lang: "en", dark: false, compact: false, stored: kept.all)
        let store = ScreenStore(session: try openScreen(route: "gallery", env: env.json, link: "tab=shell"))
        store.kept = kept
        return store
    }

    func testTheShellsServices() async throws {
        let suite = "candelabra-tests-\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let kept = KeptValues(defaults)
        let store = try gallery(kept)
        XCTAssertEqual(store.unknownKinds, [])
        var copied: [String] = []
        var opened: [URL] = []
        var asked: [ShellEffect] = []
        store.copyText = { copied.append($0) }
        store.openURL = { opened.append($0) }
        store.onEffect = { asked.append($0) }
        store.toastSeconds = 0.3

        // a file to save, a file to share: the view is asked for the dialog
        store.press("tabs/files/save")
        await wait("a file to save") { store.exporting != nil }
        XCTAssertEqual(store.exporting?.name, "gallery-note.txt")
        XCTAssertEqual(store.exporting?.mime, "text/plain")
        XCTAssertEqual(store.exporting.map { String(decoding: $0.data, as: UTF8.self) }, "Name: Hall 3\n")
        XCTAssertEqual(store.exporting?.share, false)
        store.exporting = nil
        store.press("tabs/files/share")
        await wait("a file to share") { store.exporting?.share == true }
        store.exporting = nil

        // files asked for: the dialog's answer comes to the screen
        store.press("tabs/files/pick")
        await wait("a file dialog") { store.picking != nil }
        XCTAssertEqual(store.picking?.node, "root")
        XCTAssertEqual(store.picking?.accept, [".ldt", ".ies"])
        XCTAssertEqual(store.picking?.multiple, true)
        XCTAssertEqual(store.picking?.types.count, 2)
        store.picking = nil
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("swift-road.ldt")
        try Data("an LDT".utf8).write(to: file)
        defer { try? FileManager.default.removeItem(at: file) }
        store.picked("root", url: file)
        await wait("the picked file comes to the screen") {
            store.node("tabs/files/opened")?.p.string("text").contains("swift-road.ldt") == true
        }

        // the clipboard, a page, a passing message
        store.press("tabs/say/copy")
        await wait("text is copied") { copied == ["Hall 3"] }
        store.press("tabs/say/url")
        await wait("a page is opened") { opened.map(\.absoluteString) == ["https://candelabra.eu/"] }
        store.press("tabs/say/toast")
        await wait("a message shows") { store.toasts.map(\.text) == ["Hello from Hall 3"] }
        await wait("and goes") { store.toasts.isEmpty }
        // none of these was left to the app
        XCTAssertEqual(asked.map(\.fx), [])

        // another screen to go to is the app's
        store.press("tabs/say/go")
        await wait("the app is asked to go") { asked.map(\.fx) == ["navigate"] }
        XCTAssertEqual(asked.first?.fields.string("route"), "gallery")

        // a value kept between runs
        XCTAssertNil(kept.all["gallery_keep"])
        store.change("tabs/kept/keep", "amber")
        await wait("a value is kept") { kept.all["gallery_keep"] == "amber" }
        XCTAssertEqual(store.node("tabs/kept/stored")?.p.string("text"), "amber")
        store.close()

        // the next run
        let next = try gallery(kept)
        XCTAssertEqual(next.node("tabs/kept/keep")?.p.string("value"), "amber")
        // (another language leaves it)
        next.setEnv(ScreenEnv(lang: "de", dark: true, compact: false))
        XCTAssertEqual(next.node("tabs/kept/stored")?.p.string("text"), "amber")
        next.press("tabs/kept/forget")
        await wait("until it is forgotten") { kept.all["gallery_keep"] == nil }
        next.close()
    }

    func testKeptValuesAreTheAppsOwn() throws {
        let suite = "candelabra-tests-\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        defaults.set("someone else's", forKey: "other")
        let kept = KeptValues(defaults)
        XCTAssertEqual(kept.all, [:])
        kept.set("a", "1")
        kept.set("b", "2")
        kept.set("a", nil)
        XCTAssertEqual(kept.all, ["b": "2"])
        XCTAssertEqual(defaults.string(forKey: "candelabra.kept.b"), "2")
    }
}

// The app shell: its navigation is the app core's catalogue, a file opened
// for the app is the luminaire of every tool, and a screen can send the app
// to another one.
import CandelabraKit
import XCTest

@testable import CandelabraUI

@MainActor
final class AppShellTests: XCTestCase {
    private func wait(_ what: String, _ done: @escaping () -> Bool) async {
        for _ in 0..<300 where !done() {
            try? await Task.sleep(nanoseconds: 10_000_000)
        }
        XCTAssertTrue(done(), what)
    }

    private func kept() throws -> (KeptValues, () -> Void) {
        let suite = "candelabra-tests-\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        return (KeptValues(defaults), { defaults.removePersistentDomain(forName: suite) })
    }

    /// A sample luminaire of the repository, as a file.
    private var road: URL {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { root.deleteLastPathComponent() }
        return root.appendingPathComponent("crates/eulumdat-scene/samples/road_luminaire.ldt")
    }

    func testTheNavigationIsTheCatalogue() throws {
        let (values, forget) = try kept()
        defer { forget() }
        let shell = AppShell(lang: "de", dark: false, kept: values)
        XCTAssertGreaterThanOrEqual(shell.tools.count, 7)
        XCTAssertEqual(shell.tools.first?.route, "luminaire")
        XCTAssertEqual(shell.tools.first { $0.route == "diagrams" }?.title, "Diagramme")
        XCTAssertTrue(shell.tools.allSatisfy { !$0.title.isEmpty && !$0.about.isEmpty })
        // every tool is in a group with a heading, none is listed twice
        XCTAssertEqual(shell.groups.flatMap(\.tools).count, Set(shell.tools.map(\.route)).count)
        XCTAssertTrue(shell.groups.allSatisfy { !$0.title.isEmpty })
        // the developer's gallery only when asked for
        XCTAssertFalse(shell.tools.contains { $0.route == "gallery" })
        XCTAssertTrue(AppShell(lang: "en", dark: false, developer: true, kept: values).tools.contains { $0.route == "gallery" })
    }

    func testAFileOpenedForTheAppIsEveryToolsLuminaire() async throws {
        let (values, forget) = try kept()
        defer { forget() }
        let shell = AppShell(lang: "en", dark: false, kept: values)
        // a screen that is open before the file
        let validation = try XCTUnwrap(shell.store(for: "validation"))
        XCTAssertTrue(shell.open(file: road))
        XCTAssertEqual(shell.luminaire, "road_luminaire.ldt")
        XCTAssertEqual(shell.note, "")
        // it is told by the app's state, not by the shell
        await wait("the open screen checks the luminaire") { validation.node("schemas") != nil }
        // a screen opened afterwards has it at once
        let diagrams = try XCTUnwrap(shell.store(for: "diagrams"))
        XCTAssertNotNil(diagrams.node("diagram"))
        XCTAssertEqual(diagrams.node("diagram")?.facts["view"], "polar")
        // the same store as long as the tool stays open
        XCTAssertTrue(shell.store(for: "diagrams") === diagrams)
        // what is no file of ours says so, and the luminaire stays
        let bad = FileManager.default.temporaryDirectory.appendingPathComponent("swift-notes.txt")
        try Data("hello".utf8).write(to: bad)
        defer { try? FileManager.default.removeItem(at: bad) }
        XCTAssertFalse(shell.open(file: bad))
        XCTAssertFalse(shell.note.isEmpty)
        XCTAssertEqual(shell.luminaire, "road_luminaire.ldt")
    }

    func testAScreenSendsTheAppToAnotherOne() async throws {
        let (values, forget) = try kept()
        defer { forget() }
        let shell = AppShell(lang: "en", dark: false, developer: true, kept: values)
        shell.go("gallery", link: "tab=shell")
        let gallery = try XCTUnwrap(shell.store(for: "gallery"))
        XCTAssertNotNil(gallery.node("tabs/say/go"))
        gallery.press("tabs/say/go")
        // the gallery asks for itself in another state: opened anew there
        await wait("the app goes there") { shell.store(for: "gallery") !== gallery }
        XCTAssertEqual(shell.route, "gallery")
        XCTAssertNotNil(shell.store(for: "gallery")?.node("tabs/picture/plan"))
        XCTAssertEqual(AppShell.link(JSON.parse(#"[["a","1"],["b","x y"]]"#) ?? .null), "a=1&b=x y")
    }
}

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

    /// Where this test's projects are kept (its own folder, never the
    /// user's: XCTest makes an instance per test).
    private let scratch = FileManager.default.temporaryDirectory
        .appendingPathComponent("candelabra-tests-projects-\(UUID().uuidString)")

    /// A sample luminaire of the repository, as a file.
    private var road: URL {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { root.deleteLastPathComponent() }
        return root.appendingPathComponent("crates/eulumdat-scene/samples/road_luminaire.ldt")
    }

    func testTheNavigationIsTheCatalogue() throws {
        let (values, forget) = try kept()
        defer { forget() }
        let shell = AppShell(lang: "de", dark: false, kept: values, projects: scratch)
        XCTAssertGreaterThanOrEqual(shell.tools.count, 7)
        // the Help and the overview first, then the luminaire's tools
        XCTAssertEqual(shell.tools.prefix(4).map(\.route), ["welcome", "overview", "projects", "luminaire"])
        XCTAssertEqual(shell.groups.first?.title, "Start")
        XCTAssertEqual(shell.tools.first { $0.route == "diagrams" }?.title, "Diagramme")
        XCTAssertTrue(shell.tools.allSatisfy { !$0.title.isEmpty && !$0.about.isEmpty })
        // every tool is in a group with a heading, none is listed twice
        XCTAssertEqual(shell.groups.flatMap(\.tools).count, Set(shell.tools.map(\.route)).count)
        XCTAssertTrue(shell.groups.allSatisfy { !$0.title.isEmpty })
        // the developer's gallery only when asked for
        XCTAssertFalse(shell.tools.contains { $0.route == "gallery" })
        XCTAssertTrue(AppShell(lang: "en", dark: false, developer: true, kept: values, projects: scratch).tools.contains { $0.route == "gallery" })
    }

    func testAFileOpenedForTheAppIsEveryToolsLuminaire() async throws {
        let (values, forget) = try kept()
        defer { forget() }
        let shell = AppShell(lang: "en", dark: false, kept: values, projects: scratch)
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
        let shell = AppShell(lang: "en", dark: false, developer: true, kept: values, projects: scratch)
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

    func testAFileStartsAProjectKeptInItsFolder() async throws {
        let (values, forget) = try kept()
        defer {
            forget()
            try? FileManager.default.removeItem(at: scratch)
        }
        let shell = AppShell(lang: "en", dark: false, kept: values, projects: scratch)
        let bar = try XCTUnwrap(shell.bar)
        XCTAssertEqual(bar.node("project")?.p.string("title"), "📁 Demo project")
        // a file opened in the Demo starts a project, written into the folder
        XCTAssertTrue(shell.open(file: road))
        await wait("the panel names the project") { bar.node("project")?.p.string("title") == "📁 Untitled project" }
        let kept = try FileManager.default.contentsOfDirectory(atPath: scratch.path)
        XCTAssertTrue(kept.contains { $0.hasSuffix(".json") }, "\(kept)")
        // the projects screen lists it, the one in use
        let projects = try XCTUnwrap(shell.store(for: "projects"))
        await wait("listed") { projects.node("list")?.facts["projects"] == "1" }
        XCTAssertNotNil(projects.node("current/edit"))
        // a new shell over the same folder finds it again
        let again = AppShell(lang: "en", dark: false, kept: values, projects: scratch)
        XCTAssertEqual(again.bar?.node("project")?.p.string("title"), "📁 Untitled project")
    }

    func testTheTopPanel() async throws {
        let (values, forget) = try kept()
        defer { forget() }
        let shell = AppShell(lang: "en", dark: false, kept: values, projects: scratch)
        let bar = try XCTUnwrap(shell.bar)
        // the menus and the settings, from the app core
        XCTAssertEqual(bar.node("file")?.p.string("title"), "File")
        XCTAssertTrue(bar.node("file")?.menu.contains { $0.key == "ldt" } ?? false)
        XCTAssertTrue(bar.node("project")?.menu.contains { $0.key == "sample:road-luminaire" } ?? false)
        for id in ["theme", "units", "observer", "language"] { XCTAssertNotNil(bar.node(id), id) }
        // the Mac offers the menus in its menu bar
        #if os(macOS)
        XCTAssertTrue(bar.node("file")?.menu.contains { $0.key == "menus" } ?? false)
        #endif
        XCTAssertEqual(shell.strings["quit"], "Quit Candelabra")

        // dark: the shell's appearance, and kept
        XCTAssertEqual(shell.theme, "system")
        bar.press("theme")
        await wait("the appearance is dark") { shell.theme == "dark" }
        XCTAssertEqual(values.all["theme"], "dark")
        XCTAssertEqual(shell.colorScheme, .dark)

        // German: the tools, the panel and the shell's titles
        bar.change("language", "de")
        await wait("everything in German") { shell.language == "de" }
        XCTAssertEqual(shell.tools.first { $0.route == "diagrams" }?.title, "Diagramme")
        await wait("the panel in German") { bar.node("file")?.p.string("title") == "Datei" }
        XCTAssertEqual(shell.strings["quit"], "Candelabra beenden")
        XCTAssertEqual(values.all["language"], "de")
        // a new shell starts in the language kept
        XCTAssertEqual(AppShell(dark: false, kept: values, projects: scratch).language, "de")

        // the menus into the Mac's menu bar and back
        #if os(macOS)
        bar.press("file", item: "menus")
        await wait("the menus are in the menu bar") { shell.menusInBar }
        XCTAssertEqual(values.all["menus"], "menubar")
        let menu = MenuBar(shell: shell).build()
        XCTAssertEqual(menu.items.map(\.title).prefix(3), ["Candelabra", "Datei", "📁 Demo-Projekt"])
        let file = try XCTUnwrap(menu.items[1].submenu)
        let ldt = try XCTUnwrap(file.items.first { ($0.representedObject as? [String]) == ["file", "ldt"] })
        XCTAssertEqual(ldt.title, "EULUMDAT (.ldt)")
        XCTAssertEqual(file.items.first { ($0.representedObject as? [String]) == ["file", "open"] }?.keyEquivalent, "o")
        // a sample chosen in the menu bar is the app's luminaire, ticked there
        let project = try XCTUnwrap(menu.items[2].submenu)
        let projector = try XCTUnwrap(project.items.first { ($0.representedObject as? [String])?.last == "sample:projector" })
        MenuBar(shell: shell).picked(projector)
        await wait("the projector is the luminaire") { appLuminaireName() == "projector.ldt" }
        await wait("ticked") {
            MenuBar(shell: shell).build().items[2].submenu?.items
                .first { ($0.representedObject as? [String])?.last == "sample:projector" }?.state == .on
        }
        bar.press("file", item: "menus")
        await wait("back in the window") { !shell.menusInBar }
        XCTAssertNil(values.all["menus"])
        #endif
    }
}

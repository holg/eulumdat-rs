// The app around the screens: the top panel (the shared part `app-bar`:
// File and Project menus, appearance, units, observer, language, Help), the
// tools of the app core's catalogue beside the screen that is shown, and
// files opened for the app. A shell of an Apple app is this view plus what
// only that app has (its windows, its menu bar, its document types, its
// store).
import CandelabraKit
import Foundation
import Observation
import SwiftUI
import UniformTypeIdentifiers

/// A tool of the catalogue.
public struct Tool: Identifiable, Equatable, Sendable {
    public let route: String
    public let title: String
    public let icon: String
    public let group: String
    public let about: String
    public let needsLuminaire: Bool
    /// A paid tool where Pro is not bought: it works, saving and exporting
    /// from it lead to the Pro screen.
    public let locked: Bool
    public var id: String { route }

    init(_ j: JSON) {
        route = j.string("route")
        title = j.string("title")
        icon = j.string("icon")
        group = j.string("group")
        about = j.string("about")
        needsLuminaire = j.bool("needs_luminaire")
        locked = j.bool("locked")
    }
}

/// The shop that sells Candelabra Pro (the app's: StoreKit). With one, saving,
/// exporting and reports of the paid tools need Pro; without, all is open.
@MainActor public protocol ProShop: AnyObject {
    /// Pro is bought (or restored) on this device.
    var proBought: Bool { get }
    /// The price as the shop writes it; empty while it is not known.
    var proPrice: String { get }
    /// Buy Pro; what went wrong, in the user's language (nil: nothing).
    func buyPro() async -> String?
    /// Restore an earlier purchase; what went wrong (nil: nothing).
    func restorePro() async -> String?
}

/// A group of tools with its heading.
public struct ToolGroup: Identifiable, Equatable, Sendable {
    public let id: String
    public let title: String
    public let tools: [Tool]
}

/// The running app: which tool is shown, the screens that are open, what
/// the app works on.
@MainActor
@Observable
public final class AppShell {
    public private(set) var groups: [ToolGroup] = []
    /// The tool that is shown.
    public var route: String?
    /// The luminaire all tools work on, by its name.
    public private(set) var luminaire: String?
    /// What happened last (a file that could not be opened).
    public private(set) var note = ""
    /// The screen for the file opened last: its diagrams, or an L3D model's
    /// editor.
    public private(set) var openedRoute = "diagrams"
    /// The top panel: File and Project menus, appearance, units, observer,
    /// language, Help (a part of the app core, as every shell shows it).
    public private(set) var bar: ScreenStore?
    /// The appearance chosen: `light`, `dark`, or `system`.
    public private(set) var theme = "system"
    /// The File and Project menus are in the Mac's menu bar (the panel
    /// leaves them out), not in the window.
    public private(set) var menusInBar = false
    /// The shell's own titles in the user's language (its menu bar's).
    public private(set) var strings: [String: String] = [:]
    /// Told when the appearance changes (the Mac sets its windows').
    @ObservationIgnored public var onTheme: ((String) -> Void)?
    /// Folders with the app's own files (the text recognition's), looked in
    /// before the bundle's.
    @ObservationIgnored public var assetFolders: [URL] = []

    /// The shop that sells Pro (nil: nothing is sold, everything is open).
    @ObservationIgnored private let shop: ProShop?
    @ObservationIgnored private var env: ScreenEnv
    @ObservationIgnored private var stores: [String: ScreenStore] = [:]
    /// The link a screen is opened with the next time (a screen asked to go there).
    @ObservationIgnored private var links: [String: String] = [:]
    @ObservationIgnored private let kept: KeptValues
    @ObservationIgnored private let developer: Bool
    /// The Light scene while it is shown: its tracer and its panel.
    @ObservationIgnored public private(set) var lightScene: (session: LightSceneSession, panel: ScreenStore)?
    /// A designer's plan for the Light scene, taken when it opens.
    @ObservationIgnored private var pendingPlan: String?
    /// The globe while it is shown: its renderer and its panel.
    @ObservationIgnored public private(set) var globe: (session: GlobeSession, panel: ScreenStore)?
    /// The tool that asked the globe for a place: its route and screen
    /// (kept as it is meanwhile), and its name.
    @ObservationIgnored private var asker: (route: String, store: ScreenStore, title: String)?
    /// The Skyglow demo's panel while it is shown.
    @ObservationIgnored public private(set) var skyglowStore: ScreenStore?
    /// The Skyglow demo's scene (another one starts the demo again).
    public private(set) var skyglowScene = "urban"
    /// The TM-25 rays and their panel while the tool is shown (the panel
    /// reads the ray file, the rays are drawn beside it).
    @ObservationIgnored public private(set) var tm25: (session: RaySession, panel: ScreenStore)?
    /// The 3D scene viewer's panel while it is shown.
    @ObservationIgnored public private(set) var scene3dStore: ScreenStore?

    /// `lang`: the language asked for; else the one kept, else the system's.
    /// `projects`: where the user's projects are kept (`nil`: the app's
    /// own folder in Application Support). `menuBar`: the Mac's menu bar is
    /// the shell's (`MenuBar.install`), so the panel's File and Project menus
    /// may go there; false in an app whose menu bar SwiftUI makes.
    public init(
        lang: String? = nil, dark: Bool, compact: Bool = false, developer: Bool = false, kept: KeptValues = KeptValues(),
        projects: URL? = nil, menuBar: Bool = true, shop: ProShop? = nil
    ) {
        self.shop = shop
        self.kept = kept
        self.developer = developer
        let stored = kept.all
        let theme = stored["theme"] ?? "system"
        self.theme = theme
        menusInBar = stored["menus"] == "menubar"
        var caps: [String] = []
        #if os(macOS)
        if menuBar {
            caps.append("menu_bar")
        }
        #endif
        // the Light scene, the globe and the Bevy tools are the shell's own
        // (on Metal, Mac and iPhone / iPad alike); the globe picks the places
        // tools ask for
        caps.append("light_scene")
        caps.append("globe")
        caps.append("place_picker")
        caps.append("tm25")
        // (Bevy draws nothing on the oldest GPUs iPadOS 17 runs on)
        if DeviceGPU.drawsBevy {
            caps.append("skyglow")
            caps.append("scene3d")
        }
        // Pro is sold here: the paid tools' output needs it until it is bought
        if let shop {
            caps.append("paywall")
            if shop.proBought {
                caps.append("pro")
            }
        }
        // (not "greenhouse" yet: the greenhouse demo draws nothing natively,
        // also as its own binary; the web's bundle draws)
        env = ScreenEnv(
            lang: lang ?? stored["language"] ?? ScreenEnv.systemLanguage,
            dark: Self.dark(theme, system: dark), compact: compact, caps: caps, stored: stored)
        readCatalog()
        // the user's projects (the one in use comes back with its luminaire)
        let folder = projects ?? Self.projectFolder
        appUseProjectFolder(folder: folder.path, lang: env.lang)
        luminaire = appLuminaireName()
        bar = openBar()
    }

    /// Where the app keeps the user's projects: Application Support/Candelabra/projects.
    public nonisolated static var projectFolder: URL {
        let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        return support.appendingPathComponent("Candelabra/projects", isDirectory: true)
    }

    /// The language every screen is shown in.
    public var language: String { env.lang }

    /// The welcome page opens at start (unless the user turned that off on
    /// it).
    public var startsWithWelcome: Bool {
        kept.all["welcome_at_start"] != "0" && tools.contains { $0.route == "welcome" }
    }

    /// The appearance for SwiftUI (`nil`: the system's).
    public var colorScheme: ColorScheme? {
        switch theme {
        case "dark": return .dark
        case "light": return .light
        default: return nil
        }
    }

    static func dark(_ theme: String, system: Bool) -> Bool {
        theme == "dark" ? true : theme == "light" ? false : system
    }

    /// The tools, their groups and the shell's titles, in the language now.
    private func readCatalog() {
        guard let text = try? screenCatalog(env: env.json, developer: developer), let read = JSON.parse(text) else { return }
        let tools = read["tools"].array.map(Tool.init)
        groups = read["groups"].array.compactMap { group in
            let id = group.string("id")
            let mine = tools.filter { $0.group == id }
            return mine.isEmpty ? nil : ToolGroup(id: id, title: group.string("title"), tools: mine)
        }
        if case .object(let said) = read["shell"] {
            strings = said.compactMapValues(\.string)
        }
    }

    /// The top panel's screen; its menus' presses and the shell's answers.
    private func openBar() -> ScreenStore? {
        var env = env
        env.stored = kept.all
        guard let session = try? openScreen(route: "app-bar", env: env.json, link: "") else { return nil }
        let store = ScreenStore(session: session)
        store.kept = kept
        store.assetFolders = assetFolders + store.assetFolders
        store.onEffect = { [weak self, weak store] effect in
            guard let self, let store else { return }
            self.answer(effect, of: store)
        }
        return store
    }

    /// Press an item of one of the top panel's menus (`file`, `project`):
    /// what the Mac's menu bar does with them.
    public func pressMenu(_ menu: String, item: String) {
        bar?.press(menu, item: item)
    }

    public var tools: [Tool] { groups.flatMap(\.tools) }

    /// The Light scene's tracer and panel, made when it is first shown (the
    /// link it was asked with, a designer's plan).
    public func lightSceneParts() -> (session: LightSceneSession, panel: ScreenStore)? {
        if let open = lightScene { return open }
        let session = LightSceneSession()
        if let quality = DeviceGPU.lightSceneQuality {
            session.setQuality(id: quality)
        }
        _ = session.useAppLuminaire()
        if let link = links["light-scene"], !link.isEmpty {
            _ = session.applyLink(query: link)
        }
        var env = env
        env.stored = kept.all
        guard let panel = try? session.panel(env: env.json) else { return nil }
        if let plan = pendingPlan {
            try? session.setPlan(json: plan)
            pendingPlan = nil
        }
        let store = ScreenStore(session: panel)
        store.kept = kept
        store.onEffect = { [weak self, weak store] effect in
            guard let self, let store else { return }
            self.answer(effect, of: store)
        }
        lightScene = (session, store)
        return lightScene
    }

    /// The globe's renderer and panel, made when it is first shown (to pick
    /// a place when a tool asked for one).
    public func globeParts() -> (session: GlobeSession, panel: ScreenStore)? {
        if let open = globe { return open }
        let session = GlobeSession()
        var env = env
        env.stored = kept.all
        guard let panel = try? session.panel(env: env.json, asking: asker?.title, link: links["globe"] ?? "") else { return nil }
        let store = ScreenStore(session: panel)
        store.kept = kept
        store.onEffect = { [weak self, weak store] effect in
            guard let self, let store else { return }
            self.answer(effect, of: store)
        }
        globe = (session, store)
        return globe
    }

    /// The folder with the Skyglow demo's scene files: `CANDELABRA_BEVY_ASSETS`,
    /// the app's resources, else the repository's (a build from the
    /// source); empty when none is there.
    public nonisolated static var bevyAssets: String {
        var folders: [URL] = []
        if let env = ProcessInfo.processInfo.environment["CANDELABRA_BEVY_ASSETS"] {
            folders.append(URL(fileURLWithPath: env))
        }
        if let resources = Bundle.main.resourceURL {
            folders.append(resources.appendingPathComponent("bevy-assets"))
        }
        // swift/CandelabraKit/Sources/CandelabraUI/AppShell.swift → the repository
        let repo = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        folders.append(repo.appendingPathComponent("crates/eulumdat-bevy/assets"))
        return folders.first { FileManager.default.fileExists(atPath: $0.path) }?.path ?? ""
    }

    /// The Skyglow demo's panel, made when it is first shown (the link it
    /// was asked with: a scene, the credits).
    public func skyglowParts() -> ScreenStore? {
        if let open = skyglowStore { return open }
        var env = env
        env.stored = kept.all
        guard let session = try? skyglowPanel(env: env.json, link: links["skyglow"] ?? "", assets: Self.bevyAssets)
        else { return nil }
        let store = ScreenStore(session: session)
        store.kept = kept
        store.onEffect = { [weak self, weak store] effect in
            guard let self, let store else { return }
            self.answer(effect, of: store)
        }
        skyglowStore = store
        // (the panel's scene: one whose files are here)
        let scene = store.node("scene")?.p.string("value") ?? ""
        skyglowScene = scene.isEmpty ? "urban" : scene
        return store
    }

    /// The 3D scene viewer's panel, made when it is first shown (the link it
    /// was asked with: a scene).
    public func scene3dParts() -> ScreenStore? {
        if let open = scene3dStore { return open }
        var env = env
        env.stored = kept.all
        guard let session = try? scene3dPanel(env: env.json, link: links["scene3d"] ?? "") else { return nil }
        let store = ScreenStore(session: session)
        store.kept = kept
        store.onEffect = { [weak self, weak store] effect in
            guard let self, let store else { return }
            self.answer(effect, of: store)
        }
        scene3dStore = store
        return store
    }

    /// The TM-25 rays and their panel, made when the tool is first shown.
    public func tm25Parts() -> (session: RaySession, panel: ScreenStore)? {
        if let open = tm25 { return open }
        var env = env
        env.stored = kept.all
        let session = RaySession()
        guard let panelSession = try? session.panel(env: env.json) else { return nil }
        let store = ScreenStore(session: panelSession)
        store.kept = kept
        store.onEffect = { [weak self, weak store] effect in
            guard let self, let store else { return }
            self.answer(effect, of: store)
        }
        tm25 = (session, store)
        return tm25
    }

    /// Back to the tool that asked the globe, with the place when one was
    /// chosen.
    private func back(with place: JSON?) {
        guard let asker else {
            return
        }
        self.asker = nil
        globe = nil
        if let place {
            asker.store.tell("place", place)
        }
        route = asker.route
    }

    /// The screen of a tool, opened when it is first shown and kept.
    /// The store of what is shown: a tool's own panel for the tools the
    /// shell draws itself (scripted runs send their events there).
    public var shownStore: ScreenStore? {
        switch route {
        case "light-scene": return lightScene?.panel
        case "globe": return globe?.panel
        case "skyglow": return skyglowStore
        case "tm25": return tm25?.panel
        case "scene3d": return scene3dStore
        case let route?: return store(for: route)
        case nil: return nil
        }
    }

    public func store(for route: String) -> ScreenStore? {
        if let open = stores[route] { return open }
        var env = env
        env.stored = kept.all
        guard let session = try? openScreen(route: route, env: env.json, link: links[route] ?? "") else { return nil }
        let store = ScreenStore(session: session)
        store.kept = kept
        store.assetFolders = assetFolders + store.assetFolders
        store.onEffect = { [weak self, weak store] effect in
            guard let self, let store else { return }
            self.answer(effect, of: store)
        }
        stores[route] = store
        // the Pro screen: the shop's price
        if let shop, !shop.proPrice.isEmpty, route == "pro" {
            store.tell("pro", .object(["price": .string(shop.proPrice)]))
        }
        return store
    }

    /// The shop's state changed (bought, restored, refunded; the price came):
    /// the catalogue and every screen follow.
    public func proChanged() {
        guard let shop else { return }
        if shop.proBought != env.caps.contains("pro") {
            env.caps.removeAll { $0 == "pro" }
            if shop.proBought {
                env.caps.append("pro")
            }
            env.stored = kept.all
            readCatalog()
            for store in allStores { store.setEnv(env) }
            stores["pro"]?.tell("pro", .object(["bought": .bool(shop.proBought)]))
        }
        if !shop.proPrice.isEmpty {
            stores["pro"]?.tell("pro", .object(["price": .string(shop.proPrice)]))
        }
    }

    /// Buy or restore Pro, as the Pro screen asked.
    private func shopping(_ store: ScreenStore, restore: Bool) {
        guard let shop else { return }
        Task { @MainActor in
            let error = restore ? await shop.restorePro() : await shop.buyPro()
            if shop.proBought {
                store.tell("pro", .object(["bought": .bool(true)]))
                proChanged()
            } else {
                store.tell("pro", .object(["busy": .bool(false), "error": .string(error ?? "")]))
            }
        }
    }

    /// What a screen asks that is the app's: another screen, a report, the
    /// top panel's appearance, language and menus.
    private func answer(_ effect: ShellEffect, of store: ScreenStore) {
        switch effect.fx {
        // a designer's design in the Light scene
        case "intent" where effect.intent == "open_light_scene" || effect.intent == "open_floor_scene":
            if let plan = store.scenePlan(effect) {
                pendingPlan = plan
                lightScene = nil
                go("light-scene")
            }
        case "intent" where effect.intent == "back_to_designer":
            go(effect.arg.string == "street" ? "street" : "interior")
        // a tool asks for a place: the globe picks it (the tool stays as it is)
        case "intent" where effect.intent == "pick_place" || effect.intent == "pick_site":
            let from = lightScene?.panel === store ? "light-scene" : (route ?? "")
            let title = tools.first { $0.route == from }?.title ?? from
            asker = (from, store, title)
            globe = nil
            route = "globe"
        case "intent" where effect.intent == "skyglow_scene":
            skyglowScene = effect.arg.string("scene")
        case "intent" where effect.intent == "globe_use":
            back(with: effect.arg["place"])
        case "intent" where effect.intent == "globe_cancel":
            back(with: nil)
        case "intent" where store === bar:
            switch effect.intent {
            case "set_theme": setTheme(effect.arg.string("theme"))
            case "set_language": setLanguage(effect.arg.string("lang"))
            case "set_menus": menusInBar = effect.arg.string("menus") == "menubar"
            default: break
            }
        case "navigate":
            go(effect.fields.string("route"), link: Self.link(effect.fields["link"]))
        case "intent" where effect.intent == "buy_pro":
            shopping(store, restore: false)
        case "intent" where effect.intent == "restore_pro":
            shopping(store, restore: true)
        case "report":
            Task { @MainActor in
                // made in Rust; then the user says where it goes
                guard let (name, pdf) = await store.makeReport(effect) else { return }
                store.exporting = FileToExport(id: Int.random(in: 1...Int.max), name: name, mime: "application/pdf", data: pdf, share: false)
            }
        default:
            break
        }
    }

    /// Pairs of a link as they are sent (`[["tab","graphics"]]`), as text.
    static func link(_ pairs: JSON) -> String {
        pairs.array.compactMap { pair -> String? in
            let kv = pair.array.compactMap(\.string)
            return kv.count == 2 ? "\(kv[0])=\(kv[1])" : nil
        }.joined(separator: "&")
    }

    /// Show a tool, in the state of a link (its screen is opened anew then).
    public func go(_ route: String, link: String = "") {
        // a Bevy tool asked for by name where Bevy draws nothing
        if ["skyglow", "scene3d", "greenhouse"].contains(route), !DeviceGPU.drawsBevy {
            go("overview")
            return
        }
        if route == "tm25" {
            self.route = route
            // a file named in the link (scripted runs: `file=…`), read by the
            // panel as a picked one
            for pair in link.split(separator: "&") where pair.hasPrefix("file=") {
                let value = String(pair.dropFirst(5))
                let path = value.removingPercentEncoding ?? value
                tm25Parts()?.panel.picked("open", url: URL(fileURLWithPath: path))
            }
            return
        }
        if route == "skyglow" {
            // another link (a scene, the credits): the panel anew
            if !link.isEmpty {
                links[route] = link
                skyglowStore = nil
            }
            self.route = route
            return
        }
        if route == "globe" {
            // the globe for itself (not for a tool that asked)
            if asker != nil {
                asker = nil
                globe = nil
            }
            self.route = route
            return
        }
        if route == "light-scene" {
            // the Light scene is made anew for another link or a plan
            if !link.isEmpty {
                links[route] = link
                lightScene = nil
            }
            self.route = route
            return
        }
        if !link.isEmpty || stores[route] == nil {
            stores[route]?.close()
            stores[route] = nil
            links[route] = link
        }
        self.route = route
    }

    /// Open a file for the app: a luminaire becomes the one every tool
    /// works on, a sensor joins the sensors. True when it was opened.
    @discardableResult
    public func open(file url: URL) -> Bool {
        // a ray file is read by the TM-25 tool itself, piece by piece
        if ["tm25ray", "ray"].contains(url.pathExtension.lowercased()) {
            go("tm25")
            tm25Parts()?.panel.picked("open", url: url)
            openedRoute = "tm25"
            return true
        }
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        guard let bytes = try? Data(contentsOf: url) else {
            note = "\(url.lastPathComponent): could not be read"
            return false
        }
        do {
            let what = try appOpenFile(name: url.lastPathComponent, bytes: bytes)
            note = what == "sensor" ? "📡 \(url.lastPathComponent)" : ""
            openedRoute =
                switch what {
                case "model": "l3d"
                case "sensor": "sensors"
                case "spectrum": "spectral"
                case "project": "overview"
                default: "diagrams"
                }
            luminaire = appLuminaireName()
            return true
        } catch {
            note = "\(error)"
            return false
        }
    }

    /// Another appearance (the system switched to dark, or the panel's
    /// button was pressed and SwiftUI shows it).
    public func setDark(_ dark: Bool) {
        guard env.dark != dark else { return }
        env.dark = dark
        for store in allStores { store.setEnv(env) }
    }

    /// The appearance chosen in the top panel.
    public func setTheme(_ id: String) {
        guard ["light", "dark", "system"].contains(id) else { return }
        theme = id
        onTheme?(id)
    }

    /// Every screen, the tools' names and the shell's titles in another
    /// language.
    public func setLanguage(_ code: String) {
        guard !code.isEmpty, code != env.lang else { return }
        env.lang = code
        env.stored = kept.all
        appSetLanguage(lang: code)
        readCatalog()
        for store in allStores { store.setEnv(env) }
    }

    private var allStores: [ScreenStore] {
        Array(stores.values) + (bar.map { [$0] } ?? []) + (lightScene.map { [$0.panel] } ?? [])
            + (globe.map { [$0.panel] } ?? []) + (skyglowStore.map { [$0] } ?? []) + (tm25.map { [$0.panel] } ?? [])
            + (scene3dStore.map { [$0] } ?? [])
    }
}

/// The app's window: the tools on the left, the screen beside them.
public struct AppShellView: View {
    let shell: AppShell
    /// Hosts the engines a screen's `viewport` names.
    let viewport: ((String) -> AnyView)?
    @Environment(\.colorScheme) private var scheme

    public init(shell: AppShell, viewport: ((String) -> AnyView)? = nil) {
        self.shell = shell
        self.viewport = viewport
    }

    public var body: some View {
        VStack(spacing: 0) {
            if let bar = shell.bar {
                // the top panel; its menus are the Mac's menu bar's when chosen
                ScreenView(store: bar, skip: shell.menusInBar ? ["file", "project"] : [])
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(.background)
                    .accessibilityIdentifier("app-bar")
                Divider()
            }
            tools
        }
        .background(.background)
        .toasts(of: shell.bar)
        .preferredColorScheme(shell.colorScheme)
        .onChange(of: scheme, initial: true) { _, now in shell.setDark(now == .dark) }
    }

    private var tools: some View {
        @Bindable var shell = shell
        return NavigationSplitView {
            List(selection: $shell.route) {
                ForEach(shell.groups) { group in
                    Section(group.title) {
                        ForEach(group.tools) { tool in
                            Label {
                                Text(tool.locked ? "\(tool.title) · Pro" : tool.title)
                            } icon: {
                                Text(tool.icon)
                            }
                            .help(tool.about)
                            .tag(tool.route)
                            .accessibilityIdentifier("tool-\(tool.route)")
                        }
                    }
                }
            }
            .safeAreaInset(edge: .bottom) {
                VStack(alignment: .leading, spacing: 2) {
                    if let name = shell.luminaire {
                        Text(name).font(.footnote).foregroundStyle(.secondary).lineLimit(1)
                    }
                    if !shell.note.isEmpty {
                        Text(shell.note).font(.footnote).foregroundStyle(.orange).lineLimit(3)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(10)
            }
            .navigationTitle("Candelabra")
            // (wide enough for the tools' names: "Greenhouse PPFD",
            // "Interior designer", "Compare sensors" were cut)
            .navigationSplitViewColumnWidth(min: 220, ideal: 270, max: 360)
        } detail: {
            if shell.route == "light-scene", let parts = shell.lightSceneParts() {
                LightSceneToolView(session: parts.session, panel: parts.panel)
                    .background(.background)
                    .id(ObjectIdentifier(parts.session))
            } else if shell.route == "skyglow", let panel = shell.skyglowParts() {
                SkyglowToolView(panel: panel, scene: shell.skyglowScene, assets: AppShell.bevyAssets)
            } else if shell.route == "tm25", let parts = shell.tm25Parts() {
                Tm25ToolView(session: parts.session, panel: parts.panel)
                    .background(.background)
                    .id(ObjectIdentifier(parts.session))
            } else if shell.route == "greenhouse" {
                GreenhouseToolView()
            } else if shell.route == "scene3d", let panel = shell.scene3dParts() {
                Scene3dToolView(panel: panel)
                    .background(.background)
            } else if shell.route == "globe", let parts = shell.globeParts() {
                GlobeToolView(session: parts.session, panel: parts.panel)
                    .background(.background)
                    .id(ObjectIdentifier(parts.session))
            } else {
                screen
            }
        }
    }

    @ViewBuilder private var screen: some View {
        Group {
            if let route = shell.route, let store = shell.store(for: route) {
                ScrollView {
                    ScreenView(store: store, viewport: viewport).padding(16)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(.background)
                .toasts(of: store)
                // (a tool's screen is another view, not the last one changed)
                .id(route)
            } else {
                ContentUnavailableView("Candelabra", systemImage: "lightbulb", description: Text(shell.tools.first?.about ?? ""))
            }
        }
    }
}

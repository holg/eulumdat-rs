// The app around the screens: the tools of the app core's catalogue beside
// the screen that is shown, and files opened for the app. A shell of an
// Apple app is this view plus what only that app has (its windows, its
// document types, its store).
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
    public var id: String { route }

    init(_ j: JSON) {
        route = j.string("route")
        title = j.string("title")
        icon = j.string("icon")
        group = j.string("group")
        about = j.string("about")
        needsLuminaire = j.bool("needs_luminaire")
    }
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
    /// Folders with the app's own files (the text recognition's), looked in
    /// before the bundle's.
    @ObservationIgnored public var assetFolders: [URL] = []

    @ObservationIgnored private var env: ScreenEnv
    @ObservationIgnored private var stores: [String: ScreenStore] = [:]
    /// The link a screen is opened with the next time (a screen asked to go there).
    @ObservationIgnored private var links: [String: String] = [:]
    @ObservationIgnored private let kept: KeptValues

    public init(lang: String = ScreenEnv.systemLanguage, dark: Bool, compact: Bool = false, developer: Bool = false, kept: KeptValues = KeptValues()) {
        self.kept = kept
        env = ScreenEnv(lang: lang, dark: dark, compact: compact, stored: kept.all)
        if let text = try? screenCatalog(env: env.json, developer: developer), let read = JSON.parse(text) {
            let tools = read["tools"].array.map(Tool.init)
            groups = read["groups"].array.compactMap { group in
                let id = group.string("id")
                let mine = tools.filter { $0.group == id }
                return mine.isEmpty ? nil : ToolGroup(id: id, title: group.string("title"), tools: mine)
            }
        }
        luminaire = appLuminaireName()
    }

    public var tools: [Tool] { groups.flatMap(\.tools) }

    /// The screen of a tool, opened when it is first shown and kept.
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
        return store
    }

    /// What a screen asks that is the app's: another screen, a report.
    private func answer(_ effect: ShellEffect, of store: ScreenStore) {
        switch effect.fx {
        case "navigate":
            go(effect.fields.string("route"), link: Self.link(effect.fields["link"]))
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
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        guard let bytes = try? Data(contentsOf: url) else {
            note = "\(url.lastPathComponent): could not be read"
            return false
        }
        do {
            let what = try appOpenFile(name: url.lastPathComponent, bytes: bytes)
            note = what == "sensor" ? "📡 \(url.lastPathComponent)" : ""
            luminaire = appLuminaireName()
            return true
        } catch {
            note = "\(error)"
            return false
        }
    }

    /// Another appearance (the system switched to dark).
    public func setDark(_ dark: Bool) {
        guard env.dark != dark else { return }
        env.dark = dark
        for store in stores.values { store.setEnv(env) }
    }
}

/// The app's window: the tools on the left, the screen beside them.
public struct AppShellView: View {
    let shell: AppShell
    /// Hosts the engines a screen's `viewport` names.
    let viewport: ((String) -> AnyView)?
    @State private var picking = false
    @Environment(\.colorScheme) private var scheme

    public init(shell: AppShell, viewport: ((String) -> AnyView)? = nil) {
        self.shell = shell
        self.viewport = viewport
    }

    public var body: some View {
        @Bindable var shell = shell
        NavigationSplitView {
            List(selection: $shell.route) {
                ForEach(shell.groups) { group in
                    Section(group.title) {
                        ForEach(group.tools) { tool in
                            Label {
                                Text(tool.title)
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
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button {
                    picking = true
                } label: {
                    Image(systemName: "folder")
                }
                .accessibilityLabel("Open")
            }
        }
        .fileImporter(isPresented: $picking, allowedContentTypes: [.data], allowsMultipleSelection: true) { result in
            guard case .success(let urls) = result else { return }
            for url in urls { shell.open(file: url) }
        }
        .onChange(of: scheme, initial: true) { _, now in shell.setDark(now == .dark) }
    }
}

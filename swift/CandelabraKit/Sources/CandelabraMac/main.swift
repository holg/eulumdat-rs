// Candelabra on the Mac, as far as it is: the app shell of CandelabraUI in
// a window. Every tool that is written as a shared screen is in its
// navigation; nothing here knows a tool.
//
//   swift run CandelabraMac [road.ldt …] [--route diagrams] [--link "diagram=cone"]
//                           [--lang de] [--developer] [--assets DIR]
//                           [--size 1200x800] [--seconds 4] [--shot out.png]
//                           [--pick plan.dxf] [--send '{"node":"f/find","e":"press"}' …]
//                           [--step 1.5]
//
// Files are opened for the app (the luminaire to work on, sensors). With
// --seconds the window closes by itself (and --shot saves a picture of it
// first): scripted runs. --pick gives the shown screen's first file picker
// a file, each --send is an event as the protocol writes it; they follow
// one another --step seconds apart.
import AppKit
import CandelabraKit
import CandelabraUI
import SwiftUI

struct Options {
    var files: [String] = []
    var route: String?
    var link = ""
    /// The language asked for (else the one kept, else the system's).
    var lang: String?
    var developer = false
    var assets: String?
    var width: CGFloat = 1200
    var height: CGFloat = 800
    var seconds: Double?
    var shot: String?
    var pick: String?
    var sends: [String] = []
    var step: Double = 1.5

    init(_ arguments: [String]) {
        var args = arguments.dropFirst().makeIterator()
        while let arg = args.next() {
            switch arg {
            case "--route": route = args.next()
            case "--link": link = args.next() ?? ""
            case "--lang": lang = args.next()
            case "--developer": developer = true
            case "--assets": assets = args.next()
            case "--seconds": seconds = args.next().flatMap(Double.init)
            case "--shot": shot = args.next()
            case "--pick": pick = args.next()
            case "--send": if let event = args.next() { sends.append(event) }
            case "--step": step = args.next().flatMap(Double.init) ?? step
            case "--size":
                let parts = (args.next() ?? "").split(separator: "x").compactMap { Double($0) }
                if parts.count == 2 { (width, height) = (parts[0], parts[1]) }
            default:
                if arg.hasPrefix("--") { print("unknown argument \(arg)") } else { files.append(arg) }
            }
        }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    var window: NSWindow?
    var shell: AppShell?
    var menuBar: MenuBar?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let options = Options(CommandLine.arguments)
        let dark = NSApp.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        // (a scripted run starts as the app does the first time)
        let kept = options.seconds == nil ? KeptValues() : KeptValues(UserDefaults(suiteName: "candelabra-scripted-\(UUID().uuidString)") ?? .standard)
        // (a scripted run keeps its projects apart from the user's)
        let projects = options.seconds == nil
            ? nil : FileManager.default.temporaryDirectory.appendingPathComponent("candelabra-scripted-\(UUID().uuidString)")
        let shell = AppShell(lang: options.lang, dark: dark, developer: options.developer, kept: kept, projects: projects)
        if let assets = options.assets { shell.assetFolders = [URL(fileURLWithPath: assets)] }
        // the appearance chosen in the top panel is the windows'
        NSApp.appearance = MenuBar.appearance(shell.theme)
        shell.onTheme = { NSApp.appearance = MenuBar.appearance($0) }
        // the menu bar (with the panel's File and Project menus when chosen)
        let menuBar = MenuBar(shell: shell)
        menuBar.install()
        self.menuBar = menuBar
        for file in options.files where !shell.open(file: URL(fileURLWithPath: file)) {
            print("\(file): \(shell.note)")
        }
        // a file alone: its diagrams (an L3D model: its editor); else the
        // welcome page, or the overview when the user turned it off
        let start = options.files.isEmpty ? (shell.startsWithWelcome ? "welcome" : "overview") : shell.openedRoute
        shell.go(options.route ?? start, link: options.link)
        self.shell = shell
        let hosting = NSHostingView(rootView: AppShellView(shell: shell))
        hosting.frame = NSRect(x: 0, y: 0, width: options.width, height: options.height)
        let window = NSWindow(
            contentRect: hosting.frame, styleMask: [.titled, .closable, .resizable, .miniaturizable, .fullSizeContentView],
            backing: .buffered, defer: false)
        window.title = "Candelabra"
        window.contentView = hosting
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        self.window = window
        print("tools: \(shell.tools.map(\.route).joined(separator: ", "))")
        print("luminaire: \(shell.luminaire ?? "none"), showing \(shell.route ?? "nothing")")
        // a scripted run's steps: a file for the screen, then its events
        var at = 0.8
        if let file = options.pick {
            DispatchQueue.main.asyncAfter(deadline: .now() + at) {
                if let store = shell.shownStore, let node = store.filePickers.first {
                    store.picked(node, url: URL(fileURLWithPath: file))
                } else {
                    print("no file picker on the screen")
                }
            }
            at += options.step
        }
        for event in options.sends {
            DispatchQueue.main.asyncAfter(deadline: .now() + at) {
                shell.shownStore?.send(json: event)
            }
            at += options.step
        }
        guard let seconds = options.seconds else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) {
            if let route = shell.route, let store = shell.store(for: route) {
                print("screen \(route): \(store.nodeCount) nodes, unknown kinds \(store.unknownKinds)")
            }
            // (a Metal layer is not in a picture of the view: its state is said)
            if let scene = shell.lightScene {
                print("light scene: \(scene.session.statusLine()), panel \(scene.panel.nodeCount) nodes")
            }
            if let globe = shell.globe {
                let cities = globe.panel.node("around/list")?.facts["cities"] ?? "0"
                let chosen = globe.panel.node("chosen/name")?.p.string("text") ?? ""
                print("globe: \(cities) cities around, nearest \(chosen), panel \(globe.panel.nodeCount) nodes")
            }
            if let panel = shell.skyglowStore {
                print("skyglow: scene \(shell.skyglowScene), panel \(panel.nodeCount) nodes")
            }
            if let panel = shell.tm25?.panel {
                let info = panel.node("info")?.facts ?? [:]
                let file = panel.node("file")?.p.string("text") ?? "no file"
                let flux = panel.node("info/flux")?.p.string("text") ?? ""
                let files = ["save_ldt", "save_ies", "save_atla", "save_spd", "save_ray"]
                    .filter { panel.node("files/\($0)") != nil }
                let pictures = shell.tm25?.session.pictures() ?? 0
                print("tm25: \(file), \(info["rays"] ?? "0") rays, \(info["kept"] ?? "0") kept, \(flux), files \(files), \(pictures) pictures drawn")
            }
            // Always two pixels a point, whichever display the window is on.
            let bounds = hosting.bounds
            let rep = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: Int(bounds.width * 2), pixelsHigh: Int(bounds.height * 2),
                bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)
            rep?.size = bounds.size
            if let path = options.shot, let rep {
                hosting.cacheDisplay(in: bounds, to: rep)
                if let png = rep.representation(using: .png, properties: [:]) {
                    try? png.write(to: URL(fileURLWithPath: path))
                    print("shot: \(path)")
                }
            }
            exit(0)
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
}

setvbuf(stdout, nil, _IOLBF, 0)
MainActor.assumeIsolated {
    let app = NSApplication.shared
    app.setActivationPolicy(.regular)
    let delegate = AppDelegate()
    app.delegate = delegate
    app.run()
}

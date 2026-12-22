// Candelabra 2.0: the shared screens of the Rust app core (crates/eulumdat-app)
// in the app shell of CandelabraUI, on iPhone, iPad and Mac. The tools are the
// web's, the desktop's and Android's: written once in Rust, drawn here by the
// SwiftUI renderer. Kept from the earlier app: batch export (a one-time
// purchase, Mac) and the Quick Look previews (LdtPreview, on EulumdatKit).
import CandelabraKit
import CandelabraUI
import SwiftUI

@main
struct CandelabraApp: App {
    @State private var shell: AppShell

    init() {
        // (the system's appearance follows as soon as the window is shown)
        // Candelabra Pro is sold here (StoreKit): the paid tools are locked
        // until it is bought
        let shell = AppShell(dark: false, menuBar: false, shop: StoreManager.shared)
        StoreManager.shared.onProChange = { [weak shell] in shell?.proChanged() }
        // scripted runs: `--route light-scene [--link scene=office]`
        let args = ProcessInfo.processInfo.arguments
        func value(_ name: String) -> String? {
            args.firstIndex(of: name).flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil }
        }
        // scripted runs may bring a luminaire: `--open road.ldt`
        if let file = value("--open") {
            _ = shell.open(file: URL(fileURLWithPath: file))
        }
        if let route = value("--route") {
            shell.go(route, link: value("--link") ?? "")
            // what the tool shown is doing, every five seconds
            Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { _ in
                MainActor.assumeIsolated {
                    var line = "route \(shell.route ?? "-")"
                    if let scene = shell.lightScene {
                        line += " · light scene: \(scene.session.statusLine())"
                    }
                    if let rays = shell.tm25 {
                        line += " · tm25: \(rays.session.pictures()) pictures"
                    }
                    print(line)
                }
            }
        } else {
            shell.go(shell.startsWithWelcome ? "welcome" : "overview")
        }
        _shell = State(initialValue: shell)
    }

    var body: some Scene {
        #if os(macOS)
        WindowGroup("Candelabra") { window }
            .commands { AppCommands() }

        // batch conversion (behind the one-time batch-export purchase)
        Window("Batch Convert", id: "batch-convert") {
            BatchExportGate()
        }
        .windowStyle(.titleBar)
        .windowResizability(.contentSize)
        .defaultPosition(.center)
        #else
        WindowGroup("Candelabra") { window }
        #endif
    }

    private var window: some View {
        AppShellView(shell: shell)
            // a file handed to the app (Finder, Files, AirDrop): its diagrams,
            // an L3D model's editor
            .onOpenURL { url in
                if shell.open(file: url) {
                    shell.go(shell.openedRoute)
                }
            }
    }
}

#if os(macOS)
/// The Mac's commands beside the shell's own menus (they stay in the window).
struct AppCommands: Commands {
    @Environment(\.openWindow) private var openWindow

    var body: some Commands {
        CommandGroup(after: .newItem) {
            Divider()
            Button("Batch Convert…") {
                openWindow(id: "batch-convert")
            }
            .keyboardShortcut("b", modifiers: [.command, .shift])
        }
        CommandGroup(replacing: .help) {
            Button("Candelabra on the Web") {
                if let url = URL(string: "https://candelabra.eu") {
                    NSWorkspace.shared.open(url)
                }
            }
            Button("Source Code (GitHub)") {
                if let url = URL(string: "https://github.com/holg/eulumdat-rs") {
                    NSWorkspace.shared.open(url)
                }
            }
        }
    }
}
#endif

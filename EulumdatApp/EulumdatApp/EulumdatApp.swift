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
        let shell = AppShell(dark: false, menuBar: false)
        shell.go(shell.startsWithWelcome ? "welcome" : "overview")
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

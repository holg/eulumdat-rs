// The TM-25 ray viewer (Mac, iPhone, iPad) (what tm25.eu shows): eulumdat-bevy's
// viewer (Rust, Bevy on Metal) in this view's CAMetalLayer, the shared
// panel `tm25-panel` beside it. The two follow each other a few times a
// second: the panel's settings into the viewer, what the viewer read (the
// file, how far, its numbers and files) into the panel.
import CandelabraKit
import SwiftUI

/// The TM-25 tool: the viewer (once a file is chosen), the panel beside it.
public struct Tm25ToolView: View {
    let panel: ScreenStore
    let path: String
    let onMake: (BevyView) -> Void

    public init(panel: ScreenStore, path: String, onMake: @escaping (BevyView) -> Void) {
        self.panel = panel
        self.path = path
        self.onMake = onMake
    }

    public var body: some View {
        ToolSplit(panel: panel) {
            ZStack {
                Color.black
                if !path.isEmpty {
                    BevyPicture(
                        make: { ptr, w, h, s in
                            try BevyView.tm25(view: ptr, width: w, height: h, scale: s, path: path, options: "")
                        },
                        onMake: onMake,
                        onFrame: { [session = panel.session] bevy, frame in
                            // six times a second at 60 frames
                            if frame % 10 == 1 { bevy.tm25Follow(panel: session) }
                        }
                    )
                    // (another file: another viewer)
                    .id(path)
                    .accessibilityIdentifier("tm25-picture")
                }
            }
        }
    }
}

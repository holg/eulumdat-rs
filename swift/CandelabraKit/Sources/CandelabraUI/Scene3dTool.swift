// The 3D scene viewer (Mac, iPhone, iPad): eulumdat-bevy's viewer (Rust,
// Bevy on Metal) in this view's CAMetalLayer, a room, a road, a parking lot
// or an outdoor area lit by the app's luminaire; the shared panel
// `scene3d-panel` beside it. The viewer follows the panel's settings and the
// app's luminaire a few times a second.
import CandelabraKit
import SwiftUI

/// The 3D scene tool: the viewer, the panel beside it.
public struct Scene3dToolView: View {
    let panel: ScreenStore

    public init(panel: ScreenStore) {
        self.panel = panel
    }

    public var body: some View {
        ToolSplit(panel: panel) {
            BevyPicture(
                make: { ptr, w, h, s in
                    try BevyView.scene3d(view: ptr, width: w, height: h, scale: s, options: DeviceGPU.bevyOptions)
                },
                onFrame: { [session = panel.session] bevy, frame in
                    // six times a second at 60 frames
                    if frame % 10 == 1 { bevy.scene3dFollow(panel: session) }
                }
            )
            .background(.black)
            .accessibilityIdentifier("scene3d-picture")
        }
    }
}

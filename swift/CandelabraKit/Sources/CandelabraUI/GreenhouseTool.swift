// The greenhouse demo (Mac, iPhone, iPad): eulumdat-bevy's demo (Rust,
// Bevy on Metal) in this view's CAMetalLayer, daylight through glazing,
// grow lights, canopy PPFD; its own panel is inside it.
import CandelabraKit
import SwiftUI

/// The greenhouse tool: the demo filling the tool's space.
public struct GreenhouseToolView: View {
    public init() {}

    public var body: some View {
        BevyPicture { ptr, w, h, s in
            try BevyView.greenhouse(view: ptr, width: w, height: h, scale: s, options: "")
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(.black)
        .accessibilityIdentifier("greenhouse-picture")
    }
}

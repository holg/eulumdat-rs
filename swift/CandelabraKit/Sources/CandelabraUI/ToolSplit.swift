// A tool the shell draws itself (the Light scene, the globe, the Bevy
// tools): its picture, and the shared panel beside it on a wide window or
// under it on a narrow one (an iPhone, an iPad's narrow split).
import SwiftUI

struct ToolSplit<Picture: View>: View {
    let panel: ScreenStore
    @ViewBuilder let picture: () -> Picture
    #if os(iOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    #endif

    var body: some View {
        #if os(iOS)
        if sizeClass == .compact {
            // (fixed heights: the picture never sizes the stack)
            GeometryReader { proxy in
                VStack(spacing: 0) {
                    picture()
                        .frame(width: proxy.size.width, height: (proxy.size.height * 0.48).rounded())
                        .clipped()
                    Divider()
                    panelView
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
        } else {
            wide
        }
        #else
        wide
        #endif
    }

    private var wide: some View {
        HStack(spacing: 0) {
            picture()
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            Divider()
            panelView
                .frame(width: 340)
        }
    }

    private var panelView: some View {
        ScrollView {
            ScreenView(store: panel).padding(12)
        }
        .toasts(of: panel)
    }
}

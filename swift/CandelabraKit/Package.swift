// swift-tools-version:6.0
// CandelabraKit: the Candelabra Rust library for the Apple apps (both
// namespaces, `candelabra` and `eulumdat_ffi`, in one module). Built by
// scripts/build-apple.sh; the xcframework is not in git.
import PackageDescription

let package = Package(
    name: "CandelabraKit",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [
        .library(name: "CandelabraKit", targets: ["CandelabraKit"]),
        .library(name: "CandelabraUI", targets: ["CandelabraUI"]),
    ],
    targets: [
        .binaryTarget(name: "CandelabraFFI", path: "CandelabraFFI.xcframework"),
        .target(
            name: "CandelabraKit",
            dependencies: ["CandelabraFFI"],
            path: "Sources/CandelabraKit",
            // the generated bindings are Swift 5 code
            swiftSettings: [.swiftLanguageMode(.v5)],
            // libc++: Bevy's image support carries C++ (Basis Universal)
            linkerSettings: [.linkedFramework("SystemConfiguration"), .linkedLibrary("c++")]
        ),
        // the renderer of shared screens (Rust: eulumdat_app::ui) in SwiftUI
        .target(
            name: "CandelabraUI",
            dependencies: ["CandelabraKit"],
            path: "Sources/CandelabraUI",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        // spike S2: the Light scene drawn by Rust into a CAMetalLayer, with
        // its control panel (a shared screen) beside it (macOS)
        .executableTarget(
            name: "LightSceneMac",
            dependencies: ["CandelabraKit", "CandelabraUI"],
            path: "Sources/LightSceneMac",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        // the app shell of CandelabraUI in a Mac window: every shared screen
        // that is a tool, reached through the catalogue
        .executableTarget(
            name: "CandelabraMac",
            dependencies: ["CandelabraKit", "CandelabraUI"],
            path: "Sources/CandelabraMac",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        // spike S1: a Bevy app (TM-25 ray viewer) drawn into our own view (macOS)
        .executableTarget(
            name: "BevyMac",
            dependencies: ["CandelabraKit"],
            path: "Sources/BevyMac"
        ),
        .testTarget(
            name: "CandelabraKitTests",
            dependencies: ["CandelabraKit"],
            path: "Tests/CandelabraKitTests"
        ),
        .testTarget(
            name: "CandelabraUITests",
            dependencies: ["CandelabraUI"],
            path: "Tests/CandelabraUITests",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)

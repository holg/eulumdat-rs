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
        // spike S2: the Light scene drawn by Rust into a CAMetalLayer (macOS)
        .executableTarget(
            name: "LightSceneMac",
            dependencies: ["CandelabraKit"],
            path: "Sources/LightSceneMac"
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
    ]
)

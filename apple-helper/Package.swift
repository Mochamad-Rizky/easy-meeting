// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EasyMeetingApple",
    platforms: [.macOS("27.0")],
    targets: [
        .target(name: "HelperCore"),
        .executableTarget(
            name: "EasyMeetingApple",
            dependencies: ["HelperCore"],
            // Apple's speech/TTS types are not Sendable yet; v5 mode keeps this pragmatic.
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .testTarget(name: "HelperCoreTests", dependencies: ["HelperCore"]),
    ]
)

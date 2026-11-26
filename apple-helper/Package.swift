// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EasyMeetingApple",
    platforms: [.macOS("26.0")],
    targets: [
        .target(name: "HelperCore"),
        .executableTarget(name: "EasyMeetingApple", dependencies: ["HelperCore"]),
        .testTarget(name: "HelperCoreTests", dependencies: ["HelperCore"]),
    ]
)

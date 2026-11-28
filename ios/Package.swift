// swift-tools-version:5.5
// 5.5 is the minimum that knows .iOS(.v15).

import PackageDescription

let package = Package(
    name: "tauri-plugin-device-ai-apis",
    platforms: [
        // The barcode detection path uses symbologies introduced in iOS 15
        // (.codabar, .gs1DataBar*, .microQR, .microPDF417). Newer APIs are
        // behind #available checks.
        .iOS(.v15),
    ],
    products: [
        .library(
            name: "tauri-plugin-device-ai-apis",
            type: .static,
            targets: ["tauri-plugin-device-ai-apis"]),
    ],
    dependencies: [
        .package(name: "Tauri", path: "../.tauri/tauri-api")
    ],
    targets: [
        .target(
            name: "tauri-plugin-device-ai-apis",
            dependencies: [
                .byName(name: "Tauri")
            ],
            path: "Sources"),
        .testTarget(
            name: "PluginTests",
            dependencies: ["tauri-plugin-device-ai-apis"],
            path: "Tests/PluginTests"),
    ]
)

// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "SciDraw",
    platforms: [.macOS(.v13)],
    products: [
        .executable(name: "SciDrawApp", targets: ["SciDrawApp"]),
        .executable(name: "scidraw", targets: ["scidraw"])
    ],
    targets: [
        .target(name:"SciDrawCore"),
        .executableTarget(name:"SciDrawApp",dependencies:["SciDrawCore"]),
        .executableTarget(name:"scidraw",dependencies:["SciDrawCore"]),
        .testTarget(name:"SciDrawCoreTests",dependencies:["SciDrawCore"])
    ]
)

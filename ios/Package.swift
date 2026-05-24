// swift-tools-version:5.9

import PackageDescription

let package = Package(
  name: "tauri-plugin-file-access",
  platforms: [
    .iOS(.v14)
  ],
  products: [
    .library(
      name: "tauri-plugin-file-access",
      type: .static,
      targets: ["tauri-plugin-file-access"]
    )
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-file-access",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources"
    )
  ]
)

// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa

/// Slices `macos/EVMenuBarApp/Assets/AppIcon-1024.png` into all 10 macOS Retina `.iconset` resolutions.
/// Usage: `swift generate_icons.swift <output.iconset>`
guard CommandLine.arguments.count >= 2 else {
    fputs("Usage: swift generate_icons.swift <output.iconset>\n", stderr)
    exit(1)
}

let outDir = CommandLine.arguments[1]
let scriptDir = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent()
let srcURL = scriptDir.appendingPathComponent("Assets/AppIcon-1024.png")

guard let srcImg = NSImage(contentsOf: srcURL),
      let srcCG = srcImg.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
    fputs("ERROR: Could not load \(srcURL.path)\n", stderr)
    exit(1)
}

try FileManager.default.createDirectory(atPath: outDir, withIntermediateDirectories: true)

func renderScaled(px: Int) -> Data? {
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: px,
        pixelsHigh: px,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    ) else { return nil }

    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    if let ctx = NSGraphicsContext.current?.cgContext {
        ctx.interpolationQuality = .high
        ctx.draw(srcCG, in: CGRect(x: 0, y: 0, width: px, height: px))
    }
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])
}

// Full Retina iconset up to 512px (instant native Spotlight/Launchpad icon without upscaling)
let specs: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
]

for (name, px) in specs {
    if let data = renderScaled(px: px) {
        try data.write(to: URL(fileURLWithPath: outDir).appendingPathComponent(name))
    }
}
print("Generated Retina iconset from AppIcon-1024.png at \(outDir)")

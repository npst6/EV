import Cocoa

/// Renders a crisp, modern macOS squircle App Icon for `EV` at all iconset resolutions.
/// Usage: `swift generate_icons.swift <output.iconset>`
guard CommandLine.arguments.count >= 2 else {
    fputs("Usage: swift generate_icons.swift <output.iconset>\n", stderr)
    exit(1)
}

let outDir = CommandLine.arguments[1]
try FileManager.default.createDirectory(atPath: outDir, withIntermediateDirectories: true)

func renderIcon(px: Int) -> Data? {
    let size = CGFloat(px)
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
    guard let ctx = NSGraphicsContext.current?.cgContext else {
        NSGraphicsContext.restoreGraphicsState()
        return nil
    }

    // Standard macOS icon inset (~10% padding around squircle)
    let inset = size * 0.08
    let rect = CGRect(x: inset, y: inset, width: size - inset * 2, height: size - inset * 2)
    let radius = rect.width * 0.225
    let path = NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius)

    // Soft outer drop shadow
    ctx.saveGState()
    ctx.setShadow(
        offset: CGSize(width: 0, height: -size * 0.018),
        blur: size * 0.04,
        color: NSColor(calibratedWhite: 0, alpha: 0.32).cgColor
    )
    NSColor(calibratedRed: 0.80, green: 0.14, blue: 0.16, alpha: 1.0).setFill()
    path.fill()
    ctx.restoreGState()

    // Clip to squircle for rich crimson-to-ruby vertical gradient (refined EVKey-inspired heritage)
    ctx.saveGState()
    path.addClip()
    let cs = CGColorSpaceCreateDeviceRGB()
    let colors = [
        NSColor(calibratedRed: 0.91, green: 0.20, blue: 0.22, alpha: 1.0).cgColor,
        NSColor(calibratedRed: 0.68, green: 0.08, blue: 0.12, alpha: 1.0).cgColor,
    ] as CFArray
    if let grad = CGGradient(colorsSpace: cs, colors: colors, locations: [0.0, 1.0]) {
        ctx.drawLinearGradient(
            grad,
            start: CGPoint(x: rect.midX, y: rect.maxY),
            end: CGPoint(x: rect.midX, y: rect.minY),
            options: []
        )
    }

    // Subtle top specular highlight (Tahoe glass sheen)
    let sheenRect = CGRect(x: rect.minX, y: rect.midY, width: rect.width, height: rect.height * 0.5)
    let sheenColors = [
        NSColor(calibratedWhite: 1.0, alpha: 0.22).cgColor,
        NSColor(calibratedWhite: 1.0, alpha: 0.0).cgColor,
    ] as CFArray
    if let sheen = CGGradient(colorsSpace: cs, colors: sheenColors, locations: [0.0, 1.0]) {
        ctx.drawLinearGradient(
            sheen,
            start: CGPoint(x: rect.midX, y: sheenRect.maxY),
            end: CGPoint(x: rect.midX, y: sheenRect.minY),
            options: []
        )
    }
    ctx.restoreGState()

    // Crisp 1px-scaled inner rim
    let rimRect = rect.insetBy(dx: max(1, size * 0.008), dy: max(1, size * 0.008))
    let rimPath = NSBezierPath(roundedRect: rimRect, xRadius: radius * 0.96, yRadius: radius * 0.96)
    rimPath.lineWidth = max(1, size * 0.014)
    NSColor(calibratedWhite: 1.0, alpha: 0.26).setStroke()
    rimPath.stroke()

    // Bold geometric "EV" monogram centered optically
    let fontSize = rect.width * 0.48
    let font = NSFont.systemFont(ofSize: fontSize, weight: .heavy)
    let attrs: [NSAttributedString.Key: Any] = [
        .font: font,
        .foregroundColor: NSColor.white,
        .kern: -fontSize * 0.04,
    ]
    let str = NSAttributedString(string: "EV", attributes: attrs)
    let textSize = str.size()
    let textOrigin = CGPoint(
        x: rect.midX - textSize.width / 2.0,
        y: rect.midY - textSize.height / 2.0 - size * 0.005
    )

    ctx.saveGState()
    ctx.setShadow(
        offset: CGSize(width: 0, height: -size * 0.015),
        blur: size * 0.03,
        color: NSColor(calibratedWhite: 0, alpha: 0.28).cgColor
    )
    str.draw(at: textOrigin)
    ctx.restoreGState()

    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])
}

let specs: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]

for (name, px) in specs {
    if let data = renderIcon(px: px) {
        try data.write(to: URL(fileURLWithPath: outDir).appendingPathComponent(name))
    }
}
print("Generated iconset at \(outDir)")

#!/usr/bin/env swift
// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//
// Single-source-of-truth vector logo generator for EnVi.
// Renders razor-sharp dual-color geometric "E" (vibrant blue) + "V" (vibrant red)
// with zero border ring and syncs ALL platforms automatically:
//   - macOS:   macos/EnViMenuBarApp/Assets/AppIcon-1024.png (1024x1024)
//   - Linux:   packaging/linux/ev.png (256x256)
//   - Website: docs/favicon.png (256x256)
//   - Windows: packaging/windows/EnVi.ico (multi-res 16/32/48/256 PNG-in-ICO)

import Cocoa

let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)

func renderEnViLogo(size: Int, transparentBackground: Bool = false) -> Data {
    let s = CGFloat(size)
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: size,
        pixelsHigh: size,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    ) else {
        fatalError("Failed to allocate bitmap")
    }
    rep.size = NSSize(width: s, height: s)

    NSGraphicsContext.saveGraphicsState()
    guard let ctx = NSGraphicsContext(bitmapImageRep: rep) else {
        fatalError("Failed to create graphics context")
    }
    NSGraphicsContext.current = ctx
    let cg = ctx.cgContext
    cg.setAllowsAntialiasing(true)
    cg.setShouldAntialias(true)
    cg.interpolationQuality = .high

    // Clear canvas
    cg.clear(CGRect(x: 0, y: 0, width: s, height: s))

    if !transparentBackground {
        // Subtle crisp white-to-cool-alabaster Apple squircle (NO red border!)
        let inset = s * 0.045
        let rect = CGRect(x: inset, y: inset, width: s - inset * 2, height: s - inset * 2)
        let corner = rect.width * 0.225
        let sq = NSBezierPath(roundedRect: rect, xRadius: corner, yRadius: corner)

        cg.saveGState()
        cg.setShadow(offset: CGSize(width: 0, height: -s * 0.015), blur: s * 0.035, color: NSColor(calibratedWhite: 0.0, alpha: 0.14).cgColor)
        NSColor.white.setFill()
        sq.fill()
        cg.restoreGState()

        cg.saveGState()
        sq.addClip()
        let bgColors = [
            NSColor(calibratedRed: 0.995, green: 0.997, blue: 1.000, alpha: 1.0).cgColor,
            NSColor(calibratedRed: 0.935, green: 0.950, blue: 0.975, alpha: 1.0).cgColor,
        ] as CFArray
        if let grad = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: bgColors, locations: [0.0, 1.0]) {
            cg.drawLinearGradient(grad, start: CGPoint(x: s / 2, y: s), end: CGPoint(x: s / 2, y: 0), options: [])
        }
        cg.restoreGState()

        // Hairline glass edge (neutral, never red)
        NSColor(calibratedWhite: 0.0, alpha: 0.07).setStroke()
        sq.lineWidth = max(1.0, s * 0.006)
        sq.stroke()
    }

    // Crisp geometric dual-color "E" (Blue) + "V" (Red), bold & ultra-legible at 16px..1024px
    let blueTop = NSColor(calibratedRed: 0.00, green: 0.48, blue: 1.00, alpha: 1.0).cgColor
    let blueBot = NSColor(calibratedRed: 0.00, green: 0.32, blue: 0.84, alpha: 1.0).cgColor
    let redTop  = NSColor(calibratedRed: 0.96, green: 0.20, blue: 0.22, alpha: 1.0).cgColor
    let redBot  = NSColor(calibratedRed: 0.78, green: 0.08, blue: 0.12, alpha: 1.0).cgColor

    let fontSize = transparentBackground ? s * 0.68 : s * 0.56
    let font = NSFont.systemFont(ofSize: fontSize, weight: .heavy)

    let eAttr: [NSAttributedString.Key: Any] = [.font: font]
    let vAttr: [NSAttributedString.Key: Any] = [.font: font]
    let eSize = ("E" as NSString).size(withAttributes: eAttr)
    let vSize = ("V" as NSString).size(withAttributes: vAttr)

    let kerning = -s * 0.018
    let totalW = eSize.width + vSize.width + kerning
    let startX = (s - totalW) / 2.0

    func drawGradientGlyph(_ text: String, at origin: CGPoint, top: CGColor, bot: CGColor) {
        let str = NSAttributedString(string: text, attributes: [.font: font])
        let line = CTLineCreateWithAttributedString(str)
        let runs = CTLineGetGlyphRuns(line) as? [CTRun] ?? []
        let path = CGMutablePath()
        for run in runs {
            let count = CTRunGetGlyphCount(run)
            var glyphs = [CGGlyph](repeating: 0, count: count)
            var positions = [CGPoint](repeating: .zero, count: count)
            CTRunGetGlyphs(run, CFRangeMake(0, count), &glyphs)
            CTRunGetPositions(run, CFRangeMake(0, count), &positions)
            let attrs = CTRunGetAttributes(run) as NSDictionary
            let ctFont = attrs[kCTFontAttributeName as String] as! CTFont
            for i in 0..<count {
                if let gPath = CTFontCreatePathForGlyph(ctFont, glyphs[i], nil) {
                    let t = CGAffineTransform(translationX: origin.x + positions[i].x, y: origin.y + positions[i].y)
                    path.addPath(gPath, transform: t)
                }
            }
        }
        let bbox = path.boundingBox
        // Subtle crisp drop shadow for depth
        cg.saveGState()
        cg.setShadow(offset: CGSize(width: 0, height: -s * 0.012), blur: s * 0.022, color: NSColor(calibratedWhite: 0.0, alpha: 0.16).cgColor)
        cg.addPath(path)
        cg.setFillColor(bot)
        cg.fillPath()
        cg.restoreGState()

        // Vertical vivid gradient fill
        cg.saveGState()
        cg.addPath(path)
        cg.clip()
        if let grad = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: [top, bot] as CFArray, locations: [0.0, 1.0]) {
            cg.drawLinearGradient(grad, start: CGPoint(x: bbox.midX, y: bbox.maxY), end: CGPoint(x: bbox.midX, y: bbox.minY), options: [])
        }
        cg.restoreGState()
    }

    // Center vertically using real cap-height offset
    let ctFont = font as CTFont
    let capH = CTFontGetCapHeight(ctFont)
    let glyphBaseY = (s - capH) / 2.0

    drawGradientGlyph("E", at: CGPoint(x: startX, y: glyphBaseY), top: blueTop, bot: blueBot)
    drawGradientGlyph("V", at: CGPoint(x: startX + eSize.width + kerning, y: glyphBaseY), top: redTop, bot: redBot)

    NSGraphicsContext.restoreGraphicsState()
    guard let png = rep.representation(using: .png, properties: [:]) else {
        fatalError("PNG encoding failed")
    }
    return png
}

func writeICO(pngEntries: [(Int, Data)], to url: URL) throws {
    var out = Data()
    // ICONDIR header (6 bytes)
    out.append(contentsOf: [0, 0, 1, 0]) // reserved=0, type=1 (ICO)
    let count = UInt16(pngEntries.count)
    out.append(UInt8(count & 0xFF))
    out.append(UInt8((count >> 8) & 0xFF))

    var offset = UInt32(6 + 16 * pngEntries.count)
    for (dim, data) in pngEntries {
        let w: UInt8 = dim >= 256 ? 0 : UInt8(dim)
        let h: UInt8 = dim >= 256 ? 0 : UInt8(dim)
        out.append(contentsOf: [w, h, 0, 0]) // w, h, colorCount, reserved
        out.append(contentsOf: [1, 0, 32, 0]) // planes=1, bpp=32
        var sz = UInt32(data.count).littleEndian
        var off = offset.littleEndian
        withUnsafeBytes(of: &sz) { out.append(contentsOf: $0) }
        withUnsafeBytes(of: &off) { out.append(contentsOf: $0) }
        offset += UInt32(data.count)
    }
    for (_, data) in pngEntries {
        out.append(data)
    }
    try out.write(to: url, options: .atomic)
}

let macPng   = renderEnViLogo(size: 1024, transparentBackground: false)
let linuxPng = renderEnViLogo(size: 256, transparentBackground: false)
let webPng   = renderEnViLogo(size: 256, transparentBackground: false)

let macURL   = root.appendingPathComponent("macos/EnViMenuBarApp/Assets/AppIcon-1024.png")
let linuxURL = root.appendingPathComponent("packaging/linux/ev.png")
let webURL   = root.appendingPathComponent("docs/favicon.png")
let icoURL   = root.appendingPathComponent("packaging/windows/EnVi.ico")

try macPng.write(to: macURL, options: .atomic)
try linuxPng.write(to: linuxURL, options: .atomic)
try webPng.write(to: webURL, options: .atomic)

// Multi-resolution Windows ICO (16px transparent crisp glyph for system tray + 32/48/256px squircle)
let icoEntries: [(Int, Data)] = [
    (16, renderEnViLogo(size: 16, transparentBackground: true)),
    (32, renderEnViLogo(size: 32, transparentBackground: false)),
    (48, renderEnViLogo(size: 48, transparentBackground: false)),
    (256, renderEnViLogo(size: 256, transparentBackground: false)),
]
try writeICO(pngEntries: icoEntries, to: icoURL)

print("LOGO_SYNC_OK: Synced macOS (1024px), Linux (256px), Website (256px), and Windows multi-res EnVi.ico (16/32/48/256px).")

// Run from the repository root with `swift Scripts/icon.swift` on macOS.
// Artwork is authored in a 1024-unit square and redrawn at each native size.
import AppKit

private let space = CGColorSpace(name: CGColorSpace.sRGB)!

func ink(_ rgb: Int, _ alpha: CGFloat = 1) -> CGColor {
    NSColor(srgbRed: CGFloat(rgb >> 16) / 255, green: CGFloat(rgb >> 8 & 255) / 255,
            blue: CGFloat(rgb & 255) / 255, alpha: alpha).cgColor
}

func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint { .init(x: x, y: y) }

func tile(_ inset: CGFloat) -> CGPath {
    let path = CGMutablePath()
    let lo = inset, hi = 1024 - inset, r: CGFloat = 242, k: CGFloat = 64
    path.move(to: point(lo + r, lo))
    path.addLine(to: point(hi - r, lo))
    path.addCurve(to: point(hi, lo + r), control1: point(hi - k, lo), control2: point(hi, lo + k))
    path.addLine(to: point(hi, hi - r))
    path.addCurve(to: point(hi - r, hi), control1: point(hi, hi - k), control2: point(hi - k, hi))
    path.addLine(to: point(lo + r, hi))
    path.addCurve(to: point(lo, hi - r), control1: point(lo + k, hi), control2: point(lo, hi - k))
    path.addLine(to: point(lo, lo + r))
    path.addCurve(to: point(lo + r, lo), control1: point(lo, lo + k), control2: point(lo + k, lo))
    path.closeSubpath()
    return path
}

func sheet(at y: CGFloat) -> CGPath {
    let p = CGMutablePath()
    p.move(to: point(470, y - 151))
    p.addQuadCurve(to: point(554, y - 151), control: point(512, y - 173))
    p.addLine(to: point(803, y - 25))
    p.addQuadCurve(to: point(803, y + 25), control: point(851, y))
    p.addLine(to: point(554, y + 151))
    p.addQuadCurve(to: point(470, y + 151), control: point(512, y + 173))
    p.addLine(to: point(221, y + 25))
    p.addQuadCurve(to: point(221, y - 25), control: point(173, y))
    p.closeSubpath()
    return p
}

func artwork(pixels: Int) throws -> Data {
    let scale = CGFloat(pixels) / 1024
    let c = CGContext(data: nil, width: pixels, height: pixels, bitsPerComponent: 8,
                      bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    c.translateBy(x: 0, y: CGFloat(pixels))
    c.scaleBy(x: scale, y: -scale)
    c.setLineJoin(.round)
    c.setLineCap(.round)

    func gradient(_ p: CGPath, _ colors: [CGColor], _ a: CGPoint, _ b: CGPoint) {
        c.saveGState()
        c.addPath(p)
        c.clip()
        let ramp = CGGradient(colorsSpace: space, colors: colors as CFArray, locations: nil)!
        c.drawLinearGradient(ramp, start: a, end: b, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        c.restoreGState()
    }
    func outline(_ p: CGPath, _ color: CGColor, _ width: CGFloat) {
        c.addPath(p)
        c.setStrokeColor(color)
        c.setLineWidth(width)
        c.strokePath()
    }
    func elevation(_ path: CGPath, _ offset: CGFloat, _ blur: CGFloat, _ color: CGColor, _ base: CGColor) {
        c.saveGState()
        c.setShadow(offset: CGSize(width: 0, height: -offset * scale), blur: blur * scale, color: color)
        c.addPath(path)
        c.setFillColor(base)
        c.fillPath()
        c.restoreGState()
    }

    let background = tile(100)
    elevation(background, 16, 26, ink(0x10244F, 0.28), ink(0xF8FBFF))
    elevation(background, 3, 5, ink(0x152856, 0.15), ink(0xF8FBFF))
    gradient(background, [ink(0xFFFFFF), ink(0xF6FAFF), ink(0xD1E2FF)], point(402, 122), point(624, 981))
    outline(tile(104), ink(0xFFFFFF, 0.84), 6)

    func layer(_ y: CGFloat, colors: [Int], sides: [Int], depth: CGFloat) {
        let top = sheet(at: y)
        let bottom = sheet(at: y + depth)
        elevation(bottom, 22, 40, ink(0x183A91, 0.31), ink(sides[0]))
        let edge = CGMutablePath()
        edge.addPath(bottom)
        edge.addRect(CGRect(x: 197, y: y, width: 630, height: depth))
        gradient(edge, sides.map { ink($0) }, point(197, y), point(827, y))
        gradient(top, colors.map { ink($0) }, point(340, y - 155), point(655, y + 167))
        outline(top, ink(0xF7FDFF, pixels < 64 ? 0.9 : 0.68), pixels < 64 ? 16 : 5)
    }

    layer(646, colors: [0x496CFF, 0x413FD5, 0x29209D],
          sides: [0x3936AB, 0x26209B, 0x4646CB, 0x211A93, 0x1B1479], depth: 22)
    layer(508, colors: [0x4CACFF, 0x326CFF, 0x2C45E1],
          sides: [0x2763E3, 0x2142DC, 0x416BFF, 0x182FCC, 0x151FAD], depth: 20)
    layer(370, colors: [0x52CEFF, 0x1789FA, 0x234FDF],
          sides: [0x237BEE, 0x2154DB, 0x3B83FF, 0x214BD0, 0x1631A8], depth: 17)

    let nodes = [point(351, 398), point(465, 332), point(560, 408), point(675, 342)]
    let trace = CGMutablePath()
    trace.addLines(between: nodes)
    let radius: CGFloat = pixels < 64 ? 42 : 32
    c.setShadow(offset: CGSize(width: 0, height: -5 * scale), blur: 9 * scale, color: ink(0x073EA6, 0.38))
    c.beginTransparencyLayer(auxiliaryInfo: nil)
    outline(trace, ink(0xFFFFFF), pixels < 64 ? 34 : 22)
    c.setFillColor(ink(0xFFFFFF))
    for node in nodes {
        c.fillEllipse(in: CGRect(x: node.x - radius, y: node.y - radius, width: radius * 2, height: radius * 2))
    }
    c.endTransparencyLayer()
    let bitmap = NSBitmapImageRep(cgImage: c.makeImage()!)
    guard let png = bitmap.representation(using: .png, properties: [:]) else { throw CocoaError(.fileWriteUnknown) }
    return png
}

func generate() throws {
    let fm = FileManager.default
    let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
    let temp = fm.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".iconset")
    try fm.createDirectory(at: temp, withIntermediateDirectories: false)
    defer { try? fm.removeItem(at: temp) }
    for size in [16, 32, 128, 256, 512] {
        for factor in [1, 2] {
            let suffix = factor == 1 ? "" : "@2x"
            let file = temp.appendingPathComponent("icon_\(size)x\(size)\(suffix).png")
            let data = try artwork(pixels: size * factor)
            try data.write(to: file)
            if size == 256 && factor == 1 {
                try data.write(to: root.appendingPathComponent("docs/icon.png"), options: .atomic)
            }
        }
    }
    let output = root.appendingPathComponent("resources/SciDraw.icns")
    let tool = Process()
    tool.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
    tool.arguments = ["--convert", "icns", "--output", output.path, temp.path]
    try tool.run()
    tool.waitUntilExit()
    guard tool.terminationStatus == 0 else { throw CocoaError(.fileWriteUnknown) }
    print(output.path)
}

do {
    try generate()
} catch {
    fputs("图标生成失败，请确认可执行 macOS iconutil 且输出目录可写。\n", stderr)
    exit(1)
}

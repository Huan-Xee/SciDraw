import CoreGraphics
import Foundation

// Input coordinates, sizes, path offsets and stroke widths are all in mm.
enum RenderLimits {
    static let coordinate: CGFloat = 10_000
    static let leaves = 50_000
    static let pathBytes = 8 * 1_024 * 1_024
    static let pathCommands = 300_000
    static let textBytes = 1_024 * 1_024
    static let pointsPerMM: CGFloat = 72 / 25.4
}

struct RenderFailure: LocalizedError {
    var code: String
    var message: String
    var objectID = ""
    init(_ message: String, _ code: String = "INVALID_GEOMETRY") {
        self.message = message
        self.code = code
    }
    var errorDescription: String? {
        objectID.isEmpty ? message : "\(objectID) · \(message)"
    }
}

func renderNumber(_ raw: Any?, _ name: String,
                  range: ClosedRange<CGFloat> = -RenderLimits.coordinate...RenderLimits.coordinate) throws -> CGFloat {
    guard let number = raw as? NSNumber, CFGetTypeID(number) != CFBooleanGetTypeID(),
          number.doubleValue.isFinite, range.contains(CGFloat(number.doubleValue)) else {
        throw RenderFailure("\(name) 必须是范围内的有限数值")
    }
    return CGFloat(number.doubleValue)
}

func renderFlag(_ raw: Any?, _ name: String) throws -> Bool {
    guard let raw else { return false }
    guard let number = raw as? NSNumber, CFGetTypeID(number) == CFBooleanGetTypeID() else {
        throw RenderFailure("\(name) 必须是布尔值")
    }
    return number.boolValue
}

func svgNumber(_ n: CGFloat) -> String {
    if n.rounded() == n { return String(Int(n)) }
    return String(Double(n))
}

struct RenderInk {
    let name: String
    let cg: CGColor?

    init(_ value: Any?) throws {
        if value == nil || (value as? String) == "none" {
            name = "none"
            cg = nil
            return
        }
        guard let value = value as? String, value.utf8.count == 7, value.first == "#",
              value.dropFirst().allSatisfy({ $0.isASCII && $0.isHexDigit }),
              let rgb = UInt32(value.dropFirst(), radix: 16) else {
            throw RenderFailure("颜色仅接受 #RRGGBB 或 none", "INVALID_COLOR")
        }
        name = value
        cg = CGColor(srgbRed: CGFloat(rgb >> 16) / 255, green: CGFloat((rgb >> 8) & 255) / 255,
                     blue: CGFloat(rgb & 255) / 255, alpha: 1)
    }
}

/// A deliberately small, absolute-coordinate subset of SVG. No raw path strings
/// reach the SVG writer. Both backends consume the same validated commands.
private struct VectorPath {
    private let bytes: [UInt8]
    private var offset = 0
    private var commands = 0
    private let path = CGMutablePath()
    private var canonical = ""
    private(set) var lengthBound: CGFloat = 0
    private var invalid: RenderFailure {
        RenderFailure("第 \(offset + 1) 字节附近的路径无效，仅接受绝对坐标 M、L、H、V、Q、C、Z", "INVALID_PATH")
    }

    init(_ input: String) {
        bytes = Array(input.utf8)
    }

    private var next: UInt8? { offset < bytes.count ? bytes[offset] : nil }
    private var digit: Bool { next.map { (48...57).contains($0) } ?? false }

    private mutating func spaces() {
        while let b = next, b == 32 || b == 9 || b == 10 || b == 13 { offset += 1 }
    }

    private mutating func number(allowComma: Bool) throws -> CGFloat {
        spaces()
        if allowComma, next == 44 { offset += 1; spaces() }
        let start = offset
        if next == 43 || next == 45 { offset += 1 }
        let hadDigit = digit
        while digit { offset += 1 }
        if next == 46 {
            offset += 1
            guard hadDigit || digit else { throw invalid }
            while digit { offset += 1 }
        } else if !hadDigit {
            throw invalid
        }
        if next == 69 || next == 101 {
            offset += 1
            if next == 43 || next == 45 { offset += 1 }
            guard digit else { throw invalid }
            while digit { offset += 1 }
        }
        guard offset - start <= 48,
              let value = Double(String(decoding: bytes[start..<offset], as: UTF8.self)),
              value.isFinite, abs(value) <= RenderLimits.coordinate else { throw invalid }
        return CGFloat(value)
    }

    private mutating func point(allowComma: Bool = true) throws -> CGPoint {
        let x = try number(allowComma: allowComma)
        return CGPoint(x: x, y: try number(allowComma: true))
    }

    private func pair(_ p: CGPoint) -> String {
        "\(svgNumber(p.x)) \(svgNumber(p.y))"
    }

    private func distance(_ a: CGPoint, _ b: CGPoint) -> CGFloat {
        hypot(b.x - a.x, b.y - a.y)
    }

    mutating func parse(budget: inout Int) throws -> (CGPath, String) {
        var repeatCommand: UInt8?
        var hasSegment = false
        spaces()
        while let b = next {
            let explicit = b == 77 || b == 76 || b == 72 || b == 86 || b == 81 || b == 67 || b == 90
            guard let command = explicit ? b : repeatCommand, commands > 0 || command == 77 else {
                throw invalid
            }
            guard budget > 0, commands < 32_000 else {
                throw RenderFailure("路径段数超出预算，请简化路径", "RESOURCE_LIMIT")
            }
            budget -= 1
            commands += 1
            if explicit { offset += 1 }
            repeatCommand = command == 77 ? 76 : command
            var previous = path.currentPoint
            switch command {
            case 77, 76: // M / L. Later pairs following M are implicit L commands.
                let p = try point(allowComma: !explicit)
                if command == 77 { path.move(to: p) } else { path.addLine(to: p); hasSegment = true }
                canonical += "\(command == 77 ? "M" : "L")\(pair(p))"
            case 81, 67: // Q / C
                // The control polygon bounds the arc length even for closed loops.
                // Charge it to the dash budget instead of just the endpoint chord.
                let control = try point(allowComma: !explicit)
                lengthBound += distance(previous, control)
                previous = control
                if command == 81 {
                    let end = try point()
                    path.addQuadCurve(to: end, control: control)
                    canonical += "Q\(pair(control)) \(pair(end))"
                } else {
                    let second = try point()
                    let end = try point()
                    lengthBound += distance(control, second)
                    previous = second
                    path.addCurve(to: end, control1: control, control2: second)
                    canonical += "C\(pair(control)) \(pair(second)) \(pair(end))"
                }
                hasSegment = true
            case 72: // H
                let x = try number(allowComma: !explicit)
                path.addLine(to: CGPoint(x: x, y: path.currentPoint.y))
                hasSegment = true
                canonical += "H\(svgNumber(x))"
            case 86: // V
                let y = try number(allowComma: !explicit)
                path.addLine(to: CGPoint(x: path.currentPoint.x, y: y))
                hasSegment = true
                canonical += "V\(svgNumber(y))"
            case 90: // Z
                path.closeSubpath()
                canonical += "Z"
                repeatCommand = nil
            default:
                throw invalid
            }
            if command != 77 {
                lengthBound += distance(previous, path.currentPoint)
            }
            spaces()
        }
        guard hasSegment else { throw invalid }
        return (path, canonical)
    }
}

struct RenderBudget {
    var pathBytes = RenderLimits.pathBytes
    var pathCommands = RenderLimits.pathCommands
    var textBytes = RenderLimits.textBytes
    var dashSegments: CGFloat = 500_000
}

struct RenderPart {
    let objectID: String
    let fill, stroke: RenderInk
    let strokeWidth: CGFloat
    let dash: [CGFloat]
    let bounds: CGRect
    let shape: CGPath?
    let text: RenderText?
    private let svgShape: String

    init(_ fields: [String: Any], objectID: String, budget: inout RenderBudget) throws {
        self.objectID = objectID
        fill = try RenderInk(fields["fill"])
        stroke = try RenderInk(fields["stroke"])
        let sw = try renderNumber(fields["sw"] ?? 0.25, "sw", range: 0...100)
        strokeWidth = stroke.cg == nil ? 0 : sw
        guard let kind = fields["kind"] as? String else { throw RenderFailure("缺少图元类型") }
        guard let dashes = (fields["dash"] ?? []) as? [Any], dashes.count <= 32,
              dashes.isEmpty || kind == "path" else { throw RenderFailure("虚线样式无效") }
        dash = try dashes.map { try renderNumber($0, "dash", range: 0.01...1_000) }

        if kind == "text" {
            guard stroke.cg == nil, fill.cg != nil else { throw RenderFailure("文字需要填色且不支持描边") }
            let label = try RenderText(fields, budget: &budget)
            text = label
            bounds = label.bounds
            shape = nil
            svgShape = ""
            return
        }

        text = nil
        let path: CGPath
        switch kind {
        case "rect", "ellipse":
            let x = try renderNumber(fields["x"], "x")
            let y = try renderNumber(fields["y"], "y")
            let w = try renderNumber(fields["w"], "w", range: 0.000001...RenderLimits.coordinate)
            let h = try renderNumber(fields["h"], "h", range: 0.000001...RenderLimits.coordinate)
            let frame = CGRect(x: x, y: y, width: w, height: h)
            if kind == "ellipse" {
                path = CGPath(ellipseIn: frame, transform: nil)
                svgShape = "ellipse cx=\"\(svgNumber(frame.midX))\" cy=\"\(svgNumber(frame.midY))\" rx=\"\(svgNumber(w / 2))\" ry=\"\(svgNumber(h / 2))\""
            } else {
                let r = try renderNumber(fields["r"] ?? 0, "r", range: 0...RenderLimits.coordinate)
                let rx = min(r, w / 2), ry = min(r, h / 2)
                path = r == 0 ? CGPath(rect: frame, transform: nil)
                    : CGPath(roundedRect: frame, cornerWidth: rx, cornerHeight: ry, transform: nil)
                svgShape = "rect x=\"\(svgNumber(x))\" y=\"\(svgNumber(y))\" width=\"\(svgNumber(w))\" height=\"\(svgNumber(h))\" rx=\"\(svgNumber(rx))\" ry=\"\(svgNumber(ry))\""
            }
        case "path":
            guard let d = fields["d"] as? String else { throw RenderFailure("路径缺少 d") }
            budget.pathBytes -= d.utf8.count
            guard d.utf8.count <= 512 * 1_024, budget.pathBytes >= 0 else {
                throw RenderFailure("路径过长，请简化路径", "RESOURCE_LIMIT")
            }
            var parser = VectorPath(d)
            let (result, canonical) = try parser.parse(budget: &budget.pathCommands)
            if !dash.isEmpty {
                // Short patterns on very long paths expand inside Quartz.
                budget.dashSegments -= parser.lengthBound * CGFloat(dash.count) / dash.reduce(0, +)
                guard budget.dashSegments >= 0 else {
                    throw RenderFailure("虚线过密，请增大间隔或缩短路径", "RESOURCE_LIMIT")
                }
            }
            path = result
            svgShape = "path d=\"\(canonical)\""
        default:
            throw RenderFailure("不支持此图元类型", "UNSUPPORTED_PART")
        }
        shape = path
        bounds = path.boundingBoxOfPath.insetBy(dx: -strokeWidth / 2, dy: -strokeWidth / 2)
    }

    func svg(_ index: Int) -> String {
        let attributes = "id=\"part-\(index)\" fill=\"\(fill.name)\""
        if let text { return text.svg(attributes: attributes) }
        var result = "<\(svgShape) \(attributes)"
        if strokeWidth > 0 {
            result += " stroke=\"\(stroke.name)\" stroke-width=\"\(svgNumber(strokeWidth))\""
            if !dash.isEmpty {
                result += " stroke-dasharray=\"\(dash.map(svgNumber).joined(separator: " "))\""
            }
        }
        return result + "/>"
    }

    func draw(_ context: CGContext, boardHeight: CGFloat) {
        context.saveGState()
        defer { context.restoreGState() }
        if let color = fill.cg { context.setFillColor(color) }
        if let text { text.draw(context, boardHeight: boardHeight); return }
        guard let shape, fill.cg != nil || strokeWidth > 0 else { return }
        if let color = stroke.cg, strokeWidth > 0 {
            context.setStrokeColor(color)
            context.setLineWidth(strokeWidth)
            if !dash.isEmpty { context.setLineDash(phase: 0, lengths: dash) }
        }
        context.addPath(shape)
        if strokeWidth > 0 {
            context.drawPath(using: fill.cg == nil ? .stroke : .fillStroke)
        } else {
            context.fillPath()
        }
    }
}

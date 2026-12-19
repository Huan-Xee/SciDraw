import CoreText
import Foundation

/// Stores the measured line in typographic points, including actual fallback
/// glyphs. Coordinates exposed to the rest of the engine remain in mm.
struct RenderText {
    let size: CGFloat
    let bounds: CGRect
    private let x, y, originX: CGFloat
    private let value, anchor: String
    private let italic: Bool
    private let weight: Int
    private let line: CTLine

    init(_ fields: [String: Any], budget: inout RenderBudget) throws {
        x = try renderNumber(fields["x"], "x")
        y = try renderNumber(fields["y"], "y")
        size = try renderNumber(fields["size"], "size", range: 0.05...250)
        let weightValue = try renderNumber(fields["weight"] ?? 400, "weight")
        guard [400, 500, 600, 700].contains(weightValue) else { throw RenderFailure("文字字重不受支持") }
        weight = Int(weightValue)
        italic = try renderFlag(fields["italic"], "italic")
        guard let anchor = (fields["anchor"] ?? "start") as? String,
              ["start", "middle", "end"].contains(anchor) else { throw RenderFailure("文字对齐方式无效") }
        self.anchor = anchor
        guard let value = fields["text"] as? String, value.utf8.count <= 16_384,
              value.unicodeScalars.allSatisfy({ $0.value >= 32 && $0.value != 0xFFFE && $0.value != 0xFFFF }) else {
            throw RenderFailure("文字必须是单行有效字符串，最长 16 KiB", "INVALID_TEXT")
        }
        budget.textBytes -= value.utf8.count
        guard budget.textBytes >= 0 else { throw RenderFailure("画板文字超出 1 MiB", "RESOURCE_LIMIT") }
        self.value = value

        let face = weight >= 600 ? "Bold" : (weight == 500 ? "Medium" : "")
        let suffix = face + (italic ? "Italic" : "")
        let latin = suffix.isEmpty ? "HelveticaNeue" : "HelveticaNeue-" + suffix
        let han = "PingFangSC-" + (weight >= 600 ? "Semibold" : (weight == 500 ? "Medium" : "Regular"))
        let fallback = CTFontDescriptorCreateWithNameAndSize(han as CFString, 0)
        let descriptor = CTFontDescriptorCreateWithAttributes([
            kCTFontNameAttribute: latin, kCTFontCascadeListAttribute: [fallback]
        ] as CFDictionary)
        let font = CTFontCreateWithFontDescriptor(descriptor, size * RenderLimits.pointsPerMM, nil)
        let attributes: [NSAttributedString.Key: Any] = [
            .init(kCTFontAttributeName as String): font,
            .init(kCTForegroundColorFromContextAttributeName as String): true
        ]
        line = CTLineCreateWithAttributedString(NSAttributedString(string: value, attributes: attributes))
        for run in CTLineGetGlyphRuns(line) as! [CTRun] {
            let count = CTRunGetGlyphCount(run)
            guard count > 0 else { continue }
            let attrs = CTRunGetAttributes(run) as NSDictionary
            let actual = attrs[kCTFontAttributeName] as! CTFont
            if (CTFontCopyPostScriptName(actual) as String).lowercased().contains("lastresort") {
                throw RenderFailure("本机没有能显示此字符的字体，请检查符号", "FONT_UNAVAILABLE")
            }
            if CTFontGetSymbolicTraits(actual).contains(.traitColorGlyphs) {
                throw RenderFailure("彩色字形可能在 PDF 中栅格化，请改用单色符号", "COLOR_GLYPH")
            }
            var glyphs = [CGGlyph](repeating: 0, count: count)
            CTRunGetGlyphs(run, CFRange(location: 0, length: 0), &glyphs)
            guard !glyphs.contains(0) else {
                throw RenderFailure("文字包含本机字体缺少的字形，请检查符号", "FONT_UNAVAILABLE")
            }
        }
        let width = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil)) / RenderLimits.pointsPerMM
        originX = x - (anchor == "middle" ? width / 2 : (anchor == "end" ? width : 0))
        let ink = CTLineGetBoundsWithOptions(line, [.useGlyphPathBounds])
        if ink.isNull || ink.isEmpty {
            bounds = CGRect(x: originX, y: y, width: width, height: 0)
        } else {
            bounds = CGRect(x: originX + ink.minX / RenderLimits.pointsPerMM, y: y - ink.maxY / RenderLimits.pointsPerMM,
                            width: ink.width / RenderLimits.pointsPerMM, height: ink.height / RenderLimits.pointsPerMM)
        }
    }

    func svg(attributes: String) -> String {
        let escaped = value.replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "<", with: "&lt;").replacingOccurrences(of: ">", with: "&gt;")
        let position = "x=\"\(svgNumber(x))\" y=\"\(svgNumber(y))\" text-anchor=\"\(anchor)\""
        let font = "font-family=\"'Helvetica Neue','PingFang SC',sans-serif\" font-size=\"\(svgNumber(size))\" font-weight=\"\(weight)\""
        let style = italic ? " font-style=\"italic\"" : ""
        return "<text \(attributes) \(position) \(font)\(style) xml:space=\"preserve\">\(escaped)</text>"
    }

    func draw(_ context: CGContext, boardHeight: CGFloat) {
        // Use page-absolute text positions. Quartz can emit /ActualText outside
        // a glyph's translated CTM, confusing the reading order in Poppler.
        context.translateBy(x: 0, y: boardHeight)
        context.scaleBy(x: 1 / RenderLimits.pointsPerMM, y: -1 / RenderLimits.pointsPerMM)
        context.textMatrix = .identity
        context.textPosition = CGPoint(x: originX * RenderLimits.pointsPerMM, y: (boardHeight - y) * RenderLimits.pointsPerMM)
        CTLineDraw(line, context)
    }
}

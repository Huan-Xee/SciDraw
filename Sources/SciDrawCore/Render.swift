import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

/// A scene contains only drawing primitives. The view, its zoom, selection and
/// inspector are deliberately absent from all three export paths.
public enum FigureRenderer {
    public static func render(scene: [String: Any], format: String, ppi: Int = 600) throws -> Data {
        let parsed = try RenderScene(scene)
        switch format {
        case "svg": return try parsed.svg()
        case "pdf": return try parsed.pdf()
        case "png": return try parsed.png(ppi: ppi)
        default: throw RenderFailure("请选择 SVG、PDF 或 PNG", "UNSUPPORTED_FORMAT")
        }
    }

    /// All values in the returned issues are JSON compatible.
    public static func check(scene: [String: Any]) -> [[String: Any]] {
        do {
            return try RenderScene(scene).warnings
        } catch {
            let reason = error as? RenderFailure
            let code = reason?.code ?? "RENDER_FAILED"
            return [["severity": "error", "code": code, "ruleId": code,
                     "boardId": scene["boardId"] as? String ?? "b1",
                     "objectId": reason?.objectID ?? "", "message": error.localizedDescription,
                     "suggestion": "请检查图元参数和文字后重新导出", "autoFix": false]]
        }
    }
}

private struct RenderScene {
    let width, height: CGFloat
    let boardID: String
    let parts: [RenderPart]
    let transparent: Bool

    init(_ scene: [String: Any]) throws {
        width = try renderNumber(scene["width"], "画板宽度", range: 1...5_000)
        height = try renderNumber(scene["height"], "画板高度", range: 1...5_000)
        boardID = scene["boardId"] as? String ?? "b1"
        transparent = try renderFlag(scene["transparent"], "transparent")
        guard let leaves = scene["parts"] as? [[String: Any]], leaves.count <= RenderLimits.leaves else {
            throw RenderFailure("图元列表无效或超过 50,000 项", "RESOURCE_LIMIT")
        }
        var budget = RenderBudget()
        parts = try leaves.enumerated().map { index, fields in
            let objectID = fields["id"] as? String ?? "part-\(index)"
            guard objectID.utf8.count <= 512 else { throw RenderFailure("图元标识过长", "RESOURCE_LIMIT") }
            do {
                return try RenderPart(fields, objectID: objectID, budget: &budget)
            } catch var error as RenderFailure {
                error.objectID = objectID
                throw error
            }
        }
    }

    var warnings: [[String: Any]] {
        let board = CGRect(x: 0, y: 0, width: width, height: height)
        var reported: Set<String> = []
        var result: [[String: Any]] = []
        for part in parts {
            let b = part.bounds
            func warn(_ code: String, _ message: String, _ suggestion: String,
                      _ measured: CGFloat, _ threshold: CGFloat, _ unit: String) {
                guard reported.insert(code + ":" + part.objectID).inserted else { return }
                result.append(["severity": "warning", "code": code, "ruleId": code, "boardId": boardID,
                               "objectId": part.objectID, "message": message, "suggestion": suggestion,
                               "measured": Double(measured), "threshold": Double(threshold), "unit": unit,
                               "position": ["x": Double(b.minX), "y": Double(b.minY),
                                            "w": Double(b.width), "h": Double(b.height)],
                               "autoFix": false])
            }
            if !board.contains(b) {
                let overflow = max(-b.minX, -b.minY, b.maxX - width, b.maxY - height)
                if overflow > 0.001 {
                    warn("OUT_OF_BOUNDS", "图元可能在画板边缘被裁切", "将图元移入画板或扩大画板", overflow, 0, "mm")
                }
            }
            if let text = part.text {
                let size = text.size * RenderLimits.pointsPerMM
                if size < 6 - 0.001 { warn("SMALL_TEXT", "字号小于 6 pt", "核对最终刊印字号", size, 6, "pt") }
            }
            let stroke = part.strokeWidth * RenderLimits.pointsPerMM
            if stroke > 0 && stroke < 0.25 - 0.001 {
                warn("THIN_STROKE", "线宽小于 0.25 pt", "核对印刷后的线宽", stroke, 0.25, "pt")
            }
        }
        return result
    }

    func svg() throws -> Data {
        let w = svgNumber(width), h = svgNumber(height)
        var xml = """
        <?xml version="1.0" encoding="UTF-8"?>
        <svg xmlns="http://www.w3.org/2000/svg" width="\(w)mm" height="\(h)mm" viewBox="0 0 \(w) \(h)" stroke-linejoin="round" stroke-linecap="butt">
        <rect width="\(w)" height="\(h)" fill="#FFFFFF"/>

        """
        for (index, part) in parts.enumerated() {
            xml += part.svg(index) + "\n"
        }
        xml += "</svg>\n"
        let data = Data(xml.utf8)
        let parser = XMLParser(data: data)
        parser.shouldResolveExternalEntities = false
        guard parser.parse() else { throw RenderFailure("导出的 SVG 结构校验未通过", "EXPORT_INVALID") }
        return data
    }

    private func draw(_ context: CGContext, size: CGSize, clear: Bool = false) {
        context.saveGState()
        defer { context.restoreGState() }
        let frame = CGRect(origin: .zero, size: size)
        if clear {
            context.clear(frame)
        } else {
            context.setFillColor(CGColor(gray: 1, alpha: 1))
            context.fill(frame)
        }
        context.setShouldAntialias(true)
        context.setLineJoin(.round)
        context.setLineCap(.butt)
        context.translateBy(x: 0, y: size.height)
        context.scaleBy(x: size.width / width, y: -size.height / height)
        for part in parts { part.draw(context, boardHeight: height) }
    }

    func pdf() throws -> Data {
        let data = NSMutableData()
        var mediaBox = CGRect(x: 0, y: 0, width: width * RenderLimits.pointsPerMM,
                              height: height * RenderLimits.pointsPerMM)
        guard let consumer = CGDataConsumer(data: data),
              let context = CGContext(consumer: consumer, mediaBox: &mediaBox,
                                      [kCGPDFContextCreator: "SciDraw"] as CFDictionary) else {
            throw RenderFailure("无法创建 PDF 绘图上下文", "EXPORT_FAILED")
        }
        context.beginPDFPage(nil)
        draw(context, size: mediaBox.size)
        context.endPDFPage()
        context.closePDF()
        guard let source = CGDataProvider(data: data),
              let document = CGPDFDocument(source), document.numberOfPages == 1,
              let page = document.page(at: 1) else {
            throw RenderFailure("PDF 页数或结构校验未通过", "EXPORT_INVALID")
        }
        let measured = page.getBoxRect(.mediaBox)
        guard abs(measured.width - mediaBox.width) < 0.1 * RenderLimits.pointsPerMM,
              abs(measured.height - mediaBox.height) < 0.1 * RenderLimits.pointsPerMM else {
            throw RenderFailure("PDF 页框误差达到 0.1 mm，请检查画板尺寸", "EXPORT_INVALID")
        }
        guard !Self.containsImage(page.dictionary) else {
            throw RenderFailure("PDF 包含位图，请检查彩色字形", "PDF_RASTERIZED")
        }
        return data as Data
    }

    /// Only called on the one-page document just generated above. A form
    /// XObject may have its own resources, so inspect those recursively.
    private static func containsImage(_ parent: CGPDFDictionaryRef?, depth: Int = 0) -> Bool {
        guard depth < 8 else { return true }
        var resources: CGPDFDictionaryRef?, xObjects: CGPDFDictionaryRef?
        guard let parent, CGPDFDictionaryGetDictionary(parent, "Resources", &resources), let resources,
              CGPDFDictionaryGetDictionary(resources, "XObject", &xObjects), let xObjects else { return false }
        var found = false
        CGPDFDictionaryApplyBlock(xObjects, { _, object, _ in
            var stream: CGPDFStreamRef?
            var subtype: UnsafePointer<CChar>?
            if CGPDFObjectGetValue(object, .stream, &stream), let stream,
               let dictionary = CGPDFStreamGetDictionary(stream),
               CGPDFDictionaryGetName(dictionary, "Subtype", &subtype), let subtype {
                let name = String(cString: subtype)
                found = name == "Image" || (name == "Form" && containsImage(dictionary, depth: depth + 1))
            }
            return !found
        }, nil)
        return found
    }

    func png(ppi: Int) throws -> Data {
        guard ppi == 300 || ppi == 600 else { throw RenderFailure("支持 300 或 600 ppi", "INVALID_PPI") }
        let w = Int((width * CGFloat(ppi) / 25.4).rounded())
        let h = Int((height * CGFloat(ppi) / 25.4).rounded())
        guard w <= 16_384, h <= 16_384, w * h <= 40_000_000 else {
            throw RenderFailure("PNG 太大，请缩小画板、降低分辨率或改用矢量格式", "RESOURCE_LIMIT")
        }
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let context = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8,
                                      bytesPerRow: w * 4, space: space,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw RenderFailure("无法分配 PNG 绘图缓冲区", "EXPORT_FAILED")
        }
        draw(context, size: CGSize(width: w, height: h), clear: transparent)
        let data = NSMutableData()
        guard let image = context.makeImage(),
              let destination = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil) else {
            throw RenderFailure("无法创建 PNG 图像", "EXPORT_FAILED")
        }
        let ppm = Int((Double(ppi) / 0.0254).rounded())
        let metadata: [CFString: Any] = [
            kCGImagePropertyDPIWidth: ppi, kCGImagePropertyDPIHeight: ppi,
            kCGImagePropertyPNGDictionary: [kCGImagePropertyPNGXPixelsPerMeter: ppm, kCGImagePropertyPNGYPixelsPerMeter: ppm]
        ]
        CGImageDestinationAddImage(destination, image, metadata as CFDictionary)
        guard CGImageDestinationFinalize(destination), let source = CGImageSourceCreateWithData(data, nil),
              let decoded = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              decoded[kCGImagePropertyPixelWidth] as? Int == w, decoded[kCGImagePropertyPixelHeight] as? Int == h,
              let xDPI = decoded[kCGImagePropertyDPIWidth] as? Double, let yDPI = decoded[kCGImagePropertyDPIHeight] as? Double,
              abs(xDPI - Double(ppi)) < 0.1, abs(yDPI - Double(ppi)) < 0.1 else {
            throw RenderFailure("PNG 像素尺寸或分辨率校验未通过", "EXPORT_INVALID")
        }
        return data as Data
    }
}

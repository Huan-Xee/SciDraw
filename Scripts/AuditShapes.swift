import CoreGraphics
import Foundation
import JavaScriptCore

// From scidraw/:
// swiftc -O Sources/SciDrawCore/Render*.swift Scripts/AuditShapes.swift -o /private/tmp/scidraw-audit-shapes
// /private/tmp/scidraw-audit-shapes /private/tmp/scidraw-blank.json
//
// Argument is the rejected-slug list. A sibling .report.json includes diagnostics.
// No thumbnails, prebuilt screenshots or user preferences are used by this audit.
@main
struct AuditShapes {
    typealias Object = [String: Any]
    struct AuditError: LocalizedError {
        let message: String
        var errorDescription: String? { message }
    }

    static func load(_ web: URL) throws -> JSContext {
        guard let context = JSContext() else { throw AuditError(message: "JavaScriptCore unavailable") }
        for name in ["geometry.js", "common-shapes.js", "shape-data.js", "library.js"] {
            let file = web.appendingPathComponent(name)
            context.evaluateScript(try String(contentsOf: file, encoding: .utf8), withSourceURL: file)
            if let error = context.exception { throw AuditError(message: error.toString()) }
        }
        return context
    }

    // Draw on white with the same CG paths and fill rules as PDF/PNG. Avoid
    // encoding thousands of temporary PNGs only to decode them for sampling.
    static func inspect(_ scene: Object) throws -> (peak: Int, ink: Double) {
        _ = try FigureRenderer.render(scene: scene, format: "svg")
        guard let raw = scene["parts"] as? [Object],
              let width = scene["width"] as? Double,
              let height = scene["height"] as? Double else { throw AuditError(message: "Invalid scene") }
        let scale = 152 / max(width, height)
        let w = Int(ceil(width * scale)), h = Int(ceil(height * scale))
        let stride = 4 * w
        let format = CGBitmapInfo.byteOrder32Big.rawValue | CGImageAlphaInfo.premultipliedLast.rawValue
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: stride,
                                  space: space, bitmapInfo: format), let data = ctx.data else {
            throw AuditError(message: "Bitmap allocation failed")
        }
        ctx.setFillColor(gray: 1, alpha: 1)
        ctx.fill(CGRect(x: 0, y: 0, width: w, height: h))
        ctx.setShouldAntialias(true)
        ctx.setLineJoin(.round)
        ctx.setLineCap(.butt)
        ctx.translateBy(x: 0, y: CGFloat(h))
        ctx.scaleBy(x: scale, y: -scale)
        var budget = RenderBudget()
        for item in raw {
            try RenderPart(item, objectID: "sample", budget: &budget).draw(ctx, boardHeight: height)
        }
        ctx.flush()
        return withExtendedLifetime(ctx) {
            let pixels = data.assumingMemoryBound(to: UInt8.self)
            var peak = 0, ink = 0
            for i in 0..<(w * h) {
                let offset = i * 4
                let contrast = 255 - Int(min(pixels[offset], pixels[offset+1], pixels[offset+2]))
                peak = max(peak, contrast)
                ink += contrast
            }
            return (peak, Double(ink) / 255)
        }
    }

    static func main() throws {
        let path = CommandLine.arguments.dropFirst().first ?? "/private/tmp/scidraw-blank.json"
        let output = URL(fileURLWithPath: path)
        let report = output.deletingPathExtension().appendingPathExtension("report.json")
        let context = try load(URL(fileURLWithPath: FileManager.default.currentDirectoryPath).appendingPathComponent("Web"))
        let makeScene = context.evaluateScript("""
            i => {
              const item = ShapeLibrary.items[i];
              const node = G.makeNode(item, [0.5, 0.5], {}, 'sample', 'b1');
              return JSON.stringify({width:node.frameMm.w + 1,height:node.frameMm.h + 1,parts:G.nodeParts(node)});
            }
            """)!
        guard let slugs = context.evaluateScript("ShapeLibrary.items.map(c => c.type.slice('core.lib-'.length))").toArray() as? [String],
              !slugs.isEmpty else { throw AuditError(message: "Empty shape library") }
        var rejected: [String] = [], faint: [Object] = [], failed: [Object] = []
        for (i, id) in slugs.enumerated() {
            autoreleasepool {
                do {
                    let value = makeScene.call(withArguments: [i])
                    if let exception = context.exception {
                        context.exception = nil
                        throw AuditError(message: "\(id) \(exception)")
                    }
                    guard let json = value?.toString(),
                          let scene = try JSONSerialization.jsonObject(with: Data(json.utf8)) as? Object
                    else { throw AuditError(message: "Missing geometry for \(id)") }
                    let check = try inspect(scene)
                    if check.peak < 8 || check.ink < 1 { rejected.append(id) }
                    if check.peak < 48 || check.ink < 20 {
                        faint.append(["id": id, "peak": check.peak, "ink": check.ink])
                    }
                } catch {
                    rejected.append(id)
                    failed.append(["id": id, "error": error.localizedDescription])
                }
            }
        }
        let details: Object = ["total": slugs.count, "imported": slugs.filter { $0.hasPrefix("d-") }.count,
                               "rejected": rejected.count, "faint": faint, "errors": failed]
        try JSONSerialization.data(withJSONObject: details, options: [.sortedKeys, .prettyPrinted]).write(to: report, options: .atomic)
        try JSONSerialization.data(withJSONObject: rejected).write(to: output, options: .atomic)
        print("Inspected \(slugs.count), rejected \(rejected.count), render errors \(failed.count), low contrast \(faint.count)")
        print(output.path, report.path)
        if !rejected.isEmpty { exit(1) }
    }
}

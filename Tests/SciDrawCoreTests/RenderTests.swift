import CoreGraphics
import ImageIO
import PDFKit
import XCTest
@testable import SciDrawCore

final class RenderTests: XCTestCase {
    private typealias Primitive = [String: Any]

    private var drawing: [Primitive] {
        let p = 25.4 / 72.0
        return [
            ["kind": "rect", "id": "n1", "x": 10, "y": 10, "w": 15, "h": 8, "r": 1.5, "fill": "#3659A9"],
            ["kind": "path", "id": "e1", "d": "M25,14H40V42 47L56 47", "stroke": "#191A20", "sw": 0.3, "dash": [1.0, 0.5]],
            ["kind": "ellipse", "id": "n2", "x": 56, "y": 41, "w": 22, "h": 12, "fill": "#CEDBE8"],
            ["kind": "text", "id": "t1", "x": 78, "y": 13, "text": "采样区间示意  Study α − β",
             "anchor": "middle", "size": 12 * p, "fill": "#253653"],
            ["kind": "text", "id": "t2", "x": 120, "y": 47, "text": "目标段长  N = 25",
             "anchor": "end", "weight": 500, "size": 8 * p, "fill": "#253653"],
            ["kind": "text", "id": "t3", "x": 64, "y": 66, "text": "xᵢ² + yᵢ² ≤ 10",
             "weight": 700, "italic": true, "size": 10 * p, "fill": "#215B9C"]
        ]
    }

    private func scene(_ parts: [Primitive]) -> [String: Any] {
        ["boardId": "figure-3", "width": 156, "height": 96, "parts": parts]
    }

    func testPDFPageIsVectorAndTextIsSelectable() throws {
        XCTAssertTrue(FigureRenderer.check(scene: scene(drawing)).isEmpty)
        let data = try FigureRenderer.render(scene: scene(drawing), format: "pdf")
        let document = try XCTUnwrap(PDFDocument(data: data))
        XCTAssertEqual(document.pageCount, 1)
        let page = try XCTUnwrap(document.page(at: 0))
        let box = page.bounds(for: .mediaBox)
        XCTAssertEqual(box.width, 442.205, accuracy: 0.002)
        XCTAssertEqual(box.height, 272.126, accuracy: 0.002)
        XCTAssertNil(data.range(of: Data("/Subtype /Image".utf8)))
        let text = try XCTUnwrap(page.string).filter { !$0.isWhitespace }
        for expected in ["采样区间示意", "Study", "α−β", "目标段长", "N=25", "xᵢ²+yᵢ²≤10"] {
            XCTAssertTrue(text.contains(expected), "Missing \(expected) in \(text)")
        }
        XCTAssertGreaterThan(page.selection(for: page.bounds(for: .mediaBox))?.string?.count ?? 0, 10)
    }

    func testSVGPhysicalSizeEscapingAndReproducibility() throws {
        var parts = drawing
        parts[3]["text"] = "A <script> & B"
        parts[3]["id"] = "n1"
        let data = try FigureRenderer.render(scene: scene(parts), format: "svg")
        let xml = String(decoding: data, as: UTF8.self)
        XCTAssertEqual(data, try FigureRenderer.render(scene: scene(parts), format: "svg", ppi: 300))
        XCTAssertTrue(xml.contains("width=\"156mm\" height=\"96mm\" viewBox=\"0 0 156 96\""))
        XCTAssertTrue(xml.contains("A &lt;script&gt; &amp; B"))
        XCTAssertTrue(xml.contains("stroke-dasharray=\"1 0.5\""))
        XCTAssertTrue(xml.contains("font-style=\"italic\""))
        XCTAssertFalse(xml.contains("<script"))
        XCTAssertFalse(xml.contains("<image"))
        let root = try XCTUnwrap(try XMLDocument(data: data).rootElement())
        let ids = root.children?.compactMap { ($0 as? XMLElement)?.attribute(forName: "id")?.stringValue } ?? []
        XCTAssertEqual(Set(ids).count, parts.count)
    }

    func testPNGPixelCountsAndDensity() throws {
        let data = try FigureRenderer.render(scene: scene(drawing), format: "png", ppi: 600)
        let source = try XCTUnwrap(CGImageSourceCreateWithData(data as CFData, nil))
        let props = try XCTUnwrap(CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any])
        XCTAssertEqual(props[kCGImagePropertyPixelWidth] as? Int, 3685)
        XCTAssertEqual(props[kCGImagePropertyPixelHeight] as? Int, 2268)
        XCTAssertEqual(props[kCGImagePropertyDPIWidth] as? Double ?? 0, 600, accuracy: 0.1)
        XCTAssertEqual(props[kCGImagePropertyDPIHeight] as? Double ?? 0, 600, accuracy: 0.1)
    }

    func testPNGOriginAndTransparency() throws {
        let small: Primitive = ["width": 25.4, "height": 25.4, "transparent": true,
                                "parts": [["kind": "rect", "x": 1, "y": 1, "w": 5, "h": 5, "fill": "#FF0000"]]]
        let data = try FigureRenderer.render(scene: small, format: "png", ppi: 300)
        let source = try XCTUnwrap(CGImageSourceCreateWithData(data as CFData, nil))
        let image = try XCTUnwrap(CGImageSourceCreateImageAtIndex(source, 0, nil))
        XCTAssertEqual(image.width, 300)
        XCTAssertEqual(image.height, 300)
        let bytes = try rgba(image)
        XCTAssertEqual(bytes[(30 * 300 + 30) * 4 + 3], 255)
        XCTAssertEqual(bytes[(270 * 300 + 30) * 4 + 3], 0)
    }

    private func rgba(_ image: CGImage) throws -> [UInt8] {
        let w = image.width, h = image.height
        var bytes = [UInt8](repeating: 0, count: w * h * 4)
        try bytes.withUnsafeMutableBytes { buffer in
            let context = try XCTUnwrap(CGContext(data: buffer.baseAddress, width: w, height: h,
                bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
            context.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        }
        return bytes
    }

    func testBezierBoundsAndExports() throws {
        // The upper arc reaches y=2 and the lower one reaches y=19.
        // Both control polygons extend beyond the page.
        let lens: Primitive = ["kind": "path", "d": "M2 10Q10-6,18 10C18 22 2 22 2 10Z",
                               "stroke": "#325989", "fill": "#3273BD", "sw": 0.5]
        let page: Primitive = ["width": 20, "height": 20, "parts": [lens], "transparent": true]
        var budget = RenderBudget()
        let part = try RenderPart(lens, objectID: "lens", budget: &budget)
        XCTAssertEqual(part.bounds.minX, 1.75, accuracy: 0.0001)
        XCTAssertEqual(part.bounds.minY, 1.75, accuracy: 0.0001)
        XCTAssertEqual(part.bounds.maxX, 18.25, accuracy: 0.0001)
        XCTAssertEqual(part.bounds.maxY, 19.25, accuracy: 0.0001)
        XCTAssertTrue(FigureRenderer.check(scene: page).isEmpty)
        let svg = String(decoding: try FigureRenderer.render(scene: page, format: "svg"), as: UTF8.self)
        XCTAssertTrue(svg.contains("M2 10Q10 -6 18 10C18 22 2 22 2 10Z"))
        let pdf = try FigureRenderer.render(scene: page, format: "pdf")
        XCTAssertEqual(PDFDocument(data: pdf)?.pageCount, 1)
        XCTAssertNil(pdf.range(of: Data("/Subtype /Image".utf8)))
        let png = try FigureRenderer.render(scene: page, format: "png", ppi: 300)
        let source = try XCTUnwrap(CGImageSourceCreateWithData(png as CFData, nil))
        let image = try XCTUnwrap(CGImageSourceCreateImageAtIndex(source, 0, nil))
        let bytes = try rgba(image)
        func alpha(_ y: Int) -> UInt8 { bytes[(image.height * y / 20 * image.width + image.width / 2) * 4 + 3] }
        XCTAssertEqual(alpha(1), 0)
        XCTAssertEqual(alpha(3), 255)
        XCTAssertEqual(alpha(18), 255)
        let outside: Primitive = ["kind": "path", "d": "M2 10Q10-14 18 10", "fill": "#325989"]
        let issue = try XCTUnwrap(FigureRenderer.check(scene: scene([outside])).first)
        XCTAssertEqual(issue["code"] as? String, "OUT_OF_BOUNDS")
        XCTAssertEqual(try XCTUnwrap(issue["measured"] as? Double), 2, accuracy: 0.001)
    }

    func testBezierRepeatedCommandsAndBudgets() throws {
        let chain: Primitive = ["kind": "path", "d": "M0 1Q2.0 4 5 5,7 8 9 10C11 12 13 14 15 16,1e1 2 3 4 5 6"]
        var budget = RenderBudget(pathCommands: 5)
        let part = try RenderPart(chain, objectID: "chain", budget: &budget)
        XCTAssertEqual(budget.pathCommands, 0)
        XCTAssertTrue(part.svg(0).contains("M0 1Q2 4 5 5Q7 8 9 10C11 12 13 14 15 16C10 2 3 4 5 6"))
        budget.pathCommands = 4
        XCTAssertThrowsError(try RenderPart(chain, objectID: "chain", budget: &budget)) { error in
            XCTAssertEqual((error as? RenderFailure)?.code, "RESOURCE_LIMIT")
        }
        for d in ["M0 0Q10000 0 0 0", "M0 0C10000 0 0 10000 0 0"] {
            let loop: Primitive = ["kind": "path", "d": d, "stroke": "#000000", "dash": [0.01]]
            XCTAssertEqual(FigureRenderer.check(scene: scene([loop])).first?["code"] as? String, "RESOURCE_LIMIT")
        }
    }

    func testPreflightReportsCoordinatesAndDeduplicatesByObject() throws {
        var parts = drawing
        parts[0]["x"] = -1
        parts[1]["sw"] = 0.02
        parts[3]["size"] = 1
        parts.append(parts[3])
        let issues = FigureRenderer.check(scene: scene(parts))
        XCTAssertTrue(JSONSerialization.isValidJSONObject(issues))
        XCTAssertEqual(issues.map { $0["code"] as? String }, ["OUT_OF_BOUNDS", "THIN_STROKE", "SMALL_TEXT"])
        for issue in issues {
            XCTAssertEqual(issue["boardId"] as? String, "figure-3")
            XCTAssertEqual(issue["severity"] as? String, "warning")
            XCTAssertNotNil(issue["position"])
        }
        XCTAssertEqual(issues.last?["objectId"] as? String, "t1")
    }

    func testMalformedAndUnboundedPrimitivesFailClosed() throws {
        let bad: [Primitive] = [
            ["kind": "rect", "x": 0, "y": 0, "w": Double.infinity, "h": 1],
            ["kind": "rect", "x": 0, "y": 0, "w": true, "h": 1],
            ["kind": "ellipse", "x": 0, "y": 0, "w": 2, "h": -1],
            ["kind": "image", "url": "untrusted"],
            ["kind": "path", "d": "M3 0H4", "stroke": "url(#ref)"],
            ["kind": "path", "d": "M0 0H1", "dash": [1, -1]],
            ["kind": "path", "d": "M0 0H10000", "stroke": "#123456", "dash": [0.01]],
            ["kind": "text", "x": 1, "y": 1, "size": 5, "text": "A\u{0}B", "fill": "#123456"],
            ["kind": "text", "x": 1, "y": 1, "size": 5, "text": "🦊", "fill": "#123456"],
            ["kind": "text", "x": 1, "y": 1, "size": 5, "text": "\u{0378}", "fill": "#123456"]
        ] + ["", "M1", "M1 2", "H3", "M0 1 V", "M0 0L1 2 S1 2", "M0 0L1 2Z,L3 4",
             "M0 0H1e999", "M0 0H1\" onclick=\"x", "Q1 2 3 4", "M0 0Q1 2 3", "M0 0C1 2 3 4 5",
             "M0 0q1 2 3 4", "M0 0c1 2 3 4 5 6", "M0 0C1 2 3 4 5 6 7", "M0 0Q1 2,,3 4",
             "M0 0C1 -10001 2 3 4 5", "M0 0Q1 2 3 1e999"].map { ["kind": "path", "d": $0] }
        for var item in bad {
            item["id"] = "bad"
            let target = scene([item])
            let issue = FigureRenderer.check(scene: target).first
            XCTAssertEqual(issue?["severity"] as? String, "error", "\(item)")
            XCTAssertEqual(issue?["objectId"] as? String, "bad")
            XCTAssertThrowsError(try FigureRenderer.render(scene: target, format: "svg"))
        }
        XCTAssertThrowsError(try FigureRenderer.render(scene: scene([]), format: "png", ppi: 1200))
        XCTAssertThrowsError(try FigureRenderer.render(scene: ["width": 400, "height": 400, "parts": []], format: "png"))
        XCTAssertThrowsError(try FigureRenderer.render(scene: scene([]), format: "gif"))
        XCTAssertThrowsError(try FigureRenderer.render(scene: scene(Array(repeating: drawing[0], count: 50_001)), format: "svg"))
    }

    func testPathNormalizationAndCoordinateSyntax() throws {
        let parts: [Primitive] = [["kind": "path", "d": "M+.5,2. 3.0 4H1e1V3.25ZM12 12L-2-4", "fill": "#338811"]]
        let xml = String(decoding: try FigureRenderer.render(scene: scene(parts), format: "svg"), as: UTF8.self)
        XCTAssertTrue(xml.contains("M0.5 2L3 4H10V3.25ZM12 12L-2 -4"))
    }
}

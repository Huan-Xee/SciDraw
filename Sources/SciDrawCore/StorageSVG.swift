import CoreGraphics
import Foundation

/// Accept only the geometry required by the geology example. Input markup is
/// never handed off to a web view, a browser parser, or the snapshot file.
final class StorageSVG: NSObject, XMLParserDelegate {
    private let size: [Double]
    private var parts = [[String: Any]]()
    private var depth = 0
    private var error: Error?
    private var budget = RenderBudget()

    private init(size: [Double]) { self.size = size }

    static func parse(_ data: Data, size: [Double], name: String) throws -> [[String: Any]] {
        guard data.count <= 1_048_576, !data.contains(0),
              let plain = String(data: data, encoding: .utf8),
              !plain.contains("<!"), !plain.contains("<?"), !plain.contains("&") else {
            throw StorageIssue("\(name) 仅接受纯 UTF-8 SVG，禁止声明、实体或外部引用。")
        }
        let reader = StorageSVG(size: size)
        let parser = XMLParser(data: data)
        parser.delegate = reader
        parser.shouldResolveExternalEntities = false
        parser.externalEntityResolvingPolicy = .never
        guard parser.parse(), reader.error == nil, reader.depth == 0, !reader.parts.isEmpty else {
            let message = reader.error?.localizedDescription ?? "SVG 语法有误或缺少图元。"
            throw StorageIssue("\(name) 第 \(parser.lineNumber) 行，\(message)")
        }
        return reader.parts
    }

    func parser(_ parser: XMLParser, didStartElement element: String, namespaceURI: String?,
                qualifiedName qName: String?, attributes attrs: [String: String] = [:]) {
        do {
            if depth == 0 {
                let viewBox = attrs["viewBox"]?.split(whereSeparator: { $0.isWhitespace }).map(String.init) ?? []
                guard element == "svg", Set(attrs.keys).isSubset(of: ["xmlns", "width", "height", "viewBox"]),
                      attrs["xmlns"] == "http://www.w3.org/2000/svg",
                      viewBox.count == 4, viewBox.compactMap(Double.init) == [0, 0] + size,
                      lengthMatches(attrs["width"], size[0]), lengthMatches(attrs["height"], size[1]) else {
                    throw StorageIssue("需要与 sizeMm 相同的毫米宽高和原点为零的 viewBox。")
                }
            } else {
                guard depth == 1, ["rect", "path"].contains(element), parts.count < 2_000 else {
                    throw StorageIssue("不接受 \(element) 元素或图元过多，请使用至多 2000 个矩形或折线路径。")
                }
                parts.append(try shape(element, attrs))
            }
            depth += 1
        } catch {
            self.error = error
            parser.abortParsing()
        }
    }

    func parser(_ parser: XMLParser, didEndElement element: String, namespaceURI: String?, qualifiedName qName: String?) {
        depth -= 1
    }

    func parser(_ parser: XMLParser, foundCharacters string: String) {
        if !string.allSatisfy({ $0.isWhitespace }) {
            error = StorageIssue("请将文字改为宿主中的独立标注。")
            parser.abortParsing()
        }
    }

    private func lengthMatches(_ raw: String?, _ value: Double) -> Bool {
        guard let raw else { return true }
        return raw.hasSuffix("mm") && Double(raw.dropLast(2)) == value
    }

    private func shape(_ element: String, _ attrs: [String: String]) throws -> [String: Any] {
        let allowed = ["stroke", "stroke-width", "fill"] +
            (element == "rect" ? ["x", "y", "width", "height", "rx"] : ["d"])
        let bad = StorageIssue("\(element) 属性无效。只支持平面坐标、纯色与描边。")
        guard Set(attrs.keys).isSubset(of: Set(allowed)) else { throw bad }
        func n(_ key: String, _ fallback: String = "") throws -> Double {
            guard let value = Double(attrs[key] ?? fallback), (0...1_000).contains(value) else { throw bad }
            return value
        }
        let stroke = attrs["stroke"] ?? "none", sw = try n("stroke-width", stroke == "none" ? "0" : "1")
        let fill = attrs["fill"] ?? "#000000"
        guard sw <= 20, fill != "none" || (stroke != "none" && sw > 0) else { throw bad }
        var fields: [String: Any] = ["kind": element, "stroke": stroke, "fill": fill, "sw": sw]
        if element == "rect" {
            fields["x"] = try n("x", "0")
            fields["y"] = try n("y", "0")
            fields["w"] = try n("width")
            fields["h"] = try n("height")
            fields["r"] = try n("rx", "0")
        } else {
            // The v1 snapshot format accepts straight segments only. The
            // renderer also understands curves for bundled shapes.
            guard let path = attrs["d"], path.utf8.count <= 16_384,
                  !path.contains("C"), !path.contains("Q") else { throw bad }
            fields["d"] = path
        }
        let part = try RenderPart(fields, objectID: "", budget: &budget)
        let box = CGRect(x: 0, y: 0, width: size[0], height: size[1]).insetBy(dx: -1e-7, dy: -1e-7)
        guard box.contains(part.bounds) else { throw StorageIssue("\(element) 超出插图边界。") }
        if element == "path", let path = part.shape {
            // Re-serialize the validated geometry, including separators for offsets.
            var commands: [String] = []
            path.applyWithBlock { p in
                let segment = p.pointee
                if segment.type == .closeSubpath {
                    commands.append("Z")
                } else {
                    let point = segment.points[0]
                    let op = segment.type == .moveToPoint ? "M" : "L"
                    commands.append("\(op)\(svgNumber(point.x)) \(svgNumber(point.y))")
                }
            }
            let canonical = commands.joined(separator: " ")
            guard canonical.utf8.count <= 16_384 else { throw bad }
            fields["d"] = canonical
        }
        return fields
    }
}

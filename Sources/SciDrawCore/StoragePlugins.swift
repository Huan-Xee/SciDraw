import Darwin
import Foundation

private typealias Object = [String: Any]

/// The verified .scidrawpack files are the index. Installation is a single exclusive
/// rename. An unrecognized or damaged file cannot prevent other packages loading.
public final class PluginStore {
    private let directory: URL

    public init(directory: URL) { self.directory = directory }

    public func list() -> [[String: Any]] {
        let urls = (try? FileManager.default.contentsOfDirectory(at: directory,
                              includingPropertiesForKeys: nil, options: [.skipsHiddenFiles])) ?? []
        return urls.filter { $0.pathExtension == "scidrawpack" }
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
            .compactMap { url in
                guard let item = try? read(url),
                      item["key"] as? String == url.deletingPathExtension().lastPathComponent else { return nil }
                return item
            }
    }

    public func inspect(_ data: Data) throws -> [String: Any] {
        try PackageValidator.validate(SciDrawStorage.unpack(data))
    }

    public func install(_ data: Data) throws {
        let item = try inspect(data)
        guard let key = item["key"] as? String else { throw StorageIssue("包标识缺失。") }
        let target = try file(key)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true,
                                                attributes: [.posixPermissions: 0o700])
        if FileManager.default.fileExists(atPath: target.path) {
            let old = try read(target)
            guard old["digest"] as? String == item["digest"] as? String else {
                throw StorageIssue("同一插件版本的内容不同。请使用新版本号，已有安装保持不变。")
            }
            return
        }
        try SciDrawStorage.save(data, to: target, expectedDigest: nil)
    }

    public func remove(_ key: String) throws {
        let target = try file(key)
        guard try read(target)["key"] as? String == key else { throw StorageIssue("安装记录与标识不符。") }
        guard unlink(target.path) == 0 else { throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno)) }
    }

    private func file(_ key: String) throws -> URL {
        let tokens = key.components(separatedBy: "@")
        guard tokens.count == 2, PackageValidator.validID(tokens[0]),
              PackageValidator.version(tokens[1]) != nil else { throw StorageIssue("插件标识或版本号无效。") }
        return directory.appendingPathComponent(key + ".scidrawpack")
    }

    private func read(_ url: URL) throws -> Object {
        let fd = open(url.path, O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK)
        guard fd >= 0 else { throw StorageIssue("请检查插件的文件权限。") }
        let handle = FileHandle(fileDescriptor: fd, closeOnDealloc: true)
        defer { try? handle.close() }
        var info = stat()
        let limit = 32 * 1024 * 1024
        guard fstat(fd, &info) == 0, info.st_mode & S_IFMT == S_IFREG,
              info.st_size <= limit, let data = try handle.read(upToCount: limit + 1),
              data.count == info.st_size else { throw StorageIssue("插件文件类型或大小无效。") }
        return try inspect(data)
    }
}

/// Version 1 implements the repeatX + static SVG + same-pack template subset.
private enum PackageValidator {
    private struct Resource {
        let size: [Double]
        let ports: [String: String]
        let parameters: [String: ClosedRange<Int>]
        let defaults: [String: Int]
        let parts: Int
    }

    static func validate(_ files: [String: Data]) throws -> Object {
        guard let raw = files["manifest.json"], raw.count <= 1_048_576, let license = files["LICENSE.txt"],
              license.count <= 262_144, let text = String(data: license, encoding: .utf8),
              !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, !text.contains("\0") else {
            throw StorageIssue("需要 manifest.json 和完整的 UTF-8 LICENSE.txt。")
        }
        var manifest = try SciDrawStorage.object(raw, path: "manifest.json")
        guard fields(manifest, ["id", "version", "apiVersion", "minAppVersion", "name", "author",
                                "license", "rights", "permissions", "contributes"]),
              let id = manifest["id"] as? String, validID(id),
              let release = manifest["version"] as? String, version(release) != nil,
              number(manifest["apiVersion"]) == 1,
              let floor = manifest["minAppVersion"] as? String, let minimum = version(floor),
              ![0, 2, 0].lexicographicallyPrecedes(minimum),
              ["name", "author", "license"].allSatisfy({ label(manifest[$0]) }) else {
            throw StorageIssue("manifest.json 包标识、版本或作者信息无效。当前应用 0.2.0 支持 API 1。")
        }
        guard let requests = manifest["permissions"] as? [Any], requests.isEmpty else {
            throw StorageIssue("manifest.json 的 permissions 必须为空。")
        }
        let grants = ["snapshot", "shareSnapshot", "export"]
        guard let rights = manifest["rights"] as? Object, fields(rights, grants),
              grants.allSatisfy({ key in
                  guard let flag = rights[key] as? NSNumber else { return false }
                  return CFGetTypeID(flag) == CFBooleanGetTypeID() && flag.boolValue
              }) else {
            throw StorageIssue("manifest.json 必须明确允许保存快照、交换快照及导出。")
        }
        guard var contributions = manifest["contributes"] as? [Object],
              (1...256).contains(contributions.count) else {
            throw StorageIssue("manifest.json 需要 1 至 256 项资源。")
        }
        var ids = Set<String>(), paths: Set<String> = ["manifest.json", "LICENSE.txt"]
        var resources = [String: Resource]()
        var templates: [(String, Object)] = []
        for index in contributions.indices {
            let entry = contributions[index]
            guard let name = entry["id"] as? String, identifier(name), ids.insert(name).inserted,
                  let kind = entry["kind"] as? String, label(entry["label"]),
                  let tags = entry["tags"] as? [String], tags.count <= 64, tags.allSatisfy({ label($0) }),
                  let path = entry["src"] as? String, validPath(path, kind),
                  paths.insert(path).inserted, let content = files[path], content.count <= 1_048_576,
                  fields(entry, ["id", "kind", "label", "tags", "src"] +
                         (kind == "illustration" ? ["sizeMm", "ports"] : [])) else {
                throw StorageIssue("manifest.json 中的第 \(index + 1) 项资源缺失、重复或字段不符合约定。")
            }
            let definition: Object
            switch kind {
            case "illustration":
                guard let size = size(entry["sizeMm"]) else { throw StorageIssue("\(path) 尺寸错误。") }
                let ports = try ports(entry["ports"] ?? [Object](), path: path)
                let parts = try StorageSVG.parse(content, size: size, name: path)
                definition = ["parts": parts]
                resources[name] = Resource(size: size, ports: ports, parameters: [:], defaults: [:], parts: parts.count)
            case "component":
                definition = try SciDrawStorage.object(content, path: path)
                resources[name] = try component(definition, path: path)
            case "template":
                definition = try SciDrawStorage.object(content, path: path)
                templates.append((path, definition))
            default:
                throw StorageIssue("\(path) 资源类型不受支持。")
            }
            contributions[index]["definition"] = definition
        }
        guard paths == Set(files.keys) else { throw StorageIssue("包内存在未声明的资源。") }
        for (path, definition) in templates {
            try template(definition, path: path, resources: resources)
        }
        let records = files.keys.sorted().compactMap { path in
            files[path].map { SciDrawStorage.digest($0) + "  " + path + "\n" }
        }.joined()
        manifest["digest"] = SciDrawStorage.digest(Data(records.utf8))
        manifest["key"] = id + "@" + release
        manifest["contributes"] = contributions
        return manifest
    }

    private static func fields(_ obj: Object, _ allowed: [String]) -> Bool {
        Set(obj.keys).isSubset(of: Set(allowed))
    }

    private static func number(_ raw: Any?) -> Double? {
        guard let value = raw as? NSNumber, CFGetTypeID(value) != CFBooleanGetTypeID(),
              value.doubleValue.isFinite else { return nil }
        return value.doubleValue
    }

    private static func integer(_ raw: Any?) -> Int? {
        guard let d = number(raw), d == d.rounded(), (0...100).contains(d) else { return nil }
        return Int(d)
    }

    private static func pair(_ raw: Any?, in range: ClosedRange<Double>) -> [Double]? {
        guard let array = raw as? [Any], array.count == 2 else { return nil }
        let values = array.compactMap(number)
        return values.count == 2 && values.allSatisfy(range.contains) ? values : nil
    }

    private static func size(_ raw: Any?) -> [Double]? { pair(raw, in: 0.1...1_000) }

    private static func label(_ raw: Any?) -> Bool {
        guard let s = raw as? String else { return false }
        return !s.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && s.utf8.count <= 512 && s.utf16.count <= 200
            && s.rangeOfCharacter(from: .controlCharacters) == nil
    }

    private static func identifier(_ value: String) -> Bool {
        let chars = value.utf8
        guard let first = chars.first, (97...122).contains(first), chars.count <= 64,
              !["constructor", "prototype"].contains(value) else { return false }
        return chars.allSatisfy { (97...122).contains($0) || (48...57).contains($0) || $0 == 45 || $0 == 95 }
    }

    static func validID(_ value: String) -> Bool {
        let segments = value.components(separatedBy: ".")
        return value.utf8.count <= 96 && segments.count > 1 && segments.first != "core"
            && segments.allSatisfy(identifier)
    }

    static func version(_ value: String) -> [Int]? {
        let segments = value.components(separatedBy: ".")
        guard segments.count == 3 else { return nil }
        let result = segments.compactMap { Int($0) }
        guard result.count == 3, result.allSatisfy({ (0...999_999_999).contains($0) }),
              result.map({ String($0) }).joined(separator: ".") == value else { return nil }
        return result
    }

    private static func validPath(_ path: String, _ kind: String) -> Bool {
        var parts = path.components(separatedBy: "/")
        let file = parts.removeLast().components(separatedBy: ".")
        return parts.allSatisfy(identifier) && file.count == 2 && identifier(file[0])
            && file[1] == (kind == "illustration" ? "svg" : "json")
    }

    private static func ports(_ raw: Any?, path: String) throws -> [String: String] {
        guard let values = raw as? [Object], values.count <= 32 else {
            throw StorageIssue("\(path) 的 ports 无效。")
        }
        var result = [String: String]()
        for port in values {
            guard fields(port, ["id", "direction", "at"]),
                  let name = port["id"] as? String, identifier(name), result[name] == nil,
                  let direction = port["direction"] as? String, ["in", "out", "both"].contains(direction),
                  pair(port["at"], in: 0...1) != nil else {
                throw StorageIssue("\(path) 端口名称、方向或坐标无效。")
            }
            result[name] = direction
        }
        return result
    }

    private static func component(_ obj: Object, path: String) throws -> Resource {
        guard fields(obj, ["sizeMm", "parameters", "constraints", "ports", "recipe"]),
              let size = size(obj["sizeMm"]),
              let specs = obj["parameters"] as? [String: Object], Set(specs.keys) == ["count", "highlight"],
              let rules = obj["constraints"] as? [Object], rules.count == 1, let rule = rules.first,
              fields(rule, ["op", "left", "right", "message"]), rule["op"] as? String == "lte",
              rule["left"] as? String == "highlight", rule["right"] as? String == "count", label(rule["message"]) else {
            throw StorageIssue("\(path) 需要有效尺寸、count 与 highlight 参数以及 highlight ≤ count 约束。")
        }
        var intervals: [String: ClosedRange<Int>] = [:], defaults: [String: Int] = [:]
        for (name, spec) in specs {
            guard fields(spec, ["type", "label", "min", "max", "default"]),
                  spec["type"] as? String == "integer", label(spec["label"]),
                  let min = integer(spec["min"]), let max = integer(spec["max"]), min <= max,
                  name != "count" || min > 0,
                  let value = integer(spec["default"]), (min...max).contains(value) else {
                throw StorageIssue("\(path) 的参数 \(name) 需要合法整数范围和默认值，最多 100 格。")
            }
            intervals[name] = min...max
            defaults[name] = value
        }
        guard defaults["highlight", default: 0] <= defaults["count", default: 0],
              let recipe = obj["recipe"] as? Object,
              fields(recipe, ["kind", "shape", "countParam", "accentParam", "accentEnd", "gapRatio", "normalRole", "accentRole"]),
              recipe["kind"] as? String == "repeatX", recipe["shape"] as? String == "rect",
              recipe["countParam"] as? String == "count", recipe["accentParam"] as? String == "highlight",
              let end = recipe["accentEnd"] as? String, ["left", "right"].contains(end),
              let gap = number(recipe["gapRatio"]), gap >= 0, gap < 1,
              size[0] * (1 - gap) / Double(intervals["count"]?.upperBound ?? 100) >= 0.0005,
              recipe["normalRole"] as? String == "neutral", recipe["accentRole"] as? String == "emphasis" else {
            throw StorageIssue("\(path) 的默认高亮数或 repeatX 矩形规则不受支持。")
        }
        return Resource(size: size, ports: try ports(obj["ports"], path: path), parameters: intervals,
                        defaults: defaults, parts: 0)
    }

    private static func template(_ obj: Object, path: String, resources: [String: Resource]) throws {
        guard fields(obj, ["boardMm", "nodes", "edges"]), let board = pair(obj["boardMm"], in: 10...1_000),
              let nodes = obj["nodes"] as? [Object], (1...1_000).contains(nodes.count),
              let edges = obj["edges"] as? [Object], edges.count <= 3_000 else {
            throw StorageIssue("\(path) 模板画板、节点或连线数量无效。")
        }
        var ids = Set<String>(), mapping = [String: Resource](), total = 0
        for node in nodes {
            guard fields(node, ["id", "type", "atMm", "params"]),
                  let id = node["id"] as? String, identifier(id), ids.insert(id).inserted,
                  let kind = node["type"] as? String, kind.hasPrefix("self:"),
                  let resource = resources[String(kind.dropFirst(5))],
                  let position = pair(node["atMm"], in: 0...1_000),
                  position[0] + resource.size[0] <= board[0], position[1] + resource.size[1] <= board[1],
                  let params = (node["params"] ?? Object()) as? Object else {
                throw StorageIssue("\(path) 含重复节点、无效引用、越界位置或模板递归。")
            }
            var values = resource.defaults
            for (key, value) in params {
                guard let num = integer(value), resource.parameters[key]?.contains(num) == true else {
                    throw StorageIssue("\(path) 的 \(id) 节点参数 \(key) 无效。")
                }
                values[key] = num
            }
            guard values["highlight", default: 0] <= values["count", default: 0] else {
                throw StorageIssue("\(path) 的 \(id) 节点高亮格数不能超过总格数。")
            }
            total += resource.parts + values["count", default: 0]
            guard total <= 50_000 else { throw StorageIssue("\(path) 展开图元超过 50000 个。") }
            mapping[id] = resource
        }
        var occupied = Set<[String]>()
        for edge in edges {
            guard fields(edge, ["id", "from", "to", "routing"]),
                  let id = edge["id"] as? String, identifier(id), ids.insert(id).inserted,
                  edge["routing"] as? String == "auto",
                  let from = edge["from"] as? [String], from.count == 2,
                  let to = edge["to"] as? [String], to.count == 2, from[0] != to[0],
                  let source = mapping[from[0]]?.ports[from[1]], source != "in",
                  let target = mapping[to[0]]?.ports[to[1]], target != "out", occupied.insert(to).inserted else {
                throw StorageIssue("\(path) 含重复连线、悬空端口、错误方向或重复输入。")
            }
        }
    }
}

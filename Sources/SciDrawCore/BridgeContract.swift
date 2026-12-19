import Foundation
import CoreFoundation

/// Shared discovery and input checks for CLI, MCP and the native socket.
/// Run "scidraw schema change --json" to refresh packages/contracts/change.schema.json.
public enum BridgeContract {
    public typealias Object = [String: Any]
    public static let limit = 1_048_576
    public static let protocolVersion = "2025-11-25"
    public static let unavailable = reject("APP_UNAVAILABLE", "无法连接 SciDraw。请检查桌面应用、外部 Agent 开关与随附的 scidraw。")
    public static func reject(_ code: String, _ message: String) -> Object {
        ["status":"rejected", "code":code, "message":message, "committed":false]
    }

    /// Foundation accepts duplicate JSON object names. Scan the raw key tokens
    /// before decoding and compare *decoded* names so escaped aliases also fail.
    public static func parse(_ data: Data) throws -> Object {
        enum Failure: Error { case invalid }
        let bytes = [UInt8](data)
        guard bytes.first != 0, !bytes.contains(0) else { throw Failure.invalid }
        var i = 0, objects = [Set<String>]()
        while i < bytes.count {
            switch bytes[i] {
            case 123: // {
                if objects.count >= 64 { throw Failure.invalid }
                objects.append([])
            case 125: // }
                guard objects.popLast() != nil else { throw Failure.invalid }
            case 34: // "
                let begin = i
                i += 1
                while i < bytes.count && bytes[i] != 34 {
                    i += bytes[i] == 92 ? 2 : 1
                }
                guard i < bytes.count else { throw Failure.invalid }
                var next = i + 1
                while next < bytes.count && [9,10,13,32].contains(bytes[next]) { next += 1 }
                if next < bytes.count && bytes[next] == 58 {
                    let key = try JSONDecoder().decode(String.self, from: Data(bytes[begin...i]))
                    guard !objects.isEmpty, objects[objects.count - 1].insert(key).inserted else { throw Failure.invalid }
                }
            default: break
            }
            i += 1
        }
        guard objects.isEmpty, let result = try JSONSerialization.jsonObject(with: data) as? Object
        else { throw Failure.invalid }
        return result
    }

    private static let text: Object = ["type":"string", "minLength":1]
    private static let uint: Object = ["type":"integer", "minimum":0, "maximum":9_007_199_254_740_991]
    private static func object(_ props: Object, _ required: [String] = []) -> Object {
        ["type":"object", "additionalProperties":false, "properties":props, "required":required]
    }
    private static func list(_ item: Object, _ min: Int = 0, _ max: Int = 1_000) -> Object {
        ["type":"array", "minItems":min, "maxItems":max, "items":item]
    }

    private static let change: Object = {
        let pair = list(["type":"number", "minimum":0, "maximum":1000], 2, 2)
        let endpoint = list(text, 2, 2)
        func op(_ name: String, _ fields: Object, _ required: [String]) -> Object {
            var keys = fields
            keys["op"] = ["type":"string", "const":name]
            return object(keys, ["op"] + required)
        }
        let operations = [
            op("node.setParams", ["id":text, "patch":["type":"object","minProperties":1]], ["id","patch"]),
            op("node.setText", ["id":text, "text":["type":"string"]], ["id","text"]),
            op("node.move", ["id":text, "atMm":pair], ["id","atMm"]),
            op("node.create", ["bind":text, "type":text, "atMm":pair, "params":["type":"object"]], ["type"]),
            op("edge.connect", ["bind":text, "from":endpoint, "to":endpoint], ["from","to"]),
            op("edge.setWaypoints", ["id":text, "points":list(pair,0,32)], ["id","points"]),
            op("layout.reflow", ["targetIds":list(text,1), "sameColumn":list(list(text,2)),
                                 "direction":["type":"string","enum":["right"]], "preserveManual":["type":"boolean","const":true]],
               ["targetIds","preserveManual"])
        ]
        var scope = object([
            "boardId":text, "nodeIds":list(text), "edgeIds":list(text,0,3000),
            "selectionVersion":uint, "allowCreate":["type":"boolean"],
            "edgePolicy":["type":"string", "enum":["incident-routes","created-only"]]
        ], ["boardId","nodeIds","edgePolicy"])
        scope["anyOf"] = [
            ["required":["selectionVersion"]],
            ["properties":["nodeIds":["maxItems":0], "edgeIds":["maxItems":0]]]
        ] as [Object]
        var result = object([
            "apiVersion":["type":"integer", "const":1], "requestId":text, "documentId":text,
            "baseRevision":uint, "mode":["type":"string","enum":["apply","preview"]],
            "scope":scope, "ops":list(["oneOf":operations],1,200), "checks":list(["type":"string","enum":["geometry","ports","bounds","fonts"]])
        ], ["apiVersion","requestId","documentId","baseRevision","mode","scope","ops"])
        result["$schema"] = "https://json-schema.org/draft/2020-12/schema"
        result["title"] = "scidraw_change v1"
        return result
    }()

    public static let tools: [Object] = {
        let read: Object = ["documentId":text,"revision":uint]
        func fields(_ extra: Object) -> Object { read.merging(extra) { _, new in new } }
        func tool(_ name: String, _ description: String, _ schema: Object, write: Bool = false) -> Object {
            ["name":"scidraw_" + name, "description":description,
             "inputSchema":schema,
             "outputSchema":["type":"object", "properties":["status":["type":"string"],"code":["type":"string"]]],
             "annotations":["readOnlyHint":!write, "openWorldHint":false]]
        }
        return [
            tool("context","读取当前授权范围、对象、修订号和选区版本。首次使用须在桌面配对。",object(read)),
            tool("catalog","按关键词查询可用组件。",object(fields(["query":["type":"string"]]))),
            tool("read","读取授权对象的摘要。",object(fields(["ids":list(text)]))),
            tool("changes","读取指定修订之后的变更。",object(fields(["since":uint]),["since"])),
            tool("change","一次预览或提交一批操作。先读 context，每批使用唯一 requestId，重试保持内容与 ID 不变。最多 200 项、1 MiB。",change,write:true),
            tool("result","按 requestId 查询本会话的请求结果。",object(fields(["requestId":text]),["requestId"])),
            tool("check","检查当前范围内的图形。",object(fields(["profile":text]))),
            tool("undo","只撤销本会话位于栈顶的指定事务。",object(["documentId":text,"transactionId":text,
                 "baseRevision":uint,"selectionVersion":uint],["documentId","transactionId","baseRevision","selectionVersion"]),write:true),
            tool("cancel","取消本会话尚未提交的提案。",object(["documentId":text,"requestId":text],["requestId"]),write:true)
        ]
    }()

    public static func schema(_ tool: String) -> Object? {
        if tool == "doctor" { return object([:]) }
        return tools.first { ($0["name"] as? String) == "scidraw_" + tool }?["inputSchema"] as? Object
    }

    public static func invalid(_ tool: String, _ args: Object) -> Object? {
        guard let schema = schema(tool) else { return reject("INVALID_TOOL","未知命令。用 scidraw help --json 检查支持范围。") }
        guard JSONSerialization.isValidJSONObject(args),
              let data = try? JSONSerialization.data(withJSONObject: args, options: [.withoutEscapingSlashes]),
              data.count <= limit else { return reject("INVALID_REQUEST","请求过大或包含非法数值。") }
        if let path = mismatch(args, schema, "arguments") {
            return reject("INVALID_REQUEST","请核对 \(path) 的字段、类型与取值范围。")
        }
        return nil
    }

    // Exactly the schema keywords used above. Resource-dependent checks,
    // document locks, selection state and permissions are enforced by the host.
    private static func mismatch(_ input: Any, _ spec: Object, _ path: String) -> String? {
        if let options = spec["oneOf"] as? [Object] ?? spec["anyOf"] as? [Object] {
            let matches = options.filter { mismatch(input, $0, path) == nil }.count
            if matches == 0 || (spec["oneOf"] != nil && matches > 1) { return path }
        }
        if let v = input as? Object {
            if let t = spec["type"] as? String, t != "object" { return path }
            let properties = spec["properties"] as? [String:Object] ?? [:]
            if v.count < (spec["minProperties"] as? Int ?? 0) { return path }
            for key in (spec["required"] as? [String] ?? []) where v[key] == nil { return path + "." + key }
            for (key,value) in v {
                if let subschema = properties[key] {
                    if let failed = mismatch(value,subschema,path + "." + key) { return failed }
                } else if spec["additionalProperties"] as? Bool == false { return path + "." + key }
            }
        } else if let items = input as? [Any] {
            if let t = spec["type"] as? String, t != "array" { return path }
            if items.count < (spec["minItems"] as? Int ?? 0) || items.count > (spec["maxItems"] as? Int ?? Int.max) { return path }
            if let item = spec["items"] as? Object {
                for (index,value) in items.enumerated() {
                    if let failed = mismatch(value,item,"\(path)[\(index)]") { return failed }
                }
            }
        } else if let s = input as? String {
            if spec["type"] as? String != "string" || s.count < (spec["minLength"] as? Int ?? 0) { return path }
            if let fixed = spec["const"] as? String, s != fixed { return path }
            if let allowed = spec["enum"] as? [String], !allowed.contains(s) { return path }
        } else if let n = input as? NSNumber {
            let type = spec["type"] as? String
            if CFGetTypeID(n) == CFBooleanGetTypeID() {
                guard type == "boolean" else { return path }
                if let fixed = spec["const"] as? Bool, n.boolValue != fixed { return path }
                return nil
            }
            let d = n.doubleValue
            if !d.isFinite || !(type == "number" || (type == "integer" && d.rounded() == d)) { return path }
            if let fixed = spec["const"] as? Int, d != Double(fixed) { return path }
            if let min = spec["minimum"] as? Int, d < Double(min) { return path }
            if let max = spec["maximum"] as? Int, d > Double(max) { return path }
        } else { return path }
        return nil
    }
}

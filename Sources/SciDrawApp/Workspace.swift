import AppKit
import JavaScriptCore
import SciDrawCore

typealias Dict = [String: Any]
struct Problem: LocalizedError {
  let why: String
  init(_ why: String) { self.why = why }
  var errorDescription: String? { why }
}
func json(_ object: Any) throws -> Data {
  try JSONSerialization.data(
    withJSONObject: object, options: [.sortedKeys, .withoutEscapingSlashes])
}
func jsonString(_ object: Any) throws -> String {
  String(decoding: try json(object), as: UTF8.self)
}
func limited(_ url: URL) throws -> Data {
  var url = url
  url.removeAllCachedResourceValues()
  let v = try url.resourceValues(forKeys: [.fileSizeKey, .isRegularFileKey, .isSymbolicLinkKey])
  guard v.isRegularFile == true, v.isSymbolicLink != true, let size = v.fileSize, size <= 33_554_432
  else {
    throw Problem("请选择小于 32 MiB 的普通文件。")
  }
  let f = try FileHandle(forReadingFrom: url)
  defer { try? f.close() }
  guard let data = try f.read(upToCount: 33_554_433), data.count == size else {
    throw Problem("读取文件时内容发生变化，请重试。")
  }
  return data
}

enum Project {
  static func encode(_ doc: Dict) throws -> Data {
    var files = [String: Data]()
    var body = doc
    var nodes = doc["nodes"] as? [Dict] ?? []
    var locks = [Dict]()
    for i in nodes.indices {
      if let snapshot = nodes[i].removeValue(forKey: "snapshot") as? Dict,
        let ref = nodes[i]["snapshotRef"] as? String
      {
        files[ref] = try json(snapshot)
        var meta = snapshot
        meta.removeValue(forKey: "parts")
        meta.removeValue(forKey: "ports")
        meta["type"] = nodes[i]["type"]
        meta["snapshotRef"] = ref
        locks.append(meta)
      }
    }
    body["nodes"] = nodes
    files["document.json"] = try json(body)
    files["styles.json"] = try json(["paper": ["neutral": "#CEDBE8", "emphasis": "#215B9C"]])
    files["resources.lock.json"] = try json([
      "plugins": locks, "fonts": ["Helvetica Neue", "PingFang SC"],
    ])
    let data = try SciDrawStorage.pack(files)
    _ = try decode(data)
    return data
  }

  static func decode(_ data: Data) throws -> Dict {
    let files = try SciDrawStorage.unpack(data)
    guard let raw = files["document.json"], let locks = files["resources.lock.json"],
      let styles = files["styles.json"]
    else { throw Problem("工程缺少文档、样式或资源清单。") }
    let lock = try SciDrawStorage.object(locks)
    let roles = try SciDrawStorage.object(styles)
    guard let expected = lock["plugins"] as? [Dict], roles["paper"] != nil else {
      throw Problem("样式或资源清单损坏。")
    }
    var doc = try SciDrawStorage.object(raw)
    guard var nodes = doc["nodes"] as? [Dict] else { throw Problem("工程节点列表无效。") }
    var resources = [Dict]()
    for i in nodes.indices {
      guard nodes[i]["snapshot"] == nil else { throw Problem("工程内含未声明快照。") }
      if let ref = nodes[i]["snapshotRef"] as? String {
        guard let snap = files[ref], ref.hasPrefix("snapshots/") else {
          throw Problem("工程缺少快照 " + ref)
        }
        var meta = try SciDrawStorage.object(snap)
        nodes[i]["snapshot"] = meta
        meta.removeValue(forKey: "parts")
        meta.removeValue(forKey: "ports")
        meta["type"] = nodes[i]["type"]
        meta["snapshotRef"] = ref
        resources.append(meta)
      }
    }
    guard try json(resources) == json(expected), files.count == 3 + resources.count else {
      throw Problem("图元快照与资源清单不匹配。")
    }
    doc["nodes"] = nodes
    return doc
  }
}

final class Workspace {
  let engine: JSContext
  let store: PluginStore
  let recovery: URL
  let web: URL
  let cli: URL
  let server = BridgeServer()
  var dirty = false, active = false
  var location: URL?, digest: String?
  var packs = [Dict]()
  var notify: ((String?) -> Void)?
  var revision: Int { (try? call("doc")["revision"] as? Int) ?? -1 }

  init(root: URL, resources: URL, cli: URL) throws {
    self.cli = cli
    self.web = resources.appendingPathComponent("Web")
    let fm = FileManager.default
    try fm.createDirectory(
      at: root, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    store = PluginStore(directory: root.appendingPathComponent("Packs"))
    let checkpoint = root.appendingPathComponent("Recovery.json")
    recovery = checkpoint
    guard let ctx = JSContext() else { throw Problem("无法启动本地文档服务。") }
    engine = ctx
    let makeID: @convention(block) () -> String = { UUID().uuidString.lowercased() }
    let check: @convention(block) (String) -> String = { raw in
      do {
        guard let scene = try JSONSerialization.jsonObject(with: Data(raw.utf8)) as? Dict else {
          throw Problem("画板无效")
        }
        return try jsonString(FigureRenderer.check(scene: scene))
      } catch { return "[{\"severity\":\"error\",\"message\":\"检查失败\"}]" }
    }
    let journal: @convention(block) (String) -> Bool = { raw in
      do {
        let data = Data(raw.utf8)
        guard data.count <= 33_554_432 else { return false }
        try data.write(to: checkpoint, options: .atomic)
        return true
      } catch { return false }
    }
    ctx.setObject(makeID, forKeyedSubscript: "nativeID" as NSString)
    ctx.setObject(check, forKeyedSubscript: "nativeCheck" as NSString)
    ctx.setObject(journal, forKeyedSubscript: "nativeJournal" as NSString)
    for name in ["geometry.js", "common-shapes.js", "shape-data.js", "library.js", "document.js"] {
      let script = web.appendingPathComponent(name)
      ctx.evaluateScript(try String(contentsOf: script, encoding: .utf8), withSourceURL: script)
      if let ex = ctx.exception { throw Problem(name + " " + ex.toString()) }
    }
    packs = store.list()
    try call("init", ["packs": packs])
  }
  @discardableResult func call(_ action: String, _ fields: Dict = [:]) throws -> Dict {
    var a = fields
    a["action"] = action
    let before = ["remote", "decide"].contains(action) ? revision : nil
    let raw = try jsonString(a)
    guard
      let x = engine.objectForKeyedSubscript("handleJSON")?.call(withArguments: [raw])?.toString(),
      let result = try JSONSerialization.jsonObject(with: Data(x.utf8)) as? Dict
    else { throw Problem("工作台未能读取文档服务。") }
    if result["status"] as? String == "rejected" && action != "remote" {
      throw Problem(result["message"] as? String ?? "无法完成操作。")
    }
    if ["edit", "redo", "undo"].contains(action) || (before != nil && before != revision) {
      dirty = true
    }
    return result
  }
  func state() throws -> Dict {
    var s = try call("state")
    s["dirty"] = dirty
    s["filename"] = location?.lastPathComponent ?? ""
    s["cli"] = cli.path
    s["installed"] = packs.map { ["key": $0["key"], "name": $0["name"], "license": $0["license"]] }
    return s
  }
  func refreshPacks() throws {
    packs = store.list()
    try call("plugins", ["packs": packs])
  }
  func clearRecovery() {
    if FileManager.default.fileExists(atPath: recovery.path) {
      try? FileManager.default.removeItem(at: recovery)
    }
  }
  func recover() throws {
    guard var doc = try JSONSerialization.jsonObject(with: limited(recovery)) as? Dict else {
      throw Problem("恢复记录无效。")
    }
    doc["documentId"] = UUID().uuidString.lowercased()
    try call("open", ["doc": doc])
    location = nil
    digest = nil
    dirty = true
  }
  func open(_ url: URL) throws {
    let data = try limited(url)
    let doc = try Project.decode(data)
    try call("open", ["doc": doc])
    location = url
    digest = SciDrawStorage.digest(data)
    dirty = false
    clearRecovery()
  }
  func new(_ a: Dict) throws {
    try call("new", a)
    location = nil
    digest = nil
    dirty = false
    clearRecovery()
  }
  func save(to url: URL, expected: String?) throws {
    guard url.pathExtension.lowercased() != "sfig" else {
      throw Problem("旧工程已保留，请另存为 .scidraw 工程。")
    }
    let data = try Project.encode(call("doc"))
    try SciDrawStorage.save(data, to: url, expectedDigest: expected)
    digest = SciDrawStorage.digest(data)
    location = url
    dirty = false
    clearRecovery()
  }
  func export(to url: URL, format: String, ppi: Int, expected: String? = nil, revision: Int) throws
  {
    guard self.revision == revision else { throw Problem("图稿已变化，请重新检查并导出。") }
    let scene = try call("scene")
    let data = try FigureRenderer.render(scene: scene, format: format, ppi: ppi)
    guard self.revision == revision else { throw Problem("导出期间图稿已变化，请重新导出。") }
    try SciDrawStorage.save(data, to: url, expectedDigest: expected)
  }
  func bridge(_ on: Bool) throws {
    if on && !active {
      try server.start { [weak self] client, tool, args in
        guard let self else { return BridgeContract.unavailable }
        do {
          let result = try self.call("remote", ["client": client, "tool": tool, "args": args])
          let request = result["code"] as? String == "PAIRING_REQUIRED"
          if request || ["change", "undo", "cancel"].contains(tool) {
            self.notify?(request ? "pair" : nil)
          }
          return result
        } catch { return BridgeContract.reject("APP_UNAVAILABLE", "本地文档服务不可用。") }
      }
    } else if !on {
      server.stop()
    }
    active = on
    try call("bridge", ["enabled": on])
  }
}

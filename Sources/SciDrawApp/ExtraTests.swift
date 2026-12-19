#if DEBUG
  import Foundation
  import SciDrawCore

  extension Desktop {
    /// Invoked after the live UI/CLI/MCP round trip. Reuse the isolated document
    /// service, with the socket closed. The synthetic preview client is in-process.
    func testExtras(_ folder: URL) throws {
      guard let work, !work.active, !work.dirty,
        work.recovery.deletingLastPathComponent().standardizedFileURL.path
          == folder.appendingPathComponent("Support").standardizedFileURL.path,
        work.store.list().isEmpty
      else { throw Problem("附加验收需要全新的独立插件目录和已关闭的测试连接。") }
      let runner = ExtraChecks(work: work, folder: folder)
      do {
        try runner.samples()
        try runner.geology()
        try runner.recovery()
      } catch {
        try? runner.report(error)
        throw error
      }
      try runner.report(nil)
    }
  }

  private final class ExtraChecks {
    let work: Workspace
    let folder: URL
    let fixtures = URL(fileURLWithPath: #filePath)
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
      .appendingPathComponent("resources/examples")
    let key = "org.example.geology@1.0.0"
    let testClient = "local-fixture"
    var checks = [Dict]()

    init(work: Workspace, folder: URL) {
      self.work = work
      self.folder = folder
    }

    func report(_ failure: Error?) throws {
      var result: Dict = ["passed": failure == nil, "steps": checks, "count": checks.count]
      if let failure { result["failure"] = failure.localizedDescription }
      try json(result).write(
        to: folder.appendingPathComponent("extras.json"), options: .withoutOverwriting)
    }

    func verify(_ ok: Bool, _ stage: String, _ extra: Dict = [:]) throws {
      guard ok else { throw Problem("附加验收未通过 · " + stage) }
      checks.append(extra.merging(["stage": stage, "revision": work.revision]) { $1 })
    }

    func reject(_ stage: String, containing part: String, _ body: () throws -> Void) throws {
      do {
        try body()
      } catch {
        if !error.localizedDescription.contains(part) { throw error }
        try verify(true, stage, ["reason": error.localizedDescription])
        return
      }
      throw Problem("系统接受了应拒绝的操作 · " + stage)
    }

    func edit(_ operation: Dict) throws {
      try work.call("edit", ["revision": work.revision, "ops": [operation]])
    }

    func saveAndReopen(_ filename: String) throws -> URL {
      let url = folder.appendingPathComponent(filename)
      let original = try json(work.call("doc"))
      try work.save(to: url, expected: nil)
      try work.new([:])
      try work.open(url)
      try verify(try json(work.call("doc")) == original, "round-trip", ["file": filename])
      return url
    }

    func remote(_ tool: String, _ args: Dict = [:]) throws -> Dict {
      try work.call("remote", ["client": testClient, "tool": tool, "args": args])
    }

    func pairForPreview() throws -> Dict {
      try work.call("bridge", ["enabled": true])
      let denied = try remote("context")
      try verify(denied["code"] as? String == "PAIRING_REQUIRED", "preview-needs-grant")
      try work.call("allow", ["client": testClient, "mode": "preview"])
      return try remote("context")
    }

    func samples() throws {
      try work.new(["title": "采样区间示意"])
      try edit([
        "op": "node.create", "type": "core.strip", "atMm": [30, 40],
        "params": ["count": 25, "highlight": 12],
      ])
      _ = try saveAndReopen("minimal.scidraw")
      try work.new(["title": "工况预测示意图"])
      let context = try pairForPreview()
      guard
        var request = try? SciDrawStorage.object(
          limited(fixtures.appendingPathComponent("branch-preview.json"))),
        var scope = request["scope"] as? Dict, let board = context["board"] as? Dict,
        let requestID = request["requestId"] as? String
      else { throw Problem("缺少第 7.6 章请求。") }
      request["documentId"] = context["documentId"]
      request["baseRevision"] = context["revision"]
      scope["boardId"] = board["id"]
      scope["selectionVersion"] = context["selectionVersion"]
      request["scope"] = scope
      let pending = try remote("change", request)
      try verify(
        pending["status"] as? String == "pending" && work.revision == 0, "branch-preview",
        ["client": "in-process"])
      let response = try work.call(
        "decide", ["client": testClient, "requestId": requestID, "accept": true])
      let branch = try work.call("doc")
      try verify(
        response["status"] as? String == "committed" && (branch["nodes"] as? [Dict])?.count == 5
          && (branch["edges"] as? [Dict])?.count == 5,
        "branch-approved", ["nodes": 5, "edges": 5])
      try work.call("bridge", ["enabled": false])
      _ = try saveAndReopen("branch.scidraw")
    }

    func geology() throws {
      let package = try limited(fixtures.appendingPathComponent("geology.scidrawpack"))
      let invalid = try limited(fixtures.appendingPathComponent("geology-invalid.scidrawpack"))
      try reject("unexpected-permission", containing: "permissions") {
        try work.store.install(invalid)
      }
      try work.store.install(package)
      try work.refreshPacks()
      try work.new(["title": "地层与采样区间", "width": 156, "height": 48])
      try edit(["op": "template.insert", "type": key + "/sampling"])
      let baseline = try work.call("scene")
      guard let nodes = try work.call("doc")["nodes"] as? [Dict], nodes.count == 2,
        let id = nodes.last?["id"] as? String, let parts = baseline["parts"] as? [Dict]
      else {
        throw Problem("地学模板缺少节点。")
      }
      let cells = parts.filter { $0["id"] as? String == id }
      try verify(
        cells.count == 25 && cells.first?["w"] as? Double == 2.7
          && cells.filter { $0["fill"] as? String == "#215B9C" }.count == 12
          && parts.first?["d"] as? String == "M 34 24 L 56 24", "template-geometry",
        ["total": 25, "highlight": 12, "cellWidthMm": 2.7, "linkLengthMm": 22])
      let url = try saveAndReopen("geology.scidraw")
      try work.store.remove(key)
      try work.refreshPacks()
      try work.new([:])
      try work.open(url)
      let restored = try json(work.call("scene"))
      try verify(
        try json(baseline) == restored && work.store.list().isEmpty, "snapshot-without-plugin",
        ["sceneDigest": SciDrawStorage.digest(restored)])
      let svg = folder.appendingPathComponent("geology.svg")
      try work.export(to: svg, format: "svg", ppi: 600, revision: work.revision)
      try verify(try limited(svg).contains(Data("#B9CCD6".utf8)), "portable-svg")
      let change: Dict = ["op": "node.setParams", "id": id, "patch": ["highlight": 10]]
      try reject("missing-plugin-read-only", containing: "插件") { try edit(change) }
      try edit([
        "op": "node.create", "type": "core.text", "params": ["text": "注释"], "atMm": [65, 5],
      ])
      try work.call("undo")
      try verify(try json(work.call("scene")) == restored, "other-content-editable")
      try work.store.install(package)
      try work.refreshPacks()
      try edit(change)
      guard let edited = try work.call("scene")["parts"] as? [Dict] else { throw Problem("缺少图元。") }
      let editedCells = edited.filter { $0["id"] as? String == id }
      try verify(
        editedCells.count == 25
          && editedCells.firstIndex { $0["fill"] as? String == "#215B9C" } == 15,
        "exact-reinstall-edit", ["highlight": 10, "normal": 15])
      try reject("invalid-count", containing: "共享数") {
        try edit(["op": "node.setParams", "id": id, "patch": ["count": 8]])
      }
      try work.call("undo")
      try verify(try json(work.call("scene")) == restored, "one-step-undo")
    }

    func recovery() throws {
      let support = work.recovery.deletingLastPathComponent()
      let conflict = support.appendingPathComponent("conflict.scidraw")
      try work.new(["title": "保存冲突测试"])
      try work.save(to: conflict, expected: nil)
      try work.open(conflict)
      try edit(["op": "node.create", "type": "core.strip", "atMm": [30, 40]])
      try work.save(to: conflict, expected: work.digest)
      try work.open(conflict)
      try verify(work.revision == 1, "reopen-after-replace")
      guard let id = (try work.call("doc")["nodes"] as? [Dict])?.first?["id"] as? String else {
        throw Problem("恢复样图缺少节点。")
      }
      try edit(["op": "node.setParams", "id": id, "patch": ["highlight": 10]])
      try work.call("select", ["ids": [id]])
      let current = try work.call("doc")
      let scene = try json(work.call("scene"))
      let context = try pairForPreview()
      let request: Dict = [
        "apiVersion": 1, "requestId": "pending-during-restart",
        "documentId": context["documentId"] ?? "", "baseRevision": work.revision,
        "scope": context["scope"] ?? [:], "mode": "preview",
        "ops": [["op": "node.setParams", "id": id, "patch": ["highlight": 9]]],
      ]
      let pending = try remote("change", request)
      try verify(pending["status"] as? String == "pending", "unconfirmed-preview")
      let other = try limited(folder.appendingPathComponent("minimal.scidraw"))
      try other.write(to: conflict, options: .atomic)
      try reject("external-edit-detected", containing: "原件") {
        try work.save(to: conflict, expected: work.digest)
      }
      let intact = try limited(conflict)
      _ = try Project.decode(intact)
      try verify(intact == other && work.dirty, "external-file-unchanged")
      // Simulate a fresh process by loading disk state in a second engine.
      let next = try Workspace(
        root: support, resources: work.web.deletingLastPathComponent(), cli: work.cli)
      try next.recover()
      let state = try next.state()
      let copy = try next.call("doc")
      let matches = try json(next.call("scene")) == scene
      try verify(
        matches && next.revision == work.revision && next.location == nil && next.dirty
          && copy["documentId"] as? String != current["documentId"] as? String
          && (state["access"] as? [Dict])?.isEmpty == true
          && (state["proposals"] as? [Dict])?.isEmpty == true,
        "recover-committed-copy", ["simulation": "fresh-workspace", "highlight": 10])
      try work.call("bridge", ["enabled": false])
      next.clearRecovery()
    }
  }
#endif

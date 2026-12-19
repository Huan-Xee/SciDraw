import AppKit
import SciDrawCore
import UniformTypeIdentifiers
import WebKit

private struct GridPreferences {
  static let key = "SciDraw.GridPreferences"
  static let steps = [0.5, 1, 2, 2.5, 5, 10, 20]
  var rulers = true
  var visible = true
  var snap = false
  var step = 5.0

  var payload: Dict {
    ["rulers": rulers, "visible": visible, "snap": snap, "step": step]
  }

  func applying(_ fields: Dict) -> Self? {
    var next = self
    for (field, value) in fields {
      // WebKit bridges both numbers and booleans to NSNumber, including 1 and true.
      guard let number = value as? NSNumber else { return nil }
      let boolean = CFGetTypeID(number) == CFBooleanGetTypeID()
      switch field {
      case "rulers" where boolean: next.rulers = number.boolValue
      case "visible" where boolean: next.visible = number.boolValue
      case "snap" where boolean: next.snap = number.boolValue
      case "step" where !boolean && Self.steps.contains(number.doubleValue):
        next.step = number.doubleValue
      default: return nil
      }
    }
    return next
  }
}

// Store identifiers only. Missing plug-in entries become available again after reinstallation.
private struct ShapePreferences {
  static let key = "SciDraw.ShapePreferences"
  static let maxFavorites = 200
  static let maxRecent = 32
  var favorites: [String] = []
  var recent: [String] = []
  var payload: [String: [String]] { ["favorites": favorites, "recent": recent] }

  init(_ saved: [String: Any]? = nil) {
    func read(_ field: String, _ count: Int) -> [String] {
      var seen = Set<String>()
      return (saved?[field] as? [String] ?? []).prefix(count).filter {
        !$0.isEmpty && $0.utf16.count <= 200 && seen.insert($0).inserted
      }
    }
    favorites = read("favorites", Self.maxFavorites)
    recent = read("recent", Self.maxRecent)
  }
}

final class Desktop: NSObject, NSApplicationDelegate, NSWindowDelegate, WKScriptMessageHandler,
  WKNavigationDelegate
{
  var window: NSWindow!
  var browser: WKWebView!
  var work: Workspace!
  var ready = false
  var waiting: URL?
  var tests: URL?
  var resources: URL!
  var timer: Timer?
  private static let snapKey = "SciDraw.SmartAlignmentEnabled"
  private var settings: UserDefaults?
  // Integration tests use a named pasteboard and never overwrite the user's clipboard.
  lazy var promptPasteboard: NSPasteboard = settings == nil ? NSPasteboard.withUniqueName() : .general
  private var snapEnabled = true
  private weak var snapMenuItem: NSMenuItem?
  private var gridPrefs = GridPreferences()
  private var shapePrefs = ShapePreferences()
  private var gridToggles: [String: NSMenuItem] = [:]
  private var gridStepItems: [Double: NSMenuItem] = [:]

  func applicationDidFinishLaunching(_ notification: Notification) {
    do {
      let fm = FileManager.default
      let exe = Bundle.main.executableURL!.deletingLastPathComponent()
      var root = try fm.url(
        for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
      ).appendingPathComponent("SciDraw")
      resources = Bundle.main.resourceURL!
      #if DEBUG
        if !fm.fileExists(atPath: resources.appendingPathComponent("Web").path) {
          resources = URL(fileURLWithPath: fm.currentDirectoryPath)
        }
        if CommandLine.arguments.count == 3 && CommandLine.arguments[1] == "--integration" {
          tests = URL(fileURLWithPath: CommandLine.arguments[2], isDirectory: true)
          setenv("SCIDRAW_BRIDGE_INSTANCE", "gui-" + String(UUID().uuidString.prefix(16)), 1)
          root = tests!.appendingPathComponent("Support")
        }
      #endif
      // Integration tests clear their folder marker after startup. Keep their
      // preferences in memory for the entire run, isolated from the user's defaults.
      if tests == nil {
        let defaults = UserDefaults.standard
        defaults.register(defaults: [Self.snapKey: true])
        settings = defaults
        snapEnabled = defaults.bool(forKey: Self.snapKey)
        shapePrefs = ShapePreferences(defaults.dictionary(forKey: ShapePreferences.key))
        if let saved = defaults.dictionary(forKey: GridPreferences.key) {
          gridPrefs = gridPrefs.applying(saved) ?? GridPreferences()
        }
      }
      work = try Workspace(
        root: root, resources: resources, cli: exe.appendingPathComponent("scidraw"))
      menus()
      let config = WKWebViewConfiguration()
      config.userContentController.add(self, name: "host")
      #if DEBUG
        config.userContentController.addUserScript(
          WKUserScript(
            source:
              "window.addEventListener('error',e=>window.webkit.messageHandlers.host.postMessage({jsException:[String(e.message),e.lineno,e.colno,String(e.error?.stack)]}))",
            injectionTime: .atDocumentStart, forMainFrameOnly: true))
        if tests != nil {
          DispatchQueue.main.asyncAfter(deadline: .now() + 10) { [weak self] in
            if self?.ready == false {
              fputs("工作台启动超时。\n", stderr)
              exit(1)
            }
          }
        }
      #endif
      config.websiteDataStore = .nonPersistent()
      config.preferences.javaScriptCanOpenWindowsAutomatically = false
      let maxSize = NSScreen.main?.visibleFrame.size ?? NSSize(width: 1440, height: 900)
      let frame = NSRect(
        x: 0, y: 0, width: min(1440, maxSize.width - 32), height: min(900, maxSize.height - 58))
      browser = WKWebView(frame: frame, configuration: config)
      browser.navigationDelegate = self
      browser.allowsMagnification = false
      window = NSWindow(
        contentRect: frame, styleMask: [.titled, .resizable, .closable, .miniaturizable],
        backing: .buffered, defer: false)
      window.title = "SciDraw 科研绘图"
      window.minSize = NSSize(width: 830, height: 560)
      window.isReleasedWhenClosed = false
      window.delegate = self
      window.contentView = browser
      window.center()
      if fm.fileExists(atPath: work.recovery.path) {
        let raw = try? limited(work.recovery)
        let info = raw.flatMap { try? JSONSerialization.jsonObject(with: $0) as? Dict }
        let title = info?["title"] as? String ?? "未保存工程"
        let r = info?["revision"] as? Int ?? 0
        if alert("发现未保存的图稿", "\(title) · 修订 \(r)\n恢复后会打开独立副本，原工程保持不变。", ["恢复副本", "放弃恢复"]) == 0 {
          try work.recover()
        } else {
          work.clearRecovery()
        }
      }
      if let url = waiting {
        if isPackage(url) { try install(url) }
        else if !work.dirty { try work.open(url) }
      }
      work.notify = { [weak self] event in self?.publish(event) }
      browser.loadFileURL(
        work.web.appendingPathComponent("index.html"), allowingReadAccessTo: work.web)
      window.makeKeyAndOrderFront(nil)
      NSApp.activate(ignoringOtherApps: true)
      timer = Timer.scheduledTimer(withTimeInterval: 30, repeats: true) { [weak self] _ in
        if let self, self.work.active { self.publish("tick") }
      }
    } catch {
      _ = alert("SciDraw 无法启动", error.localizedDescription, ["关闭"])
      exit(1)
    }
  }
  func application(_ sender: NSApplication, openFile filename: String) -> Bool {
    let url = URL(fileURLWithPath: filename)
    if work == nil {
      waiting = url
      return true
    }
    do {
      if isPackage(url) {
        try install(url)
      } else if try canReplace() {
        try work.open(url)
        publish("reset")
      }
      return true
    } catch {
      showError(error)
      return false
    }
  }
  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
    guard work != nil else { return .terminateNow }
    do {
      if try canReplace() {
        work.clearRecovery()
        work.server.stop()
        return .terminateNow
      }
    } catch { showError(error) }
    return .terminateCancel
  }
  func windowShouldClose(_ sender: NSWindow) -> Bool {
    NSApp.terminate(nil)
    return false
  }
  func webView(
    _ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
    decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
  ) {
    let path = navigationAction.request.url?.standardizedFileURL
    let allowed =
      path?.isFileURL == true
      && path?.path == work.web.appendingPathComponent("index.html").standardizedFileURL.path
    if !allowed { fputs("拒绝加载其他页面。\n", stderr) }
    decisionHandler(allowed ? .allow : .cancel)
  }
  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    if !ready {
      webView.evaluateJavaScript("typeof window.receive") { value, err in
        if (value as? String) == "function" {
          if !self.ready { try? self.execute(["action": "ready"]) }
        } else {
          fputs("工作台未载入 \(String(describing:value)) / \(String(describing:err))\n", stderr)
          if self.tests != nil { exit(1) }
          self.showError(Problem("请检查应用中的 Web 资源。"))
        }
      }
    }
  }
  func webView(
    _ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!,
    withError error: Error
  ) {
    fputs("WebView: \(error)\n", stderr)
    if tests != nil { exit(1) }
    showError(error)
  }
  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
    ready = false
    _ = try? work.call("busy")
    webView.reload()
  }
  func emit(_ name: String, _ data: Any) {
    guard ready else { return }
    browser.callAsyncJavaScript(
      "window.receive(eventName, payload)", arguments: ["eventName": name, "payload": data],
      in: nil, in: .page
    ) { result in
      if case .failure(let e) = result { fputs("WebKit: \(e)\n", stderr) }
    }
  }
  func publish(_ event: String? = nil) {
    do {
      var s = try work.state()
      s["snapEnabled"] = snapEnabled
      s["gridPrefs"] = gridPrefs.payload
      s["shapePrefs"] = shapePrefs.payload
      let title = (s["doc"] as? Dict)?["title"] as? String ?? "未命名图稿"
      window.title = title + "  —  SciDraw"
      window.isDocumentEdited = work.dirty
      window.representedURL = work.location
      emit(event ?? "state", s)
    } catch { showError(error) }
  }
  private func setSnap(_ enabled: Bool) {
    snapEnabled = enabled
    settings?.set(enabled, forKey: Self.snapKey)
    snapMenuItem?.state = enabled ? .on : .off
    emit("snapSetting", enabled)
  }

  @objc private func toggleSnap(_ sender: NSMenuItem) {
    setSnap(!snapEnabled)
  }

  private func refreshGridMenu() {
    let values = gridPrefs.payload
    for (field, item) in gridToggles {
      item.state = values[field] as? Bool == true ? .on : .off
    }
    for (step, item) in gridStepItems {
      item.state = step == gridPrefs.step ? .on : .off
    }
  }

  private func setGridPrefs(_ fields: Dict) {
    guard !fields.isEmpty, let next = gridPrefs.applying(fields) else { return }
    gridPrefs = next
    settings?.set(next.payload, forKey: GridPreferences.key)
    refreshGridMenu()
    emit("gridSetting", next.payload)
  }

  @objc private func changeGrid(_ sender: NSMenuItem) {
    if let field = sender.representedObject as? String, let value = gridPrefs.payload[field] as? Bool {
      setGridPrefs([field: !value])
    } else if let step = sender.representedObject as? Double {
      setGridPrefs(["step": step])
    }
  }

  func alert(_ title: String, _ detail: String, _ buttons: [String]) -> Int {
    let a = NSAlert()
    a.messageText = title
    a.informativeText = detail
    for b in buttons { a.addButton(withTitle: b) }
    return a.runModal().rawValue - NSApplication.ModalResponse.alertFirstButtonReturn.rawValue
  }
  func showError(_ error: Error) {
    #if DEBUG
      fputs("SciDraw: \(error.localizedDescription)\n", stderr)
    #endif
    if ready {
      emit("error", error.localizedDescription)
    } else {
      _ = alert("未能完成操作", error.localizedDescription, ["好"])
    }
  }
  func canReplace() throws -> Bool {
    guard work.dirty else { return true }
    switch alert("保存对当前工程的修改？", "关闭前可保存为可继续编辑的 .scidraw 工程。", ["保存", "取消", "不保存"]) {
    case 0: return try save(false)
    case 2: return true
    default: return false
    }
  }
  func isPackage(_ url: URL) -> Bool {
    ["scidrawpack", "sfigpack"].contains(url.pathExtension.lowercased())
  }
  func choose(_ ext: String) -> URL? {
    let panel = NSOpenPanel()
    panel.canChooseDirectories = false
    let legacy = ext == "scidrawpack" ? "sfigpack" : "sfig"
    panel.allowedContentTypes = [ext, legacy].compactMap { UTType(filenameExtension: $0) }
    return panel.runModal() == .OK ? panel.url : nil
  }
  func destination(_ ext: String) throws -> URL? {
    let panel = NSSavePanel()
    let title = try work.call("doc")["title"] as? String ?? "Figure"
    panel.nameFieldStringValue =
      title.replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: ":", with: "-") + "."
      + ext
    panel.allowedContentTypes = [UTType(filenameExtension: ext) ?? .data]
    panel.isExtensionHidden = false
    return panel.runModal() == .OK ? panel.url : nil
  }
  func existing(_ url: URL) throws -> String? {
    if !FileManager.default.fileExists(atPath: url.path) { return nil }
    return SciDrawStorage.digest(try limited(url))
  }
  @discardableResult func save(_ copy: Bool) throws -> Bool {
    if !copy, let url = work.location, url.pathExtension.lowercased() != "sfig" {
      try work.save(to: url, expected: work.digest)
    } else {
      guard let url = try destination("scidraw") else { return false }
      try work.save(to: url, expected: url == work.location ? work.digest : existing(url))
    }
    publish()
    emit("toast", "已保存 " + (work.location?.lastPathComponent ?? ""))
    return true
  }
  func examplePack(paper: Bool) -> URL {
    let name = paper ? "paper-demo.scidrawpack" : "geology.scidrawpack"
    #if DEBUG
      let dev = resources.appendingPathComponent("resources/examples").appendingPathComponent(name)
      if FileManager.default.fileExists(atPath: dev.path) { return dev }
    #endif
    return resources.appendingPathComponent(name)
  }
  func install(_ bundled: Bool, paper: Bool) throws {
    guard let url = bundled ? examplePack(paper: paper) : choose("scidrawpack") else { return }
    try install(url)
  }
  func install(_ url: URL) throws {
    let data = try limited(url)
    let p = try work.store.inspect(data)
    let name = p["name"] as? String ?? ""
    let key = p["key"] as? String ?? ""
    let items = (p["contributes"] as? [Dict] ?? []).compactMap { $0["label"] as? String }.joined(
      separator: "、")
    let info =
      "\(key)\n作者自述  \(p["author"] ?? "") · \(p["license"] ?? "")\n\(items)\n\n\(url.lastPathComponent) · \(data.count) 字节\n来源未验证，无额外权限。允许快照、分享和导出。"
    if alert("安装「\(name)」？", info, ["安装", "取消"]) == 0 {
      try work.store.install(data)
      try work.refreshPacks()
      publish("installed")
      emit("toast", "已安装 " + name)
    }
  }
  func execute(_ a: Dict) throws {
    let action = a["action"] as? String ?? ""
    switch action {
    case "ready":
      ready = true
      publish("reset")
      #if DEBUG
        if let tests { runTests(tests) }
      #endif
    case "new":
      if try canReplace() {
        try work.new(a)
        publish("reset")
      }
    case "open":
      if let url = choose("scidraw"), try canReplace() {
        try work.open(url)
        publish("reset")
      }
    case "save", "saveAs": try save(action == "saveAs")
    case "snap":
      if let enabled = a["enabled"] as? Bool { setSnap(enabled) }
    case "gridPrefs":
      setGridPrefs(a.filter { $0.key != "action" })
    case "favorite":
      guard let type = a["type"] as? String, !type.isEmpty, type.utf16.count <= 200 else { return }
      if let index = shapePrefs.favorites.firstIndex(of: type) {
        shapePrefs.favorites.remove(at: index)
      } else {
        guard shapePrefs.favorites.count < ShapePreferences.maxFavorites else {
          emit("toast", "最多收藏 \(ShapePreferences.maxFavorites) 项，请先取消部分收藏")
          return
        }
        shapePrefs.favorites.insert(type, at: 0)
      }
      settings?.set(shapePrefs.payload, forKey: ShapePreferences.key)
      emit("shapePrefs", shapePrefs.payload)
    case "install": try install(a["demo"] as? Bool ?? false, paper: a["paper"] as? Bool ?? false)
    case "remove":
      guard let key = a["key"] as? String else { return }
      if alert("卸载插件？", key + "\n已有实例保留图形快照，可随时重新安装原版本。", ["取消", "卸载"]) == 1 {
        try work.store.remove(key)
        try work.refreshPacks()
        publish()
      }
    case "bridge":
      try work.bridge(a["enabled"] as? Bool ?? false)
      publish()
    case "doctor":
      let path = work.cli
      DispatchQueue.global().async { [weak self] in
        let process = Process()
        let pipe = Pipe()
        process.executableURL = path
        process.arguments = ["doctor", "--json"]
        process.standardOutput = pipe
        var ok = false
        do {
          try process.run()
          process.waitUntilExit()
          ok = process.terminationStatus == 0
        } catch {}
        let message = ok ? "本机桥接可达，未读取图纸" : "连接未启用，请先打开本机桥接"
        DispatchQueue.main.async { [weak self] in self?.emit("toast", message) }
      }
    case "copyPaperPrompt":
      guard let prompt = a["text"] as? String, !prompt.isEmpty, prompt.utf8.count <= 65_536 else {
        throw Problem("提示词为空或超出长度限制")
      }
      promptPasteboard.clearContents()
      guard promptPasteboard.setString(prompt, forType: .string) else {
        throw Problem("复制失败，请展开提示词后手动复制")
      }
      emit("toast", "已复制完整提示词，可与论文一起发给 AI")
    case "copy":
      let config = try jsonString([
        "mcpServers": ["scidraw": ["command": work.cli.path, "args": ["mcp", "--stdio"]]]
      ])
      NSPasteboard.general.clearContents()
      NSPasteboard.general.setString(config, forType: .string)
      emit("toast", "已复制 MCP 配置")
    case "check":
      let scene = try work.call("scene")
      emit(
        "checks",
        [
          "issues": FigureRenderer.check(scene: scene), "revision": work.revision,
          "export": a["export"] as? Bool ?? false,
        ])
    case "export":
      let fmt = a["format"] as? String ?? "pdf"
      let ppi = a["ppi"] as? Int ?? 600
      guard ["pdf", "svg", "png"].contains(fmt), let rev = a["revision"] as? Int,
        let url = try destination(fmt)
      else { return }
      try work.export(to: url, format: fmt, ppi: ppi, expected: existing(url), revision: rev)
      emit("exported", url.lastPathComponent)
    case "busy": try work.call(action, a)
    case "select", "edit", "undo", "redo", "allow", "deny", "decide":
      try work.call(action, a)
      // A rejected drop, an undo or a batch edit must not update the recent palette.
      if action == "edit", let ops = a["ops"] as? [Dict], ops.count == 1,
        let op = ops.first, let kind = op["op"] as? String,
        kind == "node.create" || kind == "template.insert",
        let type = op["type"] as? String, shapePrefs.recent.first != type
      {
        shapePrefs.recent.removeAll { $0 == type }
        shapePrefs.recent.insert(type, at: 0)
        if shapePrefs.recent.count > ShapePreferences.maxRecent { shapePrefs.recent.removeLast() }
        settings?.set(shapePrefs.payload, forKey: ShapePreferences.key)
      }
      publish()
    default: break
    }
  }
  func userContentController(
    _ userContentController: WKUserContentController, didReceive message: WKScriptMessage
  ) {
    guard message.frameInfo.isMainFrame, message.webView === browser, let a = message.body as? Dict
    else { return }
    #if DEBUG
      if let issue = a["jsException"] {
        fputs("WebKit: \(issue)\n", stderr)
        return
      }
    #endif
    do { try execute(a) } catch {
      publish()
      showError(error)
    }
  }
  @objc func menuItem(_ sender: NSMenuItem) {
    guard let cmd = sender.representedObject as? String else { return }
    emit("command", cmd)
  }
  func menus() {
    let bar = NSMenu()
    func sub(_ title: String) -> NSMenu {
      let item = NSMenuItem()
      bar.addItem(item)
      let m = NSMenu(title: title)
      item.submenu = m
      return m
    }
    func add(_ menu: NSMenu, _ title: String, _ key: String, _ action: String) {
      let m = menu.addItem(
        withTitle: title, action: #selector(menuItem(_:)), keyEquivalent: key.lowercased())
      if key != key.lowercased() { m.keyEquivalentModifierMask = [.command, .shift] }
      m.representedObject = action
      m.target = self
    }
    let app = sub("SciDraw")
    app.addItem(
      withTitle: "关于 SciDraw", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)),
      keyEquivalent: "")
    app.addItem(.separator())
    app.addItem(withTitle: "隐藏 SciDraw", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
    app.addItem(
      withTitle: "退出 SciDraw", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
    let file = sub("文件")
    add(file, "新建…", "n", "new")
    add(file, "打开…", "o", "open")
    add(file, "保存", "s", "save")
    add(file, "另存为…", "S", "saveAs")
    add(file, "导出…", "E", "export")
    file.addItem(
      withTitle: "关闭窗口", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
    let edit = sub("编辑")
    add(edit, "撤销", "z", "undo")
    add(edit, "重做", "Z", "redo")
    edit.addItem(.separator())
    for (label, key, sel) in [
      ("剪切", "x", "cut:"), ("复制", "c", "copy:"), ("粘贴", "v", "paste:"), ("全选", "a", "selectAll:"),
    ] {
      edit.addItem(withTitle: label, action: NSSelectorFromString(sel), keyEquivalent: key)
    }
    add(edit, "复制对象", "d", "duplicate")
    let insert = sub("插入")
    for (name, cmd) in [
      ("文字", "text"), ("公式", "math"), ("矩形", "shape"), ("采样带", "strip"), ("连线", "connect"),
    ] { add(insert, name, "", cmd) }
    let view = sub("视图")
    add(view, "适合窗口", "0", "fit")
    add(view, "放大", "=", "plus")
    add(view, "缩小", "-", "minus")
    view.addItem(.separator())
    let snap = view.addItem(
      withTitle: "智能对齐", action: #selector(toggleSnap(_:)), keyEquivalent: ";")
    snap.keyEquivalentModifierMask = [.command]
    snap.target = self
    snap.state = snapEnabled ? .on : .off
    snapMenuItem = snap
    for (field, title, key) in [
      ("rulers", "显示标尺", "r"), ("visible", "显示网格", "'"), ("snap", "网格对齐", "'"),
    ] {
      let item = view.addItem(withTitle: title, action: #selector(changeGrid(_:)), keyEquivalent: key)
      item.keyEquivalentModifierMask = field == "snap" ? [.option, .command] : [.command]
      item.target = self
      item.representedObject = field
      gridToggles[field] = item
    }
    let spacing = NSMenu(title: "网格间距")
    view.addItem(withTitle: spacing.title, action: nil, keyEquivalent: "").submenu = spacing
    for step in GridPreferences.steps {
      let item = spacing.addItem(
        withTitle: String(format: "%g mm", step), action: #selector(changeGrid(_:)), keyEquivalent: "")
      item.target = self
      item.representedObject = step
      gridStepItems[step] = item
    }
    refreshGridMenu()
    view.addItem(.separator())
    add(view, "查找组件", "k", "find")
    add(view, "检查图稿", "", "check")
    let pack = sub("插件")
    add(pack, "管理本地插件…", "", "plugins")
    add(pack, "外部 Agent…", "", "agent")
    let win = sub("窗口")
    win.addItem(
      withTitle: "最小化", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
    NSApp.windowsMenu = win
    let help = sub("帮助")
    add(help, "快捷键和入门", "", "help")
    NSApp.mainMenu = bar
  }
}

let application = NSApplication.shared
let delegate = Desktop()
application.setActivationPolicy(.regular)
application.delegate = delegate
application.run()

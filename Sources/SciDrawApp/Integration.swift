#if DEBUG
  import AppKit
  import WebKit
  import Darwin
  import SciDrawCore

  extension Desktop {
    func runTests(_ folder: URL) {
      // Executed only by a dedicated debug invocation. A WebKit reload must
      // never launch a second driver or authorize a second set of clients.
      guard tests == folder, CommandLine.arguments.count == 3,
        CommandLine.arguments[1] == "--integration",
        URL(fileURLWithPath: CommandLine.arguments[2]).standardizedFileURL.path
          == folder.standardizedFileURL.path
      else { return }
      tests = nil
      Task { @MainActor in
        let driver = WindowCheck(self, folder)
        do {
          try await driver.run()
          try self.testExtras(folder)
          try driver.finish(nil)
          print("GUI, CLI, MCP: PASS \(folder.path)")
          exit(0)
        } catch {
          try? driver.finish(error)
          fputs("GUI: \(error.localizedDescription) \(error)\n", stderr)
          exit(1)
        }
      }
    }
  }

  /// UI integration driver for a synthetic, fresh --integration workspace.
  /// No debug commands are added to the desktop's production message handler.
  @MainActor private final class WindowCheck {
    let app: Desktop
    let folder: URL
    let client = Process()
    var web: WKWebView { app.browser }
    var work: Workspace { app.work }
    var marks = [Dict]()
    var start = Date()
    var strip = ""

    init(_ app: Desktop, _ folder: URL) {
      self.app = app
      self.folder = folder
    }

    func file(_ name: String) -> URL { folder.appendingPathComponent(name) }
    func exists(_ name: String) -> Bool { FileManager.default.fileExists(atPath: file(name).path) }
    func signal(_ name: String) throws {
      try Data().write(to: file(name), options: .withoutOverwriting)
    }

    func finish(_ error: Error?) throws {
      work.server.stop()
      if client.isRunning { client.terminate() }
      var result: Dict = ["passed": error == nil, "steps": marks]
      if let error { result["failure"] = error.localizedDescription }
      try json(result).write(to: file("gui.json"), options: .withoutOverwriting)
    }

    func mark(_ stage: String, _ extra: Dict = [:]) {
      var info = extra
      info["stage"] = stage
      info["elapsedMs"] = Int(Date().timeIntervalSince(start) * 1000)
      info["revision"] = work.revision
      marks.append(info)
      fputs("GUI \(stage)  r\(work.revision)\n", stderr)
    }

    func expect(_ condition: Bool, _ title: String) throws {
      if !condition { throw Problem(title) }
    }

    func wait(_ stage: String, timeout: TimeInterval = 15, _ condition: () async throws -> Bool)
      async throws
    {
      let deadline = Date().addingTimeInterval(timeout)
      while try await !condition() {
        if exists("client-failed") { throw Problem("外部客户端失败。请检查 client.json。") }
        if Date() >= deadline { throw Problem("等待超时 \(stage)") }
        try await Task.sleep(nanoseconds: 40_000_000)
      }
    }

    func script(_ body: String) async throws {
      _ = try await web.evaluateJavaScript("(()=>{ \(body)\n return true; })()")
    }

    func waitDOM(_ expr: String) async throws {
      try await wait(expr) {
        try await self.web.evaluateJavaScript("Boolean(\(expr))") as? Bool == true
      }
    }

    func closePopup() async throws {
      try await script(
        """
        for(const modal of document.querySelectorAll('dialog[open]')) modal.close()
        """)
    }

    func viewport(_ width: Int, _ height: Int, save: Bool = true, remaining: Int = 2) async throws {
      let size = NSSize(width: width, height: height)
      app.window.setContentSize(size)
      app.window.center()
      app.window.layoutIfNeeded()
      // Keep the test WebView at the requested logical size even if AppKit
      // clips the outer frame to a smaller display.
      if web.frame.size != size {
        web.setFrameSize(size)
      }
      try await waitDOM("innerWidth === \(width) && innerHeight === \(height)")
      app.emit("command", "fit")
      try await waitDOM(
        """
        document.querySelector('#canvas').getBoundingClientRect().width>300 &&
        document.querySelectorAll('#canvas rect[fill="#215B9C"]').length>=12
        """)
      try await Task.sleep(nanoseconds: 550_000_000)
      guard save else { return }
      let config = WKSnapshotConfiguration()
      config.afterScreenUpdates = true
      config.rect = web.bounds
      let image = try await web.takeSnapshot(configuration: config)
      guard
        let bitmap = NSBitmapImageRep(
          bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height,
          bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
          colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0),
        let graphics = NSGraphicsContext(bitmapImageRep: bitmap)
      else { throw Problem("无法分配预览图") }
      NSGraphicsContext.saveGraphicsState()
      NSGraphicsContext.current = graphics
      graphics.imageInterpolation = .high
      image.draw(in: NSRect(origin: .zero, size: size), from: .zero, operation: .copy, fraction: 1)
      NSGraphicsContext.restoreGraphicsState()
      // Check the actual pixels too. During window animation a WebKit capture
      // can return only the chrome and omit the composited SVG layer.
      var samplePixels = 0
      for x in stride(from: width / 3, to: width * 2 / 3, by: 4) {
        for y in stride(from: height / 2 - 20, to: height / 2 + 20, by: 4) {
          if let c = bitmap.colorAt(x: x, y: y), c.blueComponent > 0.48, c.blueComponent < 0.77,
            c.redComponent < 0.26, c.greenComponent > 0.20
          {
            samplePixels += 1
          }
        }
      }
      if samplePixels < 12 {
        guard remaining > 0 else { throw Problem("未在工作台截图中检测到采样色块") }
        try await viewport(width, height, remaining: remaining - 1)
        return
      }
      guard let png = bitmap.representation(using: .png, properties: [:]) else {
        throw Problem("工作台快照失败")
      }
      try png.write(to: file("gui-\(width).png"), options: .withoutOverwriting)
      mark(
        "viewport",
        ["width": width, "height": height, "bytes": png.count, "samplePixels": samplePixels])
    }

    func stripState(_ n: Int, _ revision: Int) async throws {
      try await waitDOM(
        """
        window.snapshot?.doc.revision === \(revision) &&
        window.snapshot.doc.nodes.some(v=>v.id==='\(strip)'&&v.params.count===25&&v.params.highlight===\(n)) &&
        Number(document.querySelector('[data-field="highlight"]')?.value) === \(n)
        """)
      try expect(work.revision == revision, "文档与 WebView 修订不一致")
    }

    func undo(_ revision: Int) async throws {
      try await waitDOM("document.querySelector('[data-action=\"undo\"]:not(:disabled)')")
      try await script("document.querySelector('[data-action=\"undo\"]').click()")
      try await stripState(12, revision)
      mark("gui-undo", ["highlight": 12])
    }

    func gesture(_ selector: String, dy: Int = 0) async throws {
      let q = try jsonString(["selector": selector])
      try await script(
        """
            const element = document.querySelector((\(q)).selector)
            if(!element) throw Error("找不到画布对象")
            const rect = element.getBoundingClientRect()
            const x = rect.left+rect.width/2, y = rect.top+rect.height/2
            function send(target,type,offset) {
                target.dispatchEvent(new PointerEvent(type,{bubbles:true,cancelable:true,button:0,
                    pointerId:1,pointerType:'mouse',isPrimary:true,buttons:type==='pointerup'?0:1,
                    clientX:x,clientY:y+offset,view:window}))
            }
            send(element,'pointerdown',0)
            if(\(dy)) {
                if(!drag) throw Error("拖动未启动")
                send(window,'pointermove',\(dy))
                if(!drag?.ops) throw Error("未产生折点 "+JSON.stringify(drag))
            }
            send(window,'pointerup',\(dy))
        """)
    }

    func manual() async throws {
      try await waitDOM(
        "window.snapshot?.doc.revision === 0 && document.querySelector('#canvas .edge')")
      let nodes = try work.call("doc")["nodes"] as? [Dict] ?? []
      guard
        let id = nodes.first(where: { $0["type"] as? String == "core.strip" })?["id"] as? String,
        UUID(uuidString: id) != nil
      else { throw Problem("未找到合成采样带") }
      strip = id
      for (w, h) in [(1440, 900), (1280, 800), (900, 620)] { try await viewport(w, h) }
      try await viewport(1280, 800, save: false)
      try await script("window.post('select',{ids:[]})")
      try await waitDOM("snapshot.selected.length === 0")
      try await gesture("#canvas [data-id=\"\(strip)\"]")
      try await waitDOM("snapshot.selected[0] === '\(strip)'")
      try await stripState(12, 0)
      try await script(
        """
            const field = document.querySelector('[data-field="highlight"]')
            field.focus()
            field.value = '10'
            field.dispatchEvent(new Event('change',{bubbles:true}))
            field.blur()
        """)
      try await stripState(10, 1)
      mark("gui-change", ["highlight": 10])
      try await undo(2)
    }

    func startClient() async throws {
      try await script("window.post('bridge',{enabled:true})")
      try await waitDOM("window.snapshot.enabled")
      try expect(work.active, "桌面桥接未启动")
      let source = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()
      let test = source.appendingPathComponent("Tests/client.py")
      try expect(FileManager.default.fileExists(atPath: test.path), "找不到 Tests/client.py")
      client.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
      client.arguments = ["-I", test.path, work.cli.path, folder.path]
      var env = ProcessInfo.processInfo.environment
      env["SCIDRAW_TEST_MINIMIZED"] = "1"
      client.environment = env
      try client.run()
    }

    func pair(_ kind: String) async throws {
      var name = ""
      try await wait("配对 " + kind, timeout: 45) {
        guard self.client.isRunning else { throw Problem("测试客户端意外退出") }
        let pending = try self.work.state()["pending"] as? [String] ?? []
        if let first = pending.first {
          name = first
          return true
        }
        return false
      }
      let pieces = name.split(separator: "-")
      guard pieces.count == 3, pieces[0] == kind, let pid = pid_t(pieces[1]) else {
        throw Problem("未知请求来源")
      }
      if kind == "CLI" {
        try expect(pid == client.processIdentifier, "拒绝非测试 CLI 的连接")
      } else {
        var info = proc_bsdinfo()
        let size = Int32(MemoryLayout<proc_bsdinfo>.size)
        try expect(
          proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &info, size) == size
            && info.pbi_ppid == UInt32(client.processIdentifier), "拒绝非测试 MCP 的连接")
      }
      let target = try jsonString(["client": name, "mode": "apply"])
      try await waitDOM("window.snapshot.pending.includes((\(target)).client)")
      try await script("window.post('allow',\(target))")
      try await waitDOM(
        "window.snapshot.access.some(a=>a.client===(\(target)).client&&a.mode==='apply')")
      try await closePopup()
      mark("paired-" + kind)
    }

    func handoff() async throws {
      try await startClient()
      try await pair("CLI")
      try await wait("cli-ok", timeout: 45) { self.exists("cli-ok") }
      try await stripState(10, 3)
      mark("cli-change", ["highlight": 10])
      try await undo(4)
      try signal("gui-undo")
      try await pair("MCP")
      try await wait("mcp-ready", timeout: 45) { self.exists("mcp-ready") }
      app.window.miniaturize(nil)
      try await wait("窗口最小化") { self.app.window.isMiniaturized }
      try signal("mcp-go")
      try await wait("mcp-ok", timeout: 45) { self.exists("mcp-ok") }
      try expect(app.window.isMiniaturized && work.revision == 5, "最小化期间未完成修改")
      mark("mcp-change", ["miniaturized": true])
      app.window.deminiaturize(nil)
      try await wait("窗口还原") { !self.app.window.isMiniaturized }
      try await stripState(10, 5)
      try await gesture("#canvas .edge", dy: 30)
      try await waitDOM("snapshot.doc.revision===6 && snapshot.doc.edges[0].points.length>0")
      mark("gui-waypoint")
      try signal("gui-move")
      try await wait("done", timeout: 45) { self.exists("done") && !self.client.isRunning }
      try expect(client.terminationStatus == 0 && work.revision == 6, "旧请求未被拒绝")
      mark("revision-conflict")
      try work.bridge(false)
      app.publish()
    }

    func reopen() async throws {
      let original = try work.call("doc")
      let url = file("handoff.scidraw")
      try work.save(to: url, expected: nil)
      try work.new([:])
      app.publish("reset")
      try await waitDOM("snapshot.doc.nodes.length===0")
      try work.open(url)
      app.publish("reset")
      try await waitDOM("snapshot.doc.revision===6 && snapshot.doc.edges[0].points.length>0")
      try expect(try json(original) == json(work.call("doc")), "重开后图形参数或引用改变")
      mark("reopen")
      for format in ["svg", "pdf", "png"] {
        let output = file("handoff." + format)
        try work.export(to: output, format: format, ppi: 600, revision: 6)
        mark("export-" + format, ["bytes": try limited(output).count])
      }
    }

    func captureOverlay(_ filename: String) async throws {
      try await Task.sleep(nanoseconds: 220_000_000)
      let config = WKSnapshotConfiguration()
      config.afterScreenUpdates = true
      config.rect = web.bounds
      let shot = try await web.takeSnapshot(configuration: config)
      guard let tiff = shot.tiffRepresentation,
        let png = NSBitmapImageRep(data: tiff)?.representation(using: .png, properties: [:])
      else { throw Problem("工作台截图失败 \(filename)") }
      try png.write(to: file(filename), options: .withoutOverwriting)
    }

    /// Drag the third rectangle to three screen pixels beyond a known anchor.
    /// Read the displayed scale, leaving the production snap math out of the test.
    func snapDrag(
      _ name: String, x: Double = 62, y: Double = 37, snap: Bool, option: Bool = false,
      spacing: Bool = false, grid: Bool = false
    ) async throws {
      let revision = work.revision
      let original = try json(work.call("scene"))
      let gesture = """
        const node = snapshot.doc.nodes[2], f = node.frameMm
        const svg = document.querySelector('#canvas').getBoundingClientRect()
        const scale = svg.width / snapshot.doc.boards[0].widthMm
        const mouse = {bubbles:true, cancelable:true, pointerType:'mouse', pointerId:1,
                       view:window, isPrimary:true, button:0, altKey:\(option)}
        function send(target, type, x, y, bias) {
          target.dispatchEvent(new PointerEvent(type, {...mouse, buttons:type==='pointerup'?0:1,
            clientX:svg.left+(x+f.w/2)*scale+bias, clientY:svg.top+(y+f.h/2)*scale+bias}))
        }
        """
      try await script(
        gesture + """

          const shape = document.querySelector('#canvas g[data-id="' + node.id + '"]')
          send(shape,'pointerdown',f.x,f.y,0)
          send(window,'pointermove',(f.x+\(x))/2,(f.y+\(y))/2,0)
          send(window,'pointermove',\(x),\(y),3)
          """)
      let guides = "document.querySelector('#snap-guides')"
      let marker = "document.querySelector('#grid-marker')"
      try await waitDOM("Boolean(\(guides)) === \(snap) && Boolean(\(marker)) === \(grid)")
      try expect(
        work.revision == revision && (try json(work.call("scene"))) == original,
        "拖动预览污染了文档或导出图元")
      if spacing {
        try await waitDOM("document.querySelector('#snap-guides [data-gap]')")
        try await captureOverlay("gui-snap.png")
      }
      try await script(gesture + "\nsend(window,'pointerup',\(x),\(y),3)")
      try await waitDOM("snapshot.doc.revision === \(revision+1) && !\(guides) && !\(marker)")
      let committed = try await web.evaluateJavaScript(
        """
        (() => {
          const {x,y} = snapshot.doc.nodes[2].frameMm
          const scale = document.querySelector('#canvas').getBoundingClientRect().width / snapshot.doc.boards[0].widthMm
          return {x, y, dx: (x-\(x))*scale, dy: (y-\(y))*scale}
        })()
        """)
      guard let result = committed as? [String: Double], let xMm = result["x"],
        let yMm = result["y"], let dx = result["dx"],
        let dy = result["dy"]
      else { throw Problem("未能读取拖动结果") }
      if snap || grid {
        try expect(dx == 0 && (!(spacing || grid) || dy == 0), "\(name) 未对齐 \(result)")
      } else {
        // WebKit may quantize each pointer coordinate independently to a CSS pixel.
        try expect(abs(dx - 3) < 1.1 && abs(dy - 3) < 1.1, "\(name) 未按鼠标自由移动 \(result)")
      }
      mark(name, ["xMm": xMm, "yMm": yMm, "guides": snap, "grid": grid, "option": option])
      try await script("document.querySelector('button[data-action=undo]').click()")
      try await waitDOM("snapshot.doc.revision === \(revision+2)")
      try expect(try json(work.call("scene")) == original, "\(name) 未能一步撤销")
    }

    func alignment() async throws {
      try work.new(["title": "自动对齐 · 等间距"])
      app.publish("reset")
      let toggle = "document.querySelector('button[data-action=snap]')"
      let checked = "\(toggle)?.getAttribute('aria-checked')"
      try await waitDOM(
        "snapshot.doc.revision===0 && snapshot.doc.nodes.length===0 && \(checked)==='true'")
      try await script(
        """
        window.post('edit',{revision:0,label:'插入三个矩形',
          ops:[[18,37],[106,37],[42,65]].map(atMm=>({op:'node.create',type:'core.shape',atMm}))})
        """)
      try await waitDOM("snapshot.doc.revision===1 && snapshot.doc.nodes.length===3")
      try await script("window.post('select',{ids:[snapshot.doc.nodes[2].id]})")
      try await waitDOM(
        "snapshot.selected.length===1 && snapshot.selected[0]===snapshot.doc.nodes[2].id")
      try await script("\(toggle).click()")
      try await waitDOM("\(checked)==='false'")
      try expect(work.revision == 1, "关闭自动对齐不应写入工程")
      try await snapDrag("snap-off", snap: false)
      try await waitDOM("\(checked)==='false'")
      try await script("\(toggle).click()")
      try await waitDOM("\(checked)==='true'")
      try expect(work.revision == 3, "开启自动对齐不应写入工程")
      try await snapDrag("snap-option", snap: false, option: true)
      // The two reference rectangles end at x=42 and start at x=106.
      // A 24 mm rectangle at x=62 leaves identical 20 mm gaps.
      try await snapDrag("snap-equal-spacing", snap: true, spacing: true)
      // Different widths distinguish aligning left edges from aligning centres.
      let next = work.revision + 1
      try await script(
        """
        window.post('edit',{revision:snapshot.doc.revision,label:'改变矩形尺寸',
          ops:[{op:'node.resize',id:snapshot.doc.nodes[2].id,patch:{w:18,h:10}}]})
        """)
      try await waitDOM("snapshot.doc.revision===\(next)")
      try await snapDrag("snap-edge", x: 18, y: 68, snap: true)
      try await snapDrag("snap-center", x: 21, y: 68, snap: true)
    }

    func rulers() async throws {
      let aligned = """
        (() => {
          const ruler = document.querySelector('#desk #ruler-x')
          const zero = ruler?.querySelector('text[data-mm="0"]')
          const vertical = document.querySelector('#desk #ruler-y text[data-mm="0"]')
          if (!zero?.hasAttribute('x')) return false
          const origin = ruler.getBoundingClientRect().left + Number(zero.getAttribute('x'))
          const page = document.querySelector('#canvas').getBoundingClientRect()
          return Math.abs(origin - page.left) < 1 && Math.abs(vertical?.getScreenCTM()?.f - page.top) < 1
        })()
        """
      let canvas = "document.querySelector('#canvas').getBoundingClientRect()"
      try await waitDOM(aligned)
      guard let width = try await web.evaluateJavaScript("\(canvas).width") as? Double else {
        throw Problem("未能读取画板宽度")
      }
      app.emit("command", "minus")
      try await waitDOM("\(canvas).width < \(width * 0.95) && \(aligned)")
      guard let left = try await web.evaluateJavaScript("\(canvas).left") as? Double else {
        throw Problem("未能读取画板原点")
      }
      try await script(
        """
        document.querySelector('#desk').dispatchEvent(new WheelEvent('wheel',
          {bubbles:true,cancelable:true,deltaX:-17,deltaY:-9}))
        """)
      try await waitDOM("Math.abs(\(canvas).left - \(left + 17)) < 1 && \(aligned)")
      app.emit("command", "fit")
      try await waitDOM("Math.abs(\(canvas).width - \(width)) < 1 && \(aligned)")
      mark("rulers-zoom-pan")
    }

    func grid() async throws {
      let smart = "document.querySelector('button[data-action=snap]')"
      let checked = "\(smart)?.getAttribute('aria-checked')"
      let toggle = "document.querySelector('button[data-action=gridSnap]')"
      let settings = "document.querySelector('button[data-action=gridSettings]')"
      let popover = "document.querySelector('#grid-popover')?.getClientRects().length"
      func preferences(
        smartOn: Bool, snap: Bool, rulers: Bool = true, visible: Bool = true, step: Double = 5
      ) async throws {
        try await waitDOM(
          """
          (() => {
            const p = snapshot.gridPrefs
            const shown = (selector, enabled) => {
              const el = document.querySelector(selector)
              return el && el.hasAttribute('hidden') !== enabled && Boolean(el.getClientRects().length) === enabled
            }
            return p?.snap === \(snap) && p.step === \(step) && p.visible === \(visible) && p.rulers === \(rulers) &&
              \(checked) === '\(smartOn)' && \(toggle)?.getAttribute('aria-checked') === '\(snap)' &&
              shown('#desk #ruler-x', \(rulers)) && shown('#desk #ruler-y', \(rulers)) &&
              shown('#board #paper-grid', \(visible))
          })()
          """)
      }
      func setStep(_ value: Double) async throws {
        try await script(
          """
          const field = document.querySelector('#grid-popover #grid-step')
          field.value = String(\(value))
          field.dispatchEvent(new Event('change', {bubbles:true}))
          """)
      }
      let revision = work.revision
      try await preferences(smartOn: true, snap: false)
      try await rulers()
      try await script("\(toggle).click()")
      try await preferences(smartOn: true, snap: true)
      try expect(work.revision == revision, "缩放、平移与对齐开关不应写入工程")
      // The first rectangle's left edge at 18 mm takes precedence over the
      // nearest grid line at 20 mm. The independent Y axis falls back to 70 mm.
      try await snapDrag("grid-smart", x: 18, y: 70, snap: true, grid: true)
      try await script("\(smart).click()")
      try await preferences(smartOn: false, snap: true)
      try await snapDrag("grid-5mm", x: 65, y: 35, snap: false, grid: true)
      try await snapDrag("grid-option", x: 65, y: 35, snap: false, option: true)
      let beforeResize = work.revision
      let scene = try json(work.call("scene"))
      // The rectangle spans (42,65) to (60,75). Keep the first corner fixed.
      try await gesture("#canvas [data-resize='11']", dy: 23)
      try await waitDOM(
        """
        snapshot.doc.revision === \(beforeResize+1) && !document.querySelector('#grid-marker') &&
        (({x,y,w,h})=>x===42 && y===65 && w===18 && y+h===80)(snapshot.doc.nodes[2].frameMm)
        """)
      try await script("document.querySelector('button[data-action=undo]').click()")
      try await waitDOM("snapshot.doc.revision === \(beforeResize+2)")
      try expect(try json(work.call("scene")) == scene, "尺寸吸附未能一步撤销")
      mark("grid-resize")

      let beforeSettings = work.revision
      try await script("\(settings).click()")
      try await waitDOM(
        """
        \(popover) && document.querySelector('#grid-popover #rulers-visible')?.checked &&
        document.querySelector('#grid-popover #grid-visible')?.checked &&
        document.querySelector('#grid-step')?.value === '5' &&
        Array.from(document.querySelectorAll('#grid-step option'), o=>Number(o.value)).join() === '0.5,1,2,2.5,5,10,20'
        """)
      try await script("document.querySelector('#rulers-visible').click()")
      try await preferences(smartOn: false, snap: true, rulers: false)
      try await script("document.querySelector('#grid-visible').click()")
      try await preferences(smartOn: false, snap: true, rulers: false, visible: false)
      try await setStep(2.5)
      try await preferences(smartOn: false, snap: true, rulers: false, visible: false, step: 2.5)
      try await script("\(settings).click()")
      try await waitDOM("!(\(popover))")
      try expect(work.revision == beforeSettings, "修改网格和标尺显示及间距不应写入工程")
      try await snapDrag("grid-hidden-2.5mm", x: 62.5, y: 37.5, snap: false, grid: true)
      try await script("\(toggle).click()")
      try await preferences(smartOn: false, snap: false, rulers: false, visible: false, step: 2.5)
      try await snapDrag("grid-off", x: 65, y: 35, snap: false)

      try await script("\(settings).click()")
      try await waitDOM(popover)
      try await setStep(5)
      try await preferences(smartOn: false, snap: false, rulers: false, visible: false)
      try await script("document.querySelector('#rulers-visible').click()")
      try await preferences(smartOn: false, snap: false, visible: false)
      try await script("document.querySelector('#grid-visible').click()")
      try await preferences(smartOn: false, snap: false)
      try await script("\(settings).click()")
      try await script("\(smart).click()")
      try await preferences(smartOn: true, snap: false)
      try expect(work.revision == revision + 12, "六次拖动和撤销应只产生十二次修订")

      try work.open(file("handoff.scidraw"))
      app.publish("reset")
      try await waitDOM(
        "snapshot.doc.revision===6 && !snapshot.dirty && !snapshot.enabled && \(checked)==='true' && !document.querySelector('dialog[open]')"
      )
      try await script("window.post('select',{ids:['\(strip)']})")
      try await stripState(10, 6)
      try await script("\(toggle).click()")
      try await preferences(smartOn: true, snap: true)
      try await script("\(settings).click()")
      try await waitDOM(
        """
        \(popover) && snapshot.selected[0] === '\(strip)' &&
        document.querySelectorAll('#canvas g[data-id="\(strip)"] rect[fill="#215B9C"]').length === 10
        """)
      try await captureOverlay("gui-grid.png")
      try await script("\(settings).click()")
      try await script("\(toggle).click()")
      try await preferences(smartOn: true, snap: false)
      try expect(!work.active && !work.dirty && work.revision == 6, "未恢复接力工程")
      mark("grid-settings")
    }


    func newLibrary() async throws {
      try work.new(["title": "组件库 · 图形与模板"])
      app.publish("reset")
      try await waitDOM("snapshot.doc.nodes.length===0 && ShapeLibrary.items.length>=11192 && document.querySelector('#query')")
      let shape = "core.lib-diamond"
      try await script("""
        const search=document.querySelector('#query')
        search.value='菱形'
        search.dispatchEvent(new Event('input',{bubbles:true}))
        """)
      try await waitDOM("document.querySelector('[data-tile=\"\(shape)\"] svg path')")
      try await script("document.querySelector('[data-favorite=\"\(shape)\"]').click()")
      try await waitDOM("snapshot.shapePrefs.favorites.includes('\(shape)')")
      try await script("document.querySelector('[data-action=favorites]').click()")
      try await waitDOM("document.querySelectorAll('#tiles [data-tile]').length===1")
      try await script("document.querySelector('[data-tile=\"\(shape)\"]').click()")
      try await waitDOM("""
        snapshot.doc.nodes[0]?.type==='\(shape)' && snapshot.shapePrefs.recent.includes('\(shape)') &&
        document.querySelector('#canvas [data-id] path') && document.querySelector('[data-field=title]')
        """)
      try await script("""
        const title=document.querySelector('[data-field=title]')
        title.value='评估'
        title.dispatchEvent(new Event('change',{bubbles:true}))
        """)
      try await waitDOM("snapshot.doc.nodes[0].params.title==='评估'")
      try await script("""
        const el=document.querySelector('#library-group')
        el.value='电气与电子'
        el.dispatchEvent(new Event('change',{bubbles:true}))
        """)
      try await waitDOM("document.querySelector('#tiles [data-tile] svg path') && !document.querySelector('#library-source').hidden")
      try await script("document.querySelector('[data-action=libNext]').click()")
      try await waitDOM("document.querySelector('#library-page').value==='2'")
      try await script("""
        const el=document.querySelector('#library-source')
        el.value='电气 · 电阻'
        el.dispatchEvent(new Event('change',{bubbles:true}))
        """)
      try await waitDOM("document.querySelector('#library-source').value==='电气 · 电阻' && document.querySelector('#tiles [data-tile] svg path')")
      try await script("document.querySelector('#tiles [data-tile]').click()")
      try await waitDOM("snapshot.doc.nodes.length===2 && snapshot.doc.nodes[1].type.startsWith('core.lib-d-')")
      let before = try json(work.call("scene"))
      let url = file("library.scidraw")
      try work.save(to: url, expected: nil)
      try work.new([:])
      try work.open(url)
      try expect(try json(work.call("scene")) == before, "内置图形跨工程保存不一致")
      for format in ["pdf", "svg", "png"] {
        try work.export(to: file("library." + format), format: format, ppi: 300, revision: work.revision)
      }
      mark("library-search-insert-export")
      try await script("""
        const el=document.querySelector('#library-group')
        el.value=''
        el.dispatchEvent(new Event('change',{bubbles:true}))
        """)
      try work.open(file("handoff.scidraw"))
      app.publish("reset")
      try await waitDOM("snapshot.doc.revision===6 && !snapshot.dirty")
    }

    func paperPrompt() async throws {
      try await script("document.querySelector('[data-action=plugins]').click()")
      try await waitDOM("document.querySelector('#paper-prompt')?.textContent===PaperPrompt && PaperPrompt.includes('checksums.json')")
      try await script("""
        const field=document.querySelector('#paper-figures')
        field.value='图 2b、图 4'
        field.dispatchEvent(new Event('input',{bubbles:true}))
        document.querySelector('#paper-preview').open=true
        document.querySelector('[data-action=copyPaperPrompt]').click()
        """)
      try await waitDOM("document.querySelector('#problem')?.textContent.includes('已复制完整提示词')")
      let saved = app.promptPasteboard.string(forType: .string)
      let shown = try await web.evaluateJavaScript("document.querySelector('#paper-prompt').textContent") as? String
      try expect(saved == shown && saved?.contains("图 2b、图 4")==true && saved?.contains(".scidrawpack")==true,
        "提示词与复制内容不一致")
      app.promptPasteboard.releaseGlobally()
      try await captureOverlay("gui-prompt.png")
      try await waitDOM("""
        document.querySelector('#problem').classList.contains('positive') &&
        document.querySelector('dialog [data-action=install]').getBoundingClientRect().bottom <=
        document.querySelector('dialog').getBoundingClientRect().bottom
        """)
      try await closePopup()
      let demo = app.examplePack(paper: true)
      let pack = "org.example.paper@1.0.1"
      try work.store.install(limited(demo))
      try work.refreshPacks()
      try work.new(["title": "论文模板示例"])
      app.publish("installed")
      try await waitDOM("snapshot.catalog.some(c=>c.type==='\(pack)/sampling')")
      try await script("""
        const field=document.querySelector('#query')
        field.value='\(pack)/sampling'
        field.dispatchEvent(new Event('input',{bubbles:true}))
        """)
      try await waitDOM("document.querySelector('[data-tile=\"\(pack)/sampling\"]')")
      try await script("document.querySelector('[data-tile=\"\(pack)/sampling\"]').click()")
      try await waitDOM("snapshot.doc.nodes.length===2 && snapshot.doc.edges.length===1 && snapshot.doc.nodes[1].params.highlight===4")
      let original = try json(work.call("scene"))
      let project = file("paper-template.scidraw")
      try work.save(to: project, expected: nil)
      try work.store.remove(pack)
      try work.refreshPacks()
      try work.open(project)
      try expect(try json(work.call("scene"))==original, "提示词示例模板快照有误")
      try work.export(to: file("paper-template.svg"), format: "svg", ppi: 300, revision: work.revision)
      try work.open(file("handoff.scidraw"))
      app.publish("reset")
      mark("paper-prompt-copy-and-template", ["characters":saved?.count ?? 0])
    }



    // Exercise both multi-layer assets and the editable native symbols in one
    // reusable document. Keep the original aspect ratio of every specimen.
    func gallery() async throws {
      try work.new(["title": "图形选集", "width": 166, "height": 106])
      app.publish("reset")
      try await waitDOM("snapshot.doc.nodes.length===0 && snapshot.doc.title==='图形选集'")
      try await script("""
        const groups=[
          ['神经网络',['dense','conv-stack','tensor','attention','autoencoder','residual'],['全连接层','卷积特征图','张量','注意力矩阵','自编码器','残差连接']],
          ['实验与信号',['flask','molecule','dna','sine','pulse','spectrum'],['锥形瓶','分子结构','DNA','正弦波','方波','频谱示意']],
          ['网络设备',['d-ace1830b9e154ebc','d-ec106925e5b3d4e5','d-353e4042c43ca293','d-5da600bfba952f2c','d-7825b9f947978719','d-bb2424f0d93ea392'],['笔记本','路由器','交换机','防火墙','服务器','监控']],
          ['云服务',['d-9bb95a2ccf31badb','d-f876c511074d2b5d','d-dad3fe43207b78b2','d-9541f2f3e864965b','d-3967c3f85311b22b','d-780dbb830d97b86e'],['EC2','Lambda','Athena','Cloud SQL','BigQuery','Pod']]
        ]
        const ops=[]
        function place(type,x,y,w,h,params,style){
          const bind='$v'+ops.length
          ops.push({op:'node.create',type,atMm:[x,y],params,bind},
                   {op:'node.resize',id:bind,patch:{w,h}})
          if(style)ops.push({op:'style.patch',id:bind,patch:style})
        }
        place('core.text',6,4,36,7,{text:'科研绘图组件选集'},{size:12,weight:600})
        place('core.text',113,5,46,5,{text:'SciDraw    /    Shape Library'},{size:8,ink:'#546D91'})
        groups.forEach(([title,ids,labels],j)=>{
          const y=14+j*22.5
          place('core.shape',7,y,152,.18,{shape:'rect'},{fill:'#DCE4EF',accent:'#DCE4EF'})
          place('core.text',5,y+7,26,6,{text:title},{size:8.5,weight:600,ink:'#215B9C'})
          ids.forEach((id,k)=>{
            const type='core.lib-'+id, c=ShapeLibrary.get(type)
            const ratio=Math.min(14/c.sizeMm[0],11/c.sizeMm[1])
            const w=c.sizeMm[0]*ratio,h=c.sizeMm[1]*ratio,x=41+k*21.5
            place(type,x-w/2,y+8.8-h/2,w,h,{},j===1?{accent:'#207D74'}:null)
            place('core.text',x-10,y+15,20,5,{text:labels[k]},{size:7.5})
          })
        })
        window.post('edit',{ops,revision:0,label:'排布组件选集'})
        """)
      try await waitDOM("snapshot.doc.revision===1 && snapshot.doc.nodes.length===58")
      try await script("window.post('select',{ids:[]}); window.post('gridPrefs',{visible:false})")
      try await waitDOM("!snapshot.gridPrefs.visible && !snapshot.selected.length")
      let url=file("gallery.scidraw")
      try work.save(to: url, expected: nil)
      try work.open(url)
      app.publish()
      try work.export(to:file("gallery.png"),format:"png",ppi:300,revision:1)
      try work.export(to:file("gallery.pdf"),format:"pdf",ppi:300,revision:1)
      try await script("""
        const filter=document.querySelector('#query')
        filter.value=''
        filter.dispatchEvent(new Event('input',{bubbles:true}))
        const el=document.querySelector('#library-group')
        el.value='科研'
        el.dispatchEvent(new Event('change',{bubbles:true}))
        """)
      try await waitDOM("document.querySelector('#tiles [data-tile] svg path') && snapshot.dirty===false")
      try await waitDOM("""
        document.querySelector('[data-action=recent]').getBoundingClientRect().right <
        document.querySelector('#left').getBoundingClientRect().right
        """)
      try await captureOverlay("gui-library.png")
      try await script("window.post('gridPrefs',{visible:true})")
      try work.open(file("handoff.scidraw"))
      app.publish("reset")
      try await waitDOM("snapshot.doc.revision===6 && snapshot.gridPrefs.visible")
      mark("library-gallery")
    }


    func run() async throws {
      let instance = ProcessInfo.processInfo.environment["SCIDRAW_BRIDGE_INSTANCE"] ?? ""
      try expect(
        !instance.isEmpty && !work.active && !work.dirty && work.location == nil
          && work.recovery.deletingLastPathComponent().standardizedFileURL.path
            == file("Support").standardizedFileURL.path,
        "需要独立的测试实例、合成画板和测试目录")
      try await manual()
      try await handoff()
      try await reopen()
      try await alignment()
      try await grid()
      try await newLibrary()
      try await paperPrompt()
      try await gallery()
    }
  }
#endif

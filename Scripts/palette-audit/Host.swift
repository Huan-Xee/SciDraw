import AppKit
import WebKit

private let app = NSApplication.shared
private let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
private let page = root.appendingPathComponent("page")
private let index = page.appendingPathComponent("audit.html")

private final class AuditHost: NSObject, WKScriptMessageHandler, WKNavigationDelegate {
    private var receivedEntries = false

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        decisionHandler(action.request.url == index ? .allow : .cancel)
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.frameInfo.isMainFrame, let data = message.body as? String else { exit(2) }
        if message.name == "error" {
            fputs(String(data.prefix(2000)) + "\n", stderr)
            exit(2)
        }
        let expected = receivedEntries ? "rendered" : "entries"
        guard expected == message.name else { exit(2) }
        do {
            try Data(data.utf8).write(to: root.appendingPathComponent(expected + ".json"),
                                       options: .withoutOverwriting)
        } catch {
            fputs(error.localizedDescription + "\n", stderr)
            exit(2)
        }
        if receivedEntries { exit(0) }
        receivedEntries = true
    }
}

private let host = AuditHost()
private let config = WKWebViewConfiguration()
config.websiteDataStore = .nonPersistent()
for name in ["entries", "rendered", "error"] {
    config.userContentController.add(host, name: name)
}
private let web = WKWebView(frame: CGRect(x: 0, y: 0, width: 1000, height: 900), configuration: config)
web.navigationDelegate = host
web.loadFileURL(index, allowingReadAccessTo: page)
DispatchQueue.main.asyncAfter(deadline: .now() + 180) { fputs("Audit timed out\n", stderr); exit(2) }
app.run()

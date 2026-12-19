import Foundation
import XCTest
@testable import SciDrawCore

final class BridgeTests: XCTestCase {
    private typealias Object = [String: Any]
    private var root: URL {
        URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    }

    private func request(_ section: String) throws -> Object {
        let doc = try String(contentsOf: root.appendingPathComponent("科研绘图软件开发说明书.md"), encoding:.utf8)
        let start = try XCTUnwrap(doc.range(of:"### " + section + " "))
        let fence = String(repeating:"\u{60}",count:3)
        let json = try XCTUnwrap(doc[start.upperBound...].range(of:fence + "json\n"))
        let end = try XCTUnwrap(doc[json.upperBound...].range(of:"\n" + fence))
        return try BridgeContract.parse(Data(doc[json.upperBound..<end.lowerBound].utf8))
    }

    func testContract() throws {
        let contract = try Data(contentsOf:root.appendingPathComponent("packages/contracts/change.schema.json"))
        let installed = try BridgeContract.parse(contract)
        let current = try XCTUnwrap(BridgeContract.schema("change"))
        XCTAssertEqual(current as NSDictionary, installed as NSDictionary)
        let sample = try request("7.3")
        XCTAssertNil(BridgeContract.invalid("change",sample))
        XCTAssertNil(BridgeContract.invalid("change",try request("7.6")))
        var invalid = sample
        invalid["baseRevision"] = false
        XCTAssertNotNil(BridgeContract.invalid("change",invalid))
        invalid = sample
        invalid["scope"] = ["boardId":"b1","edgePolicy":"incident-routes","nodeIds":["n12"]] as Object
        XCTAssertNotNil(BridgeContract.invalid("change",invalid))
        invalid["scope"] = ["boardId":"b1","edgePolicy":"incident-routes","nodeIds":[],"edgeIds":["e1"]] as Object
        XCTAssertNotNil(BridgeContract.invalid("change",invalid))
        invalid = sample
        invalid["ops"] = Array(repeating:["op":"node.setText","id":"n12","text":"x"],count:201)
        XCTAssertNotNil(BridgeContract.invalid("change",invalid))
        invalid["ops"] = [["op":"node.move","id":"n12","atMm":[1,2],"lock":false] as Object]
        XCTAssertNotNil(BridgeContract.invalid("change",invalid))
        XCTAssertNotNil(BridgeContract.invalid("catalog",["query":String(repeating:"a",count:1_048_577)]))
        XCTAssertNotNil(BridgeContract.invalid("shell",[:]))
        XCTAssertThrowsError(try BridgeContract.parse(Data(#"{"x":{"id":1,"\u0069d":2}}"#.utf8)))
        XCTAssertThrowsError(try BridgeContract.parse(Data(#"{"x":1e400}"#.utf8)))
        XCTAssertNoThrow(try BridgeContract.parse(Data(#"{"x":[{"id":"} \""},{"id":"{"}]}"#.utf8)))
    }

    private struct Output {
        var exitCode: Int32
        var lines: [Object]
        var first: Object { lines.first ?? [:] }
        var client: String { first["client"] as? String ?? "" }
    }

    /// Run the actual CLI on another thread while the main queue services its socket.
    private func launch(_ cli: URL, _ instance: String, _ args: [String], input: [Object] = []) async throws -> Output {
        try await Task.detached {
            let process = Process()
            var env = ProcessInfo.processInfo.environment
            env["SCIDRAW_BRIDGE_INSTANCE"] = instance
            process.environment = env
            process.executableURL = cli
            process.arguments = args
            let out = Pipe(), stdin = Pipe()
            process.standardOutput = out
            process.standardInput = stdin
            try process.run()
            for packet in input {
                let data = try JSONSerialization.data(withJSONObject: packet)
                try stdin.fileHandleForWriting.write(contentsOf:data + Data([10]))
            }
            try stdin.fileHandleForWriting.close()
            let output = out.fileHandleForReading.readDataToEndOfFile()
            process.waitUntilExit()
            let replies = try output.split(separator:10).map { try BridgeContract.parse(Data($0)) }
            return Output(exitCode:process.terminationStatus,lines:replies)
        }.value
    }

    @MainActor
    func testLocalCLIAndMCP() async throws {
        let cli = Bundle(for:Self.self).bundleURL.deletingLastPathComponent().appendingPathComponent("scidraw")
        XCTAssertTrue(FileManager.default.isExecutableFile(atPath:cli.path), "需要先 swift build --product scidraw")
        let instance = "test-" + String(UUID().uuidString.prefix(12))
        let server = BridgeServer(instance:instance,executable:cli)
        defer { server.stop() }
        var calls: [String] = []
        let handler: BridgeServer.Handler = { client, tool, args in
            XCTAssertTrue(Thread.isMainThread)
            calls.append(tool)
            if tool == "changes" {
                XCTAssertEqual(args["documentId"] as? String,"doc-7")
                XCTAssertEqual(args["since"] as? Int,41)
                return BridgeContract.reject("REVISION_CONFLICT","版本已改变")
            }
            return ["status":"ok","client":client,"tool":tool,"args":args]
        }
        try server.start(handler)
        let other = BridgeServer(instance:instance,executable:cli)
        XCTAssertThrowsError(try other.start(handler))
        let first = try await launch(cli,instance,["context","--json"])
        XCTAssertEqual(first.exitCode,0,"\(first.first)")
        XCTAssertTrue(first.client.hasPrefix("CLI-"))
        let sample = try request("7.3")
        let second = try await launch(cli,instance,["change","--stdin","--json"],input:[sample])
        XCTAssertEqual(first.client,second.client)
        XCTAssertEqual(second.first["args"] as? NSDictionary,sample as NSDictionary)
        let failed = try await launch(cli,instance,["changes","--document","doc-7","--since","41"])
        XCTAssertEqual(failed.exitCode,4)

        func mcp() async throws -> [Object] {
            let packets: [Object] = [
                ["jsonrpc":"2.0","id":0,"method":"initialize",
                 "params":["protocolVersion":BridgeContract.protocolVersion,"capabilities":Object(),
                           "clientInfo":["name":"bridge-test","version":"1"]] as Object],
                ["jsonrpc":"2.0","method":"notifications/initialized"],
                ["jsonrpc":"2.0","id":1,"method":"tools/list"],
                ["jsonrpc":"2.0","id":2,"method":"tools/call","params":["name":"scidraw_context"]],
                ["jsonrpc":"2.0","id":3,"method":"tools/call","params":["name":"scidraw_change","arguments":sample] as Object],
                ["jsonrpc":"2.0","id":4,"method":"tools/call",
                 "params":["name":"scidraw_changes","arguments":["since":41,"documentId":"doc-7"] as Object] as Object]
            ]
            let result = try await launch(cli,instance,["mcp","--stdio"],input:packets)
            XCTAssertEqual(result.exitCode,0)
            let replies = result.lines.compactMap { $0["result"] as? Object }
            XCTAssertEqual(replies.count,5)
            XCTAssertEqual(replies.first?["protocolVersion"] as? String,BridgeContract.protocolVersion)
            XCTAssertEqual((replies.dropFirst().first?["tools"] as? [Object])?.count,BridgeContract.tools.count)
            XCTAssertEqual(replies.last?["isError"] as? Bool,true)
            return replies.compactMap { $0["structuredContent"] as? Object }
        }
        let client1 = try await mcp(), client2 = try await mcp()
        let firstMCP = try XCTUnwrap(client1.first?["client"] as? String)
        XCTAssertTrue(firstMCP.hasPrefix("MCP-"))
        XCTAssertEqual(firstMCP,client1.dropFirst().first?["client"] as? String)
        XCTAssertEqual(client1.dropFirst().first?["args"] as? NSDictionary,sample as NSDictionary)
        XCTAssertNotEqual(firstMCP,client2.first?["client"] as? String)
        XCTAssertEqual(calls,Array(repeating:["context","change","changes"],count:3).flatMap { $0 })

        server.stop()
        let disconnected = try await launch(cli,instance,["doctor"])
        XCTAssertEqual(disconnected.exitCode,6)
        try server.start(handler)
        let fresh = try await launch(cli,instance,["context"])
        XCTAssertNotEqual(first.client,fresh.client)
        server.stop()
        let unrelated = BridgeServer(instance:instance,executable:cli.appendingPathExtension("unknown"))
        try unrelated.start(handler)
        defer { unrelated.stop() }
        let denied = try await launch(cli,instance,["context"])
        XCTAssertEqual(denied.exitCode,6)
        XCTAssertEqual(calls.count,10)
    }
}

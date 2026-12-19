import Foundation
import XCTest
@testable import SciDrawCore

final class StorageTests: XCTestCase {
    private let fixture = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("resources/examples")
    private let folder = FileManager.default.temporaryDirectory.appendingPathComponent("scidraw-\(UUID().uuidString)")
    private let key = "org.example.geology@1.0.0"
    private let expectedDigest = "b8594ffbbc1487f43571c8757ef88bc5c5f82547a714f792f22e4ebf9e438352"
    private var store: PluginStore { PluginStore(directory: folder.appendingPathComponent("Plugins")) }
    private var demo: Data {
        get throws { try Data(contentsOf: fixture.appendingPathComponent("geology.scidrawpack")) }
    }
    private typealias Object = [String: Any]

    override func setUpWithError() throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false)
    }

    override func tearDownWithError() throws {
        try FileManager.default.removeItem(at: folder)
    }

    func testReferencePackAndCleanGeometry() throws {
        let raw = try demo
        let files = try SciDrawStorage.unpack(raw)
        XCTAssertEqual(files.count, 5)
        for (name, bytes) in files {
            XCTAssertEqual(bytes, try Data(contentsOf: fixture.appendingPathComponent("geology/" + name)))
        }
        XCTAssertTrue(store.list().isEmpty)
        let pack = try store.inspect(raw)
        XCTAssertTrue(store.list().isEmpty)
        XCTAssertEqual(pack["digest"] as? String, expectedDigest)
        XCTAssertEqual(pack["key"] as? String, key)
        let entries = try XCTUnwrap(pack["contributes"] as? [Object])
        XCTAssertEqual(entries.compactMap { $0["kind"] as? String }, ["illustration", "component", "template"])
        let drawing = try XCTUnwrap(entries[0]["definition"] as? Object)
        let parts = try XCTUnwrap(drawing["parts"] as? [Object])
        XCTAssertEqual(parts.count, 4)
        XCTAssertEqual(parts[0]["kind"] as? String, "rect")
        XCTAssertEqual(parts[0]["w"] as? Double, 17.5)
        XCTAssertEqual(parts[0]["sw"] as? Double, 0.3)
        XCTAssertEqual(parts[1]["kind"] as? String, "path")
        XCTAssertEqual(parts[1]["fill"] as? String, "#B9CCD6")
        XCTAssertEqual(parts[3]["d"] as? String, "M2 3 L6 3 M9 4 L14 4 M3 19 L8 19 M11 21 L16 21")
        XCTAssertTrue(JSONSerialization.isValidJSONObject(pack))
    }

    func testRepackAndPortablePaths() throws {
        var items = try SciDrawStorage.unpack(demo)
        let repack = try SciDrawStorage.pack(items)
        XCTAssertEqual(try store.inspect(repack)["digest"] as? String, expectedDigest)
        XCTAssertEqual(repack, try SciDrawStorage.pack(items))
        items = ["document.json": Data("{}".utf8), "styles.json": Data(),
                 "resources.lock.json": Data("[]".utf8),
                 "snapshots/AF002D1E-357B-4A1F.json": Data(repeating: 111, count: 100_000)]
        XCTAssertEqual(try SciDrawStorage.unpack(SciDrawStorage.pack(items)), items)
        for path in ["../../tmp/x", "/outside", "a\\b", "C:x", "a//file", "./a", "x/", "a\0b", "../alt",
                     "a/b/c/d/e/f/g/h/i/j", String(repeating: "x", count: 161),
                     "checksums.json", "CHECKSUMS.JSON"] {
            XCTAssertThrowsError(try SciDrawStorage.pack([path: Data()]), path)
        }
        XCTAssertThrowsError(try SciDrawStorage.pack(["a": Data(), "A": Data()]))
        XCTAssertThrowsError(try SciDrawStorage.pack(["x": try demo]))
        XCTAssertThrowsError(try SciDrawStorage.pack(["large": Data(count: 8 * 1_024 * 1_024 + 1)]))
        XCTAssertThrowsError(try SciDrawStorage.unpack(Data(count: 32 * 1_024 * 1_024 + 1)))
    }

    func testCorruptHeadersPayloadAndIntegrityMap() throws {
        let sample = try demo
        for end in [0, 1, 22, 32, sample.count - 1] {
            XCTAssertThrowsError(try SciDrawStorage.unpack(sample.prefix(end)))
        }
        let central = try XCTUnwrap(sample.range(of: Data([0x50, 0x4b, 1, 2]))).lowerBound
        for (offset, bit) in [(0, 1), (6, 1), (14, 1), (22, 1), (30, 1), (50, 1),
                              (central + 8, 1), (central + 41, 0x20), (central + 45, 0xff),
                              (sample.count - 3, 0xff)] {
            var broken = sample
            broken[offset] ^= UInt8(bit)
            XCTAssertThrowsError(try SciDrawStorage.unpack(broken), "byte \(offset)")
        }
        // File names are replaced in both headers, without damaging the CRC.
        let packed = try SciDrawStorage.pack(["one": Data(), "two": Data()])
        for alias in ["one", "ONE", "../"] {
            let changed = rename("two", to: alias, in: packed)
            XCTAssertThrowsError(try SciDrawStorage.unpack(changed))
        }
        let changed = rename("two", to: "xxx", in: packed)
        XCTAssertThrowsError(try SciDrawStorage.unpack(changed)) { err in
            XCTAssertTrue(err.localizedDescription.contains("checksums"))
        }
        // Keep local and central size fields consistent while forging a lower output limit.
        var tooSmall = sample
        tooSmall[22] &-= 1
        tooSmall[central + 24] &-= 1
        XCTAssertThrowsError(try SciDrawStorage.unpack(tooSmall))
    }

    private func rename(_ before: String, to after: String, in data: Data) -> Data {
        var result = data
        for mode in [Data.SearchOptions(), .backwards] {
            if let range = result.range(of: Data(before.utf8), options: mode) {
                result.replaceSubrange(range, with: after.utf8)
            }
        }
        return result
    }

    func testInstallMultipleVersionsReinstallAndRemoval() throws {
        let original = try demo
        try store.install(original)
        try store.install(SciDrawStorage.pack(SciDrawStorage.unpack(original)))
        XCTAssertEqual(store.list().count, 1)
        let conflict = try edited("manifest.json", "地学插图示例", "新包名")
        XCTAssertThrowsError(try store.install(conflict))
        XCTAssertEqual(store.list().first?["digest"] as? String, expectedDigest)
        let newer = try edited("manifest.json", "1.0.0", "1.0.1")
        try store.install(newer)
        XCTAssertEqual(store.list().count, 2)
        XCTAssertThrowsError(try store.remove("../x"))
        try store.remove(key)
        XCTAssertEqual(store.list().first?["key"] as? String, "org.example.geology@1.0.1")
        try store.install(original)
        XCTAssertEqual(store.list().first?["digest"] as? String, expectedDigest)
        try store.remove("org.example.geology@1.0.1")
        try store.remove(key)
        XCTAssertEqual(store.list().count, 0)
    }

    private func edited(_ path: String, _ before: String, _ after: String) throws -> Data {
        var files = try SciDrawStorage.unpack(demo)
        let source = String(decoding: try XCTUnwrap(files[path]), as: UTF8.self)
        let altered = source.replacingOccurrences(of: before, with: after)
        XCTAssertNotEqual(source, altered)
        files[path] = Data(altered.utf8)
        return try SciDrawStorage.pack(files)
    }

    func testInvalidResourceDoesNotMutateRegistry() throws {
        let invalid = try Data(contentsOf: fixture.appendingPathComponent("geology-invalid.scidrawpack"))
        XCTAssertNoThrow(try SciDrawStorage.unpack(invalid))
        XCTAssertThrowsError(try store.install(invalid)) { err in
            XCTAssertTrue(err.localizedDescription.contains("permissions"))
        }
        // A failed second install must not be mistaken for ID collision.
        try store.install(demo)
        let m = "manifest.json", c = "components/sample-strip.json", t = "templates/sampling.json"
        let svg = "icons/strata.svg"
        let variants = [
            (m, "org.example.geology", "core.reserved"), (m, "1.0.0", "1.0.0-beta"),
            (m, "0.1.0", "1.1.0"), (m, "\"export\": true", "\"export\": 1"),
            (m, "\"apiVersion\": 1", "\"apiVersion\": false"),
            (m, "\"apiVersion\": 1", "\"apiVersion\": 1, \"apiVersio\\u006e\": 1"),
            (m, "strata.svg", "missing.svg"), (m, "[1, 0.5]", "[2, 0.5]"),
            (c, "\"default\": 12", "\"default\": 26"), (c, "\"max\": 100", "\"max\": 5000"),
            (c, "\"default\": 25", "\"default\": 1.2"), (c, "\"gapRatio\": 0.1", "\"gapRatio\": 1"),
            (c, "repeatX", "script"), (t, "self:sample-strip", "self:sampling"),
            (t, "self:strata", "other:rock"), (t, "\"rock\", \"out\"", "\"rock\", \"in\""),
            (t, "\"highlight\": 12", "\"highlight\": 26"), (t, "[16, 12]", "[155, 12]"),
            (svg, "<svg", "<!DOCTYPE svg><svg"), (svg, "<rect", "<rect onclick=\"x\""),
            (svg, "M0.4", "M900"), (svg, "<path", "<foreignObject"), (svg, "M2 3", "C2 3"),
            (svg, "M2 3 H6", "M2 3 Q4 1 6 3"), (svg, "M2 3 H6", "M2 3 C3 1 5 1 6 3"),
            (svg, "#F3F4F4", "url(https://example.invalid)"), (svg, "</svg>", "<script/></svg>")
        ]
        for (path, before, after) in variants {
            let bad = try edited(path, before, after)
            XCTAssertThrowsError(try store.inspect(bad), "\(path): \(after)")
        }
        XCTAssertEqual(store.list().first?["digest"] as? String, expectedDigest)
        XCTAssertEqual(store.list().count, 1)
    }

    func testProjectObjectDecodingAndDuplicateKeys() throws {
        let doc = try Data(contentsOf: fixture.appendingPathComponent("document.json"))
        let decoded = try SciDrawStorage.object(doc)
        XCTAssertEqual(decoded["documentId"] as? String, "doc-7")
        XCTAssertEqual(decoded["title"] as? String, "采样区间示意")
        let valid = #"{"a":[{"b":1},{"b":2}],"quoted":"\"x\":\"x\""}"#
        XCTAssertNoThrow(try SciDrawStorage.object(Data(valid.utf8)))
        let cases = [
            #"{"revision":41,"revision":42}"#,
            #"{"doc":{"title":"abc","tit\u006ce":"abc"}}"#,
            #"{"a":"broken}"#, "[]", "null", "{",
            #"{"x":"# + String(repeating: "[", count: 24) + String(repeating: "]", count: 24) + "}"
        ]
        for input in cases {
            XCTAssertThrowsError(try SciDrawStorage.object(Data(input.utf8)), input)
        }
        XCTAssertThrowsError(try SciDrawStorage.object(Data([0xfe, 0xff, 0x00, 0x7b, 0x00, 0x7d])))
    }

    func testProjectKeepsPortablePartsAfterUninstall() throws {
        try store.install(demo)
        let manifest = try XCTUnwrap(store.list().first)
        let contributions = try XCTUnwrap(manifest["contributes"] as? [Object])
        let rock = try XCTUnwrap(contributions.first)
        let parsed = try XCTUnwrap(rock["definition"] as? Object)
        var snapshot = manifest.filter { ["rights", "license", "author", "digest"].contains($0.key) }
        snapshot["ports"] = rock["ports"]
        snapshot["parts"] = parsed["parts"]
        let fileName = "snapshots/rock.json"
        let zip = try SciDrawStorage.pack([fileName: JSONSerialization.data(withJSONObject: snapshot)])
        let url = folder.appendingPathComponent("portable.scidraw")
        try SciDrawStorage.save(zip, to: url, expectedDigest: nil)
        try store.remove(key)
        XCTAssertTrue(store.list().isEmpty)
        let reopened = try SciDrawStorage.unpack(Data(contentsOf: url))
        let saved = try SciDrawStorage.object(XCTUnwrap(reopened[fileName]))
        let parts = try XCTUnwrap(saved["parts"] as? [Object])
        XCTAssertEqual(parts.count, 4)
        let scene: Object = ["width": 18, "height": 24, "parts": parts]
        let svg = try FigureRenderer.render(scene: scene, format: "svg", ppi: 300)
        XCTAssertTrue(String(decoding: svg, as: UTF8.self).contains("#B9CCD6"))
        try store.install(demo)
        XCTAssertEqual(store.list().first?["digest"] as? String, saved["digest"] as? String)
    }

    func testAtomicSaveExternalConflictAndSymlink() throws {
        let url = folder.appendingPathComponent("example.scidraw")
        let first = try SciDrawStorage.pack(["document.json": Data("{}".utf8)])
        let second = try SciDrawStorage.pack(["document.json": Data("{\"revision\":1}".utf8)])
        try SciDrawStorage.save(first, to: url, expectedDigest: nil)
        XCTAssertThrowsError(try SciDrawStorage.save(second, to: url, expectedDigest: nil))
        XCTAssertEqual(try Data(contentsOf: url), first)
        try SciDrawStorage.save(second, to: url, expectedDigest: SciDrawStorage.digest(first))
        try first.write(to: url, options: .atomic)
        XCTAssertThrowsError(try SciDrawStorage.save(second, to: url, expectedDigest: SciDrawStorage.digest(second)))
        XCTAssertEqual(try Data(contentsOf: url), first)
        let alias = folder.appendingPathComponent("link.scidraw")
        try FileManager.default.createSymbolicLink(at: alias, withDestinationURL: url)
        XCTAssertThrowsError(try SciDrawStorage.save(second, to: alias, expectedDigest: SciDrawStorage.digest(first)))
        XCTAssertEqual(try Data(contentsOf: url), first)
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: folder.path).sorted(), ["example.scidraw", "link.scidraw"])
    }
}

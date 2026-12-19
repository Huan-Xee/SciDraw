import Foundation
import zlib

// ZIP32 subset. No paths are extracted to disk. Check central and local headers
// before inflating a member, then require exactly the declared input and output.
extension SciDrawStorage {
    private static let maxArchive = 32 * 1024 * 1024
    private static let maxMember = 8 * 1024 * 1024
    private static let maxTotal = 128 * 1024 * 1024
    private static let maxEntries = 1000
    private static let checksName = "checksums.json"
    private static let corrupt = StorageIssue("压缩包损坏，或使用了不支持的 ZIP 格式。")
    private static let oversized = StorageIssue("压缩包超过容量或文件数量限制。")

    public static func unpack(_ data: Data) throws -> [String: Data] {
        guard data.count <= maxArchive else { throw oversized }
        let b = [UInt8](data)
        let end = b.count - 22
        guard end >= 0, b.u32(end) == 0x06054b50, b.u32(end + 4) == 0,
              b.u16(end + 8) == b.u16(end + 10), b.u16(end + 20) == 0 else { throw corrupt }
        let count = b.u16(end + 10)
        let index = b.u32(end + 16)
        guard count > 0, count <= maxEntries, index + b.u32(end + 12) == end else { throw corrupt }

        var files: [String: Data] = [:], paths = Set<String>()
        var ranges: [Range<Int>] = []
        var p = index, total = 0
        for _ in 0..<count {
            guard p + 46 <= end, b.u32(p) == 0x02014b50 else { throw corrupt }
            let flags = b.u16(p + 8), method = b.u16(p + 10)
            let crc = b.u32(p + 16), compressed = b.u32(p + 20), size = b.u32(p + 24)
            let nameLen = b.u16(p + 28), attributes = b.u32(p + 38), offset = b.u32(p + 42)
            let kind = (attributes >> 16) & 0xf000
            let next = p + 46 + nameLen
            guard flags & ~0x806 == 0, method == 0 || method == 8,
                  kind == 0 || kind == 0x8000, attributes & 0x10 == 0,
                  b.u32(p + 30) == 0, b.u16(p + 34) == 0,
                  next <= end, nameLen <= 160,
                  let path = String(bytes: b[(p + 46)..<next], encoding: .ascii) else { throw corrupt }
            try register(path, in: &paths)
            total += size
            guard size <= maxMember, total <= maxTotal else { throw oversized }

            let start = offset + 30 + nameLen, stop = start + compressed
            guard stop <= index, b.u32(offset) == 0x04034b50,
                  b.u16(offset + 6) == flags, b.u16(offset + 8) == method,
                  b.u32(offset + 14) == crc, b.u32(offset + 18) == compressed,
                  b.u32(offset + 22) == size, b.u16(offset + 26) == nameLen,
                  b.u16(offset + 28) == 0,
                  b[(offset + 30)..<start].elementsEqual(b[(p + 46)..<next]) else { throw corrupt }
            ranges.append(offset..<stop)
            let bytes: Data
            if method == 0 {
                guard compressed == size else { throw corrupt }
                bytes = Data(b[start..<stop])
            } else {
                bytes = try inflateRaw(Data(b[start..<stop]), expected: size)
            }
            guard crc == checksum(bytes) else { throw StorageIssue("\(path) 的 CRC 校验失败。") }
            try checkContents(bytes)
            files[path] = bytes
            p = next
        }
        var cursor = 0
        for range in ranges.sorted(by: { $0.lowerBound < $1.lowerBound }) {
            guard range.lowerBound == cursor else { throw corrupt }
            cursor = range.upperBound
        }
        guard cursor == index, p == end,
              let raw = files.removeValue(forKey: checksName),
              let checks = try object(raw, path: checksName) as? [String: String],
              Set(checks.keys) == Set(files.keys) else {
            throw StorageIssue("checksums.json 缺失，或与包内文件列表不一致。")
        }
        for (name, bytes) in files where checks[name] != digest(bytes) {
            throw StorageIssue("\(name) 的 SHA-256 校验失败，请重新获取文件。")
        }
        return files
    }

    public static func pack(_ files: [String: Data]) throws -> Data {
        guard files.count < maxEntries, files[checksName] == nil else { throw oversized }
        var paths = Set<String>(), total = 0
        try register(checksName, in: &paths)
        for (name, bytes) in files {
            try register(name, in: &paths)
            try checkContents(bytes)
            total += bytes.count
            guard bytes.count <= maxMember, total <= maxTotal else { throw oversized }
        }
        var all = files
        let checks = try JSONSerialization.data(withJSONObject: files.mapValues(digest),
                                                 options: [.sortedKeys, .withoutEscapingSlashes])
        guard total + checks.count <= maxTotal else { throw oversized }
        all[checksName] = checks
        var out = Data(), index = Data()
        for name in all.keys.sorted() {
            guard let bytes = all[name] else { throw corrupt }
            let zipped = try deflateRaw(bytes)
            let method = zipped.count < bytes.count ? 8 : 0
            let body = method == 8 ? zipped : bytes
            let offset = out.count
            var fields = Data()
            fields.add16(20) // version needed
            fields.add16(0)
            fields.add16(method)
            fields.add16(0)
            fields.add16(0x5c21) // 2026-01-01
            fields.add32(checksum(bytes))
            fields.add32(body.count)
            fields.add32(bytes.count)
            fields.add16(name.utf8.count)
            fields.add16(0)

            out.add32(0x04034b50)
            out.append(fields)
            out.append(contentsOf: name.utf8)
            out.append(body)
            index.add32(0x02014b50)
            index.add16(0x0314)
            index.append(fields)
            index.add32(0)
            index.add16(0)
            index.add32(0o100644 << 16)
            index.add32(offset)
            index.append(contentsOf: name.utf8)
            guard out.count + index.count + 22 <= maxArchive else { throw oversized }
        }
        let offset = out.count
        out.append(index)
        out.add32(0x06054b50)
        out.add32(0)
        out.add16(all.count)
        out.add16(all.count)
        out.add32(index.count)
        out.add32(offset)
        out.add16(0)
        return out
    }

    private static func register(_ name: String, in known: inout Set<String>) throws {
        let parts = name.split(separator: "/", omittingEmptySubsequences: false)
        guard (1...160).contains(name.utf8.count), parts.count <= 9,
              name.utf8.allSatisfy({ (65...90).contains($0) || (97...122).contains($0) ||
                  (48...57).contains($0) || [45,46,47,95].contains($0) }),
              parts.allSatisfy({ !$0.isEmpty && !$0.hasPrefix(".") && !$0.hasSuffix(".") }),
              known.insert(name.lowercased()).inserted else {
            throw StorageIssue("压缩包内存在重复、不安全或过长的路径。")
        }
    }

    private static func checkContents(_ data: Data) throws {
        if data.starts(with: [0x50, 0x4b, 0x03, 0x04]) || data.starts(with: [0x50, 0x4b, 0x05, 0x06])
            || data.starts(with: [0x1f, 0x8b]) || data.starts(with: [0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c]) {
            throw StorageIssue("不支持嵌套的压缩文件。")
        }
    }

    private static func checksum(_ bytes: Data) -> Int {
        bytes.withUnsafeBytes { Int(crc32(0, $0.bindMemory(to: UInt8.self).baseAddress, uInt($0.count))) }
    }

    private static func inflateRaw(_ input: Data, expected: Int) throws -> Data {
        var stream = z_stream()
        guard inflateInit2_(&stream, -MAX_WBITS, ZLIB_VERSION, Int32(MemoryLayout<z_stream>.size)) == Z_OK else {
            throw corrupt
        }
        defer { inflateEnd(&stream) }
        var out = Data(count: expected + 1)
        let result = process(input, into: &out, stream: &stream, encode: false)
        guard result == Z_STREAM_END, stream.avail_in == 0, stream.total_out == expected else { throw corrupt }
        out.count = expected
        return out
    }

    private static func deflateRaw(_ input: Data) throws -> Data {
        guard !input.isEmpty else { return input }
        var stream = z_stream()
        guard deflateInit2_(&stream, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MAX_WBITS, 8,
                            Z_DEFAULT_STRATEGY, ZLIB_VERSION, Int32(MemoryLayout<z_stream>.size)) == Z_OK else {
            throw corrupt
        }
        defer { deflateEnd(&stream) }
        var out = Data(count: Int(deflateBound(&stream, uLong(input.count))))
        guard process(input, into: &out, stream: &stream, encode: true) == Z_STREAM_END else { throw corrupt }
        out.count = Int(stream.total_out)
        return out
    }

    private static func process(_ input: Data, into out: inout Data, stream: inout z_stream, encode: Bool) -> Int32 {
        input.withUnsafeBytes { source in
            out.withUnsafeMutableBytes { dest in
                stream.next_in = UnsafeMutablePointer(mutating: source.bindMemory(to: UInt8.self).baseAddress)
                stream.avail_in = uInt(source.count)
                stream.next_out = dest.bindMemory(to: UInt8.self).baseAddress
                stream.avail_out = uInt(dest.count)
                return encode ? deflate(&stream, Z_FINISH) : inflate(&stream, Z_FINISH)
            }
        }
    }
}

private extension Array where Element == UInt8 {
    // Callers check the enclosing fixed-size header before reading its fields.
    func u16(_ i: Int) -> Int { Int(self[i]) | Int(self[i+1]) << 8 }
    func u32(_ i: Int) -> Int { u16(i) | u16(i+2) << 16 }
}

private extension Data {
    mutating func add16(_ n: Int) {
        append(UInt8(truncatingIfNeeded: n))
        append(UInt8(truncatingIfNeeded: n >> 8))
    }
    mutating func add32(_ n: Int) {
        add16(n)
        add16(n >> 16)
    }
}

import CryptoKit
import Darwin
import Foundation

struct StorageIssue: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

public enum SciDrawStorage {
    public static func digest(_ data: Data) -> String {
        SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
    }

    /// Pass nil only when creating a new file. For an existing file, pass the SHA-256
    /// of the bytes read at open time or of the last successful save.
    public static func save(_ data: Data, to url: URL, expectedDigest: String?) throws {
        guard url.isFileURL, !url.lastPathComponent.isEmpty else {
            throw StorageIssue("请先选择本机文件位置。")
        }
        let folder = url.deletingLastPathComponent()
        let staging = folder.appendingPathComponent(".scidraw-\(UUID().uuidString).tmp")
        let fd = open(staging.path, O_CREAT | O_EXCL | O_WRONLY | O_CLOEXEC | O_NOFOLLOW, 0o600)
        guard fd >= 0 else { throw posixError() }
        let file = FileHandle(fileDescriptor: fd, closeOnDealloc: true)
        var installed = false
        defer { if !installed { _ = unlink(staging.path) } }

        try file.write(contentsOf: data)
        try file.synchronize()
        try file.close()

        if let expectedDigest {
            let conflict = StorageIssue("磁盘上的原件已变更或无法核对。请另存副本，或重新打开原件。")
            // Check after flushing the new data. Never follow a swapped symlink.
            let source = open(url.path, O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK | O_EXLOCK)
            guard source >= 0 else { throw conflict }
            let old = FileHandle(fileDescriptor: source, closeOnDealloc: true)
            defer { try? old.close() }
            var before = stat(), after = stat()
            guard fstat(source, &before) == 0, before.st_mode & S_IFMT == S_IFREG else { throw conflict }
            var hasher = SHA256()
            var remaining = before.st_size
            while remaining > 0 {
                guard let chunk = try old.read(upToCount: min(1_048_576, Int(remaining))), !chunk.isEmpty else {
                    throw conflict
                }
                hasher.update(data: chunk)
                remaining -= off_t(chunk.count)
            }
            guard hasher.finalize().map({ String(format: "%02x", $0) }).joined() == expectedDigest,
                  lstat(url.path, &after) == 0, after.st_dev == before.st_dev, after.st_ino == before.st_ino,
                  after.st_size == before.st_size,
                  after.st_mtimespec.tv_sec == before.st_mtimespec.tv_sec,
                  after.st_mtimespec.tv_nsec == before.st_mtimespec.tv_nsec else { throw conflict }
            guard rename(staging.path, url.path) == 0 else { throw posixError() }
        } else if renamex_np(staging.path, url.path, UInt32(RENAME_EXCL)) != 0 {
            if errno == EEXIST { throw StorageIssue("目标文件已经存在，请换一个文件名。") }
            throw posixError()
        }
        installed = true
        let dir = open(folder.path, O_RDONLY | O_DIRECTORY | O_CLOEXEC)
        if dir >= 0 {
            _ = fsync(dir)
            _ = close(dir)
        }
    }

    private static func posixError() -> Error {
        NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
    }

    /// Foundation silently resolves duplicate JSON keys. Before decoding either
    /// checksum maps or plug-in metadata, reject ambiguous members and deep trees.
    public static func object(_ data: Data, path: String = "工程文件") throws -> [String: Any] {
        let invalid = StorageIssue("\(path) 需要 UTF-8 JSON 对象，请检查语法和嵌套深度。")
        guard data.count <= 8 * 1_048_576, !data.contains(0), String(data: data, encoding: .utf8) != nil else {
            throw invalid
        }
        let b = [UInt8](data)
        var levels: [Set<String>] = []
        var i = 0, members = 0
        while i < b.count {
            let char = b[i]
            i += 1
            switch char {
            case 123, 91: // object or array
                guard levels.count < 20 else { throw invalid }
                levels.append([])
            case 125, 93:
                guard !levels.isEmpty else { throw invalid }
                levels.removeLast()
            case 34:
                let start = i - 1
                while i < b.count, b[i] != 34 {
                    if b[i] == 92 { i += 1 }
                    i += 1
                }
                guard i < b.count else { throw invalid }
                i += 1
                let end = i
                while i < b.count, [32, 10, 13, 9].contains(b[i]) { i += 1 }
                if i < b.count, b[i] == 58 {
                    members += 1
                    guard !levels.isEmpty, members <= 200_000, end - start <= 2_048 else { throw invalid }
                    let key: String
                    if b[start..<end].contains(92) {
                        guard let decoded = try? JSONDecoder().decode(String.self, from: Data(b[start..<end])) else {
                            throw invalid
                        }
                        key = decoded
                    } else {
                        key = String(decoding: b[(start + 1)..<(end - 1)], as: UTF8.self)
                    }
                    guard levels[levels.count - 1].insert(key).inserted else {
                        throw StorageIssue("\(path) 含有重复字段。")
                    }
                }
            default: break
            }
        }
        guard levels.isEmpty, let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw invalid
        }
        return object
    }
}

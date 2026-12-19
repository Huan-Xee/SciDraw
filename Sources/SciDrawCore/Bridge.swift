import Foundation
import CryptoKit
import Darwin

/// Each user has a private local socket. A fresh startup key authenticates both
/// directions. A *separate* in-app grant is required for each client identity.
private struct Endpoint {
    let root: String
    var path: String { root + "/agent.sock" }
    var keyPath: String { root + "/pairing" }

    init(instance: String) throws {
        guard instance.utf8.count <= 24, instance.utf8.allSatisfy({
            (65...90).contains($0) || (97...122).contains($0) || (48...57).contains($0) || $0 == 45
        }) else { throw BridgeError("SCIDRAW_BRIDGE_INSTANCE 只允许 24 位以内的英文、数字和横线。") }
        root = "/private/tmp/scidraw-\(geteuid())" + (instance.isEmpty ? "" : "-" + instance)
    }

    func verify(create: Bool) throws {
        if create, mkdir(root, 0o700) != 0 && errno != EEXIST { throw BridgeError.unavailable }
        var st = stat()
        guard lstat(root, &st) == 0, (st.st_mode & S_IFMT) == S_IFDIR, st.st_uid == geteuid(),
              st.st_mode & 0o077 == 0 else { throw BridgeError.unavailable }
    }

    func address(_ use: (UnsafePointer<sockaddr>, socklen_t) -> Int32) throws {
        var addr = sockaddr_un()
        let bytes = Array(path.utf8) + [0]
        let length = MemoryLayout<sockaddr_un>.size
        guard bytes.count <= MemoryLayout.size(ofValue: addr.sun_path) else { throw BridgeError.unavailable }
        addr.sun_family = sa_family_t(AF_UNIX)
        addr.sun_len = UInt8(length)
        withUnsafeMutableBytes(of: &addr.sun_path) { $0.copyBytes(from: bytes) }
        let ok = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { use($0, socklen_t(length)) }
        }
        guard ok == 0 else { throw BridgeError.unavailable }
    }

    func claim() throws -> Int32 {
        try verify(create: true)
        let fd = open(root + "/lock", O_CREAT | O_RDWR | O_NOFOLLOW | O_CLOEXEC, 0o600)
        guard fd >= 0 else { throw BridgeError.unavailable }
        guard flock(fd, LOCK_EX | LOCK_NB) == 0 else {
            close(fd)
            throw BridgeError("另一个 SciDraw 窗口已启用本机桥接。请先从该窗口断开。")
        }
        // Only the lock holder may remove files left after a crash.
        unlink(path)
        unlink(keyPath)
        return fd
    }

    func key(create: Bool) throws -> SymmetricKey {
        let flags = create ? O_RDWR | O_CREAT | O_EXCL : O_RDONLY
        let fd = open(keyPath, flags | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK, 0o600)
        guard fd >= 0 else { throw BridgeError.unavailable }
        defer { close(fd) }
        var st = stat()
        guard fstat(fd, &st) == 0, st.st_uid == geteuid(), st.st_mode & 0o077 == 0,
              st.st_mode & S_IFMT == S_IFREG, st.st_nlink == 1 else { throw BridgeError.unavailable }
        if create {
            let secret = SymmetricKey(size: .bits256)
            guard secret.withUnsafeBytes({ write(fd, $0.baseAddress, $0.count) }) == 32 else {
                throw BridgeError.unavailable
            }
            return secret
        }
        var bytes = [UInt8](repeating: 0, count: 32)
        guard st.st_size == 32, read(fd, &bytes, 32) == 32 else { throw BridgeError.unavailable }
        return SymmetricKey(data: bytes)
    }
}

private struct BridgeError: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
    static let unavailable = BridgeError("无法连接 SciDraw。请启动桌面应用，启用外部 Agent 并使用随附的 scidraw。")
}

private enum Wire {
    static let instance = ProcessInfo.processInfo.environment["SCIDRAW_BRIDGE_INSTANCE"] ?? ""

    static func socketFD() throws -> Int32 {
        let fd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fd >= 0 else { throw BridgeError.unavailable }
        _ = fcntl(fd, F_SETFD, FD_CLOEXEC)
        return fd
    }

    static func configure(_ fd: Int32, timeout: Int) throws -> pid_t {
        var noPipe: Int32 = 1, interval = timeval(tv_sec: timeout, tv_usec: 0)
        var uid: uid_t = 0, gid: gid_t = 0, pid: pid_t = 0
        var length = socklen_t(MemoryLayout<pid_t>.size)
        let ts = socklen_t(MemoryLayout<timeval>.size)
        guard setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &noPipe, 4) == 0,
              setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &interval, ts) == 0,
              setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &interval, ts) == 0,
              getpeereid(fd, &uid, &gid) == 0, uid == geteuid(),
              getsockopt(fd, SOL_LOCAL, LOCAL_PEERPID, &pid, &length) == 0, pid > 0
        else { throw BridgeError.unavailable }
        return pid
    }

    static func sendAll(_ fd: Int32, _ data: Data) throws {
        try data.withUnsafeBytes { (bytes: UnsafeRawBufferPointer) in
            var offset = 0
            while offset < bytes.count {
                let n = send(fd, bytes.baseAddress! + offset, bytes.count - offset, 0)
                if n < 0 && errno == EINTR { continue }
                guard n > 0 else { throw BridgeError.unavailable }
                offset += n
            }
        }
    }

    static func receive(_ fd: Int32, count: Int) throws -> Data {
        var result = Data(count: count)
        try result.withUnsafeMutableBytes { (bytes: UnsafeMutableRawBufferPointer) in
            var offset = 0
            while offset < count {
                let n = recv(fd, bytes.baseAddress! + offset, count - offset, 0)
                if n < 0 && errno == EINTR { continue }
                guard n > 0 else { throw BridgeError.unavailable }
                offset += n
            }
        }
        return result
    }

    // A fresh 32-byte challenge and distinct domain bytes prevent replay/reflection.
    static func sendFrame(_ fd: Int32, key: SymmetricKey, domain: Data, body: Data) throws {
        let tag = Data(HMAC<SHA256>.authenticationCode(for: domain + body, using: key))
        let prefix = withUnsafeBytes(of: UInt32(body.count).bigEndian) { Data($0) }
        try sendAll(fd, prefix + tag + body)
    }

    static func readFrame(_ fd: Int32, key: SymmetricKey, domain: Data, max: Int) throws -> Data {
        let size = try receive(fd, count: 4).reduce(0) { ($0 << 8) + Int($1) }
        guard size > 0 && size <= max else { throw BridgeError.unavailable }
        let tag = try receive(fd, count: 32)
        let body = try receive(fd, count: size)
        guard HMAC<SHA256>.isValidAuthenticationCode(tag, authenticating: domain + body, using: key)
        else { throw BridgeError.unavailable }
        return body
    }

    static func clientIdentity(pid: pid_t, mcp: Bool, key: SymmetricKey, executable: URL) throws -> String {
        // Derive identity from the kernel, never from a supplied process name,
        // session ID or CLI argument. PID reuse must not renew a previous grant.
        var path = [CChar](repeating: 0, count: 4096)
        guard proc_pidpath(pid, &path, UInt32(path.count)) > 0,
              URL(fileURLWithPath: String(cString: path)).resolvingSymlinksInPath().path == executable.path
        else { throw BridgeError.unavailable }

        func process(_ id: pid_t) throws -> proc_bsdinfo {
            var info = proc_bsdinfo()
            let size = Int32(MemoryLayout<proc_bsdinfo>.size)
            guard id > 1, proc_pidinfo(id, PROC_PIDTBSDINFO, 0, &info, size) == size,
                  info.pbi_uid == geteuid() else { throw BridgeError.unavailable }
            return info
        }

        let peer = try process(pid)
        var owner = peer
        if !mcp, let parent = pid_t(exactly: peer.pbi_ppid), let info = try? process(parent) {
            owner = info
        }
        let prefix = "\(mcp ? "MCP" : "CLI")-\(owner.pbi_pid)"
        let context = "\(prefix)-\(owner.pbi_start_tvsec)-\(owner.pbi_start_tvusec)"
        let nonce = HMAC<SHA256>.authenticationCode(for: Data(context.utf8), using: key)
        return prefix + "-" + nonce.prefix(6).map { String(format: "%02x", $0) }.joined()
    }
}

public final class BridgeServer {
    public typealias Handler = (String, String, [String: Any]) -> [String: Any]
    private let instance: String
    private let executable: URL
    private var closeServer: (() -> Void)?
    private var active: UUID?

    public convenience init() {
        let dir = (Bundle.main.executableURL ?? URL(fileURLWithPath: CommandLine.arguments[0])).deletingLastPathComponent()
        self.init(instance: Wire.instance, executable: dir.appendingPathComponent("scidraw"))
    }

    init(instance: String, executable: URL) {
        self.instance = instance
        self.executable = executable.resolvingSymlinksInPath()
    }

    /// Start, stop and handler execution are serialized on the main thread.
    /// All potentially blocking I/O runs on GCD workers.
    public func start(_ handler: @escaping Handler) throws {
        precondition(Thread.isMainThread)
        guard closeServer == nil else { return }
        let endpoint = try Endpoint(instance: instance)
        let lockFD = try endpoint.claim()
        var fd: Int32 = -1
        let key: SymmetricKey
        do {
            key = try endpoint.key(create: true)
            fd = try Wire.socketFD()
            try endpoint.address { bind(fd, $0, $1) }
            guard chmod(endpoint.path, 0o600) == 0, listen(fd, 8) == 0,
                  fcntl(fd, F_SETFL, O_NONBLOCK) == 0 else { throw BridgeError.unavailable }
        } catch {
            unlink(endpoint.path)
            unlink(endpoint.keyPath)
            if fd >= 0 { close(fd) }
            close(lockFD)
            throw error
        }

        let generation = UUID(), expectedPath = executable, listener = fd
        active = generation
        let slots = DispatchSemaphore(value: 8)
        let source = DispatchSource.makeReadSource(fileDescriptor: listener, queue: DispatchQueue(label: "scidraw.accept"))
        source.setCancelHandler { close(listener) }
        source.setEventHandler { [weak self] in
            let peer = accept(listener, nil, nil)
            guard peer >= 0 else { return }
            guard slots.wait(timeout: .now()) == .success else { close(peer); return }
            DispatchQueue.global(qos: .userInitiated).async { [weak self] in
                defer { close(peer); slots.signal() }
                do {
                    _ = fcntl(peer, F_SETFD, FD_CLOEXEC)
                    _ = fcntl(peer, F_SETFL, 0)
                    let pid = try Wire.configure(peer, timeout: 5)
                    let challenge = SymmetricKey(size: .bits256).withUnsafeBytes { Data($0) }
                    try Wire.sendAll(peer, challenge)
                    let data = try Wire.readFrame(peer, key: key, domain: challenge + [0], max: BridgeContract.limit + 256)
                    let packet = try BridgeContract.parse(data)
                    guard let tool = packet["tool"] as? String, let args = packet["arguments"] as? [String: Any],
                          let kind = packet["kind"] as? String, kind == "MCP" || kind == "CLI",
                          packet.count == 3 else { return }
                    let client = try Wire.clientIdentity(pid: pid, mcp: kind == "MCP", key: key, executable: expectedPath)
                    let response: [String: Any]
                    if let invalid = BridgeContract.invalid(tool, args) {
                        response = invalid
                    } else {
                        response = DispatchQueue.main.sync { [weak self] in
                            guard self?.active == generation else { return BridgeContract.unavailable }
                            return handler(client, tool, args)
                        }
                    }
                    let encoded = try JSONSerialization.data(withJSONObject: response, options: [.withoutEscapingSlashes])
                    guard encoded.count <= 8 * BridgeContract.limit else { return }
                    try Wire.sendFrame(peer, key: key, domain: challenge + [1], body: encoded)
                } catch {
                    // Unauthenticated or broken connection. No document details in errors.
                    return
                }
            }
        }
        closeServer = {
            source.cancel()
            unlink(endpoint.path)
            unlink(endpoint.keyPath)
            close(lockFD)
        }
        source.resume()
    }

    public func stop() {
        precondition(Thread.isMainThread)
        active = nil
        closeServer?()
        closeServer = nil
    }

    deinit { closeServer?() }
}

public enum BridgeClient {
    public static func call(_ tool: String, _ args: [String: Any], mcp: Bool) -> [String: Any] {
        call(tool, args, mcp: mcp, instance: Wire.instance)
    }

    static func call(_ tool: String, _ args: [String: Any], mcp: Bool, instance: String) -> [String: Any] {
        if let invalid = BridgeContract.invalid(tool, args) { return invalid }
        do {
            let endpoint = try Endpoint(instance: instance)
            try endpoint.verify(create: false)
            let key = try endpoint.key(create: false)
            let fd = try Wire.socketFD()
            defer { close(fd) }
            try endpoint.address { connect(fd, $0, $1) }
            _ = try Wire.configure(fd, timeout: 90)
            let challenge = try Wire.receive(fd, count: 32)
            let packet: [String: Any] = ["tool": tool, "arguments": args, "kind": mcp ? "MCP" : "CLI"]
            let data = try JSONSerialization.data(withJSONObject: packet, options: [.withoutEscapingSlashes])
            try Wire.sendFrame(fd, key: key, domain: challenge + [0], body: data)
            let result = try Wire.readFrame(fd, key: key, domain: challenge + [1], max: 8 * BridgeContract.limit)
            return (try JSONSerialization.jsonObject(with: result) as? [String: Any]) ?? BridgeContract.unavailable
        } catch { return BridgeContract.unavailable }
    }
}

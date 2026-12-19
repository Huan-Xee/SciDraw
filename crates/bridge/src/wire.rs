use crate::{cli_path, contract, macos};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

const UNAVAILABLE: &str = "无法连接 SciDraw。请启动桌面应用，启用外部 Agent 并使用随附的 scidraw。";
const MAX_WORKERS: usize = 8;
const REQUEST_LIMIT: usize = contract::LIMIT + 256;
const RESPONSE_LIMIT: usize = 8 * contract::LIMIT;
type Secret = [u8; 32];
type Tag = Hmac<Sha256>;

fn random() -> io::Result<Secret> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| ErrorKind::Other)?;
    Ok(bytes)
}

fn instance() -> Result<String, String> {
    // Keep an existing client's chosen instance isolated after upgrading.
    // Both variable names select the same new endpoint namespace.
    std::env::var_os("SCIDRAW_BRIDGE_INSTANCE")
        .or_else(|| std::env::var_os("SFIG_BRIDGE_INSTANCE"))
        .unwrap_or_default()
        .into_string()
        .map_err(|_| "SCIDRAW_BRIDGE_INSTANCE 必须是 UTF-8。".into())
}

struct Endpoint(PathBuf);
impl Endpoint {
    fn new(name: &str) -> Result<Self, String> {
        if name.len() > 24 || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err("SCIDRAW_BRIDGE_INSTANCE 只允许 24 位以内的英文、数字和横线。".into());
        }
        let suffix = if name.is_empty() {
            String::new()
        } else {
            format!("-{name}")
        };
        Ok(Self(
            format!("/private/tmp/scidraw-{}{suffix}", macos::uid()).into(),
        ))
    }
    fn socket(&self) -> PathBuf {
        self.0.join("agent.sock")
    }
    fn pairing(&self) -> PathBuf {
        self.0.join("pairing")
    }

    fn verify(&self) -> io::Result<()> {
        let stat = self.0.symlink_metadata()?;
        if !stat.is_dir() || !private(&stat) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    fn claim(self) -> Result<Lease, String> {
        if let Err(e) = DirBuilder::new().mode(0o700).create(&self.0) {
            if e.kind() != ErrorKind::AlreadyExists {
                return Err(UNAVAILABLE.into());
            }
        }
        self.verify().map_err(|_| UNAVAILABLE)?;
        let lock = private_file(&self.0.join("lock"), true, false).map_err(|_| UNAVAILABLE)?;
        lock.try_lock()
            .map_err(|_| "另一个 SciDraw 窗口已启用本机桥接。请先从该窗口断开。")?;
        // Stale files belong to us only after successful exclusive locking.
        self.cleanup();
        Ok(Lease {
            endpoint: self,
            _lock: lock,
        })
    }

    fn cleanup(&self) {
        let _ = fs::remove_file(self.socket());
        let _ = fs::remove_file(self.pairing());
    }

    fn read_key(&self) -> io::Result<Secret> {
        self.verify()?;
        let mut pairing = private_file(&self.pairing(), false, false)?;
        if pairing.metadata()?.len() != 32 {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut key = [0; 32];
        pairing.read_exact(&mut key)?;
        Ok(key)
    }
}

fn private(stat: &Metadata) -> bool {
    stat.uid() == macos::uid() && stat.mode() & 0o077 == 0
}

fn private_file(path: &Path, write: bool, exclusive: bool) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(write)
        .create(write)
        .create_new(exclusive)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let stat = file.metadata()?;
    if !stat.is_file() || stat.nlink() != 1 || !private(&stat) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}

struct Lease {
    endpoint: Endpoint,
    _lock: File,
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.endpoint.cleanup();
    }
}

// The domain byte distinguishes the two directions of each fresh challenge.
fn authenticate(key: &Secret, challenge: &Secret, domain: u8, body: &[u8]) -> Tag {
    let mut mac = Tag::new_from_slice(key).expect("fixed-length HMAC key");
    mac.update(challenge);
    mac.update(&[domain]);
    mac.update(body);
    mac
}

fn send(
    stream: &mut UnixStream,
    key: &Secret,
    challenge: &Secret,
    domain: u8,
    value: &Value,
    limit: usize,
) -> io::Result<()> {
    let body = serde_json::to_vec(value)?;
    if body.len() > limit {
        return Err(ErrorKind::InvalidData.into());
    }
    let tag = authenticate(key, challenge, domain, &body)
        .finalize()
        .into_bytes();
    stream.write_all(&(body.len() as u32).to_be_bytes())?;
    stream.write_all(&tag)?;
    stream.write_all(&body)
}

fn receive(
    stream: &mut UnixStream,
    key: &Secret,
    challenge: &Secret,
    domain: u8,
    limit: usize,
) -> io::Result<Value> {
    let mut prefix = [0; 4];
    stream.read_exact(&mut prefix)?;
    let size = u32::from_be_bytes(prefix) as usize;
    if !(1..=limit).contains(&size) {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut tag = [0; 32];
    stream.read_exact(&mut tag)?;
    let mut body = vec![0; size];
    stream.read_exact(&mut body)?;
    authenticate(key, challenge, domain, &body)
        .verify_slice(&tag)
        .map_err(|_| ErrorKind::InvalidData)?;
    contract::parse(&body).ok_or(ErrorKind::InvalidData.into())
}

fn identity(pid: libc::pid_t, kind: &str, key: &Secret, executable: &Path) -> io::Result<String> {
    let owner = macos::owner(pid, kind == "MCP", executable)?;
    let prefix = format!("{}-{}", kind, owner.pbi_pid);
    // Birth time prevents PID reuse from renewing a previously paired session.
    let context = format!(
        "{}-{}-{}",
        prefix, owner.pbi_start_tvsec, owner.pbi_start_tvusec
    );
    let mut mac = Tag::new_from_slice(key).expect("fixed-length HMAC key");
    mac.update(context.as_bytes());
    let tag = mac.finalize().into_bytes();
    let nonce: String = tag[..6].iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("{prefix}-{nonce}"))
}

struct Service<F> {
    executable: PathBuf,
    key: Secret,
    active: Arc<AtomicBool>,
    handler: Mutex<F>,
}

impl<F: Fn(String, String, Value) -> Value> Service<F> {
    fn serve(&self, mut stream: UnixStream) -> io::Result<()> {
        let pid = macos::configure(&stream, 5)?;
        let challenge = random()?;
        stream.write_all(&challenge)?;
        let mut packet = receive(&mut stream, &self.key, &challenge, 0, REQUEST_LIMIT)?;
        let tool = packet["tool"]
            .as_str()
            .ok_or(ErrorKind::InvalidData)?
            .to_owned();
        let kind = packet["kind"].as_str().ok_or(ErrorKind::InvalidData)?;
        if !matches!(kind, "CLI" | "MCP")
            || !packet["arguments"].is_object()
            || packet.as_object().map(|o| o.len()) != Some(3)
        {
            return Err(ErrorKind::InvalidData.into());
        }
        let client = identity(pid, kind, &self.key, &self.executable)?;
        let args = packet["arguments"].take();
        let reply = if let Some(error) = contract::invalid(&tool, &args) {
            error
        } else {
            // Serialize host access. Queued requests from an old generation
            // must not be dispatched after stop(), even if already paired.
            let handler = self.handler.lock().map_err(|_| ErrorKind::BrokenPipe)?;
            if !self.active.load(Ordering::Acquire) {
                return Ok(());
            }
            handler(client, tool, args)
        };
        if !self.active.load(Ordering::Acquire) {
            return Ok(());
        }
        send(
            &mut stream,
            &self.key,
            &challenge,
            1,
            &reply,
            RESPONSE_LIMIT,
        )
    }
}

pub struct Bridge(Option<Running>);

struct Running {
    active: Arc<AtomicBool>,
    stop: UnixStream,
    listener: JoinHandle<()>,
    _lease: Lease,
}

impl Bridge {
    pub fn start(
        handler: impl Fn(String, String, Value) -> Value + Send + Sync + 'static,
    ) -> Result<Self, String> {
        Self::start_at(&instance()?, &cli_path()?, handler)
    }

    /// Explicit endpoint for isolated clients and tests. The production host
    /// chooses the sidecar next to its own executable via start().
    pub fn start_at(
        name: &str,
        cli: &Path,
        handler: impl Fn(String, String, Value) -> Value + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let executable = cli.canonicalize().map_err(|_| "未找到随附的 scidraw。")?;
        let lease = Endpoint::new(name)?.claim()?;
        let endpoint = &lease.endpoint;
        let key = random().map_err(|_| UNAVAILABLE)?;
        private_file(&endpoint.pairing(), true, true)
            .and_then(|mut f| f.write_all(&key))
            .map_err(|_| UNAVAILABLE)?;
        let socket = endpoint.socket();
        let listener = UnixListener::bind(&socket).map_err(|_| UNAVAILABLE)?;
        fs::set_permissions(socket, fs::Permissions::from_mode(0o600)).map_err(|_| UNAVAILABLE)?;
        listener.set_nonblocking(true).map_err(|_| UNAVAILABLE)?;
        let (stop, signal) = UnixStream::pair().map_err(|_| UNAVAILABLE)?;
        let active = Arc::new(AtomicBool::new(true));
        let service = Arc::new(Service {
            executable,
            key,
            active: active.clone(),
            handler: Mutex::new(handler),
        });
        let listener = thread::Builder::new()
            .name("scidraw-accept".into())
            .spawn(move || {
                while macos::incoming(&listener, &signal) {
                    let Ok((stream, _)) = listener.accept() else {
                        continue;
                    };
                    // Only the accept loop and each worker hold one strong reference.
                    if Arc::strong_count(&service) > MAX_WORKERS {
                        continue;
                    }
                    let worker = service.clone();
                    let _ = thread::Builder::new()
                        .name("scidraw-ipc".into())
                        .spawn(move || {
                            // Never disclose document details on failed authentication.
                            let _ = worker.serve(stream);
                        });
                }
            })
            .map_err(|_| UNAVAILABLE)?;
        Ok(Self(Some(Running {
            active,
            stop,
            listener,
            _lease: lease,
        })))
    }

    pub fn stop(&mut self) {
        if let Some(running) = self.0.take() {
            running.active.store(false, Ordering::Release);
            drop(running.stop);
            let _ = running.listener.join();
            // Dropping the lease now removes socket + pairing under lock.
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn call(tool: &str, args: Value, mcp: bool) -> Value {
    if let Some(error) = contract::invalid(tool, &args) {
        return error;
    }
    request(tool, args, mcp).unwrap_or_else(|_| contract::unavailable())
}

fn request(tool: &str, args: Value, mcp: bool) -> io::Result<Value> {
    let endpoint = Endpoint::new(&instance().map_err(|_| ErrorKind::InvalidInput)?)
        .map_err(|_| ErrorKind::InvalidInput)?;
    let key = endpoint.read_key()?;
    let mut stream = UnixStream::connect(endpoint.socket())?;
    macos::configure(&stream, 90)?;
    let mut challenge = [0; 32];
    stream.read_exact(&mut challenge)?;
    let packet = json!({"tool":tool,"arguments":args,"kind":if mcp {"MCP"} else {"CLI"}});
    send(&mut stream, &key, &challenge, 0, &packet, REQUEST_LIMIT)?;
    receive(&mut stream, &key, &challenge, 1, RESPONSE_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authenticated_frame_is_bound_to_challenge_and_direction() {
        let key = random().unwrap();
        let challenge = random().unwrap();
        let body = json!({"kind":"CLI","tool":"context","arguments":{}});
        for (nonce, domain, max, ok) in [
            (challenge, 0, REQUEST_LIMIT, true),
            (random().unwrap(), 0, REQUEST_LIMIT, false),
            (challenge, 1, REQUEST_LIMIT, false),
            (challenge, 0, 1, false),
        ] {
            let (mut sender, mut receiver) = UnixStream::pair().unwrap();
            send(&mut sender, &key, &challenge, 0, &body, REQUEST_LIMIT).unwrap();
            let result = receive(&mut receiver, &key, &nonce, domain, max);
            assert_eq!(result.is_ok(), ok);
        }
    }

    #[test]
    fn isolated_endpoint_permissions_lock_and_cleanup() {
        for bad in ["../", "x_y", "非法名称", "1234567890123456789012345"] {
            assert!(Endpoint::new(bad).is_err());
        }
        let name = format!(
            "test-{:016x}",
            u64::from_be_bytes(random().unwrap()[0..8].try_into().unwrap())
        );
        let endpoint = Endpoint::new(&name).unwrap();
        let cli = std::env::current_exe().unwrap();
        let bridge = Bridge::start_at(&name, &cli, |_, _, _| json!({})).unwrap();
        assert_eq!(endpoint.0.metadata().unwrap().mode() & 0o777, 0o700);
        assert_eq!(endpoint.socket().metadata().unwrap().mode() & 0o777, 0o600);
        assert_eq!(endpoint.pairing().metadata().unwrap().mode() & 0o777, 0o600);
        let prior = endpoint.read_key().unwrap();
        assert!(Endpoint::new(&name).unwrap().claim().is_err());
        assert_eq!(endpoint.read_key().unwrap(), prior);
        fs::set_permissions(endpoint.pairing(), fs::Permissions::from_mode(0o644)).unwrap();
        assert!(endpoint.read_key().is_err());
        drop(bridge);
        assert!(!endpoint.socket().exists() && !endpoint.pairing().exists());
        fs::remove_file(endpoint.0.join("lock")).unwrap();
        fs::remove_dir(endpoint.0).unwrap();
    }
}

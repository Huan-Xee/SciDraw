//! One bounded request and one receipt per local connection. The original
//! macOS protocol and the document's permission checks apply on both hosts.
mod endpoint;
mod peer;
use self::{endpoint::Endpoint, peer::Peer};
use super::{cli_path, contract, protocol::*};
use hmac::Mac;
pub use peer::is_test_client;
use serde_json::{json, Value};
use std::{
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeServer},
    runtime::{Builder, Runtime},
    sync::{oneshot, Semaphore},
    time::{sleep, timeout},
};
use windows_sys::Win32::{
    Foundation::ERROR_PIPE_BUSY, Storage::FileSystem::SECURITY_IDENTIFICATION,
};

fn runtime() -> io::Result<Runtime> {
    Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .max_blocking_threads(MAX_WORKERS)
        .build()
}
async fn send(
    stream: &mut (impl AsyncWrite + Unpin),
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
    stream.write_u32(body.len() as u32).await?;
    stream.write_all(&tag).await?;
    stream.write_all(&body).await
}
async fn receive(
    stream: &mut (impl AsyncRead + Unpin),
    key: &Secret,
    challenge: &Secret,
    domain: u8,
    limit: usize,
) -> io::Result<Value> {
    let size = stream.read_u32().await? as usize;
    if !(1..=limit).contains(&size) {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut tag = [0u8; 32];
    stream.read_exact(&mut tag).await?;
    let mut body = vec![0; size];
    stream.read_exact(&mut body).await?;
    authenticate(key, challenge, domain, &body)
        .verify_slice(&tag)
        .map_err(|_| ErrorKind::InvalidData)?;
    contract::parse(&body).ok_or(ErrorKind::InvalidData.into())
}

type Handler = dyn Fn(String, String, Value) -> Value + Send + Sync;
struct Service {
    expected: PathBuf,
    endpoint: Endpoint,
    key: Secret,
    active: Arc<AtomicBool>,
    handler: Mutex<Box<Handler>>,
}
impl Service {
    async fn serve(self: Arc<Self>, mut pipe: NamedPipeServer) -> io::Result<()> {
        let peer = Peer::client(&pipe, &self.endpoint.user, &self.expected)?;
        let challenge = random()?;
        pipe.write_all(&challenge).await?;
        let mut packet = timeout(
            Duration::from_secs(5),
            receive(&mut pipe, &self.key, &challenge, 0, REQUEST_LIMIT),
        )
        .await??;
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
        peer.alive()?;
        // Short-lived CLI calls from one shell share a grant. Each persistent
        // MCP stdio process must request its own. Include creation time and
        // the fresh session key so a reused PID cannot resume a grant.
        let owner = if kind == "MCP" {
            peer
        } else {
            peer.parent(&self.endpoint.user)?
        };
        let prefix = format!("{kind}-{}", owner.pid);
        let mut tag = Tag::new_from_slice(&self.key).expect("fixed-length key");
        tag.update(format!("{prefix}-{}", owner.born).as_bytes());
        let suffix: String = tag.finalize().into_bytes()[..6]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let client = format!("{prefix}-{suffix}");
        let args = packet["arguments"].take();
        let reply = if let Some(error) = contract::invalid(&tool, &args) {
            error
        } else {
            let service = self.clone();
            tokio::task::spawn_blocking(move || -> io::Result<Value> {
                let handler = service.handler.lock().map_err(|_| ErrorKind::BrokenPipe)?;
                owner.alive()?;
                if !service.active.load(Ordering::Acquire) {
                    return Err(ErrorKind::BrokenPipe.into());
                }
                Ok(handler(client, tool, args))
            })
            .await
            .map_err(io::Error::other)??
        };
        if self.active.load(Ordering::Acquire) {
            timeout(
                Duration::from_secs(15),
                send(&mut pipe, &self.key, &challenge, 1, &reply, RESPONSE_LIMIT),
            )
            .await??;
            // Keep the server end around until the client has drained its reply.
            let _ = timeout(Duration::from_secs(2), pipe.read_u8()).await;
        }
        Ok(())
    }
    async fn listen(self: Arc<Self>, mut next: NamedPipeServer) -> io::Result<()> {
        let slots = Arc::new(Semaphore::new(MAX_WORKERS));
        while self.active.load(Ordering::Acquire) {
            next.connect().await?;
            let pipe = next;
            // Keep one live server instance for the full lease.
            next = self.endpoint.server(false)?;
            let Ok(slot) = slots.clone().try_acquire_owned() else {
                continue;
            };
            let service = self.clone();
            tokio::spawn(async move {
                let _slot = slot;
                // Never disclose a document or protocol error to an unknown peer.
                let _ = service.serve(pipe).await;
            });
        }
        Ok(())
    }
}
pub struct Bridge(Option<Running>);
struct Running {
    active: Arc<AtomicBool>,
    stop: oneshot::Sender<()>,
    listener: JoinHandle<()>,
    _lease: std::os::windows::io::OwnedHandle,
}
impl Bridge {
    pub fn start(
        handler: impl Fn(String, String, Value) -> Value + Send + Sync + 'static,
    ) -> Result<Self, String> {
        Self::start_at(&instance()?, &cli_path()?, handler)
    }
    pub fn start_at(
        name: &str,
        cli: &Path,
        handler: impl Fn(String, String, Value) -> Value + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let expected = cli.canonicalize().map_err(|_| "未找到随附的 scidraw。")?;
        let endpoint = Endpoint::new(name).map_err(|_| UNAVAILABLE)?;
        let runtime = runtime().map_err(|_| UNAVAILABLE)?;
        let first = {
            let _entered = runtime.enter();
            endpoint
                .server(true)
                .map_err(|_| "无法创建本机桥接，请检查是否已有窗口启用。")?
        };
        let key = random().map_err(|_| UNAVAILABLE)?;
        let lease = endpoint.publish(&key).map_err(|_| UNAVAILABLE)?;
        let active = Arc::new(AtomicBool::new(true));
        let service = Arc::new(Service {
            expected,
            endpoint,
            key,
            active: active.clone(),
            handler: Mutex::new(Box::new(handler)),
        });
        let (stop, signal) = oneshot::channel();
        let listener = thread::Builder::new()
            .name("scidraw-pipe".into())
            .spawn(move || {
                runtime.spawn(service.listen(first));
                let _ = runtime.block_on(signal);
                // A modal callback can hold the host lock when it disconnects.
                // Never join a blocking handler from that callback.
                runtime.shutdown_background();
            })
            .map_err(|_| UNAVAILABLE)?;
        Ok(Self(Some(Running {
            active,
            listener,
            stop,
            _lease: lease,
        })))
    }
    pub fn stop(&mut self) {
        if let Some(running) = self.0.take() {
            running.active.store(false, Ordering::Release);
            let _ = running.stop.send(());
            let _ = running.listener.join();
        }
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop()
    }
}

pub fn call(tool: &str, args: Value, mcp: bool) -> Value {
    if let Some(e) = contract::invalid(tool, &args) {
        return e;
    }
    let request = || -> io::Result<Value> {
        let instance = instance().map_err(|_| ErrorKind::InvalidInput)?;
        let endpoint = Endpoint::new(&instance)?;
        runtime()?.block_on(async {
            timeout(Duration::from_secs(90), async {
                let mut opts = ClientOptions::new();
                opts.security_qos_flags(SECURITY_IDENTIFICATION);
                let mut attempts = 0;
                let mut pipe = loop {
                    match opts.open(&endpoint.pipe) {
                        Ok(client) => break client,
                        Err(e)
                            if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                                && attempts < 10 =>
                        {
                            attempts += 1;
                            sleep(Duration::from_millis(10)).await;
                        }
                        Err(e) => return Err(e),
                    }
                };
                Peer::server(&pipe, &endpoint.user, &instance)?;
                let key = endpoint.read_key()?;
                let mut challenge = Secret::default();
                pipe.read_exact(&mut challenge).await?;
                let packet = json!({"tool":tool,"arguments":args,"kind":if mcp{"MCP"}else{"CLI"}});
                send(&mut pipe, &key, &challenge, 0, &packet, REQUEST_LIMIT).await?;
                let answer = receive(&mut pipe, &key, &challenge, 1, RESPONSE_LIMIT).await?;
                let _ = pipe.write_u8(1).await;
                Ok(answer)
            })
            .await?
        })
    };
    request().unwrap_or_else(|_| contract::unavailable())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_frames_keep_direction_nonce_and_byte_limit() -> io::Result<()> {
        runtime()?.block_on(async {
            let key = random()?;
            let challenge = random()?;
            let value = json!({"kind":"CLI","tool":"context","arguments":{}});
            for (nonce, domain, limit, ok) in [
                (challenge, 0, REQUEST_LIMIT, true),
                (random()?, 0, REQUEST_LIMIT, false),
                (challenge, 1, REQUEST_LIMIT, false),
                (challenge, 0, 1, false),
            ] {
                let (mut a, mut b) = tokio::io::duplex(256);
                send(&mut a, &key, &challenge, 0, &value, REQUEST_LIMIT).await?;
                let r = receive(&mut b, &key, &nonce, domain, limit).await;
                assert_eq!(r.is_ok(), ok);
                if let Ok(reply) = r {
                    assert_eq!(reply, value);
                }
            }
            Ok(())
        })
    }
    #[test]
    fn exclusive_instance_cleans_up_and_rekeys_after_shutdown() {
        for bad in ["../", "x_y", "非法名称", "1234567890123456789012345"] {
            assert!(Endpoint::new(bad).is_err());
        }
        let name = format!("isolated-{:x}", std::process::id());
        let ep = Endpoint::new(&name).unwrap();
        let exe = std::env::current_exe().unwrap();
        let start = || Bridge::start_at(&name, &exe, |_, _, _| json!({}));
        let mut first = start().unwrap();
        let key = ep.read_key().unwrap();
        assert!(start().is_err());
        assert_eq!(key, ep.read_key().unwrap());
        first.stop();
        assert!(ep.read_key().is_err());
        let second = start().unwrap();
        assert_ne!(key, ep.read_key().unwrap());
        drop(second);
        assert!(ep.read_key().is_err());
    }
}

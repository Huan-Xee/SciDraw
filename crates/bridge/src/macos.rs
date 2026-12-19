//! macOS kernel checks. Neither an argv string nor a caller-supplied session
//! name is authoritative for pairing.
use std::ffi::OsStr;
use std::io::{self, ErrorKind};
use std::mem::{size_of, MaybeUninit};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Duration;

pub fn uid() -> libc::uid_t {
    // SAFETY: geteuid takes no arguments.
    unsafe { libc::geteuid() }
}

pub fn configure(stream: &UnixStream, seconds: u64) -> io::Result<libc::pid_t> {
    let timeout = Some(Duration::from_secs(seconds));
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;

    let (mut user, mut group, mut pid) = (0, 0, 0i32);
    let fd = stream.as_raw_fd();
    let mut size = size_of::<libc::pid_t>() as libc::socklen_t;
    let no_pipe = 1i32;
    // SAFETY: fd belongs to stream; the OS writes only the typed peer IDs
    // through the pointers, with LOCAL_PEERPID bounded by size.
    let valid = unsafe {
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_NOSIGPIPE,
            (&no_pipe as *const i32).cast(),
            size_of::<i32>() as libc::socklen_t,
        ) == 0
            && libc::getpeereid(fd, &mut user, &mut group) == 0
            && user == uid()
            && libc::getsockopt(
                fd,
                libc::SOL_LOCAL,
                libc::LOCAL_PEERPID,
                (&mut pid as *mut i32).cast(),
                &mut size,
            ) == 0
            && size as usize == size_of::<libc::pid_t>()
            && pid > 1
    };
    if !valid {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(pid)
}

fn process(pid: libc::pid_t) -> io::Result<libc::proc_bsdinfo> {
    if pid <= 1 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let mut buffer = MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    // SAFETY: proc_pidinfo writes the declared structure, and we read it
    // only on a full successful result of exactly that size.
    let info = unsafe {
        if libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            buffer.as_mut_ptr().cast(),
            size,
        ) != size
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        buffer.assume_init()
    };
    if info.pbi_uid != uid() || info.pbi_pid != pid as u32 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(info)
}

pub fn owner(pid: libc::pid_t, mcp: bool, executable: &Path) -> io::Result<libc::proc_bsdinfo> {
    let mut path = [0u8; 4096];
    // SAFETY: proc_pidpath receives a buffer of exactly path.len() bytes.
    let len = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
    if len <= 0
        || len as usize >= path.len()
        || Path::new(OsStr::from_bytes(&path[..len as usize])).canonicalize()? != executable
    {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let peer = process(pid)?;
    if !mcp {
        if let Ok(parent) = process(peer.pbi_ppid as libc::pid_t) {
            return Ok(parent);
        }
    }
    Ok(peer)
}

/// Block without periodic wakeups. Dropping the write half signals shutdown
/// even if an unauthenticated peer is parked in a worker thread.
pub fn incoming(listener: &UnixListener, stop: &UnixStream) -> bool {
    let mut fds = [listener.as_raw_fd(), stop.as_raw_fd()].map(|fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    });
    loop {
        // SAFETY: both descriptors are borrowed for the duration of poll.
        let result = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) };
        if result >= 0 {
            return fds[1].revents == 0 && fds[0].revents & libc::POLLIN != 0;
        }
        if io::Error::last_os_error().kind() != ErrorKind::Interrupted {
            return false;
        }
    }
}

/// The debug handoff driver automatically accepts its own synthetic requests.
/// Check the verified identity against the subprocess it spawned rather than
/// trusting the first pending connection.
pub fn is_test_client(client: &str, driver_pid: u32) -> bool {
    let mut fields = client.split('-');
    let kind = fields.next();
    let Some(pid) = fields.next().and_then(|s| s.parse::<libc::pid_t>().ok()) else {
        return false;
    };
    let Some(token) = fields.next() else {
        return false;
    };
    if fields.next().is_some()
        || token.len() != 12
        || !token.bytes().all(|b| b.is_ascii_hexdigit())
        || driver_pid < 2
    {
        return false;
    }
    match kind {
        Some("CLI") => pid > 1 && pid as u32 == driver_pid,
        Some("MCP") => process(pid).is_ok_and(|p| p.pbi_ppid == driver_pid),
        _ => false,
    }
}

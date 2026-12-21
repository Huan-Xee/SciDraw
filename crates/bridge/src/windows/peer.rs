//! Process identity is derived from the local pipe and process token, never
//! from JSON. Keep the process handle through authentication to avoid PID reuse.
use std::{
    ffi::OsString,
    io::{self, ErrorKind},
    mem::size_of,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{GetLastError, LocalFree, FILETIME, HANDLE, INVALID_HANDLE_VALUE, STILL_ACTIVE},
    Security::{
        Authorization::ConvertSidToStringSidW, GetTokenInformation, TokenUser, TOKEN_QUERY,
        TOKEN_USER,
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId},
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{
            GetCurrentProcess, GetExitCodeProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
            QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
};

pub(super) fn checked(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
pub(super) fn require(ok: bool) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(ErrorKind::PermissionDenied.into())
    }
}
/// Caller transfers a new, CloseHandle-compatible handle or an error sentinel.
pub(super) unsafe fn own(raw: HANDLE) -> io::Result<OwnedHandle> {
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::from_raw_os_error(
            unsafe { GetLastError() } as i32
        ));
    }
    // SAFETY: the handle is non-null, not the error sentinel and now uniquely owned.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}
fn sid(process: HANDLE) -> io::Result<String> {
    let mut raw = null_mut();
    // SAFETY: process is live and raw receives a query-only token. TOKEN_USER
    // and its SID both fit in this aligned buffer or the query fails closed.
    unsafe {
        checked(OpenProcessToken(process, TOKEN_QUERY, &mut raw))?;
        let token = own(raw)?;
        let mut words = [0usize; 128];
        let mut len = 0;
        checked(GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            words.as_mut_ptr().cast(),
            size_of_val(&words) as u32,
            &mut len,
        ))?;
        require(len as usize >= size_of::<TOKEN_USER>())?;
        let user = &*words.as_ptr().cast::<TOKEN_USER>();
        let mut text = null_mut();
        checked(ConvertSidToStringSidW(user.User.Sid, &mut text))?;
        let n = (0..256).take_while(|i| *text.add(*i) != 0).count();
        let value = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
        LocalFree(text.cast());
        require(value.starts_with("S-1-") && n < 256)?;
        Ok(value)
    }
}
fn session(pid: u32) -> io::Result<u32> {
    let mut id = 0;
    // SAFETY: only writes the session number for the supplied PID.
    checked(unsafe { ProcessIdToSessionId(pid, &mut id) })?;
    Ok(id)
}
#[derive(Clone)]
pub(super) struct User {
    pub sid: String,
    pub session: u32,
}
impl User {
    pub fn current() -> io::Result<Self> {
        // SAFETY: pseudo-handle is borrowed for the synchronous token query.
        Ok(Self {
            sid: sid(unsafe { GetCurrentProcess() })?,
            session: session(std::process::id())?,
        })
    }
}

pub(super) struct Peer {
    handle: OwnedHandle,
    pub pid: u32,
    pub born: u64,
}
impl Peer {
    fn open(pid: u32, user: &User) -> io::Result<Self> {
        require(pid > 1 && session(pid)? == user.session)?;
        // SAFETY: query-only handle, no inheritance. All FILETIME outputs
        // remain writable. The handle is closed on every exit.
        unsafe {
            let handle = own(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid))?;
            require(sid(handle.as_raw_handle())? == user.sid)?;
            let [mut start, mut end, mut kernel, mut cpu] = [FILETIME::default(); 4];
            checked(GetProcessTimes(
                handle.as_raw_handle(),
                &mut start,
                &mut end,
                &mut kernel,
                &mut cpu,
            ))?;
            let born = (u64::from(start.dwHighDateTime) << 32) | u64::from(start.dwLowDateTime);
            let peer = Self { handle, pid, born };
            peer.alive()?;
            Ok(peer)
        }
    }
    pub fn alive(&self) -> io::Result<()> {
        let mut status = 0;
        // SAFETY: borrowed process handle and writable output.
        checked(unsafe { GetExitCodeProcess(self.handle.as_raw_handle(), &mut status) })?;
        require(status == STILL_ACTIVE as u32)
    }
    pub fn image(&self) -> io::Result<PathBuf> {
        let mut buf = vec![0u16; 32768];
        let mut len = buf.len() as u32;
        // SAFETY: the length is in UTF-16 code units and updated on success.
        checked(unsafe {
            QueryFullProcessImageNameW(self.handle.as_raw_handle(), 0, buf.as_mut_ptr(), &mut len)
        })?;
        PathBuf::from(OsString::from_wide(&buf[..len as usize])).canonicalize()
    }
    pub fn parent(&self, user: &User) -> io::Result<Self> {
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        // SAFETY: the snapshot and fixed-sized entry belong to this query only.
        unsafe {
            let snap = own(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0))?;
            checked(Process32FirstW(snap.as_raw_handle(), &mut entry))?;
            while entry.th32ProcessID != self.pid {
                checked(Process32NextW(snap.as_raw_handle(), &mut entry))?;
            }
        }
        let parent = Self::open(entry.th32ParentProcessID, user)?;
        require(parent.born <= self.born)?;
        self.alive()?;
        Ok(parent)
    }
    pub fn client(pipe: &impl AsRawHandle, user: &User, expected: &Path) -> io::Result<Self> {
        let mut pid = 0;
        // SAFETY: a connected server-side pipe, output lives through call.
        checked(unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut pid) })?;
        let peer = Self::open(pid, user)?;
        require(peer.image()? == expected)?;
        Ok(peer)
    }
    pub fn server(pipe: &impl AsRawHandle, user: &User, instance: &str) -> io::Result<()> {
        let mut pid = 0;
        // SAFETY: a connected client-side pipe and stack-owned PID output.
        checked(unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) })?;
        let server = Self::open(pid, user)?;
        let image = server.image()?;
        let here = std::env::current_exe()?.canonicalize()?;
        let folder = here.parent().ok_or(ErrorKind::NotFound)?;
        let bundled = folder
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("bin"))
            && folder.parent().is_some_and(|root| {
                root.join("SciDraw.exe")
                    .canonicalize()
                    .is_ok_and(|p| p == image)
            });
        let development = folder
            .join("scidraw-desktop.exe")
            .canonicalize()
            .is_ok_and(|p| p == image);
        // Cargo's isolated integration harness hosts the pipe itself. Only
        // that direct parent, in its own PID-scoped test namespace, qualifies.
        let harness = cfg!(debug_assertions)
            && instance.starts_with(&format!("test-{pid:x}-"))
            && image
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with("bridge-"))
            && (image.starts_with(folder.join("deps"))
                || image.starts_with(folder.join("build").join("scidraw-cli")))
            && Self::open(std::process::id(), user)?.parent(user)?.pid == pid;
        require(bundled || development || harness)?;
        server.alive()
    }
}
pub fn is_test_client(client: &str, driver: u32) -> bool {
    let mut words = client.split('-');
    let kind = words.next();
    let Some(pid) = words.next().and_then(|v| v.parse::<u32>().ok()) else {
        return false;
    };
    let Some(token) = words.next() else {
        return false;
    };
    if words.next().is_some()
        || driver < 2
        || token.len() != 12
        || !token.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return false;
    }
    match kind {
        Some("CLI") => pid == driver,
        Some("MCP") => User::current()
            .and_then(|u| Peer::open(pid, &u)?.parent(&u))
            .is_ok_and(|p| p.pid == driver),
        _ => false,
    }
}

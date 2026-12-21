//! Local, per-session named objects. The secret lives only as long as
//! the bridge, in a page-file-backed mapping with a protected owner DACL.
use super::peer::{checked, own, require, User};
use crate::protocol::{valid_instance, Secret};
use std::{
    io::{self, ErrorKind},
    mem::size_of,
    os::windows::io::{AsRawHandle, OwnedHandle},
    ptr::null_mut,
};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::{
    Foundation::{GetLastError, LocalFree, ERROR_ALREADY_EXISTS, INVALID_HANDLE_VALUE},
    Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
        SECURITY_ATTRIBUTES,
    },
    System::Memory::{
        CreateFileMappingW, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ,
        FILE_MAP_WRITE, PAGE_READWRITE,
    },
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[derive(Clone)]
pub(super) struct Endpoint {
    pub pipe: String,
    mapping: Vec<u16>,
    pub user: User,
}
impl Endpoint {
    pub fn new(instance: &str) -> io::Result<Self> {
        if !valid_instance(instance) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let user = User::current()?;
        let name = format!("SciDraw-{}-{}-{instance}", user.sid, user.session);
        Ok(Self {
            pipe: format!(r"\\.\pipe\{name}"),
            mapping: wide(&format!(r"Local\{name}-session")),
            user,
        })
    }
    fn secure<T>(
        &self,
        create: impl FnOnce(&mut SECURITY_ATTRIBUTES) -> io::Result<T>,
    ) -> io::Result<T> {
        // The SID was returned by ConvertSidToStringSidW. No client data
        // enters the security descriptor. Do not inherit a default pipe ACL.
        let policy = wide(&format!("D:P(A;;GA;;;{})", self.user.sid));
        let mut descriptor = null_mut();
        // SAFETY: Windows allocates a self-contained descriptor. The object
        // creation call copies it synchronously before LocalFree.
        unsafe {
            checked(ConvertStringSecurityDescriptorToSecurityDescriptorW(
                policy.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            ))?;
            let result = create(&mut SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor,
                bInheritHandle: 0,
            });
            LocalFree(descriptor);
            result
        }
    }
    pub fn server(&self, first: bool) -> io::Result<NamedPipeServer> {
        self.secure(|attrs| {
            // SAFETY: secure() keeps the SECURITY_ATTRIBUTES and descriptor
            // alive until CreateNamedPipeW has returned.
            unsafe {
                ServerOptions::new()
                    .first_pipe_instance(first)
                    .reject_remote_clients(true)
                    .create_with_security_attributes_raw(
                        &self.pipe,
                        std::ptr::from_mut(attrs).cast(),
                    )
            }
        })
    }
    pub fn publish(&self, key: &Secret) -> io::Result<OwnedHandle> {
        self.secure(|attrs| {
            // SAFETY: page-file mapping, non-inheritable and exactly one
            // fixed-length key. Never touch an existing mapping.
            unsafe {
                let raw = CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    attrs,
                    PAGE_READWRITE,
                    0,
                    key.len() as u32,
                    self.mapping.as_ptr(),
                );
                let status = GetLastError();
                let file = own(raw)?;
                if status == ERROR_ALREADY_EXISTS {
                    return Err(ErrorKind::AlreadyExists.into());
                }
                let view = MapViewOfFile(file.as_raw_handle(), FILE_MAP_WRITE, 0, 0, key.len());
                require(!view.Value.is_null())?;
                std::ptr::copy_nonoverlapping(key.as_ptr(), view.Value.cast::<u8>(), key.len());
                checked(UnmapViewOfFile(view))?;
                Ok(file)
            }
        })
    }
    pub fn read_key(&self) -> io::Result<Secret> {
        let mut key = Secret::default();
        // SAFETY: a read-only, non-inherited handle and an exactly-sized view.
        unsafe {
            let file = own(OpenFileMappingW(FILE_MAP_READ, 0, self.mapping.as_ptr()))?;
            let view = MapViewOfFile(file.as_raw_handle(), FILE_MAP_READ, 0, 0, key.len());
            require(!view.Value.is_null())?;
            std::ptr::copy_nonoverlapping(view.Value.cast::<u8>(), key.as_mut_ptr(), key.len());
            checked(UnmapViewOfFile(view))?;
        }
        Ok(key)
    }
}

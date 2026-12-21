//! An agent can name a file, never the directory. Pin the folder chosen in
//! the native panel. All lookups, staging and publication are descriptor-relative.
use super::*;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd};

pub struct OutputDirectory {
    dir: File,
    path: PathBuf,
}
fn changed() -> Error {
    Error::new(ErrorKind::InvalidData, "输出位置已变化，请重新授权。")
}

impl OutputDirectory {
    pub fn open(path: &Path) -> io::Result<Self> {
        let dir = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(path)?;
        let location = Self {
            dir,
            path: path.to_path_buf(),
        };
        location.verify()?;
        Ok(location)
    }
    fn verify(&self) -> io::Result<()> {
        let before = self.dir.metadata()?;
        let now = fs::symlink_metadata(&self.path)?;
        if !now.is_dir() || before.ino() != now.ino() || before.dev() != now.dev() {
            return Err(changed());
        }
        Ok(())
    }
    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self {
            dir: self.dir.try_clone()?,
            path: self.path.clone(),
        })
    }
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn relative(&self, name: &CString, flags: i32) -> io::Result<File> {
        // SAFETY: the borrowed directory and NUL-terminated leaf remain live for openat.
        // The new descriptor is owned by the returned File exactly once.
        let raw = unsafe {
            libc::openat(
                self.dir.as_raw_fd(),
                name.as_ptr(),
                flags | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
                0o600 as libc::c_int,
            )
        };
        if raw < 0 {
            return Err(Error::last_os_error());
        }
        Ok(unsafe { File::from_raw_fd(raw) })
    }

    fn lock_original(&self, name: &CString, digest: &str) -> io::Result<File> {
        let mut file = self.relative(name, libc::O_RDONLY).map_err(|_| changed())?;
        file.try_lock().map_err(|_| changed())?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > MAX {
            return Err(changed());
        }
        let mut hash = Sha256::new();
        let bytes = io::copy(&mut (&mut file).take(meta.len()), &mut hash)?;
        let after = self.relative(name, libc::O_RDONLY)?.metadata()?;
        if bytes != meta.len()
            || meta.len() != after.len()
            || meta.dev() != after.dev()
            || meta.ino() != after.ino()
            || meta.mtime() != after.mtime()
            || meta.mtime_nsec() != after.mtime_nsec()
            || format!("{:x}", hash.finalize()) != digest
        {
            return Err(changed());
        }
        Ok(file)
    }

    /// Only a previously bound document can supply an expected digest.
    /// For a new project or an export, require an atomic, exclusive rename.
    pub fn write(&self, name: &str, data: &[u8], expected: Option<&str>) -> io::Result<()> {
        if name.trim() != name
            || name.is_empty()
            || name.starts_with('.')
            || name.len() > 255
            || name.contains(['/', '\\', ':'])
            || name.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            return Err(Error::new(ErrorKind::InvalidInput, "只允许单个文件名。"));
        }
        self.verify()?;
        let dst = CString::new(name)?;
        let tmp = CString::new(format!(".scidraw-{}.tmp", Uuid::new_v4()))?;
        let fd = self.dir.as_raw_fd();
        let mut stage = self.relative(&tmp, libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL)?;
        let mut commit = || -> io::Result<()> {
            stage.write_all(data)?;
            stage.sync_all()?;
            let _lock = expected
                .map(|digest| self.lock_original(&dst, digest))
                .transpose()?;
            self.verify()?;
            let flags = if expected.is_none() {
                libc::RENAME_EXCL
            } else {
                0
            };
            // SAFETY: both leaves are valid C strings relative to the same open directory.
            if unsafe { libc::renameatx_np(fd, tmp.as_ptr(), fd, dst.as_ptr(), flags) } != 0 {
                return Err(Error::last_os_error());
            }
            let _ = self.dir.sync_all();
            Ok(())
        };
        let result = commit();
        if result.is_err() {
            // SAFETY: this is our own exclusively created staging leaf.
            unsafe {
                libc::unlinkat(fd, tmp.as_ptr(), 0);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approved_directory_is_pinned_and_new_files_are_exclusive() -> io::Result<()> {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let path = root.join("approved");
        fs::create_dir_all(&path)?;
        let dir = OutputDirectory::open(&path)?;
        for name in [
            "",
            "../a",
            "d/x",
            "/tmp/z",
            "\\bad",
            "a:b",
            ".hidden",
            "a\n",
            "a\u{202e}fdp",
        ] {
            assert_eq!(
                dir.write(name, b"no", None).unwrap_err().kind(),
                ErrorKind::InvalidInput
            );
        }
        dir.write("图 1.pdf", b"first", None)?;
        assert_eq!(
            dir.write("图 1.pdf", b"no", None).unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        std::os::unix::fs::symlink(path.join("图 1.pdf"), path.join("link"))?;
        assert!(dir.write("link", b"no", Some(&digest(b"first"))).is_err());
        assert!(dir
            .write("图 1.pdf", b"no", Some(&digest(b"changed")))
            .is_err());
        assert_eq!(fs::read(path.join("图 1.pdf"))?, b"first");
        dir.write("图 1.pdf", b"next", Some(&digest(b"first")))?;
        assert_eq!(fs::read(path.join("图 1.pdf"))?, b"next");
        fs::rename(&path, root.join("moved"))?;
        fs::create_dir(&path)?;
        assert!(dir.write("no", b"no", None).is_err());
        assert_eq!(fs::read_dir(&path)?.count(), 0);
        assert_eq!(fs::read_dir(root.join("moved"))?.count(), 2);
        fs::remove_dir_all(root)
    }
}

//! Agent files always stay in a native-panel-selected folder. Retain its
//! original volume/file ID, and pin each ordinary ancestor against rename for
//! the duration of a write. Network paths and reparse points are not grants.
use super::{reject_reparse, stamp};
use crate::{save, CONFLICT};
use std::{
    fs::{File, OpenOptions},
    io::{self, ErrorKind},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Component, Path, PathBuf, Prefix},
};
use windows_sys::Win32::{
    Storage::FileSystem::{
        GetDriveTypeW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE,
    },
    System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
};

fn changed() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "输出位置已变化，请重新授权。")
}

fn handle(path: &Path, pin: bool) -> io::Result<File> {
    let mut share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    if !pin {
        share |= FILE_SHARE_DELETE;
    }
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY)
        .share_mode(share)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let info = file.metadata()?;
    reject_reparse(&info)?;
    if !info.is_dir() {
        return Err(changed());
    }
    Ok(file)
}

fn valid_name(name: &str) -> bool {
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"))
        .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n));
    !reserved && !name.is_empty() && name.len() <= 255 && name.trim()==name
        && !name.starts_with('.') && !name.ends_with('.')
        && !name.chars().any(|c| c.is_control() || matches!(c,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

pub struct OutputDirectory {
    dir: File,
    path: PathBuf,
}
impl OutputDirectory {
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut components = path.components();
        let Some(Component::Prefix(prefix)) = components.next() else {
            return Err(changed());
        };
        if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
            || components.next() != Some(Component::RootDir)
            || components.any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(changed());
        }
        let root = path.ancestors().last().ok_or_else(changed)?;
        let drive: Vec<_> = root.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: a NUL-terminated absolute drive root lives through the call.
        if !matches!(
            unsafe { GetDriveTypeW(drive.as_ptr()) },
            DRIVE_FIXED | DRIVE_REMOVABLE
        ) {
            return Err(changed());
        }
        let location = Self {
            dir: handle(path, false)?,
            path: path.to_owned(),
        };
        location.pin()?;
        Ok(location)
    }
    fn pin(&self) -> io::Result<Vec<File>> {
        let parts: Vec<_> = self.path.ancestors().collect();
        // Start at the drive root. A different directory at the old path
        // must not inherit permissions, even when its name is identical.
        let pinned: Vec<_> = parts
            .into_iter()
            .rev()
            .map(|p| handle(p, true))
            .collect::<io::Result<_>>()?;
        let before = stamp(&self.dir)?;
        let now = stamp(pinned.last().ok_or_else(changed)?)?;
        if before.0 != now.0 || before.1 != now.1 || before.1 == 0 {
            return Err(changed());
        }
        Ok(pinned)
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
    pub fn write(&self, name: &str, data: &[u8], expected: Option<&str>) -> io::Result<()> {
        if !valid_name(name) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let _pins = self.pin().map_err(|_| changed())?;
        let path = self.path.join(name);
        save(&path, data, expected).map_err(|reason| {
            if reason == CONFLICT {
                changed()
            } else if expected.is_none() && path.symlink_metadata().is_ok() {
                ErrorKind::AlreadyExists.into()
            } else {
                io::Error::other(reason)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn approved_folder_is_pinned_and_device_and_stream_names_are_rejected() -> io::Result<()> {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = root.join("approved");
        fs::create_dir_all(&path)?;
        let dir = OutputDirectory::open(&path)?;
        for name in [
            "",
            "a/b",
            "..\\ab",
            "a:b",
            "c:\\data",
            "file.pdf:meta",
            "NUL",
            "AUX .pdf",
            "com1.png",
            "LPT³.pdf",
            "a*",
            "bad.",
            " con.txt",
            ".hidden",
            "a\n",
            "a\u{202e}fdp",
        ] {
            assert_eq!(
                dir.write(name, b"no", None).unwrap_err().kind(),
                ErrorKind::InvalidInput,
                "{name}"
            );
        }
        dir.write("图 1.pdf", b"first", None)?;
        assert_eq!(
            dir.write("图 1.pdf", b"no", None).unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        assert!(dir
            .write("图 1.pdf", b"no", Some(&crate::digest(b"no")))
            .is_err());
        assert_eq!(fs::read(path.join("图 1.pdf"))?, b"first");
        dir.write("图 1.pdf", b"next", Some(&crate::digest(b"first")))?;
        assert_eq!(fs::read(path.join("图 1.pdf"))?, b"next");
        let pins = dir.pin()?;
        let moved = root.join("moved");
        assert!(fs::rename(&path, &moved).is_err());
        drop(pins);
        fs::rename(&path, &moved)?;
        fs::create_dir(&path)?;
        assert!(dir.write("no.pdf", b"no", None).is_err());
        assert_eq!(fs::read_dir(&path)?.count(), 0);
        assert_eq!(fs::read_dir(&moved)?.count(), 1);
        drop(dir);
        fs::remove_dir_all(root)
    }
}

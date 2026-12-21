//! Windows operations for user-selected documents and local recovery.
//! Agent writes require a separate, directory-bound capability.
use super::{journal::Stamp, Res, CONFLICT};
use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::os::windows::{
    ffi::OsStrExt,
    fs::{MetadataExt, OpenOptionsExt},
    io::AsRawHandle,
};
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, MoveFileExW, BY_HANDLE_FILE_INFORMATION,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, MOVEFILE_WRITE_THROUGH,
};

pub(super) fn no_follow(options: &mut OpenOptions) {
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
}

pub(super) fn reject_reparse(m: &Metadata) -> io::Result<()> {
    if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "请选择本机普通文件或目录。",
        ));
    }
    Ok(())
}

pub(super) fn open(path: &Path) -> io::Result<File> {
    let mut opts = OpenOptions::new();
    no_follow(&mut opts);
    let file = opts.read(true).open(path)?;
    reject_reparse(&file.metadata()?)?;
    Ok(file)
}

pub(super) fn stamp(file: &File) -> io::Result<Stamp> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the File owns a live handle and info is writable for the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let pair = |hi: u32, lo: u32| (u64::from(hi) << 32) | u64::from(lo);
    Ok(Stamp(
        info.dwVolumeSerialNumber.into(),
        pair(info.nFileIndexHigh, info.nFileIndexLow),
        pair(info.nFileSizeHigh, info.nFileSizeLow),
        info.ftLastWriteTime.dwHighDateTime.into(),
        info.ftLastWriteTime.dwLowDateTime.into(),
    ))
}

pub(super) fn same_file(file: &File, before: &Metadata, path: &Path) -> Res<bool> {
    let current = open(path).map_err(|_| CONFLICT)?;
    let after = current.metadata().map_err(|_| CONFLICT)?;
    Ok(before.len() == after.len()
        && before.last_write_time() == after.last_write_time()
        && stamp(file).map_err(|_| CONFLICT)? == stamp(&current).map_err(|_| CONFLICT)?)
}

pub(super) fn publish_new(stage: &Path, path: &Path) -> io::Result<()> {
    let wide = |p: &Path| -> io::Result<Vec<u16>> {
        let mut name: Vec<_> = p.as_os_str().encode_wide().collect();
        if name.contains(&0) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        name.push(0);
        Ok(name)
    };
    let (from, to) = (wide(stage)?, wide(path)?);
    // SAFETY: the buffers live through the call. No replace or cross-volume copy.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

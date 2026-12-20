//! Publish generated files only after their complete contents are on disk.
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let pending = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = File::create_new(&pending)?;
    if let Err(e) = file
        .write_all(bytes)
        .and_then(|()| fs::rename(&pending, path))
    {
        let _ = fs::remove_file(&pending);
        return Err(e);
    }
    Ok(())
}

//! Deterministic, in-memory ZIP32 for .scidraw and .scidrawpack. Never extract an
//! archive into a directory. Local records must exactly partition the bytes
//! before the central directory, including their headers and names.
mod object;
pub mod photo;
pub use object::object;

use flate2::{write::DeflateEncoder, Compression, Decompress, FlushDecompress, Status};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::io::Write;

const MAX_ARCHIVE: usize = 32 * 1024 * 1024;
const MAX_MEMBER: usize = 8 * 1024 * 1024;
const MAX_TOTAL: usize = 128 * 1024 * 1024;
const MAX_ENTRIES: usize = 1000;
const CHECKSUMS: &str = "checksums.json";
const CORRUPT: &str = "压缩包损坏，或使用了不支持的 ZIP 格式。";
const OVERSIZED: &str = "压缩包超过容量或文件数量限制。";
const MISMATCH: &str = "checksums.json 缺失，或与包内文件列表不一致。";
const LOCAL: u32 = 0x04034b50;
const CENTRAL: u32 = 0x02014b50;
const END: u32 = 0x06054b50;

type Files = BTreeMap<String, Vec<u8>>;

pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn register(path: &str, seen: &mut HashSet<String>) -> Result<(), String> {
    if !(1..=160).contains(&path.len())
        || !path
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'.' | b'/' | b'_'))
        || path.split('/').count() > 9
        || path
            .split('/')
            .any(|p| p.is_empty() || p.starts_with('.') || p.ends_with('.'))
        || !seen.insert(path.to_ascii_lowercase())
    {
        return Err("压缩包内存在重复、不安全或过长的路径。".into());
    }
    Ok(())
}

fn check_contents(bytes: &[u8]) -> Result<(), String> {
    if bytes.starts_with(b"PK\x03\x04")
        || bytes.starts_with(b"PK\x05\x06")
        || bytes.starts_with(b"\x1f\x8b")
        || bytes.starts_with(b"7z\xbc\xaf\x27\x1c")
    {
        return Err("不支持嵌套的压缩文件。".into());
    }
    Ok(())
}

/// Add a fresh checksum map, sort file names, and pin timestamps and permissions.
pub fn pack(files: &Files) -> Result<Vec<u8>, String> {
    if files.len() >= MAX_ENTRIES {
        return Err(OVERSIZED.into());
    }
    let mut seen = HashSet::new();
    register(CHECKSUMS, &mut seen)?;
    let mut total = 0;
    let mut checks = BTreeMap::new();
    let mut members = BTreeMap::new();
    for (path, bytes) in files {
        register(path, &mut seen)?;
        check_contents(bytes)?;
        if bytes.len() > MAX_MEMBER || total + bytes.len() > MAX_TOTAL {
            return Err(OVERSIZED.into());
        }
        total += bytes.len();
        checks.insert(path, digest(bytes));
        members.insert(path.as_str(), bytes.as_slice());
    }
    let manifest = serde_json::to_vec(&checks).map_err(|_| MISMATCH)?;
    if total + manifest.len() > MAX_TOTAL {
        return Err(OVERSIZED.into());
    }
    members.insert(CHECKSUMS, &manifest);
    let count = members.len() as u16;
    let mut out = Vec::new();
    let mut index = Vec::new();
    for (name, bytes) in members {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(bytes).map_err(|_| CORRUPT)?;
        let zipped = encoder.finish().map_err(|_| CORRUPT)?;
        let (method, body) = if zipped.len() < bytes.len() {
            (8u16, zipped.as_slice())
        } else {
            (0u16, bytes)
        };
        if out.len() + index.len() + 30 + 46 + 2 * name.len() + body.len() + 22 > MAX_ARCHIVE {
            return Err(OVERSIZED.into());
        }
        let offset = out.len() as u32;
        // Version through extra-field length are identical in both headers.
        let mut fields = Vec::with_capacity(26);
        for field in [20u16, 0, method, 0, 0x5c21] {
            // 2026-01-01
            fields.extend_from_slice(&field.to_le_bytes());
        }
        for field in [
            crc32fast::hash(bytes),
            body.len() as u32,
            bytes.len() as u32,
        ] {
            fields.extend_from_slice(&field.to_le_bytes());
        }
        fields.extend_from_slice(&(name.len() as u16).to_le_bytes());
        fields.extend_from_slice(&0u16.to_le_bytes());

        out.extend_from_slice(&LOCAL.to_le_bytes());
        out.extend_from_slice(&fields);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(body);

        index.extend_from_slice(&CENTRAL.to_le_bytes());
        index.extend_from_slice(&0x0314u16.to_le_bytes());
        index.extend_from_slice(&fields);
        index.extend_from_slice(&[0; 6]); // comment, disk, internal attributes
        index.extend_from_slice(&(0o100644u32 << 16).to_le_bytes());
        index.extend_from_slice(&offset.to_le_bytes());
        index.extend_from_slice(name.as_bytes());
    }
    let offset = out.len() as u32;
    out.extend_from_slice(&index);
    out.extend_from_slice(&END.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&(index.len() as u32).to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    Ok(out)
}

// All field offsets below are fixed and relative to an already bounded header.
fn short(header: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([header[i], header[i + 1]])
}
fn long(header: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]])
}

struct Member<'a> {
    name: &'a str,
    offset: usize,
    body: &'a [u8],
    method: u16,
    size: usize,
    crc: u32,
}

impl Member<'_> {
    fn decode(&self) -> Result<Vec<u8>, String> {
        let bytes = if self.method == 0 {
            if self.body.len() != self.size {
                return Err(CORRUPT.into());
            }
            self.body.to_vec()
        } else {
            // One extra byte distinguishes an exactly full buffer from a
            // forged size. Raw DEFLATE must consume the entire input stream.
            let mut out = vec![0; self.size + 1];
            let mut stream = Decompress::new(false);
            let status = stream
                .decompress(self.body, &mut out, FlushDecompress::Finish)
                .map_err(|_| CORRUPT)?;
            if status != Status::StreamEnd
                || stream.total_in() != self.body.len() as u64
                || stream.total_out() != self.size as u64
            {
                return Err(CORRUPT.into());
            }
            out.truncate(self.size);
            out
        };
        if self.crc != crc32fast::hash(&bytes) {
            return Err(format!("{} 的 CRC 校验失败。", self.name));
        }
        check_contents(&bytes)?;
        Ok(bytes)
    }
}

/// Verify topology, aggregate limits, CRC32, and checksums before returning any
/// member. The returned files exclude the generated checksums.json.
pub fn unpack(data: &[u8]) -> Result<Files, String> {
    if data.len() > MAX_ARCHIVE {
        return Err(OVERSIZED.into());
    }
    let end = data.len().checked_sub(22).ok_or(CORRUPT)?;
    let eos = &data[end..];
    let count = short(eos, 10) as usize;
    let index = long(eos, 16) as usize;
    if long(eos, 0) != END
        || long(eos, 4) != 0
        || short(eos, 8) as usize != count
        || short(eos, 20) != 0
        || !(1..=MAX_ENTRIES).contains(&count)
        || index.checked_add(long(eos, 12) as usize) != Some(end)
    {
        return Err(CORRUPT.into());
    }

    let mut seen = HashSet::new();
    let mut total = 0;
    let mut members = Vec::with_capacity(count);
    let mut directory = &data[index..end];
    for _ in 0..count {
        let header = directory.get(..46).ok_or(CORRUPT)?;
        let flags = short(header, 8);
        let method = short(header, 10);
        let crc = long(header, 16);
        let compressed = long(header, 20) as usize;
        let size = long(header, 24) as usize;
        let len = short(header, 28) as usize;
        let attributes = long(header, 38);
        let offset = long(header, 42) as usize;
        // Only regular files without extra fields, split disks, encryption,
        // descriptors, or comments. Reject symlinks and DOS directories.
        if long(header, 0) != CENTRAL
            || flags & !0x806 != 0
            || !matches!(method, 0 | 8)
            || !matches!((attributes >> 16) & 0xf000, 0 | 0x8000)
            || attributes & 0x10 != 0
            || long(header, 30) != 0
            || short(header, 34) != 0
            || len > 160
        {
            return Err(CORRUPT.into());
        }
        let name = std::str::from_utf8(directory.get(46..46 + len).ok_or(CORRUPT)?)
            .map_err(|_| CORRUPT)?;
        register(name, &mut seen)?;
        directory = &directory[46 + len..];
        if size > MAX_MEMBER || total + size > MAX_TOTAL {
            return Err(OVERSIZED.into());
        }
        total += size;

        let local = data.get(offset..index).ok_or(CORRUPT)?;
        let record = local.get(..30 + len).ok_or(CORRUPT)?;
        if long(record, 0) != LOCAL
            || short(record, 6) != flags
            || short(record, 8) != method
            || long(record, 14) != crc
            || long(record, 18) as usize != compressed
            || long(record, 22) as usize != size
            || short(record, 26) as usize != len
            || short(record, 28) != 0
            || &record[30..] != name.as_bytes()
        {
            return Err(CORRUPT.into());
        }
        let body = local[30 + len..].get(..compressed).ok_or(CORRUPT)?;
        members.push(Member {
            name,
            offset,
            body,
            method,
            size,
            crc,
        });
    }
    let mut cursor = 0;
    members.sort_by_key(|m| m.offset);
    for member in &members {
        if member.offset != cursor {
            return Err(CORRUPT.into());
        }
        cursor += 30 + member.name.len() + member.body.len();
    }
    if cursor != index || !directory.is_empty() {
        return Err(CORRUPT.into());
    }

    let mut files = BTreeMap::new();
    for member in members {
        files.insert(member.name.to_owned(), member.decode()?);
    }
    let raw = files.remove(CHECKSUMS).ok_or(MISMATCH)?;
    let value = object(&raw).map_err(|e| format!("{CHECKSUMS} {e}"))?;
    let checks = value.as_object().ok_or(MISMATCH)?;
    if checks.len() != files.len()
        || !files
            .keys()
            .all(|name| checks.get(name).is_some_and(|v| v.is_string()))
    {
        return Err(MISMATCH.into());
    }
    for (name, bytes) in &files {
        if checks[name] != digest(bytes) {
            return Err(format!("{name} 的 SHA-256 校验失败，请重新获取文件。"));
        }
    }
    Ok(files)
}

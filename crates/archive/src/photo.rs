//! Photos in a project are metadata-free, single-frame PNG assets produced
//! by the desktop importer. Never follow external URLs or resolve user paths.
use base64::prelude::*;
use serde_json::Value;

pub const MAX_BYTES: usize = 6 * 1024 * 1024;
pub const MAX_EDGE: usize = 4096;
const BAD: &str = "照片数据与像素尺寸或校验值不一致。";
pub fn encode(bytes: &[u8]) -> String {
    BASE64_STANDARD.encode(bytes)
}
pub fn bytes(data: &Value, params: &Value) -> Result<Vec<u8>, String> {
    let value = data
        .as_str()
        .filter(|s| s.len() <= MAX_BYTES * 4 / 3)
        .ok_or(BAD)?;
    let bytes = BASE64_STANDARD.decode(value).map_err(|_| BAD)?;
    verify(&bytes, params)?;
    Ok(bytes)
}
// ImageIO adds a new eXIf block even when encoding a fresh sRGB surface.
// Copy only the canonical pixel and colour chunks, preserving their CRCs.
fn allowed(tag: &[u8]) -> bool {
    matches!(
        tag,
        b"IHDR" | b"IDAT" | b"IEND" | b"sRGB" | b"gAMA" | b"cHRM" | b"PLTE" | b"tRNS"
    )
}
pub fn strip_metadata(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = data.get(..8).ok_or(BAD)?.to_vec();
    let mut rest = &data[8..];
    while !rest.is_empty() {
        if rest.len() < 12 {
            return Err(BAD.into());
        }
        let len = 12 + u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
        let chunk = rest.get(..len).ok_or(BAD)?;
        if allowed(&chunk[4..8]) {
            out.extend_from_slice(chunk);
        }
        rest = &rest[len..];
    }
    Ok(out)
}
pub fn verify(bytes: &[u8], p: &Value) -> Result<(), String> {
    if !(57..=MAX_BYTES).contains(&bytes.len())
        || !bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
        || !bytes.ends_with(b"\0\0\0\0IEND\xaeB\x60\x82")
        || p["key"] != super::digest(bytes)
    {
        return Err(BAD.into());
    }
    let num = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
    for (i, d) in [num(&bytes[16..]), num(&bytes[20..])]
        .into_iter()
        .enumerate()
    {
        if !(1..=MAX_EDGE).contains(&d) || p["pixels"][i] != d {
            return Err(BAD.into());
        }
    }
    // A forged header must not let a multi-frame source or a second IHDR
    // bypass the decoded-pixel limits. ImageIO still validates the pixels.
    let mut rest = &bytes[8..];
    let mut payload = false;
    while rest.len() >= 12 {
        let end = num(rest) + 8;
        if rest.len() < end + 4 || crc32fast::hash(&rest[4..end]) as usize != num(&rest[end..]) {
            return Err(BAD.into());
        }
        match &rest[4..8] {
            b"IEND" if rest.len() == 12 && payload => return Ok(()),
            b"IDAT" => payload = true,
            b"IHDR" if rest.len() == bytes.len() - 8 => (),
            b"IHDR" | b"IEND" => return Err(BAD.into()),
            tag if allowed(tag) => (),
            _ => return Err(BAD.into()),
        }
        rest = &rest[end + 4..];
    }
    Err(BAD.into())
}

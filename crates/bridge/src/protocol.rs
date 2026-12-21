//! Both transports authenticate bounded, direction-specific JSON frames.
use super::contract;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::io::{self, ErrorKind};

pub(super) const UNAVAILABLE: &str =
    "无法连接 SciDraw。请启动桌面应用，启用外部 Agent 并使用随附的 scidraw。";
pub(super) const MAX_WORKERS: usize = 8;
pub(super) const REQUEST_LIMIT: usize = contract::LIMIT + 256;
pub(super) const RESPONSE_LIMIT: usize = 8 * contract::LIMIT;
pub(super) type Secret = [u8; 32];
pub(super) type Tag = Hmac<Sha256>;

pub(super) fn random() -> io::Result<Secret> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| ErrorKind::Other)?;
    Ok(bytes)
}

pub(super) fn instance() -> Result<String, String> {
    // Keep an existing client's chosen instance isolated after upgrading.
    // Both variable names select the same new endpoint namespace.
    std::env::var_os("SCIDRAW_BRIDGE_INSTANCE")
        .or_else(|| std::env::var_os("SFIG_BRIDGE_INSTANCE"))
        .unwrap_or_default()
        .into_string()
        .map_err(|_| "SCIDRAW_BRIDGE_INSTANCE 必须是 UTF-8。".into())
}

// The domain byte distinguishes the two directions of each fresh challenge.
pub(super) fn authenticate(key: &Secret, challenge: &Secret, domain: u8, body: &[u8]) -> Tag {
    let mut mac = Tag::new_from_slice(key).expect("fixed-length HMAC key");
    mac.update(challenge);
    mac.update(&[domain]);
    mac.update(body);
    mac
}

pub(super) fn valid_instance(name: &str) -> bool {
    name.len() <= 24 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

//! Authenticated local IPC for SciDraw. No TCP listener or background daemon.
//! The host independently grants access to each verified process identity.
pub mod contract;
mod protocol;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod wire;

#[cfg(target_os = "macos")]
pub use wire::{call, Bridge};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{call, is_test_client, Bridge};

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

pub fn cli_path() -> Result<PathBuf, String> {
    std::env::current_exe()
        .map(|path| {
            // Windows filenames are case-insensitive. A portable SciDraw.exe
            // must not recursively launch itself when the user requests CLI.
            #[cfg(windows)]
            if path
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("SciDraw.exe"))
            {
                return path.with_file_name("bin").join("scidraw.exe");
            }
            path.with_file_name(format!("scidraw{}", std::env::consts::EXE_SUFFIX))
        })
        .map_err(|_| "无法定位随附的 scidraw。".into())
}

/// Run on a background thread. Exercise the actual sidecar and pairing channel
/// without asking for document access or reusing a GUI process identity.
pub fn doctor() -> Result<Value, String> {
    let mut cli = Command::new(cli_path()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cli.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let output = cli
        .args(["doctor", "--json"])
        .output()
        .map_err(|_| "无法启动随附的 scidraw。")?;
    let result = contract::parse(&output.stdout).ok_or("无法读取 scidraw 诊断结果。")?;
    if !output.status.success() || result["reachable"] != true {
        return Err(result["message"]
            .as_str()
            .unwrap_or("连接未启用，请先打开本机桥接")
            .into());
    }
    Ok(result)
}

#[cfg(target_os = "macos")]
pub use macos::is_test_client;

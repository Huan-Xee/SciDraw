//! Check a fixed public release feed. Never pass URLs, paths or installer
//! arguments from the webview, release notes or the user's document to the OS.
use crate::platform;
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{sync::Mutex, time::Duration};
use tauri::{State, WebviewWindow};

const FEED: &str = "https://api.github.com/repos/Huan-Xee/SciDraw/releases/latest";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Default, Serialize)]
pub struct Reminders {
    skip: String,
    today: String,
}

impl Reminders {
    pub fn load(value: &Value) -> Self {
        Self {
            skip: value["skip"].as_str().unwrap_or_default().to_owned(),
            today: value["today"].as_str().unwrap_or_default().to_owned(),
        }
    }
    fn muted(&self, version: &Version, today: &str) -> bool {
        self.today == today || stable(&self.skip).is_some_and(|skipped| *version <= skipped)
    }
}

fn stable(text: &str) -> Option<Version> {
    let version = Version::parse(text).ok()?;
    (version.pre.is_empty() && version.build.is_empty()).then_some(version)
}

fn package(version: &Version, os: &str, cpu: &str) -> Option<String> {
    let target = match (os, cpu) {
        ("macos", "aarch64") => "macOS-arm64.dmg",
        ("macos", "x86_64") => "macOS-x86_64.dmg",
        ("windows", "x86_64") => "Windows-x64.zip",
        ("windows", "aarch64") => "Windows-arm64.zip",
        ("windows", "x86") => "Windows-x86.zip",
        _ => return None,
    };
    Some(format!("SciDraw-{version}-{target}"))
}

#[derive(Debug, PartialEq)]
struct Release {
    version: Version,
    filename: String,
}

impl Release {
    fn url(&self) -> String {
        format!(
            "https://github.com/Huan-Xee/SciDraw/releases/download/v{}/{}",
            self.version, self.filename
        )
    }
}

// Only an uploaded installer for this architecture counts. A release can be
// published before all binaries finish uploading, or contain just examples.
fn release(data: &Value, current: &str, os: &str, cpu: &str) -> Result<Option<Release>, ()> {
    if data["draft"] != false || data["prerelease"] != false {
        return Err(());
    }
    let tag = data["tag_name"]
        .as_str()
        .and_then(|t| t.strip_prefix('v'))
        .ok_or(())?;
    let version = stable(tag).ok_or(())?;
    if version <= stable(current).ok_or(())? {
        return Ok(None);
    }
    let filename = package(&version, os, cpu).ok_or(())?;
    if !data["assets"].as_array().ok_or(())?.iter().any(|file| {
        file["name"] == filename
            && file["state"] == "uploaded"
            && file["size"].as_u64().is_some_and(|n| n > 0)
    }) {
        return Ok(None);
    }
    Ok(Some(Release { version, filename }))
}

async fn latest() -> Result<Value, ()> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("SciDraw-Desktop")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| ())?;
    let mut response = client
        .get(FEED)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| ())?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| ())? {
        if bytes.len() + chunk.len() > 512 * 1024 {
            return Err(());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| ())
}

struct Session {
    reminders: Reminders,
    offer: Option<Release>,
}
pub struct Updates {
    testing: bool,
    session: Mutex<Session>,
}
impl Updates {
    pub fn new(testing: bool, reminders: Reminders) -> Self {
        Self {
            testing,
            session: Mutex::new(Session {
                reminders,
                offer: None,
            }),
        }
    }
}

#[tauri::command]
pub async fn check_update(
    window: WebviewWindow,
    updates: State<'_, Updates>,
    manual: bool,
    today: String,
) -> Result<Option<String>, ()> {
    if window.label() != "main" || !valid_day(&today) {
        return Err(());
    }
    if !manual && updates.session.lock().map_err(|_| ())?.reminders.today == today {
        return Ok(None);
    }
    let (os, cpu) = (std::env::consts::OS, std::env::consts::ARCH);
    let data = if updates.testing {
        // The isolated QA workspace never reaches the network or the real browser.
        #[cfg(debug_assertions)]
        {
            if !crate::qa::settings() {
                return Ok(None);
            }
            let filename = package(&Version::new(99, 0, 0), os, cpu).ok_or(())?;
            json!({"tag_name":"v99.0.0","draft":false,"prerelease":false,
                "assets":[{"name":filename,"state":"uploaded","size":1}]})
        }
        #[cfg(not(debug_assertions))]
        return Ok(None);
    } else {
        latest().await?
    };
    let mut session = updates.session.lock().map_err(|_| ())?;
    session.offer = release(&data, CURRENT, os, cpu)?
        .filter(|r| manual || !session.reminders.muted(&r.version, &today));
    Ok(session.offer.as_ref().map(|r| r.version.to_string()))
}

fn valid_day(day: &str) -> bool {
    day.len() == 10
        && day.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Skip,
    Today,
    Install,
}

#[tauri::command]
pub fn update_choice(
    window: WebviewWindow,
    updates: State<'_, Updates>,
    version: String,
    choice: Choice,
    today: String,
) -> Result<(), ()> {
    if window.label() != "main" || !valid_day(&today) {
        return Err(());
    }
    let mut session = updates.session.lock().map_err(|_| ())?;
    let offer = session
        .offer
        .as_ref()
        .filter(|r| r.version.to_string() == version)
        .ok_or(())?;
    match choice {
        Choice::Install => {
            if !updates.testing {
                open_download(&offer.url())?;
            }
        }
        Choice::Skip | Choice::Today => {
            let mut next = session.reminders.clone();
            if matches!(choice, Choice::Skip) {
                next.skip = version;
            } else {
                next.today = today;
            }
            if !updates.testing {
                platform::invoke("remember", json!({"updates":next})).map_err(|_| ())?;
            }
            session.reminders = next;
        }
    }
    session.offer = None;
    Ok(())
}

// Use the system browser's normal download and security prompts. Neither
// the portable ZIP nor the DMG is a signed in-place updater payload.
#[cfg(target_os = "macos")]
fn open_download(url: &str) -> Result<(), ()> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .map_err(|_| ())?;
    status.success().then_some(()).ok_or(())
}

#[cfg(windows)]
fn open_download(url: &str) -> Result<(), ()> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide: Vec<_> = url.encode_utf16().chain([0]).collect();
    // SAFETY: the UTF-16 URL is NUL-terminated and alive for this call. No shell arguments.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            wide.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    ((result as isize) > 32).then_some(()).ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({"tag_name":"v1.10.0", "draft":false, "prerelease":false, "assets":[
            {"name":"SciDraw-1.10.0-Examples.zip","state":"uploaded","size":120},
            {"name":"SciDraw-1.10.0-macOS-arm64.dmg","state":"uploaded","size":1000,
             "browser_download_url":"https://example.invalid/untrusted"},
            {"name":"SciDraw-1.10.0-Windows-x64.zip","state":"uploaded","size":2000}
        ]})
    }

    #[test]
    fn only_newer_stable_versions_with_a_matching_installer() {
        let data = sample();
        for (os, cpu, filename) in [
            ("macos", "aarch64", "SciDraw-1.10.0-macOS-arm64.dmg"),
            ("windows", "x86_64", "SciDraw-1.10.0-Windows-x64.zip"),
        ] {
            let result = release(&data, "1.9.9", os, cpu).unwrap().unwrap();
            assert_eq!(
                result.url(),
                format!("https://github.com/Huan-Xee/SciDraw/releases/download/v1.10.0/{filename}")
            );
            for version in ["1.10.0", "1.10.1", "2.0.0"] {
                assert_eq!(release(&data, version, os, cpu), Ok(None));
            }
        }
        assert_eq!(release(&data, "1.7.0", "windows", "aarch64"), Ok(None));
        assert_eq!(release(&data, "1.7.0", "macos", "x86_64"), Ok(None));
        for (key, value) in [
            ("state", json!("starter")),
            ("size", json!(0)),
            ("name", json!("SciDraw-1.10.0-Windows-x64.zip.exe")),
        ] {
            let mut uploading = data.clone();
            uploading["assets"][2][key] = value;
            assert_eq!(release(&uploading, "1.7.0", "windows", "x86_64"), Ok(None));
        }
    }

    #[test]
    fn reject_untrusted_tags_and_unpublished_builds() {
        for tag in [
            "v1.10.0-rc1",
            "v1.10.0+build",
            "v2.0",
            "v2.0.1/../file",
            "https://example.invalid",
            "v02.0.1",
        ] {
            let mut data = sample();
            data["tag_name"] = json!(tag);
            assert!(release(&data, "1.7.0", "macos", "aarch64").is_err());
        }
        for field in ["draft", "prerelease"] {
            let mut data = sample();
            data[field] = true.into();
            assert!(release(&data, "1.7.0", "macos", "aarch64").is_err());
        }
    }

    #[test]
    fn local_day_and_skipped_version_survive_independently() {
        let today = "2026-12-31";
        let reminders = Reminders::load(&json!({"skip":"1.9.0","today":today}));
        let restored = Reminders::load(&json!(reminders));
        let next = "2027-01-01";
        for version in ["1.8.0", "1.9.0"] {
            assert!(restored.muted(&stable(version).unwrap(), next));
        }
        for version in ["1.9.1", "1.10.0", "2.0.0"] {
            let v = stable(version).unwrap();
            assert!(restored.muted(&v, today));
            assert!(!restored.muted(&v, next));
        }
        assert!(valid_day(today));
        assert!(!valid_day("2026-12-31T23:00:00Z"));
        assert!(!Reminders::load(&json!({"skip":"bad","today":null}))
            .muted(&Version::new(2, 0, 0), next));
    }

    #[test]
    #[ignore = "Explicit public GitHub request, never required for offline tests"]
    fn live_release_feed() {
        let data = tauri::async_runtime::block_on(latest()).expect("public release metadata");
        let mac = release(&data, "0.0.0", "macos", "aarch64").unwrap();
        let windows = release(&data, "0.0.0", "windows", "x86_64").unwrap();
        eprintln!("{} · Mac {mac:?} · Windows {windows:?}", data["tag_name"]);
        assert!(mac.is_some() || windows.is_some());
    }
}

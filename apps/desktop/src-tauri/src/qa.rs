//! Compiled out of the distributed app. Isolated defaults, pasteboard,
//! application support, bridge endpoint, process identities and test files.
use crate::{Desktop, Host, Res};
#[cfg(target_os = "macos")]
use block2::RcBlock;
#[cfg(target_os = "macos")]
use objc2::MainThreadMarker;
#[cfg(target_os = "macos")]
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
#[cfg(target_os = "macos")]
use objc2_foundation::{NSDictionary, NSError, NSNumber, NSString};
#[cfg(target_os = "macos")]
use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::OnceLock,
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, WebviewWindow};
#[cfg(target_os = "macos")]
fn capture(win: WebviewWindow, path: PathBuf) -> Res<()> {
    let reply = win.clone();
    win.with_webview(move |wv| {
        let mtm = MainThreadMarker::new().expect("WebKit runs on the main thread");
        // SAFETY: Tauri supplies a live macOS WKWebView for this closure.
        // We capture only the owned window handle in the completion block.
        let view = unsafe { &*wv.inner().cast::<WKWebView>() };
        let scale = view.window().map_or(1., |w| w.backingScaleFactor());
        let width = NSNumber::new_f64(view.bounds().size.width / scale);
        let done = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
            // SAFETY: WebKit keeps the optional NSImage alive throughout
            // completion. An empty properties dictionary requests default PNG.
            let data = unsafe {
                image
                    .as_ref()
                    .and_then(NSImage::TIFFRepresentation)
                    .and_then(|data| NSBitmapImageRep::imageRepWithData(&data))
                    .and_then(|bitmap| {
                        bitmap.representationUsingType_properties(
                            NSBitmapImageFileType::PNG,
                            &NSDictionary::new(),
                        )
                    })
            };
            let saved = data.is_some_and(|data| {
                data.writeToFile_atomically(&NSString::from_str(&path.to_string_lossy()), true)
            });
            if !saved {
                eprintln!("SciDraw snapshot failed");
            }
            let _ = reply.eval(format!("window.__scidrawCaptured={saved}"));
        });
        // SAFETY: Config is created and used on the main thread. WebKit
        // copies the escaping block and invokes it on the main thread.
        unsafe {
            let config = WKSnapshotConfiguration::new(mtm);
            config.setAfterScreenUpdates(true);
            config.setSnapshotWidth(Some(&width));
            view.takeSnapshotWithConfiguration_completionHandler(Some(&config), &done);
        }
    })
    .map_err(|e| e.to_string())
}

#[cfg(windows)]
#[path = "windows/capture.rs"]
mod webview;
#[cfg(windows)]
use webview::capture;
static DIR: OnceLock<PathBuf> = OnceLock::new();
fn handoff() -> bool {
    std::env::args().nth(1).as_deref() == Some("--qa-handoff")
}
fn workspace() -> bool {
    std::env::args().nth(1).as_deref() == Some("--qa-workspace")
}
fn production() -> bool {
    std::env::args().nth(1).as_deref() == Some("--qa-production")
}
fn publication() -> bool {
    std::env::args().nth(1).as_deref() == Some("--qa-publish")
}
fn figures() -> bool {
    std::env::args().nth(1).as_deref() == Some("--qa-figures")
}
pub fn languages() -> bool {
    std::env::args().nth(1).as_deref() == Some("--qa-languages")
}
fn design() -> bool {
    std::env::args().nth(1).as_deref() == Some("--qa-design")
}
pub fn settings() -> bool {
    std::env::args().nth(1).as_deref() == Some("--qa-settings")
}
fn agent() -> bool {
    std::env::args().nth(1).as_deref() == Some("--qa-agent")
}
pub fn requested() -> bool {
    agent()
        || settings()
        || design()
        || languages()
        || figures()
        || production()
        || publication()
        || workspace()
        || handoff()
        || std::env::args().nth(1).as_deref() == Some("--qa-ui")
}
fn dir() -> &'static Path {
    DIR.get().unwrap()
}
fn fail(message: &str) -> ! {
    eprintln!("SciDraw QA FAILED {message}");
    std::process::exit(1)
}
pub fn watch(app: &AppHandle) {
    let folder = std::env::temp_dir().join(format!("scidraw-client-{}", uuid::Uuid::new_v4()));
    crate::storage::directory(&folder).unwrap();
    eprintln!("QA client {}", folder.display());
    #[cfg(windows)]
    if languages() || figures() {
        eprintln!("QA installed OCR {:?}", crate::vision::installed_ocr());
    }
    DIR.set(folder).unwrap();
    let window = app.get_webview_window("main").unwrap();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(6));
        let _=window.eval(r#"if(!window.snapshot){console.warn('SciDraw init');if(window.__TAURI_INTERNALS__)window.__TAURI_INTERNALS__.invoke('dispatch',{message:{action:'__qa',stage:'failed',error:document.body.innerText.substring(0,500)+' '+typeof window.post}})}"#);
        thread::sleep(Duration::from_secs(85));
        fail("工作台自动验收超时")
    });
}
pub fn run(app: &AppHandle) -> Res<()> {
    let win = app.get_webview_window("main").unwrap();
    let script = if design() {
        include_str!("../../../../Tests/tauri-design.js")
    } else if settings() {
        include_str!("../../../../Tests/tauri-settings.js")
    } else if agent() {
        include_str!("../../../../Tests/tauri-agent.js")
    } else if languages() {
        include_str!("../../../../Tests/tauri-languages.js")
    } else if figures() {
        include_str!("../../../../Tests/tauri-figures.js")
    } else if production() {
        include_str!("../../../../Tests/tauri-production.js")
    } else if publication() {
        include_str!("../../../../Tests/tauri-publication.js")
    } else if workspace() {
        include_str!("../../../../Tests/tauri-workspace.js")
    } else if handoff() {
        include_str!("../../../../Tests/tauri-handoff.js")
    } else {
        let prompt = include_str!("../../src/editor/paper-prompt.txt");
        let ui = include_str!("../../../../Tests/tauri-ui.js");
        return win
            .eval(format!(
                "{{ const PaperPrompt = {}; {ui} }}",
                serde_json::json!(prompt)
            ))
            .map_err(|e| e.to_string());
    };
    win.eval(script).map_err(|e| e.to_string())
}
fn wait_until(f: impl Fn() -> bool) {
    let start = Instant::now();
    while !f() {
        if dir().join("client-failed").exists() || start.elapsed().as_secs() > 45 {
            fail("外部客户端执行失败或超时")
        }
        thread::sleep(Duration::from_millis(35));
    }
}
fn client(win: WebviewWindow, mut process: Child) {
    for stage in ["cli-ok", "mcp-ready", "mcp-ok", "done"] {
        wait_until(|| dir().join(stage).exists());
        eprintln!("QA {stage}");
        if stage == "mcp-ready" {
            win.minimize().unwrap();
            wait_until(|| win.is_minimized().unwrap_or(false));
            fs::write(dir().join("mcp-go"), []).unwrap();
            continue;
        }
        if stage == "mcp-ok" {
            let host = win.state::<Host>();
            if !win.is_minimized().unwrap_or(false) || host.lock().unwrap().work.revision() != 5 {
                fail("最小化期间修订不符")
            }
            win.unminimize().unwrap();
            wait_until(|| !win.is_minimized().unwrap_or(true));
        }
        win.eval(format!("window.__scidrawMarker='{stage}';"))
            .unwrap();
    }
    if !process.wait().unwrap().success() {
        fail("client.py 非零退出")
    }
}
pub fn step(host: &mut Desktop, app: &AppHandle, message: &Value) -> Res<()> {
    let stage = message["stage"].as_str().unwrap_or("");
    eprintln!("QA {stage} (revision {})", host.work.revision());
    match stage {
        "failed" => fail(&message["error"].to_string()),
        "settings-menu" if settings() => {
            let id = message["code"].as_str().unwrap_or("");
            if !matches!(
                id,
                "settings" | "smart" | "rulers" | "step2" | "compact" | "visible" | "snap"
            ) {
                fail("unrecognized preference menu action");
            }
            return host.menu(app, id);
        }
        "language-menu" | "language-check" | "language-preview" if languages() || settings() => {
            let lang = message["code"]
                .as_str()
                .and_then(crate::language::Language::parse)
                .unwrap_or_else(|| fail("unsupported QA language"));
            if stage == "language-menu" {
                return host.menu(app, &format!("language.{}", lang.0));
            }
            if !host.language_matches(lang) {
                fail(&format!("menu differs from editor for {}", lang.0));
            }
            if stage == "language-preview" {
                capture(
                    app.get_webview_window("main").unwrap(),
                    dir().join(format!("{}.png", lang.0)),
                )?;
            }
        }
        "language-pair" if languages() => {
            // Drive the real permissions UI without creating a listening socket.
            host.work
                .call(serde_json::json!({"action":"bridge","enabled":true}))?;
            let reply=host.work.call(serde_json::json!({"action":"remote","client":"SciDraw QA","tool":"context","args":{}}))?;
            if reply["code"] != "PAIRING_REQUIRED" {
                fail(&format!("pairing {reply}"))
            }
            host.publish(app, "pair")?;
        }
        "review-pair" | "review-change" if figures() => {
            let answer =
                host.work
                    .call(serde_json::json!({"action":"remote","client":"SciDraw QA",
             "tool":if stage=="review-pair"{"context"}else{"change"},
             "args":message.get("args").cloned().unwrap_or_else(||serde_json::json!({}))}))?;
            if answer["code"] != "PAIRING_REQUIRED" && answer["status"] != "pending" {
                fail(&format!("redraw {answer}"))
            }
            host.publish(app, "pair")?;
        }
        "capture-design"
        | "capture-sketch"
        | "capture-vertex"
        | "capture-effects"
        | "capture-shortcuts"
        | "capture-designmenu"
        | "capture-sampler"
        | "capture-settings"
        | "capture-settings-update"
        | "capture-settings-update-en"
        | "capture-settings-dark"
        | "capture-settings-canvas"
        | "capture-settings-export"
        | "capture-settings-ai"
        | "capture-settings-small"
        | "capture-settings-en"
        | "capture-settings-de"
        | "capture-settings-fr"
        | "capture-permissions"
        | "capture-guide"
        | "capture-structure"
        | "capture-structure-edit"
        | "capture-granted"
        | "capture-photo"
        | "capture-micrograph"
        | "capture-photomin"
        | "capture-photo-edit"
        | "capture-line"
        | "capture-heat"
        | "capture-box"
        | "capture-scatter"
        | "capture-plot"
        | "capture-recognition"
        | "capture-review"
        | "capture"
        | "capture-small"
        | "capture-grid"
        | "capture-snap"
        | "capture-library"
        | "capture-prompt"
        | "capture-pages"
        | "capture-arrange"
        | "capture-guides"
        | "capture-proof"
        | "capture-tex"
        | "capture-journal"
        | "capture-studio"
        | "capture-paper"
        | "capture-pack"
        | "capture-diagram"
        | "capture-colors"
        | "capture-import"
        | "capture-result"
        | "capture-panels"
        | "capture-versions"
        | "capture-brush"
        | "capture-styles"
        | "capture-boolean"
        | "capture-final"
        | "capture-tools" => {
            let path = dir().join(format!("{stage}.png"));
            capture(app.get_webview_window("main").unwrap(), path)?;
        }
        "view-min" | "view-small" | "view-mid" | "view-normal" | "view-compact" | "view-tight"
        | "view-labels" | "view-wide" | "view-expanded" | "view-boundary" => {
            let (w, h) = match stage {
                "view-min" => (830., 560.),
                "view-small" => (900., 620.),
                "view-compact" => (981., 640.),
                "view-tight" => (1101., 720.),
                "view-boundary" => (1120., 720.),
                "view-mid" => (1121., 720.),
                "view-labels" => (1291., 800.),
                "view-wide" => (1401., 800.),
                "view-expanded" => (1500., 800.),
                _ => (1280., 800.),
            };
            let win = app.get_webview_window("main").unwrap();
            // A simulated WebView2 scale changes CSS pixels independently
            // of the monitor's native DPI. Keep the logical test width fixed.
            #[cfg(windows)]
            let (w, h) =
                if let Some(scale) = message["dpr"].as_f64().filter(|s| (0.5..=4.).contains(s)) {
                    let monitor = win.scale_factor().map_err(|e| e.to_string())?;
                    eprintln!("QA webview scale {scale} monitor {monitor} target {w}");
                    // WebView2 rounds fractional viewport extents up to CSS
                    // pixels. Use the lower physical pixel for fractional DPI.
                    ((w * scale).floor() / monitor, (h * scale).floor() / monitor)
                } else {
                    (w, h)
                };
            win.set_size(tauri::LogicalSize::new(w, h))
                .map_err(|e| e.to_string())?;
            win.center().map_err(|e| e.to_string())?;
        }
        "agent-client" if agent() && host.driver.is_none() => {
            let mut process = Command::new("node")
                .arg(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../../Tests/agent-client.cjs"
                ))
                .arg(scidraw_bridge::cli_path()?)
                .arg(dir())
                .spawn()
                .map_err(|e| e.to_string())?;
            host.driver = Some(process.id());
            let win = app.get_webview_window("main").unwrap();
            thread::spawn(move || {
                if !process.wait().unwrap().success() {
                    fail("agent-client.cjs failed");
                }
                win.eval("window.__agentDone=true").unwrap();
            });
        }
        "start-client" if handoff() && host.driver.is_none() => {
            let process = Command::new(if cfg!(windows) { "python" } else { "python3" })
                .env("PYTHONUTF8", "1")
                .arg(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../../Tests/client.py"
                ))
                .arg(scidraw_bridge::cli_path()?)
                .arg(dir())
                .env("SCIDRAW_TEST_MINIMIZED", "1")
                .spawn()
                .map_err(|e| e.to_string())?;
            host.driver = Some(process.id());
            let win = app.get_webview_window("main").unwrap();
            thread::spawn(move || client(win, process));
        }
        "gui-undo" | "gui-move" => fs::write(dir().join(stage), []).map_err(|e| e.to_string())?,
        "design-ok" | "settings-ok" | "agent-ok" | "languages-ok" | "figures-ok" | "ui-ok"
        | "handoff-ok" | "workspace-ok" | "publication-ok" | "production-ok" => {
            let path = dir().join("roundtrip.scidraw");
            let expected = host.work.doc();
            #[cfg(windows)]
            if matches!(stage, "workspace-ok" | "design-ok") {
                eprintln!(
                    "QA scale {} viewport {} canvas {}",
                    message["dpr"], message["width"], message["canvasWidth"]
                );
            }
            if stage == "agent-ok" {
                let folder = host.work.root().join("Agent Output");
                if crate::storage::decode(&crate::storage::read(&folder.join("Trial.scidraw"))?)?
                    != expected
                {
                    fail("Agent save roundtrip differs");
                }
                if fs::read_dir(&folder).unwrap().count() != 5 {
                    fail("Unexpected output count");
                }
                let sample = folder.join("Structure.scidraw");
                let sketch = crate::storage::decode(&crate::storage::read(&sample)?)?;
                if sketch["revision"] != 3 || sketch["edges"].as_array().unwrap().len() != 5 {
                    fail("Missing joined branches after undo");
                }
                fs::copy(sample, dir().join("Structure.scidraw")).map_err(|e| e.to_string())?;
                for ext in ["pdf", "svg", "png"] {
                    if fs::metadata(folder.join(format!("Trial.{ext}")))
                        .unwrap()
                        .len()
                        < 128
                    {
                        fail("Empty agent output");
                    }
                }
                if host.work.root().join("bad.pdf").exists() {
                    fail("Path outside output folder");
                }
            }
            if stage == "publication-ok" {
                let xml = scidraw_interop::drawio(&expected)?;
                let decoded = scidraw_interop::import(&xml, "drawio")?;
                if decoded["pages"].as_array().unwrap().len()
                    != expected["pages"].as_array().unwrap().len()
                {
                    fail("draw.io 跨页数不一致");
                }
                fs::write(dir().join("roundtrip.drawio"), xml).map_err(|e| e.to_string())?;
            }
            host.work.save(&path)?;
            host.work.open(&path)?;
            if host.work.doc() != expected {
                fail("保存后重新打开的工程与内存不一致")
            }
            let revision = host.work.revision();
            for fmt in ["pdf", "svg", "png"] {
                let path = dir().join(format!("roundtrip.{fmt}"));
                host.work.export(&path, fmt, 300, revision)?;
                if fs::metadata(&path).unwrap().len() < 128 {
                    fail("导出文件过小")
                }
            }
            eprintln!("SciDraw QA PASS {stage} + save/open + PDF/SVG/PNG");
            app.exit(0);
        }
        _ => {}
    }
    Ok(())
}

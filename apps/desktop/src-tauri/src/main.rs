#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod charts;
mod desktop;
mod diagram;
mod language;
mod legacy;
mod media;
mod menu;
mod paper;
mod photos;
#[cfg_attr(windows, path = "windows/platform.rs")]
mod platform;
mod preferences;
#[cfg(debug_assertions)]
mod qa;
mod stencils;
mod updates;
mod versions;
mod vision;
mod workspace;
use desktop::Desktop;
use scidraw_storage as storage;
use serde_json::{json, Value};
use std::time::Duration;
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewWindowBuilder, WindowEvent};
type Res<T> = Result<T, String>;
type Host = Mutex<Desktop>;

fn send_event(app: &AppHandle, kind: &str, data: &Value) -> Res<()> {
    // Borrow the snapshot instead of cloning it and all of its stencil data.
    #[derive(Clone, serde::Serialize)]
    struct Event<'a> {
        kind: &'a str,
        data: &'a Value,
    }
    app.emit_to("main", "scidraw:event", Event { kind, data })
        .map_err(|e| e.to_string())
}
fn emit(app: &AppHandle, kind: &str, data: Value) {
    if let Err(err) = send_event(app, kind, &data) {
        eprintln!("SciDraw {kind}: {err}");
    }
}
fn with_host(app: &AppHandle, run: impl FnOnce(&mut Desktop) -> Res<()>) -> Res<()> {
    // AppKit can re-enter the main loop during a modal panel. Reject nested
    // callbacks on that thread, but enqueue normal edits behind an Agent write.
    thread_local! {static IN_CALL:std::cell::Cell<bool>=const {std::cell::Cell::new(false)};}
    struct CallGuard;
    impl Drop for CallGuard {
        fn drop(&mut self) {
            IN_CALL.set(false);
        }
    }
    if IN_CALL.replace(true) {
        return Err("请先完成当前对话框。".into());
    }
    let _guard = CallGuard;
    let state = app.try_state::<Host>().ok_or("工作台还未完成初始化。")?;
    let mut host = state
        .lock()
        .map_err(|_| "工作台异常，请重新打开应用并恢复图稿。")?;
    run(&mut host).inspect_err(|_| {
        let _ = host.publish(app, "state");
    })
}
fn report(app: &AppHandle, r: Res<()>) {
    if let Err(e) = r {
        emit(app, "error", json!(e))
    }
}

#[tauri::command]
fn dispatch(app: AppHandle, window: tauri::WebviewWindow, message: Value) -> Res<()> {
    if window.label() != "main" {
        return Err("无效窗口。".into());
    }
    with_host(&app, |host| host.dispatch(&app, message))
}

#[tauri::command]
fn workshop(app: AppHandle, window: tauri::WebviewWindow, request: Value) -> Res<Value> {
    if window.label() != "main" {
        return Err("无效窗口。".into());
    }
    let mut result = Value::Null;
    with_host(&app, |host| {
        result = host.workshop(request)?;
        Ok(())
    })?;
    Ok(result)
}
#[tauri::command]
async fn media(app: AppHandle, window: tauri::WebviewWindow, request: Value) -> Res<Value> {
    if window.label() != "main" {
        return Err("无效窗口。".into());
    }
    let mut input = None;
    with_host(&app, |host| {
        host.ensure_context(&request)?;
        #[cfg(windows)]
        if host
            .media
            .as_ref()
            .is_some_and(|s| s.is_paper() && s.id == request["ticket"])
        {
            input = host.media.take();
            return Ok(());
        }
        input = host
            .media
            .as_ref()
            .filter(|s| s.id == request["ticket"])
            .cloned();
        Ok(())
    })?;
    media::run(input.ok_or("请先打开图片或 PDF。")?, request).await
}
#[tauri::command]
async fn draw_model(
    window: tauri::WebviewWindow,
    port: u16,
    model: String,
    prompt: String,
) -> Res<String> {
    if window.label() != "main" {
        return Err("无效窗口。".into());
    }
    paper::generate(port, model, prompt).await
}
#[tauri::command]
fn stencil_thumbnails(window: tauri::WebviewWindow, keys: Vec<String>) -> Res<Vec<String>> {
    if window.label() != "main" {
        return Err("无效窗口。".into());
    }
    stencils::thumbnails(&keys)
}

fn open_file(app: &AppHandle, path: PathBuf) {
    if workspace::is_project(&path) || workspace::is_pack(&path) {
        report(app, with_host(app, |host| host.open(app, &path)));
    }
}
fn start() -> Res<()> {
    let testing = false;
    #[cfg(debug_assertions)]
    let testing = testing || qa::requested();
    let root = if testing {
        let id = uuid::Uuid::new_v4().simple().to_string();
        std::env::set_var("SCIDRAW_BRIDGE_INSTANCE", format!("gui-{}", &id[..16]));
        let folder = std::env::temp_dir().join(format!("scidraw-qa-{id}"));
        eprintln!("SciDraw QA {}", folder.display());
        folder
    } else {
        #[cfg(windows)]
        {
            platform::root()?
        }
        #[cfg(target_os = "macos")]
        PathBuf::from(std::env::var_os("HOME").ok_or("无法定位用户主目录")?)
            .join("Library/Application Support/SciDraw")
    };
    let prefs = menu::Prefs::load(testing);
    #[cfg(debug_assertions)]
    let prefs = if qa::languages() {
        let mut prefs = prefs;
        prefs.language = language::Language("en");
        prefs
    } else {
        prefs
    };
    let work = workspace::Workspace::localized(&root, prefs.language, prefs.editor.startup_size())?;
    let app = tauri::Builder::default()
        .setup(move |app| {
            let handle = app.handle().clone();
            let checks = menu::install(&handle, &prefs)?;
            let language = prefs.language;
            let compact = prefs.compact;
            let theme = prefs.editor.theme;
            handle.set_theme(theme.native());
            app.manage(updates::Updates::new(testing, prefs.updates.clone()));
            let host = Desktop::new(work, prefs, checks, testing);
            app.manage(Mutex::new(host));
            let mut config = app.config().app.windows[0].clone();
            #[cfg(debug_assertions)]
            if testing {
                // Synthetic pointer events do not need the user's keyboard.
                // Keep the independent QA workspace behind normal windows.
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                config.focus = false;
                config.focusable = false;
                config.always_on_bottom = true;
            }
            let size = menu::window_size(
                compact,
                (config.width, config.height),
                app.primary_monitor()?.as_ref(),
            );
            config.width = size.width;
            config.height = size.height;
            config.title = language.tr("SciDraw 科研绘图").to_owned();
            let window = WebviewWindowBuilder::from_config(app, &config)?
                .initialization_script(format!(
                    "window.scidrawInitialLanguage = {}; window.scidrawInitialTheme = {};",
                    json!(language),
                    json!(theme)
                ))
                .on_navigation(|url| {
                    #[cfg(target_os = "macos")]
                    let bundled = url.scheme() == "tauri"
                        && url.host_str() == Some("localhost")
                        && url.port().is_none();
                    #[cfg(windows)]
                    let bundled = url.origin().ascii_serialization() == "http://tauri.localhost";
                    let dev = cfg!(not(feature = "custom-protocol"))
                        && url.origin().ascii_serialization() == "http://127.0.0.1:1420";
                    (bundled || dev) && matches!(url.path(), "" | "/" | "/index.html")
                })
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .build()?;
            #[cfg(windows)]
            platform::set_owner(&window)?;
            window.show()?;
            if !testing {
                window.set_focus()?;
            }
            #[cfg(debug_assertions)]
            if testing {
                qa::watch(&handle);
            }
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(30));
                let a = handle.clone();
                if handle
                    .run_on_main_thread(move || {
                        let _ = with_host(&a, |host| {
                            if host.bridge.is_some() && host.work.expire_access() {
                                send_event(&a, "accessDelta", &host.work.selection_delta())
                            } else {
                                Ok(())
                            }
                        });
                    })
                    .is_err()
                {
                    break;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            dispatch,
            stencil_thumbnails,
            workshop,
            media,
            draw_model,
            updates::check_update,
            updates::update_choice
        ])
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            #[cfg(windows)]
            if id == "exitSciDraw" {
                app.exit(0);
                return;
            }
            report(app, with_host(app, |host| host.menu(app, id)));
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                window.app_handle().exit(0)
            }
        })
        .build(tauri::generate_context!())
        .map_err(|e| e.to_string())?;
    // Finder can deliver the first open event before setup registers Host.
    // The one-window editor keeps the last requested project just as it does
    // while the WebView is loading. Desktop::ready handles recovery first.
    #[cfg(target_os = "macos")]
    let mut launch_file = None;
    #[cfg(windows)]
    let mut launch_file = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .find(|p| p.is_absolute() && (workspace::is_project(p) || workspace::is_pack(p)));
    app.run(move |app, event| match event {
        RunEvent::Ready => {
            if let Some(path) = launch_file.take() {
                open_file(app, path)
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            for path in urls.into_iter().filter_map(|url| url.to_file_path().ok()) {
                if app.try_state::<Host>().is_some() {
                    open_file(app, path)
                } else if workspace::is_project(&path) || workspace::is_pack(&path) {
                    launch_file = Some(path)
                }
            }
        }
        RunEvent::ExitRequested { api, .. } => {
            let mut allow = false;
            let result = with_host(app, |host| {
                if host.confirm_replace(app)? {
                    host.bridge.take();
                    if host.ready {
                        host.work.clear_recovery()
                    }
                    allow = true;
                }
                Ok(())
            });
            if !allow {
                api.prevent_exit();
                report(app, result)
            }
        }
        _ => {}
    });
    Ok(())
}

fn main() {
    if let Err(error) = start() {
        eprintln!("SciDraw: {error}");
        if !cfg!(debug_assertions) {
            let lang = menu::Prefs::load(false).language;
            let _ = platform::invoke(
                "alert",
                json!({"title":lang.tr("SciDraw 无法启动"),"detail":lang.tr(&error),"buttons":[lang.tr("关闭")]}),
            );
        }
        std::process::exit(1)
    }
}

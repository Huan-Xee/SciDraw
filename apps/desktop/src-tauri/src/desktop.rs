use crate::{
    emit,
    language::Language,
    legacy,
    menu::{self, Checks, Prefs},
    platform::{editor_closed, invoke},
    send_event, stencils, storage,
    workspace::{filename, is_pack, Workspace, GEO, PAPER},
    Host, Res,
};
use scidraw_bridge::Bridge;
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};

#[path = "workshop.rs"]
mod workshop;
pub struct Desktop {
    pub work: Workspace,
    prefs: Prefs,
    checks: Checks,
    pub ready: bool,
    pub bridge: Option<Bridge>,
    testing: bool,
    waiting: Option<PathBuf>,
    pub media: Option<crate::media::Source>,
    sent_stencils: BTreeSet<String>,
    sent_photos: BTreeSet<String>,
    sampler: Option<(String, scidraw_rendering::Colors)>,
    #[cfg(debug_assertions)]
    pub driver: Option<u32>,
}
impl Desktop {
    fn alert(&self, title: &str, detail: &str, buttons: &[&str]) -> Res<i64> {
        let lang = self.prefs.language;
        let labels: Vec<_> = buttons.iter().map(|b| lang.tr(b)).collect();
        invoke(
            "alert",
            json!({"title":lang.tr(title),"detail":lang.tr(detail),"buttons":labels}),
        )?
        .as_i64()
        .ok_or("系统提示框无效。".into())
    }
    fn choose(&self, ext: &str) -> Res<Option<PathBuf>> {
        Ok(
            invoke("choose", json!({"ext":ext,"language":self.prefs.language}))?
                .as_str()
                .map(PathBuf::from),
        )
    }
    pub fn new(work: Workspace, prefs: Prefs, checks: Checks, testing: bool) -> Self {
        Self {
            work,
            prefs,
            checks,
            testing,
            ready: false,
            bridge: None,
            waiting: None,
            media: None,
            sent_stencils: BTreeSet::new(),
            sent_photos: BTreeSet::new(),
            sampler: None,
            #[cfg(debug_assertions)]
            driver: None,
        }
    }
    pub fn publish(&mut self, app: &AppHandle, kind: &str) -> Res<()> {
        if matches!(kind, "reset" | "installed") {
            self.sampler = None;
        }
        if !self.ready {
            return Ok(());
        }
        let mut s = self.work.state()?;
        s["appPrefs"] = self.prefs.settings();
        s["snapEnabled"] = json!(self.prefs.smart);
        s["gridPrefs"] = json!(self.prefs.grid);
        s["shapePrefs"] = json!(self.prefs.shapes);
        #[cfg(windows)]
        {
            s["ocrLanguages"] = json!(crate::vision::installed_ocr());
        }
        if let Some(win) = app.get_webview_window("main") {
            let title = s["doc"]["title"]
                .as_str()
                .unwrap_or(self.prefs.language.tr("未命名图稿"));
            let marker = if cfg!(windows) && self.work.dirty {
                "*"
            } else {
                ""
            };
            let _ = win.set_title(&format!("{marker}{title}  —  SciDraw"));
            #[cfg(target_os = "macos")]
            let _ = invoke(
                "edited",
                json!({"dirty":self.work.dirty,"path":self.work.location}),
            );
        }
        // Only this local WebView receives the artwork. The engine, project
        // archive and CLI/MCP callbacks keep their original representations.
        let next = stencils::attach(&mut s, &self.sent_stencils, kind == "reset")?;
        let photos = stencils::attach_photos(&mut s, &self.sent_photos, kind == "reset")?;
        send_event(app, kind, &s)?;
        self.sent_photos = photos;
        self.sent_stencils = next;
        Ok(())
    }
    fn ready(&mut self, app: &AppHandle) -> Res<()> {
        let lang = self.prefs.language;
        let first_launch = !self.ready;
        if !self.ready {
            let (draft, problem) = self.work.startup_draft()?;
            if let Some(msg) = problem {
                self.alert("已保留损坏的恢复文件", &msg, &["继续"])?;
            }
            if let Some(doc) = draft {
                let title = doc["title"].as_str().unwrap_or(lang.tr("未保存工程"));
                let info = format!(
                    "{title} · {} {}\n{}",
                    lang.tr("修订"),
                    doc["revision"],
                    lang.tr("恢复后会打开独立副本，原工程保持不变。")
                );
                if self.alert("发现未保存的图稿", &info, &["恢复副本", "放弃恢复"])? == 0
                {
                    self.work.recover(doc)?
                } else {
                    self.work.clear_recovery()
                }
            } else {
                let root = self.work.root().to_owned();
                for draft in legacy::drafts(&root, editor_closed) {
                    let title = draft.doc["title"].as_str().unwrap_or(lang.tr("未保存工程"));
                    let info = format!(
                        "{title}\n{}",
                        lang.tr("恢复后会打开独立副本，旧版的恢复记录将原样保留。")
                    );
                    if self.alert("发现旧版未保存的图稿", &info, &["恢复副本", "暂不恢复"])? == 0
                    {
                        draft.restore(&mut self.work)?;
                        break;
                    }
                }
            }
        } else {
            self.work.call(json!({"action":"busy"}))?;
            // A WebView reload reuses the launch script's original language.
            send_event(app, "languageSetting", &json!(lang))?;
        }
        self.ready = true;
        self.publish(app, "reset")?;
        if let Some(path) = self.waiting.take() {
            if !self.work.dirty || is_pack(&path) {
                self.open(app, &path)?
            }
        }
        // Recovery and any document supplied at launch take precedence. Do not
        // check again after a webview reload, document switch or language change.
        if first_launch {
            emit(app, "checkUpdate", Value::Null);
        }
        #[cfg(debug_assertions)]
        if self.testing {
            crate::qa::run(app)?;
        }
        Ok(())
    }
    pub fn open(&mut self, app: &AppHandle, path: &Path) -> Res<()> {
        if self.testing {
            return Ok(());
        }
        if !self.ready {
            self.waiting = Some(path.into());
            return Ok(());
        }
        if is_pack(path) {
            return self.confirm_install(app, &storage::read(path)?, &filename(path));
        }
        if self.confirm_replace(app)? {
            self.work.open(path)?;
            self.publish(app, "reset")?;
        }
        Ok(())
    }
    pub fn confirm_replace(&mut self, app: &AppHandle) -> Res<bool> {
        if !self.work.dirty || self.testing {
            return Ok(true);
        }
        match self.alert(
            "保存对当前工程的修改？",
            "关闭前可保存为可继续编辑的 .scidraw 工程。",
            &["保存", "取消", "不保存"],
        )? {
            0 => self.save(app, false),
            2 => Ok(true),
            _ => Ok(false),
        }
    }
    fn destination(&mut self, ext: &str) -> Res<Option<PathBuf>> {
        if self.testing {
            return Ok(None);
        }
        let state = self.work.state()?;
        let mut name = state["doc"]["title"]
            .as_str()
            .unwrap_or("Figure")
            .to_owned();
        if !matches!(ext, "scidraw" | "drawio") {
            if let Some(pages) = state["pages"].as_array().filter(|p| p.len() > 1) {
                if let Some(page) = pages.iter().find(|p| p["id"] == state["activePage"]) {
                    name.push_str(" - ");
                    name.push_str(
                        page["name"]
                            .as_str()
                            .unwrap_or(self.prefs.language.tr("画板")),
                    );
                }
            }
        }
        let name = name.replace(['/', ':'], "-");
        Ok(invoke(
            "destination",
            json!({"name":format!("{name}.{ext}"),"ext":ext,"language":self.prefs.language}),
        )?
        .as_str()
        .map(PathBuf::from))
    }
    fn save(&mut self, app: &AppHandle, copy: bool) -> Res<bool> {
        let path = match self.work.save_location() {
            Some(path) if !copy => Some(path.to_owned()),
            _ => self.destination("scidraw")?,
        };
        let Some(path) = path else { return Ok(false) };
        self.work.save(&path)?;
        self.publish(app, "state")?;
        let notice = match self.work.history_warning.take() {
            Some(msg) => format!("已保存 {}。历史版本未完整记录，{msg}", filename(&path)),
            None => format!("已保存 {}", filename(&path)),
        };
        emit(app, "toast", json!(notice));
        Ok(true)
    }
    fn install(&mut self, app: &AppHandle, demo: bool, paper: bool) -> Res<()> {
        let file;
        let (data, file_name) = if demo {
            if paper {
                (PAPER, "paper-demo.scidrawpack".to_string())
            } else {
                (GEO, "geology.scidrawpack".to_string())
            }
        } else {
            if self.testing {
                return Ok(());
            }
            let Some(path) = self.choose("scidrawpack")? else {
                return Ok(());
            };
            file = storage::read(&path)?;
            (file.as_slice(), filename(&path))
        };
        self.confirm_install(app, data, &file_name)
    }
    fn confirm_install(&mut self, app: &AppHandle, data: &[u8], file_name: &str) -> Res<()> {
        let p = Workspace::inspect(data)?;
        let string = |k: &str| p[k].as_str().unwrap_or_default();
        let name = string("name");
        let lang = self.prefs.language;
        let items = p["contributes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["label"].as_str())
            .collect::<Vec<_>>()
            .join(if matches!(lang.0, "zh-CN" | "zh-Hant" | "ja") {
                "、"
            } else {
                ", "
            });
        let info = format!(
            "{}\n{}  {} · {}\n{items}\n\n{file_name} · {} {}\n{}",
            string("key"),
            lang.tr("作者自述"),
            string("author"),
            string("license"),
            data.len(),
            lang.tr("字节"),
            lang.tr("来源未验证，无额外权限。允许快照、分享和导出。")
        );
        if self.testing
            || self.alert(
                &lang.format("安装「{0}」？", &[name]),
                &info,
                &["安装", "取消"],
            )? == 0
        {
            self.work.install(data)?;
            self.publish(app, "installed")?;
            emit(app, "toast", json!(format!("已安装 {name}")));
        }
        Ok(())
    }
    fn set_bridge(&mut self, app: &AppHandle, on: bool) -> Res<()> {
        if on && self.bridge.is_none() {
            let app = app.clone();
            self.bridge = Some(Bridge::start(move |client, tool, args| {
                let state = app.state::<Host>();
                // A publication on the main thread can briefly hold the editor
                // between two consecutive calls. Wait only before dispatch,
                // never replay an operation or block on a modal file picker.
                let mut lock = state.try_lock();
                for _ in 0..10 {
                    if !matches!(lock, Err(std::sync::TryLockError::WouldBlock)) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(8));
                    lock = state.try_lock();
                }
                let Ok(mut host) = lock else {
                    return json!({"status":"rejected","code":"BUSY","committed":false,"message":"工作台正忙，请重试。"});
                };
                #[cfg(debug_assertions)]
                if host.testing
                    && !host
                        .driver
                        .is_some_and(|pid| scidraw_bridge::is_test_client(&client, pid))
                {
                    return json!({"status":"rejected","code":"APP_UNAVAILABLE","committed":false});
                }
                // Polling clients must not replace the pairing form while the
                // user is reading it or selecting additional permissions.
                let waiting = host.work.awaiting_pairing(&client);
                let before = host.work.active_document()["documentId"].clone();
                let result = host
                    .work
                    .call(json!({"action":"remote","client":client,"tool":tool,"args":args}))
                    .unwrap_or_else(
                        |_| json!({"status":"rejected","code":"APP_UNAVAILABLE","committed":false}),
                    );
                let result_kind = if result["status"] == "committed" {
                    match tool.as_str() {
                        "export" => {
                            Some(host.prefs.language.tr("Agent 已导出当前画板。").to_string())
                        }
                        "save" => Some(
                            host.prefs
                                .language
                                .tr(if result["historyComplete"] == false {
                                    "工程已保存，但历史版本未完整记录。"
                                } else {
                                    "Agent 已保存当前工程。"
                                })
                                .to_string(),
                        ),
                        _ => None,
                    }
                } else {
                    None
                };
                let reset = before != host.work.active_document()["documentId"];
                if reset {
                    host.media = None;
                }
                let request = !waiting && host.work.awaiting_pairing(&client);
                drop(host);
                if request
                    || reset
                    || (result["status"] != "rejected"
                        && matches!(
                            tool.as_str(),
                            "change" | "undo" | "cancel" | "save" | "export"
                        ))
                {
                    let a = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        let _ = crate::with_host(&a, |h| {
                            if !request && result_kind.is_some() {
                                emit(&a, "toast", json!(result_kind));
                            }
                            h.publish(
                                &a,
                                if request {
                                    "pair"
                                } else if reset {
                                    "reset"
                                } else {
                                    "state"
                                },
                            )
                        });
                    });
                }
                result
            })?);
        } else if !on {
            self.bridge.take();
        }
        self.work.call(json!({"action":"bridge","enabled":on}))?;
        self.publish(app, "state")
    }
    #[cfg(debug_assertions)]
    pub fn language_matches(&self, language: Language) -> bool {
        self.prefs.language == language && self.checks.language_matches(language)
    }
    fn commit_preferences(&mut self, app: &AppHandle, next: Prefs) -> Res<()> {
        let resize = self.prefs.compact != next.compact;
        let refresh_keys = self.prefs.editor.shortcuts != next.editor.shortcuts;
        let result = (|| -> Res<()> {
            if resize {
                let win = app.get_webview_window("main").ok_or("找不到画布窗口")?;
                if win.is_fullscreen().map_err(|e| e.to_string())? {
                    return Err("请退出全屏后再调整窗口。".into());
                }
                let conf = &app.config().app.windows[0];
                let size = menu::window_size(
                    next.compact,
                    (conf.width, conf.height),
                    win.current_monitor().map_err(|e| e.to_string())?.as_ref(),
                );
                let before = win.inner_size().map_err(|e| e.to_string())?;
                win.set_size(size).map_err(|e| e.to_string())?;
                if let Err(e) = next.remember() {
                    let _ = win.set_size(before);
                    return Err(e);
                }
            } else {
                next.remember()?;
            }
            if refresh_keys {
                match menu::install(app, &next) {
                    Ok(checks) => self.checks = checks,
                    Err(error) => {
                        let _ = self.prefs.remember();
                        return Err(error.to_string());
                    }
                }
            }
            if next.editor.theme != self.prefs.editor.theme {
                app.set_theme(next.editor.theme.native());
            }
            let snap_changed = next.smart != self.prefs.smart;
            let grid_changed = next.grid != self.prefs.grid;
            self.prefs = next;
            if snap_changed {
                emit(app, "snapSetting", json!(self.prefs.smart));
            }
            if grid_changed {
                emit(app, "gridSetting", json!(self.prefs.grid));
            }
            send_event(app, "appSettings", &self.prefs.settings())
        })();
        self.checks.refresh(&self.prefs);
        result
    }

    pub fn menu(&mut self, app: &AppHandle, id: &str) -> Res<()> {
        if id.starts_with("language.") {
            // A macOS check item toggles before dispatch. Change the checkmark
            // only after the editor has accepted the switch.
            self.checks.refresh(&self.prefs);
        }
        let message = match id {
            "compact" => json!({"action":"compact","enabled":!self.prefs.compact}),
            "smart" => json!({"action":"snap","enabled":!self.prefs.smart}),
            "rulers" | "visible" | "snap" => {
                json!({"action":"gridPrefs",(id):json!(self.prefs.grid)[id]!=true})
            }
            _ if id.starts_with("step") => {
                let i = id[4..].parse::<usize>().map_err(|_| "网格配置无效")?;
                json!({"action":"gridPrefs","step":menu::STEPS.get(i).ok_or("网格配置无效")?})
            }
            _ => {
                if self.ready {
                    emit(app, "command", json!(id))
                }
                return Ok(());
            }
        };
        self.dispatch(app, message)
    }

    pub fn dispatch(&mut self, app: &AppHandle, message: Value) -> Res<()> {
        let action = message["action"].as_str().ok_or("未指定操作。")?;
        if !self.ready && action != "ready" && !(self.testing && action == "__qa") {
            return Err("工作台正在启动。".into());
        }
        let flag = |k: &str| message[k].as_bool().unwrap_or(false);
        // A page switch does not increment the project revision. Ignore stale
        // gestures and previews issued from a different page of that revision.
        if message
            .get("pageId")
            .is_some_and(|id| id != self.work.active_page_id())
        {
            return Err("当前画板已切换，请重新操作。".into());
        }
        if message
            .get("documentId")
            .is_some_and(|id| id != &self.work.active_document()["documentId"])
        {
            return Err("工程已切换，请重新操作。".into());
        }
        match action {
            "language" => {
                let automatic = message["language"] == "system";
                let next = if automatic {
                    Language::system()
                } else {
                    message["language"]
                        .as_str()
                        .and_then(Language::parse)
                        .ok_or("不支持此语言")?
                };
                let previous = self.prefs.language;
                if previous != next {
                    self.prefs.language = next;
                    match menu::install(app, &self.prefs) {
                        Ok(checks) => self.checks = checks,
                        Err(error) => {
                            self.prefs.language = previous;
                            self.checks.refresh(&self.prefs);
                            return Err(error.to_string());
                        }
                    }
                    self.work.set_language(next);
                }
                // Keep editor and menu in sync even if saving preferences fails.
                self.prefs.automatic_language = automatic;
                send_event(app, "appSettings", &self.prefs.settings())?;
                send_event(app, "languageSetting", &json!(next))?;
                self.prefs.remember_language()?;
            }
            "restoreVersion" => {
                let rev = message["revision"].as_u64().ok_or("修订号缺失")?;
                let page = message["pageId"].as_str().ok_or("缺少画板")?;
                self.work.restore_version(
                    message["key"].as_str().ok_or("请先选择版本")?,
                    rev,
                    page,
                )?;
                self.publish(app, "reset")?;
                emit(
                    app,
                    "toast",
                    json!("已恢复全部画板。可撤销，保存后才会写入工程。"),
                );
            }
            "createTemplate" => self.create_template(app, &message)?,
            "drawio" => self.save_drawio(app)?,
            "ready" => self.ready(app)?,
            "photoCommit" => {
                let command = self.photo_action(&message, true)?;
                self.work.call(command)?;
                self.publish(app, "state")?;
            }
            "mediaClose" => {
                if self
                    .media
                    .as_ref()
                    .is_some_and(|s| s.id == message["ticket"])
                {
                    self.media = None;
                }
            }
            "new" => {
                if self.confirm_replace(app)? {
                    self.work.blank(message)?;
                    self.publish(app, "reset")?;
                }
            }
            "open" => {
                if !self.testing {
                    if let Some(path) = self.choose("scidraw")? {
                        self.open(app, &path)?
                    }
                }
            }
            "fork" => {
                if let Some(path) = self.destination("scidraw")? {
                    self.work.fork(&path)?;
                    emit(
                        app,
                        "toast",
                        json!(format!(
                            "独立副本已保存为 {}，当前仍在编辑原稿。",
                            filename(&path)
                        )),
                    );
                }
            }
            "save" | "saveAs" => {
                self.save(app, action == "saveAs")?;
            }
            "editorPrefs" | "compact" | "restoreSettings" => {
                let mut next = self.prefs.clone();
                match action {
                    "compact" => {
                        next.compact = message["enabled"]
                            .as_bool()
                            .ok_or("设置无效，已保留原值。")?
                    }
                    "restoreSettings" => next.reset_editor(),
                    _ => next.editor = next.editor.patched(&message["patch"])?,
                }
                self.commit_preferences(app, next)?;
            }
            "snap" => {
                self.prefs.smart = message["enabled"].as_bool().ok_or("对齐开关无效")?;
                self.prefs.remember()?;
                self.checks.refresh(&self.prefs);
                emit(app, "snapSetting", json!(self.prefs.smart));
            }
            "gridPrefs" => {
                self.prefs.grid_patch(&message)?;
                self.checks.refresh(&self.prefs);
                emit(app, "gridSetting", json!(self.prefs.grid));
            }
            "favorite" => {
                self.prefs
                    .favorite(message["type"].as_str().ok_or("请输入图元标识")?)?;
                emit(app, "shapePrefs", json!(self.prefs.shapes));
            }
            "install" => self.install(app, flag("demo"), flag("paper"))?,
            "remove" => {
                let key = message["key"].as_str().ok_or("插件标识无效。")?;
                if !scidraw_packages::valid_key(key) {
                    return Err("插件标识无效。".into());
                }
                if self.testing
                    || self.alert(
                        "卸载插件？",
                        &format!(
                            "{key}\n{}",
                            self.prefs
                                .language
                                .tr("已有实例保留图形快照，可随时重新安装原版本。")
                        ),
                        &["取消", "卸载"],
                    )? == 1
                {
                    self.work.remove(key)?;
                    self.publish(app, "state")?;
                }
            }
            "bridge" => self.set_bridge(app, flag("enabled"))?,
            "doctor" => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let text = match scidraw_bridge::doctor() {
                        Ok(_) => "本机桥接可达，未读取图纸".into(),
                        Err(err) => err,
                    };
                    emit(&app, "toast", json!(text));
                });
            }
            "copyPaperPrompt" | "copy" => {
                let (content, tip) = if action == "copy" {
                    (json!({"mcpServers":{"scidraw":{"command":scidraw_bridge::cli_path()?,"args":["mcp","--stdio","--lang",self.prefs.language]}}}).to_string(),"已复制 MCP 配置")
                } else {
                    (
                        message["text"]
                            .as_str()
                            .filter(|s| !s.is_empty() && s.len() <= 65536)
                            .ok_or("提示词为空或超出长度限制")?
                            .to_owned(),
                        if message["kind"] == "drawing" {
                            "已复制绘图指引，请粘贴到 AI 对话中"
                        } else {
                            "已复制完整提示词，可与论文一起发给 AI"
                        },
                    )
                };
                invoke("clipboard", json!({"text":content,"testing":self.testing}))?;
                emit(app, "toast", json!(tip));
            }
            "check" => {
                let scene = self.work.call(json!({"action":"scene"}))?;
                let issues = scidraw_rendering::check(&scene);
                emit(
                    app,
                    "checks",
                    json!({"issues":issues,"png":scidraw_rendering::png_options(scene["width"].as_f64().unwrap_or_default(),scene["height"].as_f64().unwrap_or_default()),"revision":self.work.revision(),"pageId":self.work.active_page_id(),"export":flag("export")}),
                );
            }
            "export" => {
                let format = message["format"].as_str().unwrap_or("pdf");
                if !matches!(format, "pdf" | "svg" | "png") {
                    return Err("请选择 SVG、PDF 或 PNG。".into());
                }
                let rev = message["revision"].as_u64().ok_or("请先检查图稿。")?;
                if self.work.revision() != rev {
                    return Err("图稿已变化，请重新检查并导出。".into());
                }
                if format == "png" {
                    let board = &self.work.active_document()["boards"][0];
                    scidraw_rendering::check_png_size(
                        board["widthMm"].as_f64().unwrap_or_default(),
                        board["heightMm"].as_f64().unwrap_or_default(),
                        message["ppi"].as_u64().unwrap_or(600),
                    )?;
                }
                if let Some(path) = self.destination(format)? {
                    self.work
                        .export(&path, format, message["ppi"].as_u64().unwrap_or(600), rev)?;
                    emit(app, "exported", json!(filename(&path)));
                }
            }
            "busy" => {
                self.work.call(message)?;
            }
            "syncState" => self.publish(app, "state")?,
            "select" => {
                self.work.call(message)?;
                send_event(app, "selectionDelta", &self.work.selection_delta())?;
            }
            "allow" => {
                let options = &message["permissions"];
                if message
                    .get("revision")
                    .is_some_and(|r| r != self.work.revision())
                    || message
                        .get("selectionVersion")
                        .is_some_and(|v| v != &self.work.selection_delta()["selectionVersion"])
                {
                    return Err("画布或选区已变化，请重新读取后预览".into());
                }
                let needs_folder = options["export"] == true
                    || (options["save"] == true
                        && (options["create"] == true || self.work.save_location().is_none()));
                let mut directory = None;
                if needs_folder {
                    if self.testing {
                        let path = self.work.root().join("Agent Output");
                        storage::directory(&path)?;
                        directory = Some(path);
                    } else {
                        let lang = self.prefs.language;
                        let choice = invoke(
                            "outputFolder",
                            json!({"prompt":lang.tr("允许写入此文件夹"),"message":lang.tr("为该连接选择输出文件夹。新文件不会覆盖同名文件。")}),
                        )?;
                        let Some(path) = choice.as_str() else {
                            return Ok(());
                        };
                        directory = Some(PathBuf::from(path));
                    }
                }
                self.work.grant(message, directory.as_deref())?;
                self.publish(app, "state")?;
            }
            "edit" | "page" | "undo" | "redo" | "deny" | "decide" => {
                self.work.call(message.clone())?;
                if action == "edit" {
                    self.prefs.recent(&message)?
                }
                self.publish(app, "state")?;
            }
            #[cfg(debug_assertions)]
            "__qa" if self.testing => crate::qa::step(self, app, &message)?,
            _ => return Err("此窗口没有执行该操作的权限。".into()),
        }
        Ok(())
    }
}

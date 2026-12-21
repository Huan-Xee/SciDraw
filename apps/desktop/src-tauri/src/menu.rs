use crate::{
    language::{Language, LANGUAGES},
    platform,
    preferences::EditorDefaults,
    Res,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu, SubmenuBuilder},
    AppHandle, Wry,
};

// Use fewer backing pixels without changing display scale or output quality.
pub fn window_size(
    compact: bool,
    normal: (f64, f64),
    monitor: Option<&tauri::Monitor>,
) -> tauri::LogicalSize<f64> {
    let (mut w, mut h) = if compact { (1016., 600.) } else { normal };
    if let Some(m) = monitor {
        let size = m.size().to_logical::<f64>(m.scale_factor());
        w = w.min((size.width - 32.).max(830.));
        h = h.min((size.height - 95.).max(560.));
    }
    tauri::LogicalSize::new(w, h)
}
pub const STEPS: [f64; 7] = [0.5, 1., 2., 2.5, 5., 10., 20.];
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub rulers: bool,
    pub visible: bool,
    pub snap: bool,
    pub step: f64,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            rulers: true,
            visible: true,
            snap: false,
            step: 5.,
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Shapes {
    favorites: Vec<String>,
    recent: Vec<String>,
}
#[derive(Clone, Serialize)]
pub struct Prefs {
    #[serde(skip)]
    pub language: Language,
    #[serde(skip)]
    pub automatic_language: bool,
    pub editor: EditorDefaults,
    pub smart: bool,
    pub compact: bool,
    pub grid: Grid,
    pub shapes: Shapes,
    // Written independently so changing a toolbar preference cannot reset a skip.
    #[serde(skip)]
    pub updates: crate::updates::Reminders,
    #[serde(skip)]
    test: bool,
}
fn valid(key: &str) -> bool {
    !key.is_empty() && key.encode_utf16().count() <= 200
}
impl Prefs {
    pub fn load(test: bool) -> Self {
        let p = if test {
            Value::Null
        } else {
            platform::invoke("prefs", json!({})).unwrap_or_default()
        };
        let grid = serde_json::from_value::<Grid>(p["grid"].clone())
            .ok()
            .filter(|g| STEPS.contains(&g.step))
            .unwrap_or_default();
        let read = |field: &str, count: usize| {
            let mut result = vec![];
            for s in p["shapes"][field]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .take(count)
            {
                if valid(s) && !result.iter().any(|v| v == s) {
                    result.push(s.to_owned())
                }
            }
            result
        };
        let specified = p["language"].as_str().and_then(Language::parse);
        Self {
            language: if test {
                Language("zh-CN")
            } else {
                specified.unwrap_or_else(Language::system)
            },
            automatic_language: !test && specified.is_none(),
            editor: EditorDefaults::load(&p["editor"]),
            updates: crate::updates::Reminders::load(&p["updates"]),
            compact: !test
                && (std::env::args_os().any(|arg| arg == "--compact") || p["compact"] == true),
            smart: p["smart"].as_bool().unwrap_or(true),
            grid,
            shapes: Shapes {
                favorites: read("favorites", 200),
                recent: read("recent", 32),
            },
            test,
        }
    }
    pub fn reset_editor(&mut self) {
        // Keep language choice, recent items, favorites and permissions separate.
        self.smart = true;
        self.compact = false;
        self.grid = Grid::default();
        self.editor = EditorDefaults::default();
    }

    pub fn settings(&self) -> Value {
        let mut settings = json!(self.editor);
        settings["compact"] = self.compact.into();
        settings["automaticLanguage"] = self.automatic_language.into();
        settings["version"] = env!("CARGO_PKG_VERSION").into();
        settings
    }

    pub fn remember_language(&self) -> Res<()> {
        if !self.test {
            let code = if self.automatic_language {
                "system"
            } else {
                self.language.0
            };
            platform::invoke("remember", json!({"language":code}))?;
        }
        Ok(())
    }

    pub fn remember(&self) -> Res<()> {
        if !self.test {
            platform::invoke("remember", json!(self))?;
        }
        Ok(())
    }
    pub fn grid_patch(&mut self, patch: &Value) -> Res<()> {
        let mut g = json!(self.grid);
        for (k, v) in patch.as_object().ok_or("网格参数无效")? {
            if k != "action" {
                g[k] = v.clone()
            }
        }
        let next = serde_json::from_value::<Grid>(g).map_err(|_| "网格参数无效")?;
        if !STEPS.contains(&next.step) {
            return Err("无效的网格间距".into());
        }
        self.grid = next;
        self.remember()
    }
    pub fn favorite(&mut self, key: &str) -> Res<()> {
        if !valid(key) {
            return Err("图元 ID 无效。".into());
        }
        let list = &mut self.shapes.favorites;
        if let Some(idx) = list.iter().position(|s| s == key) {
            list.remove(idx);
        } else if list.len() >= 200 {
            return Err("最多收藏 200 项，请先取消部分收藏".into());
        } else {
            list.insert(0, key.into());
        }
        self.remember()
    }
    pub fn recent(&mut self, request: &Value) -> Res<()> {
        if let Some([op]) = request["ops"].as_array().map(Vec::as_slice) {
            if matches!(op["op"].as_str(), Some("node.create" | "template.insert")) {
                if let Some(key) = op["type"].as_str().filter(|s| valid(s)) {
                    let list = &mut self.shapes.recent;
                    if list.first().is_none_or(|s| s != key) {
                        list.retain(|s| s != key);
                        list.insert(0, key.into());
                        list.truncate(32);
                        self.remember()?;
                    }
                }
            }
        }
        Ok(())
    }
}

pub struct Checks(Vec<CheckMenuItem<Wry>>, Vec<CheckMenuItem<Wry>>);
impl Checks {
    #[cfg(debug_assertions)]
    pub fn language_matches(&self, language: Language) -> bool {
        self.1.len() == LANGUAGES.len()
            && self.1.iter().zip(LANGUAGES).all(|(item, (code, name))| {
                item.text().as_deref().ok() == Some(name)
                    && item.is_checked().ok() == Some(code == language.0)
            })
    }
    pub fn refresh(&self, p: &Prefs) {
        for (item, (code, _)) in self.1.iter().zip(LANGUAGES) {
            let _ = item.set_checked(p.language.0 == code);
        }
        for (i, item) in self.0.iter().enumerate() {
            let value = match i {
                0 => p.smart,
                1 => p.grid.rulers,
                2 => p.grid.visible,
                3 => p.grid.snap,
                4 => p.compact,
                _ => p.grid.step == STEPS[i - 5],
            };
            let _ = item.set_checked(value);
        }
    }
}
pub fn install(app: &AppHandle, p: &Prefs) -> tauri::Result<Checks> {
    let tr = |title: &'static str| p.language.tr(title);
    let group = |title: &str| Submenu::new(app, p.language.tr(title), true);
    let command = |m: &Submenu<Wry>, id: &str, label: &str, key: &str| {
        // Plain drawing keys belong to the WebView. A customized native
        // command relinquishes its old accelerator immediately.
        let key = if p.editor.shortcuts.contains_key(id) {
            ""
        } else {
            key
        };
        m.append(&MenuItem::with_id(
            app,
            id,
            p.language.tr(label),
            true,
            (!key.is_empty()).then_some(key),
        )?)
    };
    let languages = group("语言")?;
    let mut choices = Vec::new();
    for (code, name) in LANGUAGES {
        let choice = CheckMenuItem::with_id(
            app,
            format!("language.{code}"),
            name,
            true,
            p.language.0 == code,
            None::<&str>,
        )?;
        languages.append(&choice)?;
        choices.push(choice);
    }
    let about = SubmenuBuilder::new(app, "SciDraw")
        .about_with_text(tr("关于 SciDraw"), None)
        .separator()
        .item(&MenuItem::with_id(
            app,
            "settings",
            tr("设置…"),
            true,
            Some("CmdOrCtrl+Comma"),
        )?)
        .item(&languages)
        .separator();
    #[cfg(target_os = "macos")]
    let about = about
        .hide_with_text(tr("隐藏 SciDraw"))
        .quit_with_text(tr("退出 SciDraw"));
    #[cfg(windows)]
    let about = about.text("exitSciDraw", tr("退出 SciDraw"));
    let about = about.build()?;
    let file = group("文件")?;
    for (id, title, key) in [
        ("new", "新建…", "CmdOrCtrl+N"),
        ("open", "打开…", "CmdOrCtrl+O"),
        ("save", "保存", "CmdOrCtrl+S"),
        ("saveAs", "另存为…", "CmdOrCtrl+Shift+S"),
        ("fork", "保存独立副本…", ""),
        ("export", "导出…", "CmdOrCtrl+Shift+E"),
        ("versions", "历史版本…", ""),
    ] {
        command(&file, id, title, key)?;
    }
    file.append(&PredefinedMenuItem::close_window(
        app,
        Some(tr("关闭窗口")),
    )?)?;
    let edit = SubmenuBuilder::new(app, tr("编辑"))
        .item(&MenuItem::with_id(
            app,
            "undo",
            tr("撤销"),
            true,
            Some("CmdOrCtrl+Z"),
        )?)
        .item(&MenuItem::with_id(
            app,
            "redo",
            tr("重做"),
            true,
            Some("CmdOrCtrl+Shift+Z"),
        )?)
        .separator()
        .cut_with_text(tr("剪切"))
        .copy_with_text(tr("拷贝"))
        .paste_with_text(tr("粘贴"))
        .select_all_with_text(tr("全选"))
        .build()?;
    command(&edit, "duplicate", "复制对象", "CmdOrCtrl+D")?;
    command(&edit, "brush", "格式刷", "")?;
    command(&edit, "copyStyle", "复制格式", "CmdOrCtrl+Alt+C")?;
    command(&edit, "pasteStyle", "粘贴格式", "CmdOrCtrl+Alt+V")?;
    command(&edit, "appearance", "设置外观…", "")?;
    for (id, label) in [
        ("repeat", "重复上一次操作"),
        ("sampler", "吸管取色"),
        ("effects", "效果"),
        ("transform", "变换"),
        ("vertices", "编辑顶点"),
    ] {
        command(&edit, id, label, "")?;
    }
    let layout = group("排列")?;
    for (id, title, key) in [
        ("arrange", "智能排版…", ""),
        ("group", "编组", "CmdOrCtrl+G"),
        ("ungroup", "取消编组", "CmdOrCtrl+Shift+G"),
        ("autoLayout", "自动布局", ""),
        ("boolean", "图形布尔运算…", ""),
    ] {
        command(&layout, id, title, key)?;
    }
    let pages = group("画板")?;
    for (id, title, key) in [
        ("pages", "管理画板…", ""),
        ("panels", "多图组合…", ""),
        ("pageAdd", "新建画板…", "CmdOrCtrl+Shift+N"),
        ("pageDuplicate", "复制当前画板", ""),
        ("pageRename", "重命名当前画板…", ""),
        ("pagePrevious", "上一画板", "CmdOrCtrl+Shift+Left"),
        ("pageNext", "下一画板", "CmdOrCtrl+Shift+Right"),
        ("pageRemove", "删除当前画板…", ""),
    ] {
        command(&pages, id, title, key)?;
    }
    let insert = SubmenuBuilder::new(app, tr("插入"))
        .text("text", tr("文字"))
        .text("math", tr("公式"))
        .text("equation", tr("LaTeX 公式…"))
        .text("shape", tr("矩形"))
        .text("strip", tr("采样带"))
        .text("connect", tr("连线"))
        .build()?;
    let view = group("视图")?;
    for (id, title, key) in [
        ("fit", "适合窗口", "CmdOrCtrl+0"),
        ("plus", "放大", "CmdOrCtrl+Equal"),
        ("minus", "缩小", "CmdOrCtrl+Minus"),
    ] {
        command(&view, id, title, key)?
    }
    view.append(&PredefinedMenuItem::separator(app)?)?;
    let mut check = Checks(vec![], choices);
    for (id, title, key) in [
        ("smart", "智能对齐", "CmdOrCtrl+Semicolon"),
        ("rulers", "显示标尺", "CmdOrCtrl+R"),
        ("visible", "显示网格", "CmdOrCtrl+Quote"),
        ("snap", "网格对齐", "CmdOrCtrl+Alt+Quote"),
    ] {
        let item = CheckMenuItem::with_id(app, id, tr(title), true, false, Some(key))?;
        view.append(&item)?;
        check.0.push(item);
    }
    let compact = CheckMenuItem::with_id(
        app,
        "compact",
        tr("紧凑窗口"),
        true,
        false,
        Some("CmdOrCtrl+Alt+0"),
    )?;
    check.0.push(compact.clone());
    let space = group("网格间距")?;
    for (i, step) in STEPS.iter().enumerate() {
        let item = CheckMenuItem::with_id(
            app,
            format!("step{i}"),
            format!("{step} mm"),
            true,
            false,
            None::<&str>,
        )?;
        space.append(&item)?;
        check.0.push(item);
    }
    check.refresh(p);
    view.append(&space)?;
    command(&view, "guideAdd", "添加参考线…", "")?;
    command(&view, "guideVisible", "显示或隐藏参考线", "")?;
    command(&view, "guideClear", "清空当前画板参考线", "")?;
    view.append(&PredefinedMenuItem::separator(app)?)?;
    view.append(&compact)?;
    command(&view, "find", "查找组件", "CmdOrCtrl+K")?;
    command(&view, "check", "检查图稿", "")?;
    let science = SubmenuBuilder::new(app, tr("科研"))
        .text("workshop", tr("科研工具…"))
        .text("journal", tr("期刊尺寸…"))
        .text("palette", tr("科研配色…"))
        .text("preflight", tr("投稿前检查…"))
        .separator()
        .text("aiDraw", tr("AI 论文绘图…"))
        .text("recognize", tr("AI 论文识图…"))
        .text("photo", tr("实验照片与显微图…"))
        .text("chart", tr("数据图表 · CSV / Excel…"))
        .text("importFigure", tr("导入 SVG / draw.io…"))
        .text("saveDrawio", tr("导出 draw.io…"))
        .text("packStudio", tr("从选区制作插件…"))
        .build()?;
    let packs = SubmenuBuilder::new(app, tr("插件"))
        .text("plugins", tr("管理本地插件…"))
        .text("agent", tr("外部 Agent…"))
        .build()?;
    let win = SubmenuBuilder::new(app, tr("窗口"))
        .minimize_with_text(tr("最小化"))
        .build()?;
    let help = SubmenuBuilder::new(app, tr("帮助"))
        .text("help", tr("快捷键和入门"))
        .build()?;
    app.set_menu(Menu::with_items(
        app,
        &[
            &about, &file, &edit, &insert, &layout, &pages, &view, &science, &packs, &win, &help,
        ],
    )?)?;
    #[cfg(target_os = "macos")]
    win.set_as_windows_menu_for_nsapp()?;
    Ok(check)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restoring_preferences_keeps_language_and_component_history() -> Res<()> {
        let mut p = Prefs::load(true);
        p.smart = false;
        p.compact = true;
        p.language = Language("ja");
        p.automatic_language = true;
        p.editor = p
            .editor
            .patched(&json!({"theme":"dark","startup":"blank","widthMm":90}))?;
        p.grid_patch(&json!({"step":10,"snap":true}))?;
        p.favorite("core.rect")?;
        p.recent(&json!({"ops":[{"op":"node.create","type":"core.text"}]}))?;
        p.reset_editor();
        assert!(p.smart && !p.compact && p.automatic_language);
        assert_eq!(p.language.0, "ja");
        assert_eq!(p.grid, Grid::default());
        assert_eq!(p.editor, EditorDefaults::default());
        assert_eq!(p.shapes.favorites, ["core.rect"]);
        assert_eq!(p.shapes.recent, ["core.text"]);
        Ok(())
    }

    #[test]
    fn strict_grid_and_history() {
        let mut p = Prefs::load(true);
        for bad in [
            json!({"step":3}),
            json!({"visible":1}),
            json!({"rulers":false,"extra":"x"}),
            json!({"step":true}),
        ] {
            assert!(p.grid_patch(&bad).is_err());
            assert_eq!(p.grid, Grid::default());
        }
        p.grid_patch(&json!({"snap":true,"visible":false,"step":0.5}))
            .unwrap();
        assert!(p.grid.snap && !p.grid.visible);
        for i in 0..34 {
            p.recent(&json!({"ops":[{"op":"node.create","type":format!("type{i}")}]}))
                .unwrap()
        }
        assert_eq!(p.shapes.recent.len(), 32);
        assert_eq!(p.shapes.recent[0], "type33");
    }
}

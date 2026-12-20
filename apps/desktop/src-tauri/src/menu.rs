use crate::{platform, Res};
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
#[derive(Default, Serialize, Deserialize)]
pub struct Shapes {
    favorites: Vec<String>,
    recent: Vec<String>,
}
#[derive(Serialize)]
pub struct Prefs {
    pub smart: bool,
    pub compact: bool,
    pub grid: Grid,
    pub shapes: Shapes,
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
        Self {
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

pub struct Checks(Vec<CheckMenuItem<Wry>>);
impl Checks {
    pub fn refresh(&self, p: &Prefs) {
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
    let group = |title: &str| Submenu::new(app, title, true);
    let command = |m: &Submenu<Wry>, id: &str, label: &str, key: &str| {
        m.append(&MenuItem::with_id(
            app,
            id,
            label,
            true,
            (!key.is_empty()).then_some(key),
        )?)
    };
    let about = SubmenuBuilder::new(app, "SciDraw")
        .about_with_text("关于 SciDraw", None)
        .separator()
        .hide_with_text("隐藏 SciDraw")
        .quit_with_text("退出 SciDraw")
        .build()?;
    let file = group("文件")?;
    for (id, title, key) in [
        ("new", "新建…", "Cmd+N"),
        ("open", "打开…", "Cmd+O"),
        ("save", "保存", "Cmd+S"),
        ("saveAs", "另存为…", "Cmd+Shift+S"),
        ("fork", "保存独立副本…", ""),
        ("export", "导出…", "Cmd+Shift+E"),
        ("versions", "历史版本…", ""),
    ] {
        command(&file, id, title, key)?;
    }
    file.append(&PredefinedMenuItem::close_window(app, Some("关闭窗口"))?)?;
    let edit = SubmenuBuilder::new(app, "编辑")
        .item(&MenuItem::with_id(
            app,
            "undo",
            "撤销",
            true,
            Some("Cmd+Z"),
        )?)
        .item(&MenuItem::with_id(
            app,
            "redo",
            "重做",
            true,
            Some("Cmd+Shift+Z"),
        )?)
        .separator()
        .cut_with_text("剪切")
        .copy_with_text("复制")
        .paste_with_text("粘贴")
        .select_all_with_text("全选")
        .build()?;
    command(&edit, "duplicate", "复制对象", "Cmd+D")?;
    command(&edit, "brush", "格式刷", "")?;
    command(&edit, "copyStyle", "复制格式", "Cmd+Alt+C")?;
    command(&edit, "pasteStyle", "粘贴格式", "Cmd+Alt+V")?;
    command(&edit, "appearance", "设置外观…", "")?;
    let layout = group("排列")?;
    for (id, title, key) in [
        ("arrange", "智能排版…", ""),
        ("group", "编组", "Cmd+G"),
        ("ungroup", "取消编组", "Cmd+Shift+G"),
        ("autoLayout", "自动布局", ""),
        ("boolean", "图形布尔运算…", ""),
    ] {
        command(&layout, id, title, key)?;
    }
    let pages = group("画板")?;
    for (id, title, key) in [
        ("pages", "管理画板…", ""),
        ("panels", "多图组合…", ""),
        ("pageAdd", "新建画板…", "Cmd+Shift+N"),
        ("pageDuplicate", "复制当前画板", ""),
        ("pageRename", "重命名当前画板…", ""),
        ("pagePrevious", "上一画板", "Cmd+Shift+Left"),
        ("pageNext", "下一画板", "Cmd+Shift+Right"),
        ("pageRemove", "删除当前画板…", ""),
    ] {
        command(&pages, id, title, key)?;
    }
    let insert = SubmenuBuilder::new(app, "插入")
        .text("text", "文字")
        .text("math", "公式")
        .text("equation", "LaTeX 公式…")
        .text("shape", "矩形")
        .text("strip", "采样带")
        .text("connect", "连线")
        .build()?;
    let view = group("视图")?;
    for (id, title, key) in [
        ("fit", "适合窗口", "Cmd+0"),
        ("plus", "放大", "Cmd+Equal"),
        ("minus", "缩小", "Cmd+Minus"),
    ] {
        command(&view, id, title, key)?
    }
    view.append(&PredefinedMenuItem::separator(app)?)?;
    let mut check = Checks(vec![]);
    for (id, title, key) in [
        ("smart", "智能对齐", "Cmd+Semicolon"),
        ("rulers", "显示标尺", "Cmd+R"),
        ("visible", "显示网格", "Cmd+Quote"),
        ("snap", "网格对齐", "Cmd+Alt+Quote"),
    ] {
        let item = CheckMenuItem::with_id(app, id, title, true, false, Some(key))?;
        view.append(&item)?;
        check.0.push(item);
    }
    let compact =
        CheckMenuItem::with_id(app, "compact", "紧凑窗口", true, false, Some("Cmd+Alt+0"))?;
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
    command(&view, "find", "查找组件", "Cmd+K")?;
    command(&view, "check", "检查图稿", "")?;
    let science = SubmenuBuilder::new(app, "科研")
        .text("workshop", "科研工具…")
        .text("journal", "期刊尺寸…")
        .text("palette", "科研配色…")
        .text("preflight", "投稿前检查…")
        .separator()
        .text("aiDraw", "AI 论文绘图…")
        .text("recognize", "AI 论文识图…")
        .text("photo", "实验照片与显微图…")
        .text("chart", "数据图表 · CSV / Excel…")
        .text("importFigure", "导入 SVG / draw.io…")
        .text("saveDrawio", "导出 draw.io…")
        .text("packStudio", "从选区制作插件…")
        .build()?;
    let packs = SubmenuBuilder::new(app, "插件")
        .text("plugins", "管理本地插件…")
        .text("agent", "外部 Agent…")
        .build()?;
    let win = SubmenuBuilder::new(app, "窗口")
        .minimize_with_text("最小化")
        .build()?;
    let help = SubmenuBuilder::new(app, "帮助")
        .text("help", "快捷键和入门")
        .build()?;
    app.set_menu(Menu::with_items(
        app,
        &[
            &about, &file, &edit, &insert, &layout, &pages, &view, &science, &packs, &win, &help,
        ],
    )?)?;
    win.set_as_windows_menu_for_nsapp()?;
    Ok(check)
}
#[cfg(test)]
mod tests {
    use super::*;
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

use super::*;
use std::collections::HashSet;

fn port(key: &str, dir: &str, x: f64, y: f64) -> V {
    json!({"id":key,"direction":dir,"at":[number(x),number(y)]})
}
pub fn catalog(packs: &V) -> Result<V> {
    let core = [
        (
            "strip",
            "区间采样带",
            96,
            9,
            json!({"count":25,"highlight":12}),
            "共享 采样 序列 sampling strip",
        ),
        (
            "matrix",
            "矩阵叠片",
            18,
            20,
            json!({"layers":3,"rows":4,"columns":4}),
            "矩阵 叠片 matrix",
        ),
        (
            "block",
            "处理模块",
            25,
            12,
            json!({"title":"处理模块"}),
            "模块 block 流程",
        ),
        (
            "operator",
            "运算节点",
            13,
            13,
            json!({"kind":"concat","inputCount":2,"title":"拼接"}),
            "加法 拼接 operator",
        ),
        (
            "shape",
            "矩形",
            24,
            14,
            json!({"shape":"rect"}),
            "基础 矩形 rect",
        ),
        (
            "ellipse",
            "椭圆",
            20,
            14,
            json!({"shape":"ellipse"}),
            "基础 圆形 circle",
        ),
        (
            "text",
            "文字",
            36,
            7,
            json!({"text":"双击编辑文字"}),
            "基础 文字 text",
        ),
        (
            "math",
            "公式",
            36,
            9,
            json!({"text":"x_{i}^{2} + y_{i}^{2}"}),
            "基础 公式 math tex",
        ),
    ];
    let mut list:Vec<V>=core.into_iter().map(|(k,label,w,h,defaults,tags)|
        json!({"type":format!("core.{k}"),"label":label,"kind":"component","sizeMm":[w,h],"defaults":defaults,"tags":tags.split(' ').collect::<Vec<_>>()})).collect();
    for p in packs.as_array().ok_or_else(|| invalid("无效的插件列表"))? {
        for c in p["contributes"]
            .as_array()
            .ok_or_else(|| invalid("插件组件列表无效"))?
        {
            let d = &c["definition"];
            let size = c
                .get("sizeMm")
                .or_else(|| d.get("sizeMm"))
                .unwrap_or(&d["boardMm"]);
            let ports = c
                .get("ports")
                .or_else(|| d.get("ports"))
                .cloned()
                .unwrap_or_else(|| json!([]));
            let mut defaults = json!({});
            if let Some(fields) = d["parameters"].as_object() {
                for (k, v) in fields {
                    defaults[k] = v["default"].clone();
                }
            }
            let mut item = json!({
                "type":format!("{}/{}",text(&p["key"]),text(&c["id"])),
                "sizeMm":size,"definition":d,"ports":ports,"defaults":defaults
            });
            for k in ["label", "kind", "tags"] {
                if let Some(v) = c.get(k) {
                    item[k] = v.clone();
                }
            }
            for k in ["digest", "author", "license", "rights"] {
                if let Some(v) = p.get(k) {
                    item[k] = v.clone();
                }
            }
            if let Some(name) = p.get("name") {
                item["source"] = name.clone();
            }
            if d["format"] == "scidraw.fragment" {
                item["group"] = d["category"].clone();
            }
            list.push(item);
        }
    }
    Ok(V::Array(list))
}

pub fn ports(n: &V) -> Result<V> {
    if let Some(s) = n.get("snapshot") {
        return Ok(s["ports"].clone());
    }
    let t = text(&n["type"]);
    let p = &n["params"];
    match t {
        "core.text" | "core.math" => Ok(json!([])),
        "core.block" | "core.operator" => {
            let mut result = vec![];
            for (dir, field, x) in [("in", "inputs", 0.), ("out", "outputs", 1.)] {
                if t == "core.operator" && dir == "in" {
                    let count = real(&p["inputCount"]) as u32;
                    ensure(count <= 8, "运算节点参数无效")?;
                    for i in 1..=count {
                        result.push(port(
                            &format!("in{i}"),
                            dir,
                            x,
                            i as f64 / (count + 1) as f64,
                        ))
                    }
                } else if let Some(names) = p.get(field) {
                    for (i, name) in array(names).iter().enumerate() {
                        result.push(port(
                            text(name),
                            dir,
                            x,
                            (i + 1) as f64 / (array(names).len() + 1) as f64,
                        ));
                    }
                } else {
                    result.push(port(dir, dir, x, 0.5))
                }
            }
            Ok(V::Array(result))
        }
        "core.vector" => Ok(json!([
            port("in", "in", 0., 0.5),
            port("out", "out", 1., 0.5),
            port("top", "both", 0.5, 0.),
            port("bottom", "both", 0.5, 1.)
        ])),
        _ if t.starts_with("core.lib-") => get(t)
            .map(|v| v["ports"].clone())
            .ok_or_else(|| invalid("未识别的内置组件")),
        _ => Ok(json!([
            port("in", "in", 0., 0.5),
            port("out", "out", 1., 0.5)
        ])),
    }
}
fn int(v: &V, min: f64, max: f64) -> bool {
    num(v, min, max) && real(v).fract() == 0.
}
pub fn validate_params(n: &V, item: Option<&V>) -> Result<()> {
    let ty = text(&n["type"]);
    let p = &n["params"];
    if ty == "core.strip"
        || item.is_some_and(|c| c["kind"] == "component" && c["definition"].is_object())
    {
        if ty == "core.strip" {
            keys(p, "count highlight labelLocale")?;
            if let Some(lang) = p.get("labelLocale") {
                ensure(
                    matches!(
                        text(lang),
                        "zh-CN" | "zh-Hant" | "en" | "fr" | "ja" | "de" | "es"
                    ),
                    "不支持此语言",
                )?;
            }
        } else {
            keys(p, "count highlight")?;
        }
        for (field, label, default_min) in [("count", "总格数", 1.), ("highlight", "高亮格数", 0.)]
        {
            let def = item
                .map(|c| &c["definition"]["parameters"][field])
                .unwrap_or(&V::Null);
            let min = def["min"].as_f64().unwrap_or(default_min);
            let max = def["max"].as_f64().unwrap_or(100.);
            if !int(&p[field], min, max) {
                return Err(error(
                    "PARAM_RANGE",
                    &format!("{label}请输入 {min} 至 {max} 的整数"),
                ));
            }
        }
        if real(&p["highlight"]) > real(&p["count"]) {
            return Err(error("PARAM_RANGE", "共享数不能大于总数"));
        }
        return Ok(());
    }
    match ty {
        "core.matrix" => {
            keys(p, "rows columns layers")?;
            if !(int(&p["rows"], 1., 16.)
                && int(&p["columns"], 1., 16.)
                && int(&p["layers"], 1., 8.))
            {
                return Err(error("PARAM_RANGE", "行列为 1–16，层数为 1–8"));
            }
        }
        "core.block" | "core.operator" => {
            if ty == "core.operator" {
                keys(p, "title kind inputCount")?;
                ensure(
                    int(&p["inputCount"], 1., 8.)
                        && matches!(text(&p["kind"]), "concat" | "add" | "multiply"),
                    "运算节点参数无效",
                )?;
            } else {
                keys(p, "title inputs outputs")?;
            }
            ensure(
                string(&p["title"], 80) && !text(&p["title"]).is_empty(),
                "请输入模块标题",
            )?;
            for k in ["inputs", "outputs"] {
                if let Some(a) = p.get(k) {
                    ensure(
                        a.is_array() && array(a).len() <= 8 && array(a).iter().all(id),
                        "端口名称无效",
                    )?;
                }
            }
            let values = ports(n)?;
            let mut names = HashSet::new();
            ensure(
                array(&values).iter().all(|v| names.insert(text(&v["id"]))),
                "端口名称不能重复",
            )?;
        }
        "core.math" if p.get("tex").is_some() => formula::tex::validate(p)?,
        "core.text" | "core.math" => {
            keys(p, "text")?;
            ensure(
                string(&p["text"], 160) && !text(&p["text"]).trim().is_empty(),
                "请输入 1–160 字的单行文字",
            )?;
        }
        _ if ty.starts_with("core.lib-") => {
            keys(p, "title")?;
            ensure(
                get(ty).is_some() && string(&p["title"], 160),
                "图形或标签无效",
            )?;
        }
        "core.photo" => photo::validate(n)?,
        "core.chart" => chart::validate(n)?,
        "core.vector" => vector::validate(n)?,
        "core.shape" | "core.ellipse" => {
            keys(p, "shape")?;
            ensure(matches!(text(&p["shape"]), "rect" | "ellipse"), "形状无效")?;
        }
        _ if item.is_some_and(|c| c["kind"] == "illustration") => keys(p, "")?,
        _ if item.is_none() && n["snapshot"].is_object() => keys(p, "count highlight")?,
        _ => return Err(error("PLUGIN_MISSING", "未找到对应的组件")),
    }
    Ok(())
}

pub fn validate_snapshot(s: &V) -> Result<()> {
    keys(s, "digest author license rights ports parts")?;
    let hash = text(&s["digest"]);
    ensure(
        hash.len() == 64
            && hash
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            && ["snapshot", "shareSnapshot", "export"]
                .iter()
                .all(|k| s["rights"][k] == true),
        "快照缺少授权或版本记录",
    )?;
    let ports = &s["ports"];
    ensure(
        ports.is_array()
            && array(ports).len() <= 32
            && array(ports).iter().all(|p| {
                id(&p["id"])
                    && matches!(text(&p["direction"]), "in" | "out" | "both")
                    && point(&p["at"])
                    && array(&p["at"]).iter().all(|x| real(x) <= 1.)
            }),
        "快照端口无效",
    )?;
    let parts = array(&s["parts"]);
    ensure((1..=2000).contains(&parts.len()), "快照数量异常")?;
    for p in parts {
        keys(p, "kind x y w h r d fill stroke sw")?;
        ensure(
            matches!(text(&p["kind"]), "rect" | "path" | "ellipse"),
            "快照包含不支持的图形",
        )?;
        for key in ["fill", "stroke"] {
            ensure(
                p.get(key).is_none_or(|c| c == "none" || color(c)),
                "快照颜色无效",
            )?;
        }
        ensure(p["sw"].is_null() || num(&p["sw"], 0., 20.), "快照线宽无效")?;
        if p["kind"] == "path" {
            let d = text(&p["d"]);
            ensure(
                (2..=16384).contains(&d.len())
                    && d.starts_with('M')
                    && d.bytes()
                        .all(|b| b.is_ascii_digit() || b"MLHVZ., -+eE".contains(&b)),
                "快照路径无效",
            )?;
        } else {
            ensure(
                ["x", "y", "w", "h"].iter().all(|k| num(&p[k], 0., 1000.))
                    && p.get("r").is_none_or(|r| num(r, 0., 1000.)),
                "快照尺寸无效",
            )?;
        }
    }
    Ok(())
}

pub(crate) fn strip_parts(n: &V, recipe: &V) -> Result<Vec<V>> {
    let p = &n["params"];
    ensure(
        int(&p["count"], 1., 100.) && int(&p["highlight"], 0., real(&p["count"])),
        "采样带参数无效",
    )?;
    let count = real(&p["count"]) as usize;
    let highlighted = real(&p["highlight"]) as usize;
    let frame = &n["frameMm"];
    let slot = real(&frame["w"]) / count as f64;
    let gap = slot * recipe["gapRatio"].as_f64().unwrap_or(0.1);
    let left = recipe["accentEnd"] == "left";
    let style = &n["overrides"];
    let accent = style["accent"].as_str().unwrap_or(BLUE);
    let fill = style["fill"].as_str().unwrap_or(PALE);
    Ok((0..count)
        .map(|i| {
            let lit = if left {
                i < highlighted
            } else {
                i >= count - highlighted
            };
            json!({"kind":"rect","x":number(round(i as f64*slot+gap/2.)),"y":0,
            "w":number(round(slot-gap)),"h":frame["h"],"fill":if lit{accent}else{fill}})
        })
        .collect())
}
pub fn refresh(n: &mut V, item: &V) -> Result<()> {
    validate_params(n, Some(item))?;
    if let Some(d) = item.get("definition") {
        let parts = if item["kind"] == "illustration" {
            d["parts"].clone()
        } else {
            V::Array(strip_parts(n, &d["recipe"])?)
        };
        let mut snapshot = json!({"parts":parts});
        for k in ["digest", "author", "license", "rights", "ports"] {
            snapshot[k] = item[k].clone();
        }
        validate_snapshot(&snapshot)?;
        n["snapshot"] = snapshot;
        n["snapshotRef"] = format!("snapshots/{}.json", text(&n["id"])).into();
    }
    Ok(())
}
pub fn make_node(item: &V, at: &V, params: &V, key: &str, board_id: &str) -> Result<V> {
    if !item.is_object() || item["kind"] == "template" {
        return Err(error("PLUGIN_MISSING", "缺少组件"));
    }
    let mut merged = item
        .get("defaults")
        .and_then(V::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(values) = params.as_object() {
        merged.extend(values.clone())
    }
    let mut n = json!({
        "id":key,"boardId":board_id,"parentId":null,"type":item["type"],"name":item["label"],
        "frameMm":{"x":number(round(real(&at[0]))),"y":number(round(real(&at[1]))),"w":item["sizeMm"][0],"h":item["sizeMm"][1]},
        "params":merged,"rotationDeg":0,"locks":{"position":false,"params":false,"style":false},
        "styleRef":"paper","overrides":{}
    });
    refresh(&mut n, item)?;
    Ok(n)
}

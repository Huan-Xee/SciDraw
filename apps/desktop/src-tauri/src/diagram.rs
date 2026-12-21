//! Interpret a declarative graph as a new, fully editable SciDraw page.
//! There is no command, filename, markup or drawing-operation channel in the input.
use crate::language::Language;
use scidraw_geometry as g;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const MAX_NODES: usize = 64;
const MAX_EDGES: usize = 192;
const LIMIT: &str = "一张图支持 1 至 64 个节点和最多 192 条连线，请拆分过长的图。";
const BOARD: &str = "generated";
const MARGIN: f64 = 10.;
const GAP: f64 = 13.;
const SPACING: f64 = 8.;
const FONT: f64 = 9.;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Role {
    Input,
    Process,
    Output,
    Decision,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    id: String,
    label: String,
    kind: Option<Role>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Graph {
    name: Option<String>,
    nodes: Vec<Node>,
    edges: Vec<[String; 2]>,
}

fn clean(text: &str, max: usize) -> bool {
    !text.trim().is_empty()
        && text.encode_utf16().count() <= max
        && !text.chars().any(|c| {
            c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

fn arrows(source: &str) -> Result<Graph, String> {
    let mut graph = Graph {
        name: None,
        nodes: vec![],
        edges: vec![],
    };
    let input = source
        .replace("-->", "→")
        .replace("->", "→")
        .replace("=>", "→")
        .replace('⇒', "→");
    let mut ids = HashMap::new();
    let mut links = HashSet::new();
    for line in input
        .split(['\n', ';', '；'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !line.contains('→') {
            return Err(
                "请按「输入 → 特征提取 → 输出」输入，每行一条路径，或粘贴图结构 JSON。".into(),
            );
        }
        let mut previous = None;
        for label in line.split('→').map(str::trim) {
            if !clean(label, 80) {
                return Err("请在每个箭头两侧填写节点名称，每个名称最多 80 个字符。".into());
            }
            let id = ids
                .entry(label)
                .or_insert_with(|| {
                    let id = format!("s{}", graph.nodes.len());
                    graph.nodes.push(Node {
                        id: id.clone(),
                        label: label.into(),
                        kind: None,
                    });
                    id
                })
                .clone();
            if let Some(prev) = previous.replace(id.clone()) {
                let pair = [prev, id];
                // Lines may share a common prefix or suffix.
                if links.insert(pair.clone()) {
                    graph.edges.push(pair);
                }
            }
            if graph.nodes.len() > MAX_NODES || graph.edges.len() > MAX_EDGES {
                return Err(LIMIT.into());
            }
        }
    }
    Ok(graph)
}

fn parse(source: &str) -> Result<Graph, String> {
    if source.len() > 128 * 1024 {
        return Err("图结构文本超过 128 KiB，请缩短输入。".into());
    }
    let source = source.trim().trim_start_matches('\u{feff}').trim();
    let body = if let Some(fence) = source.strip_prefix("```") {
        let (lang, content) = fence.split_once('\n').ok_or("JSON 代码块不完整。")?;
        if !lang.trim().is_empty() && !lang.trim().eq_ignore_ascii_case("json") {
            return Err("只接受 JSON 代码块。".into());
        }
        content
            .strip_suffix("```")
            .ok_or("JSON 代码块不完整。")?
            .trim()
    } else if source.starts_with(['{', '[']) {
        source
    } else {
        return arrows(source);
    };
    serde_json::from_str(body).map_err(|e| {
        format!(
            "图结构 JSON 第 {} 行、第 {} 列无效。请核对 nodes、edges、节点类型和字段名称。",
            e.line(),
            e.column()
        )
    })
}

#[derive(Default)]
struct Vertex {
    incoming: Vec<usize>,
    outgoing: Vec<usize>,
    col: usize,
    y: f64,
    height: f64,
}

impl Vertex {
    fn role(&self, node: &Node) -> Role {
        node.kind
            .unwrap_or(if self.incoming.is_empty() && !self.outgoing.is_empty() {
                Role::Input
            } else if self.outgoing.is_empty() && !self.incoming.is_empty() {
                Role::Output
            } else {
                Role::Process
            })
    }
}

fn connect(graph: &Graph) -> Result<Vec<Vertex>, String> {
    if graph.nodes.is_empty() || graph.nodes.len() > MAX_NODES || graph.edges.len() > MAX_EDGES {
        return Err(LIMIT.into());
    }
    let mut lookup = HashMap::new();
    let mut layout = Vec::new();
    for (i, node) in graph.nodes.iter().enumerate() {
        let key = node.id.as_str();
        if !clean(key, 80)
            || !key
                .chars()
                .all(|c| c.is_alphanumeric() || "._-".contains(c))
            || matches!(key, "__proto__" | "prototype" | "constructor")
            || lookup.insert(key, i).is_some()
        {
            return Err(format!(
                "第 {} 个节点 ID 无效或重复，请用字母、数字、点、下划线或短横线。",
                i + 1
            ));
        }
        if !clean(&node.label, 80) {
            return Err(format!(
                "第 {} 个节点的标签须为 1 至 80 个字符的单行文字。",
                i + 1
            ));
        }
        layout.push(Vertex::default());
    }
    for (i, [from, to]) in graph.edges.iter().enumerate() {
        let (Some(&a), Some(&b)) = (lookup.get(from.as_str()), lookup.get(to.as_str())) else {
            return Err(format!("第 {} 条连线引用了不存在的节点。", i + 1));
        };
        if a == b || layout[a].outgoing.contains(&b) {
            return Err(format!(
                "第 {} 条连线重复或指向节点自身，请为不同步骤使用独立的名称或 ID。",
                i + 1
            ));
        }
        layout[a].outgoing.push(b);
        layout[b].incoming.push(a);
        if layout[a].outgoing.len() > 8 || layout[b].incoming.len() > 8 {
            return Err("每个节点最多支持 8 条输入和 8 条输出，请按功能增加分组节点。".into());
        }
    }
    Ok(layout)
}

// Longest-path ranks on the acyclic portion. If no vertex is ready, cut
// a minimum number of incoming edges at the next vertex for ranking only.
// Those edges are retained and routed as feedback below the drawing.
fn columns(vertices: &mut [Vertex]) -> Vec<Vec<usize>> {
    let n = vertices.len();
    let mut placed = vec![false; n];
    let mut cols: Vec<Vec<usize>> = Vec::new();
    for _ in 0..n {
        let i = (0..n)
            .filter(|&i| !placed[i])
            .min_by_key(|&i| vertices[i].incoming.iter().filter(|&&j| !placed[j]).count())
            .unwrap();
        let rank = vertices[i]
            .incoming
            .iter()
            .filter(|&&j| placed[j])
            .map(|&j| vertices[j].col + 1)
            .max()
            .unwrap_or(0);
        vertices[i].col = rank;
        placed[i] = true;
        if rank == cols.len() {
            cols.push(vec![]);
        }
        cols[rank].push(i);
    }
    // Keep neighbouring branches in the order of their parents.
    let mut positions = vec![0.; n];
    for (column, members) in cols.iter_mut().enumerate() {
        members.sort_by_cached_key(|&i| {
            let parents = vertices[i]
                .incoming
                .iter()
                .filter(|&&j| vertices[j].col < column);
            let count = parents.clone().count().max(1) as f64;
            (parents.map(|&j| positions[j]).sum::<f64>() / count * 10000.) as i64
        });
        for (row, &i) in members.iter().enumerate() {
            positions[i] = (row as f64 + 0.5) / members.len() as f64;
        }
    }
    cols
}

// A conservative advance estimate in em for mixed Latin and CJK labels.
fn width(label: &str, role: Role) -> f64 {
    let em: f64 = label
        .chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | 'I' | ' ' | '.' | ':' | ',' => 0.36,
            'm' | 'w' | 'M' | 'W' => 0.98,
            'A'..='Z' => 0.77,
            c if c.is_ascii() => 0.63,
            _ => 1.04,
        })
        .sum();
    let text = em * FONT * 25.4 / 72.;
    match role {
        Role::Decision => (text * 1.6 + 12.).max(31.),
        Role::Input | Role::Output => (text + 13.).max(27.),
        Role::Process => (text + 8.).max(27.),
    }
    .ceil()
}

fn paint(role: Role, model: bool) -> Value {
    let (fill, stroke, ink) = match role {
        Role::Input => ("#E2F4F0", "#287C73", "#164C49"),
        Role::Output => ("#F0EAFB", "#7456A4", "#433069"),
        Role::Decision => ("#FFF0D3", "#B57624", "#6D4214"),
        Role::Process if model => ("#E3EEFF", "#386DB2", "#183E75"),
        Role::Process => ("#EAF1FB", "#4F72A6", "#1B3F67"),
    };
    json!({"fill":fill,"accent":stroke,"ink":ink})
}

fn port_name(prefix: &str, index: usize, total: usize) -> String {
    if total <= 1 {
        prefix.to_owned()
    } else {
        format!("{prefix}{}", index + 1)
    }
}

fn layout(graph: &Graph, model: bool, name: &str) -> Result<Value, String> {
    let mut vertices = connect(graph)?;
    let cols = columns(&mut vertices);
    let mut warnings = Vec::<String>::new();
    if vertices
        .iter()
        .any(|v| v.incoming.is_empty() && v.outgoing.is_empty())
    {
        warnings.push("图中有未连接的节点，请核对连线。".into());
    }
    let mut left = Vec::new();
    let mut widths = Vec::new();
    let mut heights = Vec::new();
    let mut x = MARGIN;
    for col in &cols {
        let mut w: f64 = 0.;
        let mut h = 0.;
        for &i in col {
            let v = &mut vertices[i];
            let node = &graph.nodes[i];
            let role = v.role(node);
            w = w.max(width(&node.label, role));
            let min: f64 = if role == Role::Decision {
                18.
            } else if model {
                15.
            } else {
                13.
            };
            v.height = min.max((v.incoming.len().max(v.outgoing.len()) + 1) as f64 * 2.7);
            h += v.height + SPACING;
        }
        heights.push(h - SPACING);
        left.push(x);
        widths.push(w);
        x += w + GAP;
    }
    let body_height = heights.iter().copied().fold(0., f64::max);
    for (column, members) in cols.iter().enumerate() {
        let mut y = MARGIN + (body_height - heights[column]) / 2.;
        for &i in members {
            vertices[i].y = y;
            y += vertices[i].height + SPACING;
        }
    }
    let centers: Vec<_> = vertices.iter().map(|v| v.y + v.height / 2.).collect();
    let mut bypasses = 0;
    let mut feedback = 0;
    for (i, v) in vertices.iter().enumerate() {
        for &j in &v.outgoing {
            if vertices[j].col != vertices[i].col + 1 {
                bypasses += 1;
            }
            if vertices[j].col <= vertices[i].col {
                feedback += 1;
            }
        }
    }
    if feedback > 0 {
        warnings.push(format!("已保留 {feedback} 条反馈连线，沿图形下方布线。"));
    }
    let width = x - GAP + MARGIN;
    let height = MARGIN * 2. + body_height + bypasses as f64 * 3.;
    let scale = (999. / width.max(height)).min(1.);
    if FONT * scale < 3. {
        return Err("图形超过画板容量，请缩短标签或拆成多张图。".into());
    }
    if scale < 1. {
        warnings.push("为适应画板上限已按比例缩放，请检查最终字号。".into());
    }
    let mm = |v: f64| g::round(v * scale);
    let catalog = g::catalog(&json!([])).map_err(|_| "无法载入内置组件。")?;
    let block = catalog
        .as_array()
        .and_then(|list| list.iter().find(|c| c["type"] == "core.block"))
        .ok_or("缺少内置流程组件。")?;
    let mut nodes = Vec::new();
    let mut order = Vec::new();
    for (i, v) in vertices.iter_mut().enumerate() {
        let node = &graph.nodes[i];
        let role = v.role(node);
        // Port order follows connector position, independent of the order
        // in which a model happened to emit its edges.
        for list in [&mut v.incoming, &mut v.outgoing] {
            list.sort_by(|&a, &b| centers[a].total_cmp(&centers[b]));
        }
        let stencil = match role {
            Role::Decision if v.incoming.len() <= 1 => Some("core.lib-diamond"),
            Role::Input | Role::Output
                if !model && v.incoming.len() <= 1 && v.outgoing.len() <= 1 =>
            {
                Some("core.lib-pill")
            }
            _ => None,
        };
        let item = stencil.and_then(g::get).unwrap_or(block);
        let mut params = json!({"title":node.label.trim()});
        if item["type"] == "core.block" {
            for (key, prefix, total) in [
                ("inputs", "in", v.incoming.len()),
                ("outputs", "out", v.outgoing.len()),
            ] {
                if total > 1 {
                    params[key] = (0..total)
                        .map(|idx| port_name(prefix, idx, total))
                        .collect::<Vec<_>>()
                        .into();
                }
            }
        }
        let id = format!("n{}", i + 1);
        let at = json!([mm(left[v.col]), mm(v.y)]);
        let mut shape =
            g::make_node(item, &at, &params, &id, BOARD).map_err(|_| "无法创建图形。")?;
        shape["frameMm"]["w"] = mm(widths[v.col]).into();
        shape["frameMm"]["h"] = mm(v.height).into();
        shape["name"] = node.label.trim().into();
        shape["overrides"] = paint(role, model);
        shape["overrides"]["size"] = mm(FONT).into();
        nodes.push(shape);
        order.push(id);
    }

    let mut edges = Vec::new();
    let mut lane = MARGIN + body_height + 3.;
    for (i, v) in vertices.iter().enumerate() {
        for (index, &j) in v.outgoing.iter().enumerate() {
            let target = &vertices[j];
            let slot = target
                .incoming
                .iter()
                .position(|&k| k == i)
                .ok_or("缺少连线端口。")?;
            let from = if nodes[i]["type"] == "core.block" {
                port_name("out", index, v.outgoing.len())
            } else {
                "out".into()
            };
            let to = port_name("in", slot, target.incoming.len());
            let mut edge = json!({
                "id":format!("e{}",edges.len()+1),"from":[order[i],from],"to":[order[j],to],
                "locked":false,"color":"#4B617D","routing":"auto","points":[]
            });
            if target.col != v.col + 1 {
                // Keep skip and feedback edges in the empty inter-column
                // gutters. Use editable waypoints supported by the engine.
                let start = g::endpoint(&nodes[i], &from, "out").map_err(|_| "连线起点无效。")?;
                let end = g::endpoint(&nodes[j], &to, "in").map_err(|_| "连线终点无效。")?;
                // Stagger vertical runs heading into the same gutter. The
                // eight-port limit leaves a gap between facing bundles.
                let a = mm(left[v.col] + widths[v.col] + 2. + index as f64 * 0.5);
                let b = mm(left[target.col] - 2. - slot as f64 * 0.5);
                edge["routing"] = "manual".into();
                edge["points"] = json!([[a, start[1]], [a, mm(lane)], [b, mm(lane)], [b, end[1]]]);
                lane += 3.;
            }
            edges.push(edge);
        }
    }
    let content = json!({
        "boards":[{"id":BOARD,"profile":"imported","widthMm":mm(width),"heightMm":mm(height)}],
        "nodes":nodes,"edges":edges,"order":order
    });
    let mut doc = content.clone();
    for (key, value) in [
        ("format", json!("scidraw")),
        ("schemaVersion", json!(1)),
        ("documentId", json!("draft")),
        ("revision", json!(0)),
        ("title", json!(name)),
    ] {
        doc[key] = value;
    }
    scidraw_document::validate_artboard(doc).map_err(|e| format!("图形校验失败。{e}"))?;
    Ok(json!({"pages":[{"name":name,"content":content}],"warnings":warnings}))
}

fn default_name(kind: &str, language: Language) -> Result<&'static str, String> {
    match kind {
        "flow" if language == Language("zh-CN") => Ok("流程图"),
        "flow" => Ok(language.tr("研究流程图")),
        "model" => Ok(language.tr("模型结构图")),
        _ => Err("请选择流程图或模型结构图。".into()),
    }
}

pub fn generate(source: &str, kind: &str, language: Language) -> Result<Value, String> {
    let default = default_name(kind, language)?;
    let graph = parse(source)?;
    let name = graph.name.as_deref().unwrap_or(default);
    if !clean(name, 200) {
        return Err("图名须为 1 至 200 个字符的单行文字。".into());
    }
    layout(&graph, kind == "model", name.trim())
}

const NO_STEPS:&str = "没有找到明确步骤。请选取方法段落，用「1. 采集；2. 分析」或「首先…，然后…」标出顺序，也可以直接输入箭头链。";

// Zero indicates a continuation marker whose order follows the text.
fn marker(s: &str) -> Option<(usize, &str)> {
    // The language of a paper is independent of the interface language.
    // Chinese and Japanese transitions may directly precede the next verb.
    for (word, n) in [
        ("首先", 1),
        ("其次", 0),
        ("然后", 0),
        ("然後", 0),
        ("接着", 0),
        ("接著", 0),
        ("随后", 0),
        ("隨後", 0),
        ("最后", 0),
        ("最後に", 0),
        ("最後", 0),
        ("まず", 1),
        ("次に", 0),
        ("その後", 0),
    ] {
        if let Some(rest) = s.strip_prefix(word) {
            return Some((n, rest));
        }
    }
    for (word, n) in [
        ("d'abord", 1),
        ("d’abord", 1),
        ("ensuite", 0),
        ("puis", 0),
        ("enfin", 0),
        ("zuerst", 1),
        ("zunächst", 1),
        ("dann", 0),
        ("danach", 0),
        ("anschließend", 0),
        ("zuletzt", 0),
        ("primero", 1),
        ("a continuación", 0),
        ("luego", 0),
        ("después", 0),
        ("finalmente", 0),
        ("first", 1),
        ("and then", 0),
        ("and finally", 0),
        ("next", 0),
        ("then", 0),
        ("second", 2),
        ("third", 3),
        ("finally", 0),
        ("subsequently", 0),
    ] {
        if s.get(..word.len())
            .is_some_and(|v| v.eq_ignore_ascii_case(word))
        {
            let rest = &s[word.len()..];
            if rest.starts_with([' ', ',', ':', '\t']) {
                return Some((n, rest));
            }
        }
    }
    let rest = [
        "步骤",
        "步驟",
        "第",
        "ステップ",
        "手順",
        "step",
        "étape",
        "Étape",
        "schritt",
        "paso",
    ]
    .iter()
    .find_map(|word| {
        s.get(..word.len())
            .filter(|v| v.eq_ignore_ascii_case(word))
            .map(|_| &s[word.len()..])
    })
    .unwrap_or(s)
    .trim_start();
    let raw = rest.trim_start_matches(['(', '（']);
    let digits = raw.len() - raw.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (n, tail) = if digits > 0 {
        (raw[..digits].parse().ok()?, &raw[digits..])
    } else {
        let ch = raw.chars().next()?;
        (
            "一二三四五六七八九十".chars().position(|c| c == ch)? + 1,
            &raw[ch.len_utf8()..],
        )
    };
    // Four-digit years and decimal quantities are common in method sections.
    if n == 0
        || digits > 3
        || (tail.starts_with('.') && tail[1..].starts_with(|c: char| c.is_ascii_digit()))
    {
        return None;
    }
    if s.starts_with('第') && !tail.starts_with('步') {
        return None;
    }
    let label = tail
        .strip_prefix(['.', '、', ')', '）', ':', '：', '步'])
        .or_else(|| (rest != s && tail.starts_with(char::is_whitespace)).then_some(tail))?;
    Some((n, label))
}

fn composition(sentence: &str) -> Option<(Vec<String>, bool)> {
    let (_, list) = [
        "模型由",
        "网络由",
        "網路由",
        "網絡由",
        "模型依次由",
        "网络依次由",
        "網路依次由",
        "網絡依次由",
        "模型依次包括",
        "网络依次包括",
        "網路依次包括",
        "網絡依次包括",
    ]
    .iter()
    .find_map(|key| sentence.split_once(key))?;
    let ordered = sentence.contains("依次");
    let names = list
        .strip_suffix("组成")
        .or_else(|| list.strip_suffix("構成"))
        .or_else(|| list.strip_suffix("組成"))
        .or_else(|| list.strip_suffix("构成"))
        .or_else(|| sentence.contains("依次包括").then_some(list))?
        .trim();
    let names = names.trim_end_matches("依次").replace("以及", "、");
    let mut items = names.split(['、', '，', ',']).collect::<Vec<_>>();
    if let Some((a, b)) = items.last()?.rsplit_once(['和', '与', '與']) {
        items.pop();
        items.extend([a, b]);
    }
    (items.len() >= 2).then(|| (items.iter().map(|s| s.trim().to_owned()).collect(), ordered))
}

/// Literal offline extraction only. Numbered items, explicit transitions and
/// model component lists are not paraphrased or completed with guessed steps.
pub fn outline(text: &str, kind: &str, language: Language) -> Result<String, String> {
    let name = default_name(kind, language)?;
    if text.len() > 128 * 1024 {
        return Err("请将方法段落缩短到 128 KiB 以内。".into());
    }
    let mut labels = Vec::new();
    let mut modules = None;
    let trim = |c: char| c.is_whitespace() || ",，、:：.".contains(c);
    let mut start = 0;
    for (end, ch) in text.char_indices().chain([(text.len(), '\n')]) {
        if !"\n。;；!?！？".contains(ch)
            && !(ch == '.'
                && !text[..end].ends_with(|c: char| c.is_ascii_digit())
                && text[end + 1..].starts_with(char::is_whitespace))
        {
            continue;
        }
        let sentence = text[start..end].trim();
        start = end + ch.len_utf8();
        if kind == "model" && modules.is_none() {
            modules = composition(sentence);
        }
        let mut begin = None;
        for (i, ch) in sentence.char_indices() {
            if ch.is_whitespace()
                || begin.is_some_and(|pos| pos >= i)
                || (i > 0 && !sentence[..i].ends_with(|c: char| trim(c) || c == '、'))
            {
                continue;
            }
            let Some((n, rest)) = marker(&sentence[i..]) else {
                continue;
            };
            if let Some(pos) = begin {
                labels.push(sentence[pos..i].trim_matches(trim).to_owned());
            }
            if (n == 0 && labels.is_empty()) || (n != 0 && n != labels.len() + 1) {
                if labels.is_empty() {
                    continue;
                }
                return Err("步骤编号不连续或存在多组流程，请只选择一组完整的步骤。".into());
            }
            begin = Some(sentence.len() - rest.len());
        }
        if let Some(pos) = begin {
            labels.push(sentence[pos..].trim_matches(trim).to_owned());
        }
    }
    let (labels, ordered) = modules.unwrap_or((labels, true));
    if labels.len() < 2 {
        return Err(NO_STEPS.into());
    }
    if labels.len() > MAX_NODES {
        return Err(LIMIT.into());
    }
    if labels.iter().any(|s| !clean(s, 80)) {
        return Err("请给每一步保留 1 至 80 个字符的单行名称。".into());
    }
    let nodes = labels
        .iter()
        .enumerate()
        .map(|(i, label)| json!({"id":format!("n{i}"),"label":label,"kind":"process"}))
        .collect::<Vec<_>>();
    let edges = nodes
        .windows(2)
        .filter(|_| ordered)
        .map(|pair| json!([pair[0]["id"], pair[1]["id"]]))
        .collect::<Vec<_>>();
    Ok(json!({"name":name,"nodes":nodes,"edges":edges}).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generate(source: &str, kind: &str) -> Result<Value, String> {
        super::generate(source, kind, Language("zh-CN"))
    }

    fn outline(source: &str, kind: &str) -> Result<String, String> {
        super::outline(source, kind, Language("zh-CN"))
    }

    #[test]
    fn generated_names_follow_the_ui_unless_the_source_supplies_a_title() {
        let language = Language("fr");
        let page = super::generate("收集 → Test", "flow", language).unwrap();
        assert_eq!(page["pages"][0]["name"], language.tr("研究流程图"));
        let input = json!({"name":"流程图","nodes":[{"id":"a","label":"Analyse"}],"edges":[]});
        let page = super::generate(&input.to_string(), "flow", language).unwrap();
        assert_eq!(page["pages"][0]["name"], "流程图");
    }

    #[test]
    fn offline_outline_keeps_only_explicit_steps() {
        for (source, expected) in [
            (
                "方法如下。1. 获取样本\n2. 归一化\n3. 训练模型",
                vec!["获取样本", "归一化", "训练模型"],
            ),
            (
                "（1）去噪；（2）CNN；（3）验证。",
                vec!["去噪", "CNN", "验证"],
            ),
            ("步骤一：初筛。步骤二：重测。", vec!["初筛", "重测"]),
            ("步驟一：初篩。步驟二：重測。", vec!["初篩", "重測"]),
            (
                "首先，輸入，然後處理，最後輸出。",
                vec!["輸入", "處理", "輸出"],
            ),
            (
                "まず、採取。次に、分析。最後に、確認。",
                vec!["採取", "分析", "確認"],
            ),
            ("手順1：標本。手順2：分析。", vec!["標本", "分析"]),
            (
                "Étape 1 : Trier. Étape 2 : Mesurer.",
                vec!["Trier", "Mesurer"],
            ),
            (
                "D’abord, trier. Ensuite, compter. Enfin, tester.",
                vec!["trier", "compter", "tester"],
            ),
            (
                "Schritt 1: Prüfen. Schritt 2: Auswerten.",
                vec!["Prüfen", "Auswerten"],
            ),
            ("Zuerst messen, dann prüfen.", vec!["messen", "prüfen"]),
            (
                "Paso 1: Tomar datos. Paso 2: Analizar.",
                vec!["Tomar datos", "Analizar"],
            ),
            (
                "Primero medir, después analizar.",
                vec!["medir", "analizar"],
            ),
            (
                "First, select data from 2024. Then train, and finally test.",
                vec!["select data from 2024", "train", "test"],
            ),
            (
                "本文使用如下方法：首先，读取数据，然后去噪，随后训练，最后验证。准确率为 95%。",
                vec!["读取数据", "去噪", "训练", "验证"],
            ),
            (
                "First, read images. Then normalize. Finally, evaluate. The result improved.",
                vec!["read images", "normalize", "evaluate"],
            ),
            (
                "Step 1: Raw data; Step 2: CNN; Step 3: Prediction",
                vec!["Raw data", "CNN", "Prediction"],
            ),
        ] {
            let source = outline(source, "flow").unwrap();
            let page = content(&source, "flow");
            let labels = page["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n["params"]["title"].as_str().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(labels, expected);
            assert_eq!(page["edges"].as_array().unwrap().len(), labels.len() - 1);
        }
    }

    #[test]
    fn offline_models_preserve_named_modules_without_guessing_links() {
        let long = (1..=65)
            .map(|i| format!("{i}. 步骤"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(outline(&long, "flow").unwrap_err(), LIMIT);
        for (text, edges) in [
            ("模型由 A、B 和 C 依次组成。", 2),
            ("网络依次由 A、B 和 C 组成。", 2),
            ("模型由 A、B 和 C 组成。", 0),
            ("網路依次由 A、B 與 C 組成。", 2),
        ] {
            let value = outline(text, "model").unwrap();
            let page = content(&value, "model");
            assert_eq!(page["nodes"].as_array().unwrap().len(), 3);
            assert_eq!(page["nodes"][2]["name"], "C");
            assert_eq!(page["edges"].as_array().unwrap().len(), edges);
        }
        for text in [
            "没有明确步骤。",
            "首先做实验。",
            "1.2 cm × 2.5 cm",
            "1. 输入；3. 输出",
            "第一次试验。第二次试验。",
        ] {
            assert!(outline(text, "flow").is_err(), "{text}");
        }
    }

    fn content(input: &str, mode: &str) -> Value {
        let result = generate(input, mode).unwrap();
        let page = &result["pages"][0];
        assert_eq!(page["content"]["boards"][0]["profile"], "imported");
        let scene = g::scene(&page["content"]).unwrap();
        assert!(!scene["parts"].as_array().unwrap().is_empty());
        page["content"].clone()
    }

    #[test]
    fn flow_and_model_use_editable_nodes_and_real_ports() {
        let source = "输入 -> CNN → 输出";
        let flow = content(source, "flow");
        let model = content(source, "model");
        for page in [&flow, &model] {
            assert_eq!(page["nodes"].as_array().unwrap().len(), 3);
            assert_eq!(page["edges"].as_array().unwrap().len(), 2);
            assert_eq!(page["nodes"][1]["params"]["title"], "CNN");
            assert_eq!(page["order"], json!(["n1", "n2", "n3"]));
            assert_eq!(page["edges"][0]["from"], json!(["n1", "out"]));
            assert_eq!(page["edges"][1]["to"], json!(["n3", "in"]));
            assert_eq!(page["edges"][1]["routing"], "auto");
            assert_ne!(
                page["nodes"][0]["overrides"]["fill"],
                page["nodes"][2]["overrides"]["fill"]
            );
            assert_eq!(page["nodes"][0]["locks"]["params"], false);
        }
        assert_eq!(flow["nodes"][0]["type"], "core.lib-pill");
        assert_eq!(model["nodes"][0]["type"], "core.block");
        assert_eq!(model, content(source, "model"));
    }

    #[test]
    fn shared_chain_prefixes_fan_out_and_merge_on_distinct_ports() {
        let page = content(
            "数据 -> 预处理 -> LSTM -> 合并 -> 输出\n数据 -> 预处理 -> SVM -> 合并 -> 输出",
            "model",
        );
        let nodes = &page["nodes"];
        assert_eq!(nodes.as_array().unwrap().len(), 6);
        assert_eq!(nodes[1]["params"]["outputs"], json!(["out1", "out2"]));
        assert_eq!(nodes[3]["params"]["inputs"], json!(["in1", "in2"]));
        assert_eq!(nodes[2]["frameMm"]["x"], nodes[5]["frameMm"]["x"]);
        assert_ne!(nodes[2]["frameMm"]["y"], nodes[5]["frameMm"]["y"]);
        assert_eq!(page["edges"].as_array().unwrap().len(), 6);
        assert!(page["edges"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| g::route(&page, e).is_ok()));
    }

    #[test]
    fn json_decisions_and_non_topological_ids_retain_all_edges() {
        let input = r#"```json
        {"name":"Threshold","nodes":[
          {"id":"yes","label":"合格","kind":"output"},
          {"id":"check","label":"x < 0.5?","kind":"decision"},
          {"id":"no","label":"Retry","kind":"process"},
          {"id":"原料","label":"测试值","kind":"input"}
        ],"edges":[["check","no"],["check","yes"],["原料","check"]]}
        ```"#;
        let page = content(input, "flow");
        let nodes = &page["nodes"];
        assert_eq!(nodes[1]["type"], "core.lib-diamond");
        assert_eq!(nodes[1]["params"]["title"], "x < 0.5?");
        assert_eq!(nodes[0]["frameMm"]["x"], nodes[2]["frameMm"]["x"]);
        assert!(nodes[3]["frameMm"]["x"].as_f64() < nodes[1]["frameMm"]["x"].as_f64());
        assert_eq!(
            generate(input, "flow").unwrap()["pages"][0]["name"],
            "Threshold"
        );
    }

    #[test]
    fn cycles_and_skip_connections_route_outside_the_nodes() {
        let input = "输入 -> A -> B -> 输出; B -> A; 输入 -> 输出";
        let page = content(input, "model");
        let warnings = generate(input, "model").unwrap()["warnings"].clone();
        assert!(warnings[0].as_str().unwrap().contains("反馈"));
        assert_eq!(
            page["edges"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["routing"] == "manual")
                .count(),
            2
        );
        let cyclic = content("A → B → C → A", "flow");
        assert_eq!(cyclic["edges"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn a_long_chain_stays_within_the_board_and_a_wide_join_has_unique_ports() {
        let source = (1..=64)
            .map(|i| format!("步骤{i}"))
            .collect::<Vec<_>>()
            .join(" → ");
        let result = generate(&source, "flow").unwrap();
        let chain = &result["pages"][0]["content"];
        assert!(chain["boards"][0]["widthMm"].as_f64().unwrap() <= 1000.);
        assert!(chain["nodes"][0]["overrides"]["size"].as_f64().unwrap() >= 3.);
        assert!(result["warnings"][0].as_str().unwrap().contains("缩放"));
        let input = (0..8)
            .map(|i| format!("输入 -> 分支{i} -> 合并"))
            .collect::<Vec<_>>()
            .join("\n");
        let wide = content(&input, "model");
        let inputs: HashSet<_> = wide["edges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["to"][0] == "n3")
            .map(|e| e["to"][1].as_str().unwrap())
            .collect();
        assert_eq!(inputs.len(), 8);
    }

    #[test]
    fn rejects_unexpected_fields_bad_links_and_oversized_inputs() {
        for source in [
            "",
            "just words",
            "a -> ",
            "A → A",
            "A -> → B",
            "```js\nA -> B\n```",
            r#"{"nodes":[],"edges":[]}"#,
            r#"{"nodes":[{"id":"x","label":"X","kind":"script"}],"edges":[]}"#,
            r#"{"nodes":[{"id":"x","label":"X","op":"edit"}],"edges":[]}"#,
            r#"{"nodes":[{"id":"x","label":"X"}],"edges":[],"commands":[]}"#,
            r#"{"nodes":[{"id":"x","label":"X"}],"edges":[["x","missing"]]}"#,
            r#"{"nodes":[{"id":"x","label":"X"},{"id":"x","label":"Y"}],"edges":[]}"#,
            r#"{"nodes":[{"id":"x","label":"X"},{"id":"y","label":"Y"}],"edges":[["x","y"],["x","y"]]}"#,
            r#"{"nodes":[{"id":"x","label":"X"}],"edges":[],"edges":[]}"#,
            r#"{"nodes":[{"id":"x","label":"X\nY"}],"edges":[]}"#,
        ] {
            assert!(generate(source, "flow").is_err(), "{source}");
        }
        assert!(generate("a → b", "script").is_err());
        assert!(generate(&"a".repeat(128 * 1024 + 1), "flow").is_err());
        let fan = (0..9)
            .map(|i| format!("a -> b{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(generate(&fan, "model").is_err());
        let long = (0..65)
            .map(|i| format!("n{i}"))
            .collect::<Vec<_>>()
            .join(" → ");
        assert!(generate(&long, "flow").is_err());
    }
}

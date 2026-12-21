//! Shared proposal for both preview and commit. Spreadsheet data remains
//! editable in a single chart node instead of thousands of loose marks.
use crate::{language::Language, Res};
use scidraw_geometry as g;
use serde_json::{json, Value};

fn message(e: Value) -> String {
    e["message"].as_str().unwrap_or("无法生成图表").to_string()
}
// Never include unchecked columns in a new project or an authorized
// agent read unless the user explicitly keeps the complete working table.
fn mapped(request: &Value) -> Res<std::borrow::Cow<'_, Value>> {
    let params = &request["params"];
    if request["selectedOnly"] != true {
        return Ok(std::borrow::Cow::Borrowed(params));
    }
    g::chart::statistics(params).map_err(message)?;
    let series = params["series"].as_array().unwrap();
    let mut columns = std::collections::BTreeSet::new();
    let x = params["x"].as_u64().filter(|_| params["kind"] != "box");
    columns.extend(x);
    columns.extend(series.iter().filter_map(Value::as_u64));
    if columns.len() == params["data"][0].as_array().unwrap().len()
        && (x.is_some() || params["x"].is_null())
    {
        return Ok(std::borrow::Cow::Borrowed(params));
    }
    let mut result = json!({});
    for (k, v) in params.as_object().unwrap() {
        if k != "data" {
            result[k] = v.clone();
        }
    }
    let index: std::collections::BTreeMap<_, _> = columns
        .iter()
        .copied()
        .enumerate()
        .map(|(i, k)| (k, i))
        .collect();
    let rows: Vec<Value> = params["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| Value::Array(columns.iter().map(|&k| r[k as usize].clone()).collect()))
        .collect();
    result["data"] = Value::Array(rows);
    result["x"] = json!(x.map(|k| index[&k]));
    result["series"] = Value::Array(
        series
            .iter()
            .map(|k| json!(index[&k.as_u64().unwrap()]))
            .collect(),
    );
    Ok(std::borrow::Cow::Owned(result))
}

pub fn draft(board: &Value, request: &Value, language: Language) -> Res<Value> {
    let mapped = mapped(request)?;
    let params = mapped.as_ref();
    let stats = g::chart::statistics(params).map_err(message)?;
    let def = g::get("core.chart").ok_or("图表组件不可用")?;
    let mut node = g::make_node(def, &json!([4, 4]), params, "plot", "data").map_err(message)?;
    let fallback = match params["kind"].as_str() {
        Some("box") => "箱线图",
        Some("scatter") => "散点图",
        Some("heat") => "热力图",
        _ => "折线图",
    };
    let title = params["title"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| language.tr(fallback));
    node["name"] = title.into();
    let mut size = [156., 96.];
    let mut ops = Value::Null;
    if let Some(key) = request["id"].as_str() {
        let original = board["nodes"]
            .as_array()
            .and_then(|nodes| {
                nodes
                    .iter()
                    .find(|n| n["id"] == key && n["type"] == "core.chart")
            })
            .ok_or("选中的图表已变化")?;
        if original["locks"]["params"] == true {
            return Err("请先解锁图表参数".into());
        }
        node["overrides"] = original["overrides"].clone();
        for (i, k) in ["w", "h"].iter().enumerate() {
            node["frameMm"][k] = original["frameMm"][k].clone();
            size[i] = original["frameMm"][k].as_f64().unwrap_or_default() + 8.;
        }
        ops = json!([{"op":"node.setParams","id":key,"patch":params}]);
    } else if request["current"] == true {
        let b = &board["boards"][0];
        let (bw, bh) = (
            b["widthMm"].as_f64().unwrap_or_default(),
            b["heightMm"].as_f64().unwrap_or_default(),
        );
        let scale = ((bw - 4.) / 148.).min((bh - 4.) / 88.).min(1.);
        let (w, h) = (g::round(148. * scale), g::round(88. * scale));
        if w < 5. || h < 5. {
            return Err("当前画板太小，请添加到新画板。".into());
        }
        size = [w + 8., h + 8.];
        node["frameMm"]["w"] = w.into();
        node["frameMm"]["h"] = h.into();
        ops = json!([{"op":"node.create","type":"core.chart","params":params,"atMm":[(bw-w)/2.,(bh-h)/2.],"bind":"$plot"},
           {"op":"node.resize","id":"$plot","patch":{"w":w,"h":h}},{"op":"node.rename","id":"$plot","name":title}]);
    }
    let content = json!({"boards":[{"id":"data","profile":"data","widthMm":size[0],"heightMm":size[1]}],
        "nodes":[node],"edges":[],"order":["plot"]});
    Ok(json!({"pages":[{"name":title,"content":content}],"ops":ops,"stats":stats,"warnings":[]}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn column_mapping_drops_hidden_values_without_reordering_series() {
        let mut p = g::get("core.chart").unwrap()["defaults"].clone();
        p["data"] = json!([
            ["B", "private", "time", "A"],
            ["1", "secret", "0", "2"],
            ["2", "secret", "1", "3"]
        ]);
        p["series"] = json!([3, 0]);
        p["x"] = 2.into();
        let mut r = json!({"params":p,"selectedOnly":true});
        let d = draft(&Value::Null, &r, Language("zh-CN")).unwrap();
        let params = &d["pages"][0]["content"]["nodes"][0]["params"];
        assert_eq!(params["x"], 1);
        assert_eq!(params["series"], json!([2, 0]));
        assert_eq!(params["data"][1], json!(["1", "0", "2"]));
        assert!(!d.to_string().contains("secret"));
        r["params"]["kind"] = "box".into();
        let kept = mapped(&r).unwrap();
        assert!(kept["x"].is_null());
        assert_eq!(kept["data"][0], json!(["B", "A"]));
        r["selectedOnly"] = false.into();
        assert_eq!(*mapped(&r).unwrap(), r["params"]);
        r["selectedOnly"] = true.into();
        r["params"]["series"] = json!([5]);
        assert!(mapped(&r).is_err());
    }
    #[test]
    fn all_charts_validate_and_export_as_native_vectors() {
        let data = scidraw_data::parse(include_str!(
            "../../../../resources/examples/measurements.csv"
        ))
        .unwrap();
        for kind in ["line", "scatter", "box", "heat"] {
            let mut params = g::get("core.chart").unwrap()["defaults"].clone();
            params["data"] = json!(data);
            params["series"] = json!([1, 2, 3]);
            params["kind"] = kind.into();
            params["title"] = "数据检验".into();
            params["yLabel"] = "响应值".into();
            let d = draft(&Value::Null, &json!({"params":params}), Language("fr")).unwrap();
            let content = &d["pages"][0]["content"];
            let mut board = content.clone();
            board.as_object_mut().unwrap().extend(json!({"format":"scidraw","schemaVersion":1,"documentId":"paper","revision":0,"title":"统计图"}).as_object().unwrap().clone());
            scidraw_document::validate_artboard(board).unwrap();
            let scene = g::scene(content).unwrap();
            for format in ["pdf", "svg", "png"] {
                let b = scidraw_rendering::render(&scene, format, 300).unwrap();
                assert!(b.len() > 300);
                if format == "svg" {
                    let s = std::str::from_utf8(&b).unwrap();
                    assert!(!s.contains("<image") && s.contains("数据检验"));
                }
            }
        }
    }
}

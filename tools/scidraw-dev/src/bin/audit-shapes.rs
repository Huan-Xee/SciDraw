//! Audit rendered shapes using the application's native library and exporter.
use scidraw_dev::write_atomic;
use scidraw_geometry as geometry;
use scidraw_rendering::palette_metrics;
use serde_json::{json, Value};
use std::{env, path::PathBuf, process::ExitCode};

fn inspect(item: &Value) -> Result<(u8, f64), String> {
    let node = geometry::make_node(item, &json!([0.5, 0.5]), &json!({}), "sample", "b1")
        .map_err(|e| e.to_string())?;
    let dimension = |field: &str| node["frameMm"][field].as_f64().ok_or("invalid frame");
    let parts = geometry::node_parts(&node).map_err(|e| e.to_string())?;
    palette_metrics(&json!({
        "width": dimension("w")? + 1.,
        "height": dimension("h")? + 1.,
        "parts": parts
    }))
}

fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| env::temp_dir().join("scidraw-blank.json"));
    let report = output.with_extension("report.json");
    let items = geometry::items();
    if items.is_empty() {
        return Err("empty shape library".into());
    }
    let mut imported = 0;
    let mut rejected = Vec::new();
    let mut faint = Vec::new();
    let mut errors = Vec::new();
    for item in items {
        let id = item["type"]
            .as_str()
            .and_then(|s| s.strip_prefix("core.lib-"))
            .ok_or("invalid library item")?;
        if id.starts_with("d-") {
            imported += 1;
        }
        match inspect(item) {
            Ok((peak, ink)) => {
                if peak < 8 || ink < 1. {
                    rejected.push(id);
                }
                if peak < 48 || ink < 20. {
                    faint.push(json!({"id":id,"peak":peak,"ink":ink}));
                }
            }
            Err(error) => {
                rejected.push(id);
                errors.push(json!({"id":id,"error":error}));
            }
        }
    }
    let stats = json!({"total":items.len(),"imported":imported,
        "rejected":rejected.len(),"faint":faint,"errors":errors});
    write_atomic(&report, &serde_json::to_vec_pretty(&stats)?)?;
    write_atomic(&output, &serde_json::to_vec(&rejected)?)?;
    println!(
        "Inspected {}, rejected {}, render errors {}, low contrast {}",
        items.len(),
        rejected.len(),
        errors.len(),
        faint.len()
    );
    println!("{} {}", output.display(), report.display());
    Ok(if rejected.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_blank_is_rejected_and_malformed_scene_fails() {
        assert_eq!(
            palette_metrics(&json!({"width":11.5,"height":9.1,"parts":[]})).unwrap(),
            (0, 0.)
        );
        assert!(palette_metrics(&json!({"width":11.5,"height":9.1,"parts":[{}]})).is_err());
    }

    #[test]
    fn both_catalogs_render_nonblank_on_white() {
        for diagram in [false, true] {
            let item = geometry::items()
                .iter()
                .find(|v| v["type"].as_str().unwrap().starts_with("core.lib-d-") == diagram)
                .unwrap();
            let (peak, ink) = inspect(item).unwrap();
            assert!(peak >= 8 && ink >= 1.);
        }
    }
}

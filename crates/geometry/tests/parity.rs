//! Compare all shipped thumbnail strings, scene paths, palette substitutions,
//! sizes, captions, and representative inline formulas with version 0.3.
use scidraw_geometry as g;
use serde_json::{json, Value as V};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

#[test]
fn all_shapes_and_formulas_match_previous_editor() {
    let mut child = Command::new("node")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reference.cjs"))
        .stdout(Stdio::piped())
        .spawn()
        .expect("node is required to run the legacy oracle");
    let core = g::catalog(&json!([])).unwrap();
    let mut seen = 0;
    let mut originals = 0;
    for row in BufReader::new(child.stdout.take().unwrap()).lines() {
        let reference: V = serde_json::from_str(&row.unwrap()).unwrap();
        let item = &reference[0];
        let t = item["type"].as_str().unwrap();
        if t.starts_with("core.lib-") {
            assert_eq!(item, &g::items()[seen]);
            assert_eq!(Some(item), g::get(t));
            let thumb = g::invoke("ShapeLibrary.thumb", json!([t])).unwrap();
            assert_eq!(&thumb, &reference[1], "thumbnail {t}");
            seen += 1;
        } else {
            assert!(core.as_array().unwrap().contains(item));
            originals += 1;
        }
        let node = &reference[2];
        let actual = g::node_parts(node).unwrap();
        assert_eq!(
            actual.as_array().unwrap().len(),
            reference[3].as_array().unwrap().len(),
            "{t}"
        );
        for (i, part) in actual.as_array().unwrap().iter().enumerate() {
            assert_eq!(part, &reference[3][i], "draw {t} part {i}");
        }
    }
    assert!(child.wait().unwrap().success());
    assert_eq!(seen, g::items().len());
    assert_eq!(seen, 12751);
    assert_eq!(originals, 36);
}

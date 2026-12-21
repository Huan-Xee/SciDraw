//! Bundle compact offline copies. The CLI must also work outside an .app.
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::PathBuf,
};
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let gallery = "../../packages/shapes/common.json";
    println!("cargo:rerun-if-changed={gallery}");
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(gallery).unwrap()).unwrap();
    let mut labels = BTreeSet::from([
        "区间采样带",
        "矩阵叠片",
        "处理模块",
        "运算节点",
        "矩形",
        "椭圆",
        "文字",
        "公式",
    ]);
    for row in &rows {
        labels.insert(row[1].as_str().unwrap());
    }
    fs::write(
        out.join("label-keys.json"),
        serde_json::to_vec(&labels).unwrap(),
    )
    .unwrap();
    let english: BTreeMap<String, String> =
        serde_json::from_str(include_str!("../desktop/src/locales/en.json")).unwrap();
    for code in ["en", "fr", "ja", "de", "es", "zh-Hant"] {
        let path = format!("../desktop/src/locales/{code}.json");
        println!("cargo:rerun-if-changed={path}");
        let mut table = english.clone();
        if code != "en" {
            let translated: BTreeMap<String, String> =
                serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            table.extend(translated);
        }
        // Large paper-prompt paragraphs and editor help aren't CLI messages.
        table.retain(|key, _| key.len() <= 512);
        let data = serde_json::to_vec(&table).unwrap();
        fs::write(
            out.join(format!("{code}.deflate")),
            miniz_oxide::deflate::compress_to_vec(&data, 9),
        )
        .unwrap();
    }
}

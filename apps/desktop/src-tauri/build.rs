use std::{collections::BTreeMap, env, fs, path::PathBuf};

fn main() {
    // Keep native menus and the editor on one source of translations. The
    // native side only needs a subset, even before a webview has been created.
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=src/native-keys.json");
    let keys: Vec<String> = serde_json::from_str(include_str!("src/native-keys.json")).unwrap();
    for code in ["en", "fr", "ja", "de", "es", "zh-Hant"] {
        let path = format!("../src/locales/{code}.json");
        println!("cargo:rerun-if-changed={path}");
        let catalog: BTreeMap<String, String> =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let mut native = BTreeMap::new();
        for key in &keys {
            let value = catalog
                .get(key)
                .unwrap_or_else(|| panic!("Missing native label {key:?} in {path}"));
            native.insert(key, value);
        }
        fs::write(
            out.join(format!("native-{code}.json")),
            serde_json::to_vec(&native).unwrap(),
        )
        .unwrap();
    }
    tauri_build::build()
}

//! Keep vectors in the native executable only. The browser uses a compact
//! search index, then receives paths for the current drawing on demand.
use flate2::{write::ZlibEncoder, Compression};
use std::{
    env, fs,
    io::{self, BufWriter, Write},
    path::PathBuf,
};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    let metadata_only = env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "wasm32";
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut runs: Vec<(String, String, usize)> = Vec::new();
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    let mut cards = std::collections::BTreeMap::new();
    let mut index = 0;
    for name in ["common", "diagram"] {
        let mut metadata = Vec::new();
        // The legacy WebKit harness and the Rust packer share the same
        // generated JSON lines. Never execute JavaScript in a build script.
        let path = if name == "diagram" {
            "../../Web/shape-data.js"
        } else {
            "../../packages/shapes/common.json"
        };
        println!("cargo:rerun-if-changed={path}");
        let source = fs::read_to_string(path)?;
        let source = if name == "diagram" {
            source
                .split_once("const DiagramShapes=")
                .and_then(|(_, data)| data.trim().strip_suffix(';'))
                .expect("invalid shape-data wrapper")
        } else {
            &source
        };
        let mut file = BufWriter::new(fs::File::create(out.join(format!("{name}.pack")))?);
        for row in source.lines().map(str::trim) {
            if matches!(row, "[" | "]" | "") {
                continue;
            }
            let row = row.trim_end_matches(',');
            if metadata_only {
                let mut fields: Vec<serde_json::Value> = serde_json::from_str(row)?;
                assert!(fields.len() >= 10);
                fields.truncate(7);
                // The initial palette only shows 12 entries per category. Store
                // their labels separately so an idle canvas never builds the
                // full search index, or even inflates the catalog.
                let group = fields[2].as_str().expect("group");
                let source = fields[3].as_str().expect("source");
                if let Some(last) = runs
                    .last_mut()
                    .filter(|last| last.0 == group && last.1 == source)
                {
                    last.2 += 1;
                } else {
                    runs.push((group.into(), source.into(), 1));
                }
                let count = counts.entry(group.to_string()).or_default();
                if *count < 12 {
                    cards.insert(index, [fields[0].clone(), fields[1].clone()]);
                }
                *count += 1;
                index += 1;
                serde_json::to_writer(&mut metadata, &fields)?;
                writeln!(metadata)?;
                continue;
            }
            let slug = row.split('"').nth(1).expect("missing bundled stencil id");
            assert!(!slug.is_empty() && slug.is_ascii() && !slug.contains('\0'));
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(row.as_bytes())?;
            let bytes = encoder.finish()?;
            // UTF-8 key and NUL, little-endian payload length, zlib payload.
            file.write_all(slug.as_bytes())?;
            file.write_all(&[0])?;
            file.write_all(&u32::try_from(bytes.len()).unwrap().to_le_bytes())?;
            file.write_all(&bytes)?;
        }
        if metadata_only {
            file.write_all(&u32::try_from(metadata.len()).unwrap().to_le_bytes())?;
            let mut compress = ZlibEncoder::new(&mut file, Compression::best());
            compress.write_all(&metadata)?;
            compress.finish()?;
        }
        file.flush()?;
    }
    if metadata_only {
        fs::write(out.join("runs.json"), serde_json::to_vec(&runs)?)?;
        fs::write(out.join("cards.json"), serde_json::to_vec(&cards)?)?;
    }
    Ok(())
}

//! Produce print proofs from the same immutable inputs on Mac and Windows.
//! No GUI, user preferences, grants, recovery journal or external source files.
#[cfg(any(target_os = "macos", windows))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use scidraw_document::{Engine, Services};
    use serde_json::{json, Value};
    use std::{env, fs, io::Write, path::Path};

    struct Reader;
    impl Services for Reader {
        fn journal(&self, _: &Value) -> bool {
            // This reader cannot persist an edit.
            false
        }
        fn check(&self, scene: &Value) -> Value {
            scidraw_rendering::check(scene)
        }
    }

    let args: Vec<_> = env::args_os().skip(1).collect();
    let [destination] = args.as_slice() else {
        return Err("Usage: fixed_exports <new directory>".into());
    };
    let out = Path::new(destination);
    fs::create_dir(out)?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in [
        "handoff",
        "workspace",
        "snapshots",
        "publication",
        "panels",
        "science",
        "design",
        "mac-science",
    ] {
        let source = match name {
            "handoff" => root.join("docs/verification/rust/handoff.scidraw"),
            "mac-science" => root.join("resources/examples/science.scidraw"),
            _ => root.join(format!("docs/verification/windows/{name}.scidraw")),
        };
        let source = fs::read(source)?;
        let doc = scidraw_storage::decode(&source)?;
        let mut editor = Engine::new(Reader);
        for mut request in [
            json!({"action":"init","packs":[]}),
            json!({"action":"open","doc":doc}),
        ] {
            request["revision"] = editor.revision().into();
            let reply = editor.call(request);
            if reply["status"] != "ok" {
                return Err(format!("{name}: {reply}").into());
            }
        }
        if editor.call(json!({"action":"doc"})) != doc {
            return Err(format!("{name}: unexpected document change").into());
        }
        let scene = editor.call(json!({"action":"scene"}));
        for (format, ppi) in [("svg", 300), ("pdf", 300), ("png", 300), ("png", 600)] {
            let bytes = scidraw_rendering::render(&scene, format, ppi)?;
            let suffix = if ppi == 600 { ".600" } else { "" };
            let file = format!("{name}{suffix}.{format}");
            fs::File::create_new(out.join(&file))?.write_all(&bytes)?;
            println!("{}  {file}", scidraw_archive::digest(&bytes));
        }
    }
    Ok(())
}

#[cfg(not(any(target_os = "macos", windows)))]
fn main() {
    eprintln!("This example requires a Mac or Windows rendering backend.");
    std::process::exit(1);
}

use scidraw_archive::{object, pack, unpack};
use scidraw_packages::{inspect, valid_key};
use serde_json::{json, Value};

const GEOLOGY: &[u8] = include_bytes!("../../../resources/examples/geology.scidrawpack");
const PAPER: &[u8] = include_bytes!("../../../resources/examples/paper-demo.scidrawpack");
const INVALID: &[u8] = include_bytes!("../../../resources/examples/geology-invalid.scidrawpack");
const MANIFEST: &str = "manifest.json";
const COMPONENT: &str = "components/sample-strip.json";
const TEMPLATE: &str = "templates/sampling.json";

// The platform adapter validates SVG. Here we verify its inputs and verify
// that the pack exposes only returned geometry, including on a repack.
fn geometry(bytes: &[u8], size: [f64; 2], path: &str) -> Result<Value, String> {
    match path {
        "icons/strata.svg" => {
            assert_eq!(size, [18.0, 24.0]);
            assert_eq!(
                bytes,
                include_bytes!("../../../resources/examples/geology/icons/strata.svg")
            );
        }
        "icons/signal.svg" => {
            assert_eq!(size, [22.0, 16.0]);
            assert!(bytes.starts_with(b"<svg"));
        }
        _ => panic!("unexpected resource {path}"),
    }
    Ok(json!([{"kind":"rect","x":0.1,"y":0.1,"w":17.5,"h":15,"fill":"#F3F4F4"}]))
}

fn edit(path: &str, change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut files = unpack(GEOLOGY).unwrap();
    let data = files.get_mut(path).unwrap();
    let mut obj = object(data).unwrap();
    change(&mut obj);
    *data = serde_json::to_vec(&obj).unwrap();
    pack(&files).unwrap()
}

#[test]
fn original_and_paper_demo_keep_definitions_and_identity() {
    let item = inspect(GEOLOGY, geometry).unwrap();
    assert_eq!(item["key"], "org.example.geology@1.0.0");
    assert_eq!(
        item["digest"],
        "b8594ffbbc1487f43571c8757ef88bc5c5f82547a714f792f22e4ebf9e438352"
    );
    let entries = &item["contributes"];
    assert_eq!(entries[0]["definition"]["parts"][0]["w"], 17.5);
    assert_eq!(
        entries[1]["definition"]["parameters"]["count"]["default"],
        25
    );
    assert_eq!(entries[2]["definition"]["nodes"][0]["type"], "self:strata");
    assert!(!item.to_string().contains("<svg"));
    let repacked = pack(&unpack(GEOLOGY).unwrap()).unwrap();
    assert_eq!(inspect(&repacked, geometry).unwrap(), item);
    assert_eq!(
        inspect(PAPER, geometry).unwrap()["key"],
        "org.example.paper@1.0.1"
    );
    let reordered = edit(MANIFEST, |m| {
        m["contributes"].as_array_mut().unwrap().reverse()
    });
    let reversed = inspect(&reordered, geometry).unwrap();
    assert_eq!(reversed["contributes"][0], entries[2]);
    assert_ne!(reversed["digest"], item["digest"]);
}

#[test]
fn package_namespace_versions_and_registry_filenames() {
    for good in ["org.example.geology@1.0.0", "a.b@999999999.23.0"] {
        assert!(valid_key(good));
    }
    for bad in [
        "../x",
        "a.b@1.2.3@x",
        "a.b@../x",
        "core.pack@1.0.0",
        "a.prototype@1.0.0",
        "constructor.b@1.0.0",
        "a.b@1.2.03",
        "a.b@+1.0.0",
        "a.b@1.0.0-beta",
        "a.b@1.1000000000.0",
        "a@1.0.0",
        "a/b.c@1.0.0",
        "a..b@1.0.0",
    ] {
        assert!(!valid_key(bad), "{bad}");
    }
    for v in [
        "0.0.0",
        "0.1.999999999",
        "0.2.1",
        "0.2.999999999",
        "0.3.0",
        "0.3.1",
        "0.4.0",
        "0.4.1",
        "0.5.0",
        "0.6.0",
        "0.6.1",
        "0.7.0",
        "0.7.999",
        "0.8.0",
        "0.8.1",
        "0.9.0",
        "0.99.4",
        "1.0.0",
        "1.0.1",
        "1.1.0",
        "1.6.1",
        env!("CARGO_PKG_VERSION"),
    ] {
        inspect(&edit(MANIFEST, |m| m["minAppVersion"] = v.into()), geometry).unwrap();
    }
    for v in ["1.7.1", "2.0.0", "0.3", "0.02.0", "0.3.0-beta"] {
        assert!(inspect(&edit(MANIFEST, |m| m["minAppVersion"] = v.into()), geometry).is_err());
    }
}

#[test]
fn grants_declarations_and_permissions_are_strict() {
    assert!(inspect(INVALID, geometry)
        .unwrap_err()
        .contains("permissions"));
    for (key, value) in [
        ("name", json!("  ")),
        ("name", json!("abc\u{202e}xyz")),
        ("author", json!("换\n行")),
        ("license", json!("a".repeat(201))),
        ("apiVersion", json!(true)),
        ("apiVersion", json!(2)),
        ("permissions", json!(["network"])),
        (
            "rights",
            json!({"snapshot":true,"shareSnapshot":true,"export":1}),
        ),
        (
            "rights",
            json!({"snapshot":true,"shareSnapshot":false,"export":true}),
        ),
        (
            "rights",
            json!({"snapshot":true,"shareSnapshot":true,"export":true,"other":true}),
        ),
        ("script", json!("no")),
        ("contributes", json!([])),
    ] {
        assert!(
            inspect(&edit(MANIFEST, |m| m[key] = value), geometry).is_err(),
            "{key}"
        );
    }
    for (key, value) in [
        ("id", json!("sample-strip")),
        ("label", json!("")),
        ("tags", json!(["valid", false])),
        (
            "ports",
            json!([{"id":"out","direction":"out","at":[2,0.5]}]),
        ),
        ("src", json!("icons/missing.svg")),
        ("src", json!("../strata.svg")),
        ("kind", json!("script")),
        ("definition", json!({"parts":[]})),
    ] {
        assert!(
            inspect(
                &edit(MANIFEST, |m| m["contributes"][0][key] = value),
                geometry
            )
            .is_err(),
            "{key}"
        );
    }
    let mut files = unpack(GEOLOGY).unwrap();
    files.insert("unused.json".into(), b"{}".to_vec());
    assert!(inspect(&pack(&files).unwrap(), geometry)
        .unwrap_err()
        .contains("未声明"));
    files.remove("unused.json");
    let raw = std::str::from_utf8(&files[MANIFEST]).unwrap();
    let doubled = raw.replace(
        r#""apiVersion": 1"#,
        r#""apiVersion": 1, "apiVersio\u006e": 1"#,
    );
    files.insert(MANIFEST.into(), doubled.into_bytes());
    assert!(inspect(&pack(&files).unwrap(), geometry)
        .unwrap_err()
        .contains("重复"));
}

#[test]
fn constraints_defaults_and_template_references() {
    for (path, pointer, value) in [
        (COMPONENT, "/parameters/highlight/default", json!(26)),
        (COMPONENT, "/parameters/count/default", json!(1.2)),
        (COMPONENT, "/parameters/count/min", json!(0)),
        (COMPONENT, "/parameters/count/max", json!(5000)),
        (COMPONENT, "/constraints/0/op", json!("eval")),
        (COMPONENT, "/recipe/gapRatio", json!(1)),
        (COMPONENT, "/recipe/gapRatio", json!(0.99999)),
        (COMPONENT, "/recipe/kind", json!("script")),
        (TEMPLATE, "/nodes/0/type", json!("other:rock")),
        (TEMPLATE, "/nodes/0/type", json!("self:sampling")),
        (TEMPLATE, "/nodes/0/atMm", json!([155, 12])),
        (TEMPLATE, "/nodes/1/params/highlight", json!(26)),
        (TEMPLATE, "/nodes/1/params", json!({"count":3})),
        (TEMPLATE, "/edges/0/id", json!("rock")),
        (TEMPLATE, "/edges/0/from/1", json!("in")),
        (TEMPLATE, "/edges/0/to/1", json!("out")),
        (TEMPLATE, "/edges/0/routing", json!("manual")),
    ] {
        let bytes = edit(path, |body| *body.pointer_mut(pointer).unwrap() = value);
        assert!(inspect(&bytes, geometry).is_err(), "{path} {pointer}");
    }
    let collision = edit(TEMPLATE, |t| {
        let mut next = t["edges"][0].clone();
        next["id"] = "also".into();
        t["edges"].as_array_mut().unwrap().push(next);
    });
    assert!(inspect(&collision, geometry)
        .unwrap_err()
        .contains("重复输入"));
}

#[test]
fn svg_callback_and_template_expansion_budget() {
    assert_eq!(
        inspect(GEOLOGY, |_, _, _| Err("SVG validation error".into())).unwrap_err(),
        "SVG validation error"
    );
    for bad in [
        json!([]),
        json!("raw svg"),
        json!([null]),
        Value::Array(vec![json!({}); 2001]),
    ] {
        assert!(inspect(GEOLOGY, |_, _, _| Ok(bad.clone())).is_err());
    }
    for count in [500, 501] {
        let bytes = edit(TEMPLATE, |t| {
            let nodes:Vec<_> = (0..count).map(|i|json!({
                "id":format!("strip{i}"),"type":"self:sample-strip","atMm":[1,1],"params":{"count":100}
            })).collect();
            t["nodes"] = Value::Array(nodes);
            t["edges"] = json!([]);
        });
        let result = inspect(&bytes, geometry);
        if count == 500 {
            result.unwrap();
        } else {
            assert!(result.unwrap_err().contains("50000"));
        }
    }
}

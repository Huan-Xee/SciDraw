use base64::{prelude::BASE64_STANDARD, Engine as _};
use flate2::{write::DeflateEncoder, Compression};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use scidraw_document::{Engine, Services};
use scidraw_interop::{drawio, import};
use serde_json::{json, Value};
use std::io::Write;

const SVG: &[u8] = include_bytes!("fixtures/example.svg");
const MX: &[u8] = include_bytes!("fixtures/basic.drawio");

struct Host;
impl Services for Host {
    fn journal(&self, _: &Value) -> bool {
        true
    }
    fn check(&self, _: &Value) -> Value {
        json!([])
    }
}

/// Cross the same editor, geometry and archive boundaries as an opened project.
fn open(imported: &Value) -> Value {
    let mut pages = imported["pages"].as_array().unwrap().clone();
    let mut doc = pages[0].as_object_mut().unwrap().remove("content").unwrap();
    for page in &mut pages {
        let fields = page.as_object_mut().unwrap();
        fields.remove("widthMm");
        fields.remove("heightMm");
    }
    doc["format"] = "scidraw".into();
    doc["schemaVersion"] = 1.into();
    doc["revision"] = 0.into();
    doc["documentId"] = "integration".into();
    doc["title"] = "示例".into();
    doc["pages"] = pages.into();
    let bytes = scidraw_storage::encode(&doc).unwrap();
    assert_eq!(scidraw_storage::decode(&bytes).unwrap(), doc);
    let mut writer = Engine::new(Host);
    writer.call(json!({"action":"init"}));
    let r = writer.call(json!({"action":"open","doc":doc}));
    assert_eq!(r["status"], "ok", "{r}");
    doc
}

#[test]
fn svg_curves_units_transforms_text_and_local_references() {
    let book = import(SVG, ".SVG").unwrap();
    let doc = open(&book);
    assert_eq!(doc["boards"][0]["widthMm"], 80.);
    assert_eq!(doc["boards"][0]["heightMm"], 40.);
    assert_eq!(doc["groups"][0]["members"].as_array().unwrap().len(), 3);
    let nodes = doc["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 5);
    assert_eq!(nodes[0]["frameMm"]["x"], 9.5);
    assert_eq!(nodes[0]["frameMm"]["y"], 8.);
    assert_eq!(nodes[0]["overrides"]["fill"], "#FF0055");
    assert_eq!(nodes[1]["overrides"]["accent"], "#336699");
    assert_eq!(nodes[1]["params"]["sw"], 0.6);
    let d = nodes[1]["params"]["d"].as_str().unwrap();
    assert!(d.matches('C').count() >= 3 && d.matches('Q').count() == 2);
    assert_eq!(nodes[2]["params"]["text"], "A & B α");
    let xml = drawio(&doc).unwrap();
    let back = open(&import(&xml, "drawio").unwrap());
    for (from, to) in nodes.iter().zip(back["nodes"].as_array().unwrap()) {
        assert_eq!(from["type"], to["type"]);
        assert_eq!(from["params"], to["params"]);
        assert_eq!(from["frameMm"], to["frameMm"]);
    }
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn svg_generated_by_scidraw_remains_editable() {
    let mut writer = Engine::new(Host);
    writer.call(json!({"action":"init"}));
    let scene = writer.call(json!({"action":"scene"}));
    let bytes = scidraw_rendering::render(&scene, "svg", 300).unwrap();
    let project = open(&import(&bytes, "svg").unwrap());
    let nodes = project["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|n| n["type"] == "core.vector"));
    assert!(nodes
        .iter()
        .any(|n| n["params"]["text"] == "多起点预测的共享区间"));
    let imported = open(&import(SVG, "svg").unwrap());
    let scene = scidraw_geometry::scene(&imported).unwrap();
    let xml = scidraw_rendering::render(&scene, "svg", 300).unwrap();
    let back = open(&import(&xml, "svg").unwrap());
    assert_eq!(back["nodes"][1]["params"], imported["nodes"][1]["params"]);
}

#[test]
fn drawio_multiple_pages_groups_labels_and_waypoints() {
    let mut xml = MX.to_vec();
    for _ in 0..2 {
        let book = import(&xml, "xml").unwrap();
        let doc = open(&book);
        assert_eq!(doc["pages"][0]["name"], "A & B");
        assert_eq!(doc["pages"][1]["name"], "参考页");
        assert_eq!(
            doc["pages"][1]["content"]["nodes"][0]["params"]["text"],
            "说明 <β>"
        );
        assert_eq!(doc["boards"][0]["widthMm"], 127.);
        assert_eq!(doc["nodes"][0]["frameMm"]["x"], 10.583);
        assert_eq!(doc["nodes"][0]["type"], "core.block");
        assert_eq!(doc["nodes"][0]["params"]["title"], "数据");
        assert_eq!(doc["nodes"][1]["params"]["title"], "标签 & 编号");
        assert_eq!(doc["groups"][0]["members"].as_array().unwrap().len(), 2);
        let edge = &doc["edges"][0];
        assert_eq!(edge["from"][0], doc["nodes"][0]["id"]);
        assert_eq!(edge["to"][0], doc["nodes"][1]["id"]);
        assert_eq!(edge["color"], "#BB2233");
        assert_eq!(edge["points"][0][0], 53.975);
        xml = drawio(&doc).unwrap();
    }
}

fn pack(data: &[u8]) -> String {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(data).unwrap();
    BASE64_STANDARD.encode(encoder.finish().unwrap())
}
#[test]
fn raw_and_compressed_models() {
    let model = r#"<mxGraphModel><root><mxCell id="t" vertex="1" value="单页 50% / π" style="text;"><mxGeometry x="7" width="100" height="24"/></mxCell></root></mxGraphModel>"#;
    let compressed = pack(
        utf8_percent_encode(model, NON_ALPHANUMERIC)
            .to_string()
            .as_bytes(),
    );
    let archive =
        format!("<mxfile><diagram>{compressed}</diagram><diagram>{compressed}</diagram></mxfile>");
    let doc = open(&import(archive.as_bytes(), "drawio").unwrap());
    assert_eq!(doc["pages"].as_array().unwrap().len(), 2);
    assert_eq!(doc["nodes"][0]["params"]["text"], "单页 50% / π");
    let raw = open(&import(model.as_bytes(), "auto").unwrap());
    assert_eq!(raw["nodes"][0]["params"], doc["nodes"][0]["params"]);
}

#[test]
fn rejects_invalid_or_active_content_and_unbounded_inputs() {
    for bad in [
        "<svg/>",
        "<svg><circle r='4'></svg>",
        "<svg onload='alert()'><circle r='4'/></svg>",
        "<svg><script/><circle r='4'/></svg>",
        "<!DOCTYPE svg><svg><circle r='4'/></svg>",
        "<?xml-stylesheet href='file:///tmp/a.css'?><svg><circle r='4'/></svg>",
        "<svg><image href='file:///tmp/test'/><circle r='4'/></svg>",
        "<svg><defs><use id='a' href='#a'/></defs><use href='#a'/></svg>",
        "<svg><rect width='1e200' height='1'/></svg>",
        "<svg><path d='M 1 1 L NaN 2'/></svg>",
        "<svg><path d='M 1 1 L 3 5' fill='url(https://example.org/image)'/></svg>",
        "<diagram>!!</diagram>",
        "<mxGraphModel><root><mxCell id='x'/><mxCell id='x'/></root></mxGraphModel>",
        "<mxGraphModel><root><mxCell id='x' vertex='1' style='scidrawVector=%7B%7D'><mxGeometry width='9' height='9'/></mxCell></root></mxGraphModel>",
    ] {
        assert!(import(bad.as_bytes(),"").is_err(),"{bad}");
    }
    let large = vec![b'x'; 8 * 1024 * 1024 + 1];
    assert!(import(&large, "svg").is_err());
    let bomb = format!("<diagram>{}</diagram>", pack(&large));
    assert!(import(bomb.as_bytes(), "xml")
        .unwrap_err()
        .contains("8 MiB"));
}

#[test]
fn obstacle_routing_and_unbound_lines_are_explicit() {
    let xml = std::str::from_utf8(MX).unwrap();
    for (x, routing) in [(184, "auto"), (112, "path")] {
        let obstacle = format!(
            r#"<mxCell id="obstacle" vertex="1" parent="g"><mxGeometry x="{}" y="48" width="28" height="30"/></mxCell>"#,
            x - 14
        );
        let data = xml.replacen("</root>", &format!("{obstacle}</root>"), 1);
        let book = import(data.as_bytes(), "xml").unwrap();
        let doc = open(&book);
        assert!(!book["warnings"].as_array().unwrap().is_empty());
        if routing == "auto" {
            assert_eq!(doc["edges"][0]["routing"], "auto");
        } else {
            assert_eq!(doc["edges"].as_array().unwrap().len(), 0);
            assert_eq!(doc["nodes"][3]["type"], "core.vector");
        }
    }
    let free = br#"<mxGraphModel><root><mxCell id="e" edge="1"><mxGeometry>
        <mxPoint x="-10" y="0" as="sourcePoint"/><mxPoint x="100" y="0" as="targetPoint"/>
        </mxGeometry></mxCell></root></mxGraphModel>"#;
    let book = import(free, "xml").unwrap();
    assert!(!book["warnings"].as_array().unwrap().is_empty());
    let doc = open(&book);
    assert_eq!(doc["nodes"][0]["type"], "core.vector");
    assert_eq!(doc["nodes"][0]["frameMm"]["x"], 0.);
}

#[test]
fn custom_port_names_survive_drawio() {
    let mut doc = open(&import(MX, "drawio").unwrap());
    doc["nodes"][0]["params"]["outputs"] = json!(["forward", "feedback"]);
    doc["edges"][0]["from"][1] = "feedback".into();
    let bytes = drawio(&doc).unwrap();
    let back = open(&import(&bytes, "drawio").unwrap());
    assert_eq!(
        back["nodes"][0]["params"]["outputs"],
        json!(["forward", "feedback"])
    );
    assert_eq!(back["edges"][0]["from"][1], "feedback");
}

#[test]
fn physical_strokes_and_medium_text_survive_drawio_and_native_rendering() {
    let source = std::str::from_utf8(MX)
        .unwrap()
        .replace("fontStyle=1", "fontStyle=1;strokeWidth=2")
        .replace("endArrow=block", "endArrow=block;strokeWidth=3");
    let mut doc = open(&import(source.as_bytes(), "drawio").unwrap());
    assert_eq!(doc["nodes"][0]["overrides"]["strokePt"], 1.5);
    assert_eq!(doc["edges"][0]["strokePt"], 2.25);
    doc["nodes"][0]["overrides"]["weight"] = 600.into();
    doc["nodes"][1]["overrides"]["weight"] = 500.into();
    let xml = drawio(&doc).unwrap();
    let back = open(&import(&xml, "drawio").unwrap());
    for (i, weight) in [600, 500].into_iter().enumerate() {
        assert_eq!(back["nodes"][i]["overrides"]["weight"], weight);
    }
    let scene = scidraw_geometry::scene(&back).unwrap();
    for (id, pt) in [
        (&back["nodes"][0]["id"], 1.5),
        (&back["edges"][0]["id"], 2.25),
    ] {
        let sw = scene["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|part| &part["id"] == id && part.get("sw").is_some())
            .unwrap()["sw"]
            .as_f64()
            .unwrap();
        assert!((sw - pt * scidraw_geometry::PT).abs() < 1e-9);
    }
    let mut paths = open(&import(SVG, "svg").unwrap());
    paths["nodes"][1]["overrides"]["strokePt"] = json!(0.75);
    let back = open(&import(&drawio(&paths).unwrap(), "drawio").unwrap());
    assert_eq!(back["nodes"][1]["params"], paths["nodes"][1]["params"]);
    assert_eq!(back["nodes"][1]["overrides"]["strokePt"], 0.75);
    let part = &scidraw_geometry::node_parts(&back["nodes"][1]).unwrap()[0];
    assert_eq!(part["sw"].as_f64(), Some(0.75 * scidraw_geometry::PT));
}

#[test]
fn shape_design_and_ratio_survive_drawio_with_standard_style_fields() {
    let mx = |style: &str| {
        format!(
            r#"<mxGraphModel pageWidth="500" pageHeight="400"><root>
        <mxCell id="0"/><mxCell id="1" parent="0"/>
        <mxCell id="a" vertex="1" parent="1" style="{style}">
        <mxGeometry x="40" y="55" width="60" height="60" as="geometry"/></mxCell>
    </root></mxGraphModel>"#
        )
    };
    let source=mx("rounded=0;opacity=75;aspect=fixed;rotation=-15;flipH=1;fillColor=#FFDD00;gradientColor=#33CCFF;gradientDirection=north;shadow=1;");
    let mut doc = open(&import(source.as_bytes(), "drawio").unwrap());
    let n = &mut doc["nodes"][0];
    assert_eq!(n["type"], "core.shape");
    assert_eq!(n["rotationDeg"], -15.0);
    assert_eq!(n["flipX"], true);
    assert!(scidraw_geometry::transform::constrained(n));
    assert_eq!(n["overrides"]["opacity"], 0.75);
    assert_eq!(
        n["overrides"]["gradient"],
        json!({"angle":270.0,"end":"#33CCFF"})
    );
    n["flipY"] = true.into();
    n["lockAspect"] = false.into();
    n["skewDeg"] = (-31.5).into();
    n["overrides"]["gradient"]["angle"] = (-70.).into();
    n["overrides"]["radiusMm"] = 2.5.into();
    n["overrides"]["shadow"] = json!({"x":-3.25,"y":1.5,"opacity":0.4,"color":"#334455"});
    let bytes = drawio(&doc).unwrap();
    let data = std::str::from_utf8(&bytes).unwrap();
    for token in [
        "rotation=-15",
        "opacity=75",
        "flipH=1",
        "flipV=1",
        "gradientColor=#33CCFF",
        "gradientDirection=north",
        "aspect=variable",
    ] {
        assert!(data.contains(token), "{token}");
    }
    let back = open(&import(&bytes, "drawio").unwrap());
    for field in [
        "type",
        "rotationDeg",
        "skewDeg",
        "flipX",
        "flipY",
        "lockAspect",
        "overrides",
    ] {
        assert_eq!(doc["nodes"][0][field], back["nodes"][0][field], "{field}");
    }
    let redirected = data.replace("gradientDirection=north", "gradientDirection=west");
    let changed = open(&import(redirected.as_bytes(), "drawio").unwrap());
    assert_eq!(changed["nodes"][0]["overrides"]["gradient"]["angle"], 180.0);
    for invalid in [
        "opacity=NaN;",
        "rotation=1e500;",
        "scidrawSkew=-90;",
        "shadow=1;scidrawShadowAlpha=2;",
    ] {
        assert!(
            import(mx(invalid).as_bytes(), "drawio").is_err(),
            "{invalid}"
        );
    }
}

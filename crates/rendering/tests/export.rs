use scidraw_rendering::{check, parse_svg, render};
use serde_json::{json, Value};
use std::io::{Cursor, Write};
use std::process::{Command, Stdio};

fn scene(parts: Value) -> Value {
    json!({"boardId":"figure-3","width":156,"height":96,"parts":parts})
}
fn drawing() -> Value {
    let p = 25.4 / 72.;
    scene(json!([
        {"kind":"rect","id":"n1","x":10,"y":10,"w":15,"h":8,"r":1.5,"fill":"#3659A9"},
        {"kind":"path","id":"e1","d":"M25,14H40V42 47L56 47","stroke":"#191A20","sw":0.3,"dash":[1.,0.5]},
        {"kind":"ellipse","id":"n2","x":56,"y":41,"w":22,"h":12,"fill":"#CEDBE8"},
        {"kind":"text","id":"t1","x":78,"y":13,"text":"采样区间示意  Study α − β","anchor":"middle","size":12.*p,"fill":"#253653"},
        {"kind":"text","id":"t2","x":120,"y":47,"text":"目标段长  N = 25","anchor":"end","weight":500,"size":8.*p,"fill":"#253653"},
        {"kind":"text","id":"t3","x":64,"y":66,"text":"xᵢ² + yᵢ² ≤ 10","weight":700,"italic":true,"size":10.*p,"fill":"#215B9C"}
    ]))
}
fn pixels(data: &[u8], ppi: u32) -> (usize, usize, Vec<u8>) {
    let mut r = png::Decoder::new(Cursor::new(data)).read_info().unwrap();
    let dims = r.info().pixel_dims.unwrap();
    assert_eq!(dims.unit, png::Unit::Meter);
    assert_eq!(dims.xppu, dims.yppu);
    assert!((dims.xppu as f64 * 0.0254 - ppi as f64).abs() < 0.1);
    let mut rgba = vec![0; r.output_buffer_size().unwrap()];
    let info = r.next_frame(&mut rgba).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    (info.width as usize, info.height as usize, rgba)
}
fn poppler(name: &str, args: &[&str], data: &[u8]) -> Option<String> {
    let mut proc = Command::new(name)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    proc.stdin.take().unwrap().write_all(data).unwrap();
    let result = proc.wait_with_output().unwrap();
    assert!(result.status.success());
    Some(String::from_utf8(result.stdout).unwrap())
}
#[test]
fn vector_pdf_and_font_embedding() {
    let doc = drawing();
    assert_eq!(check(&doc), json!([]));
    let data = render(&doc, "pdf", 600).unwrap();
    assert!(data.starts_with(b"%PDF"));
    let pdf = String::from_utf8_lossy(&data);
    assert!(!pdf.contains("/Subtype /Image"));
    assert!(pdf.contains("/FontFile"));
    if let Some(text) = poppler("pdftotext", &["-", "-"], &data) {
        let stripped = text.split_whitespace().collect::<String>();
        for part in [
            "采样区间示意",
            "Study",
            "α−β",
            "目标段长",
            "N=25",
            "xᵢ²+yᵢ²≤10",
        ] {
            assert!(stripped.contains(part), "missing {part} in {stripped}");
        }
    }
    if let Some(fonts) = poppler("pdffonts", &["-"], &data) {
        for row in fonts.lines().skip(2) {
            let cols: Vec<_> = row.split_whitespace().collect();
            assert_eq!(cols[cols.len() - 5], "yes", "unembedded {row}");
        }
        #[cfg(target_os = "macos")]
        {
            assert!(fonts.contains("PingFangSC"));
            assert!(fonts.contains("HelveticaNeue"));
        }
        #[cfg(windows)]
        {
            assert!(fonts.contains("Arial"), "{fonts}");
            assert!(fonts.contains("YaHei"), "{fonts}");
        }
    }
}
#[cfg(windows)]
#[test]
fn windows_mixed_labels_preserve_weight_and_latin_face() {
    let doc = scene(json!([
        {"kind":"text","id":"normal","x":4,"y":12,"size":4,"fill":"#253653","text":"常规 N = 25"},
        {"kind":"text","id":"bold","x":4,"y":24,"size":4,"fill":"#253653","weight":600,"text":"加粗 A & B < 10"}
    ]));
    let pdf = render(&doc, "pdf", 300).unwrap();
    let names = String::from_utf8_lossy(&pdf);
    let names = names
        .lines()
        .filter(|s| s.contains("/BaseFont "))
        .collect::<Vec<_>>();
    for face in [
        "MicrosoftYaHei",
        "MicrosoftYaHei-Bold",
        "ArialMT",
        "Arial-BoldMT",
    ] {
        assert!(
            names.iter().any(|n| n.trim().ends_with(face)),
            "{face} missing in {names:?}"
        );
    }
    if let Some(text) = poppler("pdftotext", &["-", "-"], &pdf) {
        assert_eq!(
            text.split_whitespace().collect::<String>(),
            "常规N=25加粗A&B<10"
        );
    }
}
#[cfg(windows)]
#[test]
fn windows_scientific_runs_and_long_mixed_labels() {
    for label in [
        "样品 Δα 25 µm，xᵢ² ≤ 10",
        "Fig. 01 输入 ABC 输出 200 nm",
        "p<0.05 与 α > β & γ",
        &"甲A".repeat(12),
        &"样本A".repeat(86),
    ] {
        let doc = scene(json!([{
            "kind":"text","id":"run","x":1,"y":10,"size":0.5,"fill":"#253653","text":label
        }]));
        let pdf = render(&doc, "pdf", 300).unwrap_or_else(|e| panic!("{label}: {e}"));
        if let Some(text) = poppler("pdftotext", &["-", "-"], &pdf) {
            let compact = |s: &str| s.split_whitespace().collect::<String>();
            assert_eq!(compact(&text), compact(label));
        }
    }
}

#[test]
fn static_svg_size_escaping_and_ids() {
    let mut doc = drawing();
    doc["parts"][3]["text"] = json!("A <script> & B");
    doc["parts"][3]["id"] = json!("n1");
    let data = render(&doc, "svg", 600).unwrap();
    assert_eq!(data, render(&doc, "svg", 300).unwrap());
    let xml = String::from_utf8(data).unwrap();
    assert!(xml.contains(r#"width="156mm" height="96mm" viewBox="0 0 156 96""#));
    assert!(xml.contains("A &lt;script&gt; &amp; B"));
    assert!(xml.contains(r#"stroke-dasharray="1 0.5""#));
    assert!(xml.contains(r#"font-style="italic""#));
    assert!(!xml.contains("<script"));
    assert!(!xml.contains("<image"));
    for i in 0..6 {
        assert_eq!(xml.matches(&format!("id=\"part-{i}\"")).count(), 1)
    }
}
#[test]
fn png_origin_transparency_and_scale() {
    let small = json!({"width":25.4,"height":25.4,"transparent":true,"parts":[{"kind":"rect","x":1,"y":1,"w":5,"h":5,"fill":"#FF0000"}]});
    let data = render(&small, "png", 300).unwrap();
    let (w, h, values) = pixels(&data, 300);
    assert_eq!((w, h), (300, 300));
    assert_eq!(values[(30 * w + 30) * 4 + 3], 255);
    assert_eq!(values[(270 * w + 30) * 4 + 3], 0);
    let (w, h, _) = pixels(&render(&drawing(), "png", 600).unwrap(), 600);
    assert_eq!((w, h), (3685, 2268));
}
#[test]
fn plugin_path_rewrite() {
    let xml = include_bytes!("../../../resources/examples/geology/icons/strata.svg");
    let parts = parse_svg(xml, [18., 24.], "icons/strata.svg").unwrap();
    assert_eq!(parts.as_array().unwrap().len(), 4);
    assert_eq!(
        parts[3]["d"],
        "M2 3 L6 3 M9 4 L14 4 M3 19 L8 19 M11 21 L16 21"
    );
    assert!(parse_svg(xml, [18., 25.], "wrong").is_err());
    let bom = [b"\xef\xbb\xbf".as_slice(), xml.as_slice()].concat();
    assert_eq!(parse_svg(&bom, [18., 24.], "bom.svg").unwrap(), parts);
}
fn pdf_words(data: &[u8]) -> Option<Vec<(String, [f64; 4])>> {
    let bbox = poppler("pdftotext", &["-bbox", "-", "-"], data)?;
    let mut words = vec![];
    for line in bbox
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("<word "))
    {
        let (tag, body) = line.split_once('>').unwrap();
        let text = body.strip_suffix("</word>").unwrap().to_owned();
        let coords = ["xMin", "yMin", "xMax", "yMax"].map(|name| {
            let value = tag.split_once(&format!(r#"{name}=""#)).unwrap().1;
            value.split_once('"').unwrap().0.parse::<f64>().unwrap()
        });
        words.push((text, coords));
    }
    Some(words)
}
// The scene is the unmodified output of G.scene on the 0.3 handoff fixture.
// It is stored as data so no JavaScript runtime is needed by the renderer.
#[test]
fn handoff_matches_archived_reference() {
    let doc: Value = serde_json::from_str(include_str!("fixtures/handoff.scene.json")).unwrap();
    let svg = String::from_utf8(render(&doc, "svg", 300).unwrap()).unwrap();
    let expected = include_str!("../../../docs/verification/tauri/handoff.svg");
    assert_eq!(svg.lines().count(), expected.lines().count());
    for (actual, reference) in svg.lines().zip(expected.lines()) {
        assert_eq!(actual, reference)
    }
    let png = render(&doc, "png", 300).unwrap();
    let expected = include_bytes!("../../../docs/verification/tauri/handoff.png");
    let (w, h, rgba) = pixels(&png, 300);
    let (ew, eh, old) = pixels(expected, 300);
    assert_eq!((w, h), (ew, eh));
    let delta = rgba.iter().zip(old.iter()).filter(|(a, b)| a != b).count();
    eprintln!(
        "Current vs archived handoff: {delta}/{} differing RGBA channels",
        rgba.len()
    );
    // The original Apple-font threshold applies to Mac-to-Mac runs.
    #[cfg(target_os = "macos")]
    assert!(delta < rgba.len() / 100);
    #[cfg(windows)]
    {
        // Windows has different typefaces and antialiasing. Preserve the
        // exact SVG check, and measure the magnitude of raster changes.
        let error: u64 = rgba
            .iter()
            .zip(&old)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        let mean = error as f64 / (rgba.len() as f64 * 255.);
        eprintln!("Normalized mean absolute channel difference: {mean}");
        assert!(mean < 0.01);
    }
    let pdf = render(&doc, "pdf", 300).unwrap();
    // The reference PDF has the original 26 words and coordinates, with
    // the updated PDF creator metadata.
    let previous = include_bytes!("../../../docs/verification/handoff.pdf");
    if let Some(reference) = pdf_words(previous) {
        let words = pdf_words(&pdf).unwrap();
        assert!(!reference.is_empty());
        #[cfg(windows)]
        {
            // Different fonts can split a single run into several words.
            let join = |items: &[(String, [f64; 4])]| {
                items.iter().map(|p| p.0.as_str()).collect::<String>()
            };
            assert_eq!(join(&reference), join(&words));
        }
        #[cfg(target_os = "macos")]
        {
            assert_eq!(reference.len(), words.len());
            let mut max_error = 0.0_f64;
            for ((text1, coords1), (text2, coords2)) in reference.into_iter().zip(words) {
                assert_eq!(text1, text2);
                for (a, b) in coords1.into_iter().zip(coords2) {
                    max_error = max_error.max((a - b).abs() * 25.4 / 72.);
                }
            }
            eprintln!("Current vs archived handoff: max PDF word coordinate error {max_error} mm");
            assert!(max_error < 0.1);
        }
    }
}

#[test]
fn preflight_reports_positions_and_deduplicates() {
    let mut doc = drawing();
    doc["parts"][0]["x"] = json!(-1);
    doc["parts"][1]["sw"] = json!(0.02);
    doc["parts"][3]["size"] = json!(1);
    let repeated = doc["parts"][3].clone();
    doc["parts"].as_array_mut().unwrap().push(repeated);
    let issues = check(&doc);
    let codes = issues
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["code"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(codes, ["OUT_OF_BOUNDS", "THIN_STROKE", "SMALL_TEXT"]);
    for issue in issues.as_array().unwrap() {
        assert_eq!(issue["boardId"], "figure-3");
        assert_eq!(issue["severity"], "warning");
        assert!(issue["position"]["h"].as_f64().unwrap() > 0.);
    }
    assert_eq!(issues[2]["objectId"], "t1");
    assert_eq!(issues[2]["measured"].as_f64(), Some(72. / 25.4));
}

#[test]
fn bezier_bounds_fill_and_repeated_path_commands() {
    let lens = json!({"kind":"path","d":"M2 10Q10-6,18 10C18 22 2 22 2 10Z","stroke":"#325989","fill":"#3273BD","sw":0.5});
    let mut page = json!({"width":20,"height":20,"parts":[lens],"transparent":true});
    assert_eq!(check(&page), json!([]));
    let xml = String::from_utf8(render(&page, "svg", 300).unwrap()).unwrap();
    assert!(xml.contains("M2 10Q10 -6 18 10C18 22 2 22 2 10Z"));
    assert!(
        !String::from_utf8_lossy(&render(&page, "pdf", 300).unwrap()).contains("/Subtype /Image")
    );
    let (w, h, data) = pixels(&render(&page, "png", 300).unwrap(), 300);
    let alpha = |y: usize| data[(h * y / 20 * w + w / 2) * 4 + 3];
    assert_eq!(alpha(1), 0);
    assert_eq!(alpha(3), 255);
    assert_eq!(alpha(18), 255);
    page["width"] = json!(10);
    let b = &check(&page)[0]["position"];
    assert_eq!(*b, json!({"x":1.75,"y":1.75,"w":16.5,"h":17.5}));
    let page = scene(json!([{"kind":"path","d":"M2 10Q10-14 18 10","fill":"#325989"}]));
    assert_eq!(check(&page)[0]["measured"].as_f64(), Some(2.));
    for (path, result) in [
        (
            "M+.5,2. 3.0 4H1e1V3.25ZM12 12L-2-4",
            "M0.5 2L3 4H10V3.25ZM12 12L-2 -4",
        ),
        (
            "M0 1Q2.0 4 5 5,7 8 9 10C11 12 13 14 15 16,1e1 2 3 4 5 6",
            "M0 1Q2 4 5 5Q7 8 9 10C11 12 13 14 15 16C10 2 3 4 5 6",
        ),
    ] {
        let page = scene(json!([{"kind":"path","d":path}]));
        assert!(String::from_utf8(render(&page, "svg", 600).unwrap())
            .unwrap()
            .contains(result));
    }
}

#[test]
fn malformed_shapes_color_glyphs_and_resource_budgets() {
    let mut bad = vec![
        json!({"kind":"rect","x":0,"y":0,"w":true,"h":1}),
        json!({"kind":"ellipse","x":0,"y":0,"w":2,"h":-1}),
        json!({"kind":"image","url":"untrusted"}),
        json!({"kind":"path","d":"M3 0H4","stroke":"url(#ref)"}),
        json!({"kind":"path","d":"M0 0H1","dash":[1,-1]}),
        json!({"kind":"path","d":"M0 0H10000","stroke":"#123456","dash":[0.01]}),
    ];
    for text in ["A\0B", "🦊", "\u{0378}"] {
        bad.push(json!({"kind":"text","x":1,"y":1,"size":5,"text":text,"fill":"#123456"}))
    }
    for d in [
        "",
        "M1",
        "M1 2",
        "H3",
        "M0 1 V",
        "M0 0L1 2 S1 2",
        "M0 0L1 2Z,L3 4",
        "M0 0H1e999",
        "M0 0H1\" onclick=\"x",
        "Q1 2 3 4",
        "M0 0Q1 2 3",
        "M0 0C1 2 3 4 5",
        "M0 0q1 2 3 4",
        "M0 0c1 2 3 4 5 6",
        "M0 0C1 2 3 4 5 6 7",
        "M0 0Q1 2,,3 4",
        "M0 0C1 -10001 2 3 4 5",
        "M0 0Q1 2 3 1e999",
    ] {
        bad.push(json!({"kind":"path","d":d}))
    }
    for mut item in bad {
        item["id"] = json!("bad");
        let page = scene(json!([item]));
        let issues = check(&page);
        assert_eq!(issues[0]["severity"], "error", "{page}");
        assert_eq!(issues[0]["objectId"], "bad");
        assert!(render(&page, "svg", 300).is_err());
    }
    for path in ["M0 0Q10000 0 0 0", "M0 0C10000 0 0 10000 0 0"] {
        let page = scene(json!([{"kind":"path","d":path,"stroke":"#000000","dash":[0.01]}]));
        assert_eq!(check(&page)[0]["code"], "RESOURCE_LIMIT");
    }
    assert!(render(&scene(json!([])), "png", 1200).is_err());
    assert!(render(&json!({"width":400,"height":400,"parts":[]}), "png", 600).is_err());
    assert!(render(&drawing(), "gif", 600).is_err());
    assert!(render(&scene(Value::Array(vec![json!({}); 50_001])), "svg", 600).is_err());
    let path = format!("M1 2{}", "H1".repeat(32_000));
    assert_eq!(
        check(&scene(json!([{"kind":"path","d":path}])))[0]["code"],
        "RESOURCE_LIMIT"
    );
}

#[test]
fn plugin_does_not_accept_scripts_curves_or_external_content() {
    let xml = include_str!("../../../resources/examples/geology/icons/strata.svg");
    for (from, to) in [
        ("<svg", "<!DOCTYPE svg><svg"),
        ("<rect", "<rect onclick=\"x\""),
        ("M0.4", "M900"),
        ("<path", "<foreignObject"),
        ("M2 3", "C2 3"),
        ("M2 3 H6", "M2 3 Q4 1 6 3"),
        ("M2 3 H6", "M2 3 C3 1 5 1 6 3"),
        ("#F3F4F4", "url(https://example.invalid)"),
        ("</svg>", "<script/></svg>"),
        ("</svg>", ""),
        ("</svg>", "&entity;</svg>"),
        ("<rect", "<rect x=\"1\""),
        ("width=\"18mm\"", "width=\"19mm\""),
    ] {
        let invalid = xml.replace(from, to);
        assert!(
            parse_svg(invalid.as_bytes(), [18., 24.], "icons/strata.svg").is_err(),
            "{to}"
        );
    }
    let duplicate = xml.repeat(2);
    assert!(parse_svg(duplicate.as_bytes(), [18., 24.], "dup").is_err());
}

#[test]
fn a3_png_limits_are_known_before_opening_a_file_dialog() {
    let options = scidraw_rendering::png_options(297., 420.);
    assert_eq!(options[0]["width"], 7016);
    assert_eq!(options[0]["height"], 9921);
    assert_eq!(options[0]["allowed"], false);
    assert_eq!(options[1]["allowed"], true);
    assert_eq!(options[1]["bytes"], 3508 * 4961 * 4);
    assert!(scidraw_rendering::check_png_size(297., 420., 600).is_err());
    assert!(scidraw_rendering::check_png_size(297., 420., 300).is_ok());
    assert!(scidraw_rendering::check_png_size(1000., 10., 600).is_err());
}

#[test]
fn affine_gradient_and_group_alpha_are_vector_and_match_png() {
    // Rotate the red-to-blue ramp a quarter turn and offset its shadow.
    let scene = json!({"width":25.4,"height":25.4,"transparent":true,"parts":[
        {"id":"a","kind":"rect","x":4,"y":9,"w":14,"h":4,"r":1,"fill":"#000000",
         "matrix":[0,1,-1,0,24,2],"opacity":0.6,"shadowOpacity":0.5},
        {"id":"a","kind":"rect","x":4,"y":9,"w":14,"h":4,"r":1,"fill":"#FF0000",
         "matrix":[0,1,-1,0,22,0],"opacity":0.6,"gradient":{"end":"#0000FF","axis":[4,11,18,11]}},
        {"id":"label","kind":"text","x":1,"y":23,"text":"Sample","size":2.7,"fill":"#223344",
         "matrix":[1,0,0.2,1,0,0],"opacity":0.8}
    ]});
    let xml = String::from_utf8(render(&scene, "svg", 300).unwrap()).unwrap();
    for expected in [
        r#"<linearGradient id="grad-1""#,
        r#"fill="url(#grad-1)""#,
        r#"transform="matrix(0 1 -1 0 22 0)""#,
        r#"<g opacity="0.6">"#,
        "Sample",
    ] {
        assert!(xml.contains(expected), "{expected} missing in {xml}");
    }
    let pdf = render(&scene, "pdf", 300).unwrap();
    let text = String::from_utf8_lossy(&pdf);
    assert!(!text.contains("/Subtype /Image"));
    assert!(text.contains("/Shading"));
    let (width, _, rgba) = pixels(&render(&scene, "png", 300).unwrap(), 300);
    let px = |x: f64, y: f64| {
        let i = ((y * 300. / 25.4) as usize * width + (x * 300. / 25.4) as usize) * 4;
        &rgba[i..i + 4]
    };
    let red = px(11., 5.5);
    let blue = px(11., 16.5);
    assert!(
        red[0] > 200 && red[2] < 55 && blue[0] < 55 && blue[2] > 200,
        "{red:?} {blue:?}"
    );
    assert!(red[3].abs_diff(153) <= 1 && blue[3].abs_diff(153) <= 1);
    assert!(px(14., 9.)[3].abs_diff(77) <= 2);
    assert_eq!(px(6., 11.)[3], 0);
}

#[test]
fn transformed_ink_extents_and_invalid_appearance() {
    let mut doc = scene(
        json!([{"kind":"ellipse","id":"node","x":1,"y":1,"w":8,"h":4,"fill":"#446677","matrix":[0,1,-1,0,8,-2]}]),
    );
    let issues = check(&doc);
    assert_eq!(issues[0]["code"], "OUT_OF_BOUNDS");
    assert_eq!(issues[0]["position"]["y"], -1.);
    assert_eq!(issues[0]["position"]["h"], 8.);
    for (k, v) in [
        ("opacity", json!(1.2)),
        ("matrix", json!([1, 1, 1, 1, 0, 0])),
        ("gradient", json!({"end":"url(x)","axis":[0,0,1,0]})),
    ] {
        let mut bad = doc.clone();
        bad["parts"][0][k] = v;
        assert!(render(&bad, "svg", 300).is_err());
    }
    doc["parts"][0]["matrix"] = json!([1, 0, 0, 1, 0, 0]);
    assert_eq!(check(&doc), json!([]));
}

#[test]
fn local_sampler_ignores_canvas_chrome_and_composites_on_white() {
    let scene = scene(
        json!([{"kind":"rect","x":5,"y":7,"w":24,"h":12,"fill":"#347CB2"},{"kind":"rect","x":6,"y":70,"w":18,"h":7,"fill":"#000000","opacity":0.5}]),
    );
    let map = scidraw_rendering::Colors::render(&scene).unwrap();
    assert_eq!(map.sample([10., 10.]).as_deref(), Some("#347CB2"));
    assert_eq!(map.sample([10., 30.]).as_deref(), Some("#FFFFFF"));
    assert!(matches!(
        map.sample([10., 73.]).as_deref(),
        Some("#808080" | "#7F7F7F")
    ));
    assert!(map.sample([-1., 0.]).is_none());
}

#[cfg(windows)]
#[test]
fn windows_preflight_measures_transformed_ink_in_document_mm() {
    let board = scene(json!([
        {"kind":"ellipse","x":1,"y":8,"w":4,"h":8,"fill":"#234567","stroke":"#000000",
         "sw":0.6,"matrix":[1,0,1,1,-16,0]},
        {"kind":"rect","x":1,"y":8,"w":4,"h":8,"r":1,"fill":"#234567","matrix":[1,0,1,1,-16,0]},
        {"kind":"path","d":"M0 0 Q5 10 10 0","stroke":"#000000","sw":0.4,"matrix":[0,1,-1,0,0,0]},
        {"kind":"text","x":5,"y":20,"text":"Label","size":4,"fill":"#234567","matrix":[1,0,0,1,-60,0]}
    ]));
    let warnings = check(&board);
    assert_eq!(warnings.as_array().unwrap().len(), 4, "{warnings}");
    let position = |i: usize, field: &str| {
        assert_eq!(warnings[i]["code"], "OUT_OF_BOUNDS");
        warnings[i]["position"][field].as_f64().unwrap()
    };
    let radius = 20_f64.sqrt() + 0.3 * 2_f64.sqrt();
    assert!((position(0, "x") + 1. + radius).abs() < 1e-9);
    assert!((position(0, "w") - 2. * radius).abs() < 1e-9);
    assert!((position(1, "x") + 5. + 2_f64.sqrt()).abs() < 1e-9);
    assert!((position(2, "x") + 5.2).abs() < 1e-9);
    assert!((position(2, "w") - 5.4).abs() < 1e-9);
    assert!((-56.0..-53.0).contains(&position(3, "x")));
}

#[cfg(windows)]
#[test]
fn windows_sampler_handles_transparent_edges_and_invalid_points() {
    let mut board = scene(json!([
        {"kind":"rect","x":0,"y":0,"w":20,"h":20,"fill":"#000000","opacity":0.5},
        {"kind":"rect","x":20,"y":20,"w":20,"h":20,"fill":"#BC2C3F","opacity":0}
    ]));
    board["transparent"] = true.into();
    let colors = scidraw_rendering::Colors::render(&board).unwrap();
    assert!(matches!(
        colors.sample([3., 3.]).as_deref(),
        Some("#808080" | "#7F7F7F")
    ));
    assert_eq!(colors.sample([27., 26.]).as_deref(), Some("#FFFFFF"));
    assert_eq!(colors.sample([156., 96.]).as_deref(), Some("#FFFFFF"));
    for pos in [[156.01, 96.], [f64::NAN, 0.], [1., f64::INFINITY]] {
        assert!(colors.sample(pos).is_none());
    }
}

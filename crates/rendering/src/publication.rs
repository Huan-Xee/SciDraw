//! Profile checks apply to final printed proportions, independent of screen zoom.
use super::*;

fn metrics(s: &Scene, input: &Value) -> Value {
    let formulas = input["formulaOutlines"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let minimum_text = s
        .parts
        .iter()
        .filter_map(|p| match &p.shape {
            geometry::Shape::Label(line) => Some(line.size * PT_PER_MM),
            _ => None,
        })
        .reduce(f64::min);
    let minimum_sw = s
        .parts
        .iter()
        .filter(|p| p.sw > 0.)
        .map(|p| p.sw * PT_PER_MM)
        .reduce(f64::min);

    let minimum = minimum_text
        .into_iter()
        .chain(formulas.iter().filter_map(|item| item["size"].as_f64()))
        .reduce(f64::min);
    json!({"minFont":minimum,"minStroke":minimum_sw,"hasText":minimum_text.is_some(),"formulaCount":formulas.len()})
}
pub fn print_metrics(input: &Value) -> std::result::Result<Value, String> {
    let scene = Scene::new(input).map_err(|e| e.describe())?;
    Ok(metrics(&scene, input))
}

pub fn preflight(input: &Value, profile: &Value) -> std::result::Result<Value, String> {
    let s = Scene::new(input).map_err(|e| e.describe())?;
    let field = |k: &str, default: f64, min: f64, max: f64| -> std::result::Result<f64, String> {
        if let Some(v) = profile.get(k) {
            number(v, k, min, max).map_err(|e| e.describe())
        } else {
            Ok(default)
        }
    };
    let width = field("widthMm", s.width, 10., 1000.)?;
    let ratio = width / s.width;
    let font = field("minFont", 6., 1., 96.)?;
    let stroke = field("minStroke", 0.25, 0.01, 10.)?;
    let ppi = field("ppi", 600., 300., 600.)?;
    let minimum = field("minPpi", 300., 72., 2400.)?;
    let format = profile["format"].as_str().unwrap_or("pdf");
    if !matches!(format, "pdf" | "svg" | "png") || !matches!(ppi, 300.0 | 600.0) {
        return Err("无效的输出设置".into());
    }
    let board = input["boardId"].as_str().unwrap_or("b1");
    let mut warnings = s.print_warnings(board, ratio, font, stroke);
    let issues = warnings.as_array_mut().unwrap();
    let metrics = metrics(&s, input);
    let minimum_text = metrics["minFont"].as_f64().map(|pt| pt * ratio);
    let minimum_sw = metrics["minStroke"].as_f64().map(|pt| pt * ratio);
    for item in input["formulaOutlines"].as_array().into_iter().flatten() {
        let Some(size) = item["size"].as_f64() else {
            continue;
        };
        if size * ratio < font - 0.001
            && !issues
                .iter()
                .any(|e| e["code"] == "SMALL_TEXT" && e["objectId"] == item["id"])
        {
            issues.push(json!({"severity":"warning","code":"SMALL_TEXT","objectId":item["id"],"boardId":board,
                "message":format!("公式字号小于 {font} pt"),"suggestion":"核对公式字号与上下标是否清晰",
                "measured":size*ratio,"threshold":font,"unit":"pt"}));
        }
    }
    let image = [
        (s.width * ppi / 25.4).round(),
        (s.height * ppi / 25.4).round(),
    ];
    let effective = image[0] * 25.4 / width;
    let mut photo_ppi: Option<f64> = None;
    for part in &s.parts {
        if let geometry::Shape::Image(photo) = &part.shape {
            let ppi = photo.ppi(ratio);
            photo_ppi = Some(photo_ppi.map_or(ppi, |x| x.min(ppi)));
            if ppi + 0.5 < minimum {
                let name = if photo.crop == crate::raster::FULL {
                    "照片"
                } else {
                    "局部放大图"
                };
                issues.push(json!({"objectId":part.id,"code":"LOW_PHOTO_PPI","severity":"warning","message":format!("{name}的实际分辨率低于设定值"),"suggestion":"使用更多原始像素、减小刊印尺寸或降低放大倍数","measured":ppi,"threshold":minimum,"unit":"ppi"}));
            }
        }
    }
    let mut fonts = Value::Null;
    if format == "png" {
        if effective + 0.5 < minimum {
            issues.push(json!({"code":"LOW_PPI","severity":"warning","message":"刊印分辨率低于设定值","suggestion":"选择更高的导出分辨率，或改用 PDF / SVG","measured":effective,"threshold":minimum,"unit":"ppi"}));
        }
        if !super::bitmap_fits(image[0] as usize, image[1] as usize) {
            issues.push(json!({"code":"BITMAP_LIMIT","severity":"error","message":"位图超出导出限制","suggestion":"降低分辨率或改用矢量格式"}));
        }
    } else if format == "pdf" {
        match s.proof_pdf(){
            Ok((_,report))=>{
                fonts=json!({"total":report.total,"embedded":report.embedded});
                if report.embedded<report.total || (report.total==0 && metrics["hasText"]==true){
                    issues.push(json!({"code":"PDF_FONT","severity":"warning","message":"未能确认全部 PDF 字体嵌入","suggestion":"检查字体可嵌入性及文字是否已转曲。请在投稿前复核输出文件。"}));
                }
            }
            Err(e)=>issues.push(json!({"code":e.code,"severity":"error","message":e.describe(),"suggestion":"请检查图元、字体及图稿尺寸"}))
        }
    } else if metrics["hasText"] == true {
        issues.push(json!({"code":"SVG_FONTS","severity":"warning","message":"SVG 保留文本，未嵌入字体","suggestion":"确认接收方具备对应字体，或使用 PDF 并检查嵌入状态。"}));
    }
    Ok(
        json!({"widthMm":width,"heightMm":s.height*ratio,"factor":ratio,"fonts":fonts,"pixels":image,"effectivePpi":effective,"photoPpi":photo_ppi,
        "minFont":minimum_text,"minStroke":minimum_sw,"issues":warnings,"format":format,"formulaCount":metrics["formulaCount"]}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outlined_formula_is_measured_without_claiming_text_fonts() {
        let scene = json!({"width":170,"height":96,"formulaOutlines":[{"id":"equation","size":8}],
        "parts":[{"kind":"path","id":"equation","d":"M 1 1 L 2 1 L 2 2 Z","fill":"#334455","stroke":"none","sw":0}]});
        let report = preflight(&scene, &json!({"widthMm":85,"format":"svg"})).unwrap();
        assert_eq!(report["formulaCount"], 1);
        assert_eq!(report["minFont"].as_f64(), Some(4.));
        assert_eq!(report["issues"].as_array().unwrap().len(), 1);
        assert_eq!(report["issues"][0]["objectId"], "equation");
    }
    #[test]
    fn physical_size_and_embedding_are_measured() {
        let scene = json!({"boardId":"b1","width":156,"height":96,"parts":[
        {"kind":"text","id":"caption","x":20,"y":18,"text":"Title 123","size":8.*25.4/72.,"weight":400,"anchor":"middle","fill":"#334455"},
        {"kind":"path","id":"line","d":"M 20 28 L 30 28","stroke":"#334455","sw":0.4*25.4/72.,"fill":"none"}]});
        let report = preflight(&scene, &json!({"widthMm":85})).unwrap();
        assert!((report["minFont"].as_f64().unwrap() - 4.359).abs() < 0.001);
        assert_eq!(
            report["fonts"]["total"], report["fonts"]["embedded"],
            "{report}"
        );
        assert!(report["fonts"]["total"].as_u64().unwrap() > 0, "{report}");
        assert_eq!(report["issues"].as_array().unwrap().len(), 2, "{report}");
        let png = preflight(&scene, &json!({"format":"png","widthMm":312,"ppi":300})).unwrap();
        assert_eq!(png["issues"][0]["code"], "LOW_PPI");
        assert_eq!(png["pixels"][0].as_f64(), Some(1843.));
        let svg = preflight(&scene, &json!({"format":"svg"})).unwrap();
        assert_eq!(svg["issues"][0]["code"], "SVG_FONTS");
        assert!(preflight(&scene, &json!({"widthMm":0})).is_err());
    }
}

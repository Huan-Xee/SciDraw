//! Local Vision OCR plus a conservative diagram recognizer. Never infer an
//! edge solely from reading order. Low-confidence labels remain reviewable.
use crate::{language::Language, Res};
#[cfg(target_os = "macos")]
use objc2::{
    class, msg_send,
    rc::{autoreleasepool, Allocated, Retained},
    runtime::AnyObject,
};
#[cfg(target_os = "macos")]
use objc2_core_foundation::CGRect;
#[cfg(target_os = "macos")]
use objc2_foundation::{NSArray, NSData, NSError, NSString};
use scidraw_rendering::raster::Raster;
use serde_json::{json, Value};

#[cfg(target_os = "macos")]
#[link(name = "Vision", kind = "framework")]
extern "C" {}

#[derive(Debug, Clone)]
struct Label {
    text: String,
    rect: [usize; 4], // x0, y0, x1, y1 in top-left pixel coordinates
    confidence: f32,
}
#[cfg(target_os = "macos")]
const UNSUPPORTED: &str = "当前 macOS 的本机识别不支持所选语言。请选择其他语言或使用本机视觉模型。";

// A paper's language can differ from the editor's. Keep English available
// for notation and labels alongside the selected language.
#[cfg(target_os = "macos")]
fn recognition_languages(
    lang: Language,
    available: &NSArray<NSString>,
) -> Res<Retained<NSArray<NSString>>> {
    let prefix = match lang.0 {
        "zh-CN" => "zh-Hans",
        "zh-Hant" => "zh-Hant",
        code => code,
    };
    let mut values = Vec::new();
    for wanted in std::iter::once(prefix).chain((prefix != "en").then_some("en")) {
        let code = (0..available.count())
            .map(|i| available.objectAtIndex(i))
            .find(|tag| {
                tag.to_string()
                    .strip_prefix(wanted)
                    .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with('-'))
            })
            .ok_or(UNSUPPORTED)?;
        values.push(code);
    }
    Ok(NSArray::from_retained_slice(&values))
}

#[cfg(target_os = "macos")]
fn recognize(img: &Raster, language: Language) -> Res<Vec<Label>> {
    let bytes = img.png()?;
    // SAFETY: all selectors below belong to the documented Objective-C
    // Vision API on macOS 13+. The handler and data are retained through
    // synchronous completion. Only owned strings and numbers leave the pool.
    autoreleasepool(|_| unsafe {
        let request: Retained<AnyObject> = msg_send![class!(VNRecognizeTextRequest), new];
        let supported: Option<Retained<NSArray<NSString>>> = msg_send![
            &*request, supportedRecognitionLanguagesAndReturnError:std::ptr::null_mut::<*mut NSError>()
        ];
        let langs = recognition_languages(language, supported.as_deref().ok_or(UNSUPPORTED)?)?;
        let _: () = msg_send![&*request,setRecognitionLanguages:&*langs];
        let _: () = msg_send![&*request,setUsesLanguageCorrection:false];
        let _: () = msg_send![&*request,setMinimumTextHeight:0.006f32];
        let data = NSData::with_bytes(&bytes);
        let options: Retained<AnyObject> = msg_send![class!(NSDictionary), new];
        let handler: Allocated<AnyObject> = msg_send![class!(VNImageRequestHandler), alloc];
        let handler: Retained<AnyObject> = msg_send![handler,initWithData:&*data,options:&*options];
        let requests = NSArray::from_slice(&[&*request]);
        let done: bool = msg_send![&*handler,performRequests:&*requests,error:std::ptr::null_mut::<*mut NSError>()];
        if !done {
            return Err("系统文字识别未完成。请缩小框选区域，或使用本机视觉模型。".into());
        }
        let results: Option<Retained<NSArray<AnyObject>>> = msg_send![&*request, results];
        let mut labels = vec![];
        if let Some(list) = results {
            if list.count() > 160 {
                return Err("区域中包含过多文字，请只框选一张流程图。".into());
            }
            for i in 0..list.count() {
                let line = list.objectAtIndex(i);
                let r: CGRect = msg_send![&*line, boundingBox];
                let candidates: Retained<NSArray<AnyObject>> =
                    msg_send![&*line,topCandidates:1usize];
                if candidates.count() == 0 {
                    continue;
                }
                let best = candidates.objectAtIndex(0);
                let text: Retained<NSString> = msg_send![&*best, string];
                let confidence: f32 = msg_send![&*best, confidence];
                let px = |value: f64, max: usize| {
                    (value.clamp(0., 1.) * ((max - 1) as f64)).round() as usize
                };
                let (x, y) = (r.origin.x, 1. - r.origin.y - r.size.height);
                let rect = [
                    px(x, img.width),
                    px(y, img.height),
                    px(x + r.size.width, img.width),
                    px(y + r.size.height, img.height),
                ];
                let text = text
                    .to_string()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if rect[2] > rect[0]
                    && rect[3] > rect[1]
                    && text.chars().any(|c| c.is_alphanumeric())
                {
                    labels.push(Label {
                        text,
                        rect,
                        confidence,
                    });
                }
            }
        }
        Ok(labels)
    })
}

#[cfg(windows)]
#[path = "windows/ocr.rs"]
mod ocr;
#[cfg(windows)]
pub(crate) use ocr::available as installed_ocr;
#[cfg(windows)]
use ocr::recognize;
type Frame = [usize; 4];
struct Ink {
    data: Vec<u8>,
    w: usize,
    h: usize,
}
impl Ink {
    fn dark(&self, x: usize, y: usize) -> bool {
        x < self.w && y < self.h && self.data[y * self.w + x] < 184
    }
    fn vertical(&self, x: usize, top: usize, bottom: usize) -> bool {
        (x.saturating_sub(3)..=(x + 3).min(self.w - 1))
            .any(|i| (top..bottom).filter(|&y| self.dark(i, y)).count() * 10 >= (bottom - top) * 8)
    }
    // Pair horizontal border runs, then verify both sides against the
    // original image. Retain the smallest enclosing frame for each label.
    fn boxes(&self) -> Vec<Frame> {
        let min = (self.w / 70).max(18);
        let mut runs: Vec<[usize; 3]> = vec![];
        let mut boxes = vec![];
        for y in 0..self.h {
            let mut x = 0;
            while x < self.w {
                if !self.dark(x, y) {
                    x += 1;
                    continue;
                }
                let left = x;
                while x < self.w && self.dark(x, y) {
                    x += 1
                }
                let right = x - 1;
                if x - left < min || x - left > self.w * 97 / 100 {
                    continue;
                }
                if runs
                    .iter()
                    .rev()
                    .take(32)
                    .any(|&[l, t, r]| y - t < 4 && l.abs_diff(left) < 5 && r.abs_diff(right) < 5)
                {
                    continue;
                }
                let tol = ((right - left) / 18).clamp(4, 22);
                for &[l, t, r] in runs.iter().rev().take(512) {
                    let h = y - t;
                    if h < (self.h / 52).max(15)
                        || l.abs_diff(left) > tol
                        || r.abs_diff(right) > tol
                        || h > 8 * (right - left)
                    {
                        continue;
                    }
                    // Rounded corners can move the real vertical borders a
                    // few pixels outside a horizontal run.
                    let lo = l.min(left);
                    let hi = r.max(right);
                    if !(0..=tol)
                        .step_by(5)
                        .any(|i| self.vertical(lo.saturating_sub(i), t, y))
                        || !(0..=tol).step_by(5).any(|i| self.vertical(hi + i, t, y))
                    {
                        continue;
                    }
                    let mid = (t + y) / 2;
                    if (lo..hi).filter(|&i| self.dark(i, mid)).count() * 10 > (hi - lo) * 9 {
                        continue;
                    }
                    if !boxes.iter().any(|&[a, b, c, d]: &Frame| {
                        a.abs_diff(lo) <= tol
                            && c.abs_diff(hi) <= tol
                            && b.abs_diff(t) < 10
                            && d.abs_diff(y) < 10
                    }) {
                        boxes.push([lo, t, hi, y]);
                    }
                    break;
                }
                runs.push([left, y, right]);
                if runs.len() > 3200 || boxes.len() > 128 {
                    return vec![];
                }
            }
        }
        boxes.sort_by_key(|r| (r[2] - r[0]) * (r[3] - r[1]));
        boxes
    }
    // Search inside the common band for a line spanning most of the gap.
    // The wider end of a triangular head determines direction. A plain line
    // is reported as ambiguous, never silently presented as a certain arrow.
    fn link(&self, vertical: bool, from: Frame, to: Frame) -> Option<(bool, bool)> {
        let axis = |r: Frame| {
            if vertical {
                [r[1], r[0], r[3], r[2]]
            } else {
                r
            }
        };
        let (a, b) = (axis(from), axis(to));
        if a[2] + 9 >= b[0] {
            return None;
        }
        let (lo, hi) = (a[1].max(b[1]), a[3].min(b[3]));
        if hi <= lo + 4 {
            return None;
        }
        let dark = |x, y| {
            if vertical {
                self.dark(y, x)
            } else {
                self.dark(x, y)
            }
        };
        let margin = ((b[0] - a[2]) / 30).clamp(2, 8);
        let (start, end) = (a[2] + margin, b[0] - margin);
        let length = end - start;
        let row = |y| (start..end).filter(|&x| dark(x, y)).count();
        let mid = (lo + hi) / 2;
        let gap = (hi - lo) / 8;
        let mut best = (0, mid);
        for y in (lo + gap..=hi - gap).step_by(((hi - lo) / 100).max(1)) {
            let n = row(y);
            if n > best.0 || (n == best.0 && y.abs_diff(mid) < best.1.abs_diff(mid)) {
                best = (n, y)
            }
        }
        if best.0 * 100 < length * 65 {
            return None;
        }
        let y = best.1;
        let strength = |x| {
            if !dark(x, y) {
                return 0;
            }
            let mut size = 1usize;
            for i in 1..=40.min(y) {
                if !dark(x, y - i) {
                    break;
                }
                size += 1;
            }
            for i in 1..=40 {
                if !dark(x, y + i) {
                    break;
                }
                size += 1;
            }
            size
        };
        let mut center: Vec<_> = (start + length * 2 / 5..end - length * 2 / 5)
            .map(strength)
            .collect();
        center.sort_unstable();
        let stroke = center[center.len() / 2].max(1);
        if stroke > (hi - lo) / 3 {
            return None;
        }
        let power = |x: usize| strength(x).min(stroke * 8);
        let start_head = (start..start + length * 2 / 5)
            .map(power)
            .max()
            .unwrap_or(0);
        let end_head = (end - length * 2 / 5..end).map(power).max().unwrap_or(0);
        let clear = start_head.max(end_head) > stroke + 2 && start_head.abs_diff(end_head) > stroke;
        Some((clear && start_head > end_head, clear))
    }
}
#[derive(Debug)]
struct Region {
    rect: Frame,
    boxed: bool,
    name: String,
    confidence: f32,
}
fn is_cjk(ch: char) -> bool {
    matches!(ch, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
}
fn trace(pixels: &Ink, mut labels: Vec<Label>, ui: Language) -> Res<Value> {
    let frames = pixels.boxes();
    #[cfg(windows)]
    ocr::reading_order(&mut labels, |label| label.rect);
    #[cfg(target_os = "macos")]
    labels.sort_by_key(|l| (l.rect[1], l.rect[0]));
    let mut regions = Vec::<Region>::new();
    for Label {
        text,
        rect,
        confidence,
    } in labels
    {
        let (x, y) = ((rect[0] + rect[2]) / 2, (rect[1] + rect[3]) / 2);
        let frame = frames.iter().find(|&&[l, t, r, b]| {
            x > l
                && x < r
                && y > t
                && y < b
                && rect[2] - rect[0] <= r - l + 8
                && b - t >= rect[3] - rect[1]
        });
        if let Some(prev) = regions.iter_mut().find(|r| Some(&r.rect) == frame) {
            if !(cfg!(windows)
                && prev.name.chars().last().is_some_and(is_cjk)
                && text.chars().next().is_some_and(is_cjk))
            {
                prev.name.push(' ');
            }
            prev.name.push_str(&text);
            prev.confidence = prev.confidence.min(confidence);
        } else {
            regions.push(Region {
                rect: frame.copied().unwrap_or(rect),
                boxed: frame.is_some(),
                name: text,
                confidence,
            });
        }
    }
    for &f in &frames {
        if regions.iter().any(|node| {
            let [x, y, r, b] = node.rect;
            (x + r) / 2 >= f[0] && (x + r) / 2 <= f[2] && (y + b) / 2 >= f[1] && (y + b) / 2 <= f[3]
        }) || f[2] - f[0] < pixels.w / 22
            || f[3] - f[1] < pixels.h / 28
        {
            continue;
        }
        regions.push(Region {
            rect: f,
            boxed: true,
            name: ui.format("未命名节点 {0}", &[&(regions.len() + 1).to_string()]),
            confidence: 0.,
        });
    }
    if regions.is_empty() {
        return Err(
            "未检测到可编辑的文字或节点框。请扩大选区、提高图像清晰度或使用本机视觉模型。".into(),
        );
    }
    if regions.len() > 64 {
        return Err(format!(
            "检测到 {} 个候选节点，请把区域缩小到 64 个节点以内。",
            regions.len()
        ));
    }
    #[cfg(windows)]
    ocr::reading_order(&mut regions, |n| n.rect);
    #[cfg(target_os = "macos")]
    regions.sort_by_key(|n| (n.rect[1], n.rect[0]));
    let id = |i: usize| format!("n{}", i + 1);
    let mut edges = vec![];
    let mut ambiguous = Vec::new();
    for (i, from) in regions.iter().enumerate() {
        for vertical in [false, true] {
            let k = usize::from(vertical);
            let mut candidates = regions
                .iter()
                .enumerate()
                .filter(|(_, n)| {
                    n.rect[k] > from.rect[k + 2]
                        && n.rect[1 - k] < from.rect[3 - k]
                        && n.rect[3 - k] > from.rect[1 - k]
                })
                .collect::<Vec<_>>();
            candidates.sort_by_key(|(_, n)| n.rect[k]);
            for (j, to) in candidates {
                if let Some((reverse, clear)) = pixels.link(vertical, from.rect, to.rect) {
                    if !clear {
                        ambiguous.push(edges.len())
                    }
                    edges.push(if reverse {
                        [id(j), id(i)]
                    } else {
                        [id(i), id(j)]
                    });
                    break;
                }
                if to.boxed {
                    break;
                }
            }
        }
    }
    let mut uncertain = Vec::new();
    let nodes = regions
        .iter()
        .enumerate()
        .map(|(i, n)| {
            if n.confidence < 0.65 || n.name.encode_utf16().count() > 80 {
                uncertain.push(id(i))
            }
            let mut length = 0;
            let label = n
                .name
                .trim()
                .chars()
                .take_while(|ch| {
                    length += ch.len_utf16();
                    length <= 80
                })
                .collect::<String>();
            let mut node = json!({"id":id(i),"label":label});
            if label.ends_with(['?', '？']) {
                node["kind"] = "decision".into();
            }
            node
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"source":serde_json::to_string_pretty(&json!({"name":ui.tr("论文插图"),"nodes":nodes,"edges":edges})).unwrap(),
    "boxes":regions.iter().filter(|n|n.boxed).count(),"uncertain":uncertain.len(),"ambiguous":ambiguous.len(),"checkLabels":uncertain,"checkEdges":ambiguous,
    "regions":regions.iter().map(|n|n.rect).collect::<Vec<_>>(),"edges":edges.len(),"nodes":nodes.len()}),
    )
}
pub fn extract(image: &Raster, language: Language, ui: Language) -> Res<Value> {
    if image.width < 48 || image.height < 24 {
        return Err("选区过小，请重新框选。".into());
    }
    let labels = recognize(image, language)?;
    let pixels = Ink {
        data: image.gray()?,
        w: image.width,
        h: image.height,
    };
    trace(&pixels, labels, ui)
}

#[cfg(any(test, debug_assertions))]
pub fn example(format: &str, language: Language) -> Res<Vec<u8>> {
    let labels = match language.0 {
        "zh-CN" => ["样品采集", "数据分析", "实验结果"],
        "zh-Hant" => ["樣品採集", "資料分析", "實驗結果"],
        "ja" => ["試料採取", "データ解析", "実験結果"],
        "fr" => ["Entrée", "Analyse", "Résultat"],
        "de" => ["Probe", "Prüfung", "Ergebnis"],
        "es" => ["Muestra", "Análisis", "Resultado"],
        _ => ["Sample", "Analysis", "Result"],
    };
    let mut parts = vec![];
    for (i, label) in labels.into_iter().enumerate() {
        let x = 6 + i * 54;
        parts.push(json!({"id":format!("block{i}"),"kind":"rect","x":x,"y":12,"w":36,"h":18,"r":1.2,"fill":"#F2F6FC","stroke":"#2A5179","sw":0.5}));
        parts.push(json!({"id":format!("text{i}"),"kind":"text","x":x+18,"y":22.5,"anchor":"middle","size":4.8,"text":label,"fill":"#153755"}));
        if i < 2 {
            parts.push(json!({"id":format!("line{i}"),"kind":"path","d":format!("M{} 21 H{}",x+36,x+53),"stroke":"#1F3654","sw":0.65}));
            parts.push(json!({"id":format!("head{i}"),"kind":"path","d":format!("M{} 19 L{} 21 L{} 23 Z",x+49,x+53,x+49),"fill":"#1F3654"}));
        }
    }
    scidraw_rendering::render(&json!({"width":156,"height":42,"parts":parts}), format, 300)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unconnected_boxes_are_not_a_chain_and_reverse_arrows_keep_direction() {
        let mut ink = Ink {
            data: vec![255; 200 * 80],
            w: 200,
            h: 80,
        };
        let a = [0, 10, 28, 65];
        let b = [173, 10, 198, 65];
        assert_eq!(ink.link(false, a, b), None);
        for x in 28..174 {
            ink.data[40 * 200 + x] = 0;
        }
        assert_eq!(ink.link(false, a, b), Some((false, false)));
        for offset in 1..15 {
            for y in (40 - offset / 2)..=(40 + offset / 2) {
                ink.data[y * 200 + 28 + offset] = 0;
            }
        }
        assert_eq!(ink.link(false, a, b), Some((true, true)));
        let rotated = Ink {
            data: (0..200 * 80)
                .map(|i| ink.data[(i % 80) * 200 + i / 80])
                .collect(),
            w: 80,
            h: 200,
        };
        assert_eq!(
            rotated.link(true, [10, 0, 65, 28], [10, 173, 65, 198]),
            Some((true, true))
        );
    }
    #[test]
    #[cfg(target_os = "macos")]
    fn vision_can_select_supported_languages_without_changing_the_interface() {
        let codes = [
            "zh-Hans", "zh-Hant", "en-US", "fr-FR", "ja-JP", "de-DE", "es-ES",
        ];
        let available = NSArray::from_retained_slice(&codes.map(NSString::from_str));
        for (id, _) in crate::language::LANGUAGES {
            let chosen = recognition_languages(Language(id), &available).unwrap();
            assert_eq!(chosen.count(), if id == "en" { 1 } else { 2 });
            assert_eq!(chosen.lastObject().unwrap().to_string(), "en-US");
        }
        let limited = NSArray::from_retained_slice(&[NSString::from_str("en-GB")]);
        assert!(recognition_languages(Language("fr"), &limited).is_err());
    }
    #[test]
    #[cfg(windows)]
    fn chinese_flowchart_preserves_reviewable_labels_and_order() -> Res<()> {
        let language = Language("zh-CN");
        let data = example("pdf", language)?;
        for area in [scidraw_rendering::raster::FULL, [0.02, 0.04, 0.96, 0.92]] {
            let img = scidraw_rendering::raster::read(&data, 1, area, 2000)?;
            let result = extract(&img, language, language)?;
            let g: Value = serde_json::from_str(result["source"].as_str().unwrap()).unwrap();
            assert_eq!(g["edges"], json!([["n1", "n2"], ["n2", "n3"]]), "{g}");
            assert_eq!(g["nodes"][1]["label"], "数据分析", "{g}");
            assert_eq!(result["uncertain"], 3);
        }
        Ok(())
    }
    #[test]
    fn offline_text_on_a_printed_flowchart() {
        let data = example("pdf", Language("en")).unwrap();
        let img = scidraw_rendering::raster::read(&data, 1, [0., 0., 1., 1.], 1760).unwrap();
        #[cfg(target_os = "macos")]
        let language = Language("zh-CN");
        #[cfg(windows)]
        let language = Language("en");
        let result = extract(&img, language, Language("fr")).unwrap();
        assert_eq!(result["ambiguous"], 0);
        assert_eq!(result["nodes"], 3);
        assert_eq!(result["boxes"], 3);
        assert_eq!(result["edges"], 2);
        let source = result["source"].as_str().unwrap();
        let g: Value = serde_json::from_str(source).unwrap();
        assert_eq!(g["name"], Language("fr").tr("论文插图"));
        assert_eq!(g["edges"], json!([["n1", "n2"], ["n2", "n3"]]));
        let graph =
            crate::diagram::generate(source, "flow", crate::language::Language("zh-CN")).unwrap();
        assert_eq!(
            graph["pages"][0]["content"]["edges"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        for name in ["Sample", "Analysis", "Result"] {
            assert!(source.contains(name), "{name}");
        }
    }
}

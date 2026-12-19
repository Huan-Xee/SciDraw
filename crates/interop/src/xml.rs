//! Restricted, non-rendering XML reader shared by SVG and mxGraph.
//! Imported text never enters a browser or an external resource loader.
use crate::{Res, LIMIT};
use quick_xml::{
    events::{BytesStart, Event},
    Reader, XmlVersion,
};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Element {
    pub tag: String,
    pub attrs: BTreeMap<String, String>,
    pub children: Vec<Element>,
    pub text: String,
}
impl Element {
    pub fn attr(&self, k: &str) -> &str {
        self.attrs.get(k).map_or("", String::as_str)
    }
    pub fn child(&self, k: &str) -> Option<&Self> {
        self.children.iter().find(|c| c.tag == k)
    }
    fn push(&mut self, mut node: Self) {
        if matches!(self.tag.as_str(), "text" | "tspan" | "title") {
            // Only the outer text object is drawn. Do not keep a copy of
            // the same potentially large string at every nested tspan.
            let text = std::mem::take(&mut node.text);
            if self.text.is_empty() {
                self.text = text;
            } else {
                self.text.push_str(&text);
            }
        }
        self.children.push(node);
    }
}
fn element(start: &BytesStart<'_>) -> Res<Element> {
    let name = start.name();
    let tag = name.0.rsplit(':').next().unwrap_or_default();
    if tag.is_empty() || tag.len() > 128 {
        return Err("XML 元素名称无效".into());
    }
    if matches!(
        tag.to_ascii_lowercase().as_str(),
        "script"
            | "iframe"
            | "embed"
            | "applet"
            | "audio"
            | "video"
            | "foreignobject"
            | "animate"
            | "animatemotion"
            | "animatetransform"
            | "set"
    ) {
        return Err("不能导入含脚本、动态行为或嵌入网页的文件，请先转换为静态矢量图".into());
    }
    let mut attrs = BTreeMap::new();
    for field in start.attributes() {
        let field = field.map_err(|_| "XML 属性无效")?;
        let key = field.key.0;
        let local = key
            .rsplit(':')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if attrs.len() >= 96 || key.len() > 128 || field.value.contains('<') {
            return Err("XML 属性数量、名称或内容无效".into());
        }
        if local.starts_with("on") || matches!(local.as_str(), "src" | "srcset") {
            return Err("不能导入事件处理程序或外部资源".into());
        }
        let value = field
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|_| "XML 属性实体无效")?;
        if local == "href" && !value.starts_with('#') {
            return Err("仅支持指向当前 SVG 内部的引用".into());
        }
        if matches!(
            local.as_str(),
            "style" | "fill" | "stroke" | "filter" | "clip-path" | "mask"
        ) {
            for url in value.to_lowercase().split("url(").skip(1) {
                if !url.trim_start_matches([' ', '\'', '"']).starts_with('#') {
                    return Err("不能引用外部图片、样式或字体".into());
                }
            }
        }
        if value.len() > 128 * 1024 && !matches!(local.as_str(), "d" | "style" | "points") {
            return Err("XML 属性过长".into());
        }
        if attrs.insert(key.into(), value.into_owned()).is_some() {
            return Err("XML 属性重复".into());
        }
    }
    Ok(Element {
        tag: tag.into(),
        attrs,
        ..Element::default()
    })
}
pub fn parse(data: &[u8]) -> Res<Element> {
    if data.is_empty() || data.len() > LIMIT {
        return Err("文件为空或超过 8 MiB".into());
    }
    let raw = std::str::from_utf8(data)
        .map_err(|_| "文件应采用 UTF-8 编码")?
        .trim_start_matches('\u{feff}');
    if raw.bytes().any(|c| c < 32 && !c.is_ascii_whitespace()) {
        return Err("XML 内容无效".into());
    }
    let mut reader = Reader::from_str(raw);
    let mut stack = vec![Element::default()];
    let mut count = 0;
    loop {
        let event = reader
            .read_event()
            .map_err(|_| "XML 格式错误，请检查文件")?;
        if matches!(event, Event::Start(_) | Event::Empty(_)) {
            count += 1;
            if count > 30000 || stack.len() > 64 {
                return Err("XML 元素数量或嵌套深度超过限制".into());
            }
        }
        match event {
            Event::Start(t) => stack.push(element(&t)?),
            Event::Empty(t) => stack.last_mut().unwrap().push(element(&t)?),
            Event::End(_) => {
                if stack.len() < 2 {
                    return Err("XML 结束标记异常".into());
                }
                let node = stack.pop().unwrap();
                stack.last_mut().unwrap().push(node);
            }
            Event::Text(t) => stack.last_mut().unwrap().text.push_str(&t.xml10_content()),
            Event::CData(t) => stack.last_mut().unwrap().text.push_str(&t.xml10_content()),
            Event::GeneralRef(r) => {
                let value = quick_xml::escape::unescape(&format!("&{};", r.xml10_content()))
                    .map_err(|_| "未知的 XML 实体")?
                    .into_owned();
                stack.last_mut().unwrap().text.push_str(&value);
            }
            Event::DocType(_) | Event::PI(_) => {
                return Err("不能导入 XML 文档类型声明或处理指令".into())
            }
            Event::Eof => break,
            Event::Decl(_) | Event::Comment(_) => {}
        }
    }
    if stack.len() != 1 || !stack[0].text.trim().is_empty() || stack[0].children.len() != 1 {
        return Err("XML 没有唯一完整的根元素".into());
    }
    Ok(stack[0].children.pop().unwrap())
}

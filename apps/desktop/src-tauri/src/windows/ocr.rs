//! Windows OCR receives only the already-cropped, upright grayscale image.
use super::{Label, Language, Raster, Res};
use windows::{
    core::HSTRING,
    Globalization,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};

// A WinRT word can be just one Han character. Small differences in the
// top of each glyph must not change reading order within the same line.
pub(super) fn reading_order<T>(items: &mut [T], frame: impl Fn(&T) -> super::Frame) {
    items.sort_by_key(|item| frame(item)[1]);
    let mut rows = items;
    while let Some(first) = rows.first() {
        let [_, top, _, bottom] = frame(first);
        let edge = top + ((bottom - top) / 3).max(2);
        let count = rows.partition_point(|item| frame(item)[1] <= edge);
        let (row, rest) = rows.split_at_mut(count);
        row.sort_by_key(|item| frame(item)[0]);
        rows = rest;
    }
}

fn tag(language: Language) -> &'static str {
    match language.0 {
        "zh-Hant" => "zh-TW",
        "en" => "en-US",
        "de" => "de-DE",
        "fr" => "fr-FR",
        "ja" => "ja-JP",
        "es" => "es-ES",
        other => other,
    }
}

pub(crate) fn available() -> &'static [&'static str] {
    static INSTALLED: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    INSTALLED.get_or_init(|| {
        crate::language::LANGUAGES
            .into_iter()
            .filter_map(|(id, _)| {
                let lang =
                    Globalization::Language::CreateLanguage(&HSTRING::from(tag(Language(id))))
                        .ok()?;
                OcrEngine::IsLanguageSupported(&lang).ok()?.then_some(id)
            })
            .collect()
    })
}

pub(super) fn recognize(img: &Raster, language: Language) -> Res<Vec<Label>> {
    let bytes = img.gray()?;
    let tag = tag(language);
    let run = |bytes: &[u8], scale: usize| -> windows::core::Result<Vec<Label>> {
        let lang = Globalization::Language::CreateLanguage(&HSTRING::from(tag))?;
        let engine = OcrEngine::TryCreateFromLanguage(&lang)?;
        let writer = DataWriter::new()?;
        writer.WriteBytes(bytes)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Gray8,
            img.width.div_ceil(scale) as i32,
            img.height.div_ceil(scale) as i32,
        )?;
        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        let mut labels = Vec::new();
        for line in result.Lines()? {
            for word in line.Words()? {
                let r = word.BoundingRect()?;
                let text = word.Text()?.to_string();
                let rect = [
                    (r.X as usize * scale).min(img.width),
                    (r.Y as usize * scale).min(img.height),
                    ((r.X + r.Width).ceil() as usize * scale).min(img.width),
                    ((r.Y + r.Height).ceil() as usize * scale).min(img.height),
                ];
                if rect[0] < rect[2] && rect[1] < rect[3] && text.chars().any(char::is_alphanumeric)
                {
                    // WinRT supplies no confidence score. Keep the review flag.
                    labels.push(Label {
                        text,
                        rect,
                        confidence: 0.,
                    });
                }
            }
        }
        Ok(labels)
    };
    let error = |e| format!("本机识别不可用，请检查 Windows 的 {tag} OCR 语言包。{e}");
    let labels = run(&bytes, 1).map_err(error)?;
    if !labels.is_empty() || img.width.max(img.height) < 1024 {
        return Ok(labels);
    }
    // A large-font page can return no words even though a crop succeeds.
    // Try one half-resolution pass on the same pixels. Keep every returned
    // box in the original coordinate system for tracing and manual review.
    let mut half = Vec::with_capacity(img.width.div_ceil(2) * img.height.div_ceil(2));
    for y in (0..img.height).step_by(2) {
        let next = (y + 1).min(img.height - 1);
        for x in (0..img.width).step_by(2) {
            let right = (x + 1).min(img.width - 1);
            let at = |x: usize, y: usize| u16::from(bytes[y * img.width + x]);
            half.push(((at(x, y) + at(right, y) + at(x, next) + at(right, next) + 2) / 4) as u8);
        }
    }
    run(&half, 2).map_err(error)
}

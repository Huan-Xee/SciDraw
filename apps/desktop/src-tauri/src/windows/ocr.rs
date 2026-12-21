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

pub(super) fn recognize(img: &Raster, language: Language) -> Res<Vec<Label>> {
    let bytes = img.gray()?;
    let tag = match language.0 {
        "zh-Hant" => "zh-TW",
        "en" => "en-US",
        other => other,
    };
    let run = || -> windows::core::Result<Vec<Label>> {
        let lang = Globalization::Language::CreateLanguage(&HSTRING::from(tag))?;
        let engine = OcrEngine::TryCreateFromLanguage(&lang)?;
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bytes)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Gray8,
            img.width as i32,
            img.height as i32,
        )?;
        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        let mut labels = Vec::new();
        for line in result.Lines()? {
            for word in line.Words()? {
                let r = word.BoundingRect()?;
                let text = word.Text()?.to_string();
                let rect = [
                    r.X as usize,
                    r.Y as usize,
                    ((r.X + r.Width).ceil() as usize).min(img.width),
                    ((r.Y + r.Height).ceil() as usize).min(img.height),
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
    run().map_err(|e| format!("本机识别不可用，请检查 Windows 的 {tag} OCR 语言包。{e}"))
}

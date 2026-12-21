//! Decode only user-selected bytes. Crops and previews are re-encoded from
//! oriented pixels; no EXIF, file name or data outside a crop is forwarded.
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use std::io::Cursor;
type Response<T> = Result<T, String>;
pub const FULL: [f64; 4] = [0., 0., 1., 1.];

pub struct Raster {
    image: DynamicImage,
    pub width: usize,
    pub height: usize,
    pub source: [usize; 2],
    pub pages: usize,
}

pub fn valid_crop([x, y, w, h]: [f64; 4]) -> bool {
    x >= 0. && y >= 0. && w >= 0.001 && h >= 0.001 && x + w <= 1.0000001 && y + h <= 1.0000001
}

// Windows.Data.Pdf accepts a stream. Never give the renderer a path or
// send the original PDF to OCR. Page sizes are DIPs, document sizes points.
fn win<T>(result: windows::core::Result<T>) -> Response<T> {
    result.map_err(|_| "无法解码所选图片或 PDF，请检查格式和文件内容。".to_string())
}

fn open_pdf(bytes: &[u8]) -> Response<windows::Data::Pdf::PdfDocument> {
    use windows::{
        Data::Pdf::PdfDocument,
        Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
    };
    if bytes.len() > 32 << 20 || !bytes.starts_with(b"%PDF-") {
        return Err("请选择不超过 32 MiB 的 PDF 文件。".into());
    }
    let input = win(InMemoryRandomAccessStream::new())?;
    let writer = win(DataWriter::new())?;
    win(writer.WriteBytes(bytes))?;
    let data = win(writer.DetachBuffer())?;
    if win(win(input.WriteAsync(&data))?.join())? as usize != bytes.len() {
        return Err("无法读取 PDF。".into());
    }
    win(input.Seek(0))?;
    win(win(PdfDocument::LoadFromStreamAsync(&input))?.join())
}

/// Read page count without rasterizing a page or retaining the input stream.
pub fn pdf_page_count(bytes: &[u8]) -> Response<usize> {
    let doc = open_pdf(bytes)?;
    if win(doc.IsPasswordProtected())? {
        return Err("请先解锁 PDF，或粘贴方法部分。".into());
    }
    Ok(win(doc.PageCount())? as usize)
}

fn from_pdf(bytes: &[u8], number: usize, [x, y, w, h]: [f64; 4], limit: usize) -> Response<Raster> {
    use windows::{
        Data::Pdf::PdfPageRenderOptions,
        Foundation::Rect,
        Graphics::Imaging::BitmapEncoder,
        Storage::Streams::{Buffer, DataReader, InMemoryRandomAccessStream, InputStreamOptions},
    };
    let doc = open_pdf(bytes)?;
    let pages = win(doc.PageCount())? as usize;
    if !(1..=pages).contains(&number) {
        return Err("PDF 页码超出范围".into());
    }
    let page = win(doc.GetPage((number - 1) as u32))?;
    let size = win(page.Size())?;
    let (sw, sh) = (f64::from(size.Width), f64::from(size.Height));
    if ![sw, sh]
        .iter()
        .all(|v| (0.1..=100_000.).contains(&(v * 0.75)))
    {
        return Err("PDF 页面尺寸无效".into());
    }
    let opts = win(PdfPageRenderOptions::new())?;
    let scale = limit as f64 / (sw * w).max(sh * h);
    let width = (sw * w * scale).round().max(1.) as usize;
    let height = (sh * h * scale).round().max(1.) as usize;
    win(opts.SetSourceRect(Rect {
        X: (sw * x) as f32,
        Y: (sh * y) as f32,
        Width: (sw * w) as f32,
        Height: (sh * h) as f32,
    }))?;
    win(opts.SetDestinationWidth(width as u32))?;
    win(opts.SetDestinationHeight(height as u32))?;
    win(opts.SetBitmapEncoderId(win(BitmapEncoder::PngEncoderId())?))?;
    let output = win(InMemoryRandomAccessStream::new())?;
    win(win(page.RenderWithOptionsToStreamAsync(&output, &opts))?.join())?;
    win(page.Close())?;
    let len = win(output.Size())?;
    if !(1..=80 << 20).contains(&len) {
        return Err("图片超出解码预算。".into());
    }
    win(output.Seek(0))?;
    let buffer = win(Buffer::Create(len as u32))?;
    let data = win(win(output.ReadAsync(&buffer, len as u32, InputStreamOptions::None))?.join())?;
    let mut png = vec![0; len as usize];
    win(win(DataReader::FromBuffer(&data))?.ReadBytes(&mut png))?;
    let image = image::load_from_memory_with_format(&png, ImageFormat::Png)
        .map_err(|_| "无法读取所选 PDF 页")?;
    if image.width() as usize != width || image.height() as usize != height {
        return Err("PDF 页面尺寸无效".into());
    }
    Ok(Raster {
        image,
        width,
        height,
        pages,
        source: [(sw * 0.75).round() as usize, (sh * 0.75).round() as usize],
    })
}

pub fn read(bytes: &[u8], page: usize, crop: [f64; 4], max_size: usize) -> Response<Raster> {
    if bytes.is_empty() || bytes.len() > 32 << 20 {
        return Err("请选择不超过 32 MiB 的图片或 PDF 文件。".into());
    }
    if !valid_crop(crop) || !(1..=4096).contains(&max_size) {
        return Err("请在图片内框选区域。".into());
    }
    if bytes.starts_with(b"%PDF-") {
        return from_pdf(bytes, page, crop, max_size);
    }
    if page != 1 {
        return Err("图片页码超出范围".into());
    }
    let bad = |_| "无法解码所选图片。请使用 PNG、JPEG、TIFF 或 WebP。".to_owned();
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(65535);
    limits.max_image_height = Some(65535);
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(bad)?;
    let (width, height) = decoder.dimensions();
    if width == 0
        || height == 0
        || u64::from(width) * u64::from(height) > 120_000_000
        || decoder.total_bytes() > 256 << 20
    {
        return Err("图片超出解码预算。".into());
    }
    let orientation = decoder.orientation().map_err(bad)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(bad)?;
    image.apply_orientation(orientation);
    let source = [image.width() as usize, image.height() as usize];
    let [x, y, w, h] = crop;
    let interval = |pos: f64, len: f64, total: u32| {
        let begin = ((pos * f64::from(total)).floor() as u32).min(total - 1);
        let end = (((pos + len) * f64::from(total)).ceil() as u32).clamp(begin + 1, total);
        (begin, end - begin)
    };
    if crop != FULL {
        let (left, width) = interval(x, w, image.width());
        let (top, height) = interval(y, h, image.height());
        image = image.crop_imm(left, top, width, height);
    }
    let max = max_size as u32;
    if image.width().max(image.height()) > max {
        image = image.resize(max, max, image::imageops::FilterType::Lanczos3);
    }
    Ok(Raster {
        width: image.width() as usize,
        height: image.height() as usize,
        image,
        source,
        pages: 1,
    })
}
impl Raster {
    pub fn gray(&self) -> Response<Vec<u8>> {
        let gray = self.image.to_luma_alpha8();
        let mut out = Vec::with_capacity(self.width * self.height);
        for p in gray.pixels() {
            let [v, alpha] = p.0;
            out.push((255 - ((255 - u16::from(v)) * u16::from(alpha) + 127) / 255) as u8);
        }
        Ok(out)
    }
    pub fn png(&self) -> Response<Vec<u8>> {
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(self.image.to_rgba8())
            .write_to(&mut out, ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    }
    pub fn jpeg(&self) -> Response<Vec<u8>> {
        let mut out = Vec::new();
        let mut opaque = image::RgbaImage::from_pixel(
            self.width as u32,
            self.height as u32,
            image::Rgba([255; 4]),
        );
        image::imageops::overlay(&mut opaque, &self.image, 0, 0);
        let rgb = DynamicImage::ImageRgba8(opaque).into_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 94)
            .encode_image(&rgb)
            .map_err(|e| e.to_string())?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pdf_crop_uses_top_left_and_reports_original_points() -> Response<()> {
        let scene = serde_json::json!({"width":50.8,"height":25.4,"parts":[
            {"id":"ink","kind":"rect","x":26,"y":1,"w":24,"h":10,"fill":"#000000"}
        ]});
        let data = crate::render(&scene, "pdf", 300)?;
        let right = read(&data, 1, [0.5, 0., 0.5, 0.5], 200)?;
        assert_eq!((right.pages, right.source), (1, [144, 72]));
        assert_eq!((right.width, right.height), (200, 100));
        assert!(right.gray()?[50 * 200 + 100] < 10);
        let left = read(&data, 1, [0., 0., 0.5, 1.], 200)?;
        assert!(left.gray()?.iter().all(|&v| v > 245));
        assert!(read(&data, 0, FULL, 128).is_err());
        assert!(read(&data, 2, FULL, 128).is_err());
        assert!(read(b"%PDF-1.7 broken", 1, FULL, 128).is_err());
        Ok(())
    }
    #[test]
    fn crop_excludes_unselected_pixels_and_keeps_source_dimensions() {
        let mut pixels = image::RgbaImage::from_pixel(8, 4, image::Rgba([0, 0, 255, 255]));
        pixels.put_pixel(1, 1, image::Rgba([255, 0, 0, 255]));
        let mut bytes = Cursor::new(Vec::new());
        pixels.write_to(&mut bytes, ImageFormat::Png).unwrap();
        let data = bytes.into_inner();
        let crop = read(&data, 1, [0.5, 0., 0.5, 1.], 4096).unwrap();
        assert_eq!(crop.source, [8, 4]);
        assert_eq!((crop.width, crop.height), (4, 4));
        let decoded = image::load_from_memory(&crop.png().unwrap())
            .unwrap()
            .into_rgba8();
        assert!(decoded.pixels().all(|p| p.0 == [0, 0, 255, 255]));
        assert!(read(&data, 2, FULL, 4096).is_err());
        assert!(read(&data, 1, [0.5, 0., 0.6, 1.], 4096).is_err());
        assert!(read(&data, 1, [f64::NAN, 0., 0.5, 1.], 4096).is_err());
    }
}

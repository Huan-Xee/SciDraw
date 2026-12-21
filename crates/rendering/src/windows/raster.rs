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

pub fn read(bytes: &[u8], page: usize, crop: [f64; 4], max_size: usize) -> Response<Raster> {
    if bytes.is_empty() || bytes.len() > 32 << 20 || page != 1 {
        return Err("请选择不超过 32 MiB 的单页图片。".into());
    }
    if !valid_crop(crop) || !(1..=4096).contains(&max_size) {
        return Err("请在图片内框选区域。".into());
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

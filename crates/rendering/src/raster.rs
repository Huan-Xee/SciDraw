//! Bounded, upright raster input for figure recognition and photographs.
//! The public interface exposes only encoded pixels, never a file path or a
//! pointer. Re-encoding a crop via a fresh bitmap drops metadata and hidden
//! pixels, which must not accompany an image sent to a local vision model.
use crate::{ffi::*, Failure, Result};
use core_foundation_sys::{
    base::CFGetTypeID,
    data::CFDataCreate,
    dictionary::CFDictionaryGetValue,
    number::{
        kCFBooleanFalse, kCFBooleanTrue, kCFNumberFloat64Type, CFNumberCreate, CFNumberGetTypeID,
        CFNumberGetValue,
    },
};
use std::ptr::{null, null_mut};
type Response<T> = std::result::Result<T, String>;
pub const FULL: [f64; 4] = [0., 0., 1., 1.];
pub struct Raster {
    image: Owned,
    pub width: usize,
    pub height: usize,
    /// In original pixels, before any thumbnailing. PDF pages use points.
    pub source: [usize; 2],
    pub pages: usize,
}
pub fn valid_crop([x, y, w, h]: [f64; 4]) -> bool {
    x >= 0. && y >= 0. && w >= 0.001 && h >= 0.001 && x + w <= 1.0000001 && y + h <= 1.0000001
}
fn scaled(w: f64, h: f64, max: usize, upscale: bool) -> (usize, usize) {
    let mut factor = max as f64 / w.max(h);
    if !upscale {
        factor = factor.min(1.)
    }
    (
        (w * factor).round().max(1.) as usize,
        (h * factor).round().max(1.) as usize,
    )
}
fn surface(w: usize, h: usize) -> Result<Owned> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return Err(Failure::limit("图片尺寸无效或超过 4096 像素"));
    }
    // SAFETY: both extents and the row stride are bounded. Quartz owns the pixels.
    unsafe {
        let space = Owned::take(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))?;
        Owned::take(CGBitmapContextCreate(
            null_mut(),
            w,
            h,
            8,
            w * 4,
            space.ptr(),
            1,
        ))
    }
}
fn property(dict: &Owned, key: Ref) -> Option<usize> {
    // SAFETY: borrowed value lives for the lifetime of the input dictionary.
    unsafe {
        let raw = CFDictionaryGetValue(dict.ptr().cast(), key);
        let mut n = 0f64;
        if raw.is_null()
            || CFGetTypeID(raw) != CFNumberGetTypeID()
            || !CFNumberGetValue(
                raw.cast(),
                kCFNumberFloat64Type,
                (&mut n as *mut f64).cast(),
            )
        {
            return None;
        }
        (n > 0. && n.is_finite()).then_some(n as usize)
    }
}
fn from_pdf(data: &Owned, number: usize, [x, y, cw, ch]: [f64; 4], limit: usize) -> Result<Raster> {
    // SAFETY: the document owns the borrowed page, and the provider retains
    // an immutable CFData. The destination clipping rectangle is the crop.
    unsafe {
        let provider = Owned::take(CGDataProviderCreateWithCFData(data.ptr()))?;
        let doc = Owned::take(CGPDFDocumentCreateWithProvider(provider.ptr()))?;
        if !CGPDFDocumentIsUnlocked(doc.ptr()) {
            return Err(Failure::invalid("请先解锁 PDF 文件"));
        }
        let pages = CGPDFDocumentGetNumberOfPages(doc.ptr());
        if number == 0 || number > pages {
            return Err(Failure::invalid("PDF 页码超出范围"));
        }
        let page = CGPDFDocumentGetPage(doc.ptr(), number);
        if page.is_null() {
            return Err(Failure::invalid("无法读取所选 PDF 页"));
        }
        const CROP_BOX: i32 = 1;
        let rect = CGPDFPageGetBoxRect(page, CROP_BOX);
        let (mut w, mut h) = (rect.w, rect.h);
        if ![w, h].iter().all(|v| (0.1..=100_000.).contains(v)) {
            return Err(Failure::invalid("PDF 页面尺寸无效"));
        }
        if CGPDFPageGetRotationAngle(page).rem_euclid(180) == 90 {
            std::mem::swap(&mut w, &mut h)
        }
        let (width, height) = scaled(w * cw, h * ch, limit, true);
        let canvas = surface(width, height)?;
        let c = canvas.ptr();
        CGContextSetGrayFillColor(c, 1., 1.);
        CGContextFillRect(c, Rect::new(0., 0., width as f64, height as f64));
        let (fw, fh) = (width as f64 / cw, height as f64 / ch);
        // CGPDFPageGetDrawingTransform only scales down. Apply the requested
        // pixel density ourselves before mapping the rotated crop box 1:1.
        CGContextTranslateCTM(c, -x * fw, -(1. - y - ch) * fh);
        CGContextScaleCTM(c, fw / w, fh / h);
        let dest = Rect::new(0., 0., w, h);
        CGContextConcatCTM(
            c,
            CGPDFPageGetDrawingTransform(page, CROP_BOX, dest, 0, false),
        );
        CGContextDrawPDFPage(c, page);
        Ok(Raster {
            image: Owned::take(CGBitmapContextCreateImage(c))?,
            width,
            height,
            source: [w.round() as usize, h.round() as usize],
            pages,
        })
    }
}
fn from_image(
    data: &Owned,
    number: usize,
    [x, y, cw, ch]: [f64; 4],
    limit: usize,
) -> Result<Raster> {
    // SAFETY: ImageIO validates the source and supplies an EXIF-oriented
    // thumbnail. All copy/create results are released by Owned, including on errors.
    unsafe {
        let no_cache = Owned::dict([(kCGImageSourceShouldCache, kCFBooleanFalse.cast())])?;
        let src = Owned::take(CGImageSourceCreateWithData(data.ptr(), no_cache.ptr()))?;
        let pages = CGImageSourceGetCount(src.ptr());
        if number == 0 || number > pages {
            return Err(Failure::invalid("图片页码超出范围"));
        }
        let props = Owned::take(CGImageSourceCopyPropertiesAtIndex(
            src.ptr(),
            number - 1,
            null(),
        ))?;
        let mut ow = property(&props, kCGImagePropertyPixelWidth).unwrap_or(0);
        let mut oh = property(&props, kCGImagePropertyPixelHeight).unwrap_or(0);
        if ow == 0 || oh == 0 || ow > 65535 || oh > 65535 || ow * oh > 120_000_000 {
            return Err(Failure::limit("无法识别图片尺寸或原图超过 1.2 亿像素"));
        }
        if matches!(property(&props, kCGImagePropertyOrientation), Some(5..=8)) {
            std::mem::swap(&mut ow, &mut oh)
        }
        let fraction = (cw * ow as f64).max(ch * oh as f64) / ow.max(oh) as f64;
        let max = ((limit as f64 / fraction).ceil() as usize)
            .min(ow.max(oh))
            .min(4096);
        let size = Owned::number(max as i64)?;
        let options = Owned::dict([
            (
                kCGImageSourceCreateThumbnailFromImageAlways,
                kCFBooleanTrue.cast(),
            ),
            (
                kCGImageSourceCreateThumbnailWithTransform,
                kCFBooleanTrue.cast(),
            ),
            (kCGImageSourceThumbnailMaxPixelSize, size.ptr()),
        ])?;
        let raw = Owned::take(CGImageSourceCreateThumbnailAtIndex(
            src.ptr(),
            number - 1,
            options.ptr(),
        ))?;
        let (w, h) = (
            CGImageGetWidth(raw.ptr()) as f64,
            CGImageGetHeight(raw.ptr()) as f64,
        );
        let left = (x * w).round();
        let top = (y * h).round();
        let right = ((x + cw) * w).round().min(w);
        let bottom = ((y + ch) * h).round().min(h);
        if right <= left || bottom <= top {
            return Err(Failure::invalid("请扩大图片选区"));
        }
        let crop = Owned::take(CGImageCreateWithImageInRect(
            raw.ptr(),
            Rect::new(left, top, right - left, bottom - top),
        ))?;
        let (width, height) = scaled(right - left, bottom - top, limit, false);
        let canvas = surface(width, height)?;
        let dest = Rect::new(0., 0., width as f64, height as f64);
        CGContextClearRect(canvas.ptr(), dest);
        CGContextDrawImage(canvas.ptr(), dest, crop.ptr());
        Ok(Raster {
            image: Owned::take(CGBitmapContextCreateImage(canvas.ptr()))?,
            width,
            height,
            source: [ow, oh],
            pages,
        })
    }
}
pub fn read(bytes: &[u8], page: usize, crop: [f64; 4], max_size: usize) -> Response<Raster> {
    if bytes.is_empty() || bytes.len() > 32 * 1024 * 1024 {
        return Err("请选择不超过 32 MiB 的图片或 PDF 文件。".into());
    }
    if !valid_crop(crop) || !(1..=4096).contains(&max_size) {
        return Err("请在图片内框选区域。".into());
    }
    // SAFETY: the CFData copies the bounded, borrowed Rust slice.
    let data =
        unsafe { Owned::take(CFDataCreate(null(), bytes.as_ptr(), bytes.len() as isize).cast()) }
            .map_err(|_| "无法打开图片。")?;
    let result = if bytes.starts_with(b"%PDF-") {
        from_pdf(&data, page, crop, max_size)
    } else {
        from_image(&data, page, crop, max_size)
    };
    result.map_err(|err| {
        if err.code == "EXPORT_FAILED" {
            "无法解码所选图片或 PDF，请检查格式和文件内容。".to_string()
        } else {
            err.describe()
        }
    })
}

impl Raster {
    fn encode(&self, jpeg: bool) -> Result<Vec<u8>> {
        let target = Output::new()?;
        let format = Owned::string(if jpeg { "public.jpeg" } else { "public.png" })?;
        // SAFETY: only newly rendered pixels reach ImageIO. The sink lives
        // through finalization. JPEG is flattened onto white, preserving contrast.
        unsafe {
            let out = Owned::take(CGImageDestinationCreateWithData(
                target.ptr(),
                format.ptr(),
                1,
                null(),
            ))?;
            if jpeg {
                let canvas = surface(self.width, self.height)?;
                let dest = Rect::new(0., 0., self.width as f64, self.height as f64);
                CGContextSetGrayFillColor(canvas.ptr(), 1., 1.);
                CGContextFillRect(canvas.ptr(), dest);
                CGContextDrawImage(canvas.ptr(), dest, self.image.ptr());
                let flat = Owned::take(CGBitmapContextCreateImage(canvas.ptr()))?;
                let quality = 0.94f64;
                let value = Owned::take(
                    CFNumberCreate(
                        null(),
                        kCFNumberFloat64Type,
                        (&quality as *const f64).cast(),
                    )
                    .cast(),
                )?;
                let params =
                    Owned::dict([(kCGImageDestinationLossyCompressionQuality, value.ptr())])?;
                CGImageDestinationAddImage(out.ptr(), flat.ptr(), params.ptr());
            } else {
                CGImageDestinationAddImage(out.ptr(), self.image.ptr(), null());
            }
            if !CGImageDestinationFinalize(out.ptr()) {
                return Err(Failure::invalid("图片编码失败"));
            }
        }
        target.bytes()
    }
    pub fn png(&self) -> Response<Vec<u8>> {
        self.encode(false).map_err(|err| err.describe())
    }
    pub fn jpeg(&self) -> Response<Vec<u8>> {
        self.encode(true).map_err(|err| err.describe())
    }
    pub fn gray(&self) -> Response<Vec<u8>> {
        let mut pixels = vec![0u8; self.width * self.height * 4];
        // SAFETY: the RGBA buffer is fixed in size, fully covers the checked
        // canvas and is not read, resized or dropped until the context is released.
        unsafe {
            let space = Owned::take(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))
                .map_err(|err| err.describe())?;
            let ctx = Owned::take(CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                self.width,
                self.height,
                8,
                self.width * 4,
                space.ptr(),
                1,
            ))
            .map_err(|err| err.describe())?;
            let dest = Rect::new(0., 0., self.width as f64, self.height as f64);
            CGContextSetGrayFillColor(ctx.ptr(), 1., 1.);
            CGContextFillRect(ctx.ptr(), dest);
            CGContextDrawImage(ctx.ptr(), dest, self.image.ptr());
        }
        Ok(pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| ((54 * p[0] as u32 + 183 * p[1] as u32 + 19 * p[2] as u32) >> 8) as u8)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn crops_use_top_left_coordinates_and_survive_reencoding() {
        let s = json!({"width":40,"height":20,"parts":[
            {"id":"mark","kind":"rect","x":1,"y":1,"w":18,"h":8,"fill":"#000000"}]});
        for format in ["png", "pdf"] {
            let source = crate::render(&s, format, 300).unwrap();
            let all = read(&source, 1, FULL, 400).unwrap();
            assert_eq!((all.width, all.height), (400, 200));
            assert!(read(&source, 2, FULL, 400).is_err());
            let a = read(&source, 1, [0., 0., 0.5, 0.5], 200).unwrap();
            let b = read(&source, 1, [0., 0.5, 0.5, 0.5], 200).unwrap();
            for bytes in [a.png().unwrap(), a.jpeg().unwrap()] {
                let r = read(&bytes, 1, FULL, 200).unwrap();
                assert!(
                    r.gray().unwrap()[(r.height / 2) * r.width + r.width / 2] < 10,
                    "{format}"
                );
            }
            assert!(b.gray().unwrap().iter().all(|v| *v >= 250), "{format}");
        }
    }
    #[test]
    fn rejects_broken_inputs_and_invalid_bounds() {
        for data in [b"".as_slice(), b"%PDF-1.7 no page", b"plain text"] {
            assert!(read(data, 1, FULL, 320).is_err())
        }
        for crop in [
            [0., 0., 0., 1.],
            [-1., 0., 1., 1.],
            [0.2, 0.3, 1., 1.],
            [0., 0., f64::NAN, 0.2],
        ] {
            assert!(!valid_crop(crop));
        }
    }
}

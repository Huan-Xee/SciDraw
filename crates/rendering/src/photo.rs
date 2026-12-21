//! A scene owns each decoded source once. The same normalized crop rectangle
//! drives vector overlays in the editor, SVG viewBoxes and Quartz clipping.
#[cfg(target_os = "macos")]
use crate::ffi::*;
use crate::{bounds::Rect, coord, number, raster, Budget, Failure, Result, LIMIT};
#[cfg(target_os = "macos")]
use core_foundation_sys::data::CFDataCreate;
use serde_json::Value;
#[cfg(target_os = "macos")]
use std::ptr::null;
use std::rc::Rc;

pub struct Asset {
    pub key: String,
    pub data: String,
    #[cfg(target_os = "macos")]
    pub raw: Owned,
    size: [usize; 2],
}
pub struct Photo {
    pub asset: Rc<Asset>,
    pub frame: Rect,
    pub crop: [f64; 4],
}
impl Photo {
    pub fn parse(fields: &Value, budget: &mut Budget) -> Result<Self> {
        let key = fields["key"]
            .as_str()
            .ok_or_else(|| Failure::invalid("照片标识缺失"))?;
        let frame = Rect::new(
            coord(fields, "x")?,
            coord(fields, "y")?,
            number(&fields["w"], "w", 1e-6, LIMIT)?,
            number(&fields["h"], "h", 1e-6, LIMIT)?,
        );
        let crop = serde_json::from_value(fields["crop"].clone())
            .map_err(|_| Failure::invalid("照片选区无效"))?;
        if !raster::valid_crop(crop) {
            return Err(Failure::invalid("照片选区超出原图"));
        }
        if let Some(asset) = budget.images.get(key) {
            if fields
                .get("data")
                .is_some_and(|s| s.as_str() != Some(&asset.data))
                || fields["pixels"][0] != asset.size[0]
                || fields["pixels"][1] != asset.size[1]
            {
                return Err(Failure::invalid("同一照片的不同引用不一致"));
            }
            return Ok(Self {
                asset: asset.clone(),
                frame,
                crop,
            });
        }
        let bytes =
            scidraw_archive::photo::bytes(&fields["data"], fields).map_err(Failure::invalid)?;
        budget.image_bytes = budget
            .image_bytes
            .checked_sub(bytes.len())
            .ok_or_else(|| Failure::limit("照片超出容量限制"))?;
        // SAFETY: CFData copies the checked PNG. The CGImage owns its backing
        // bytes. ImageIO can defer decoding large sources until raster output.
        #[cfg(target_os = "macos")]
        let (raw, size) = unsafe {
            let data =
                Owned::take(CFDataCreate(null(), bytes.as_ptr(), bytes.len() as isize).cast())?;
            let source = Owned::take(CGImageSourceCreateWithData(data.ptr(), null()))?;
            let raw = Owned::take(CGImageSourceCreateImageAtIndex(source.ptr(), 0, null()))?;
            let size = [CGImageGetWidth(raw.ptr()), CGImageGetHeight(raw.ptr())];
            (raw, size)
        };
        #[cfg(windows)]
        let size = crate::windows::raster_size(&bytes)?;
        if fields["pixels"][0] != size[0] || fields["pixels"][1] != size[1] {
            return Err(Failure::invalid("照片解码尺寸不一致"));
        }
        let asset = Rc::new(Asset {
            key: key.into(),
            data: fields["data"].as_str().unwrap().into(),
            #[cfg(target_os = "macos")]
            raw,
            size,
        });
        budget.images.insert(key.into(), asset.clone());
        Ok(Self { asset, frame, crop })
    }
    pub fn ppi(&self, ratio: f64) -> f64 {
        let x = self.asset.size[0] as f64 * self.crop[2] / self.frame.w;
        let y = self.asset.size[1] as f64 * self.crop[3] / self.frame.h;
        x.min(y) * 25.4 / ratio
    }
    // SAFETY: the caller provides a live context with a saved graphics
    // state. Quartz image coordinates point up while board coordinates point down.
    #[cfg(target_os = "macos")]
    pub unsafe fn draw(&self, c: Ref) {
        let [x, y, w, h] = self.crop;
        let r = self.frame;
        let (width, height) = (r.w / w, r.h / h);
        CGContextClipToRect(c, r);
        CGContextTranslateCTM(c, r.origin.x - x * width, r.origin.y + (1. - y) * height);
        CGContextScaleCTM(c, 1., -1.);
        CGContextDrawImage(c, Rect::new(0., 0., width, height), self.asset.raw.ptr());
    }
}

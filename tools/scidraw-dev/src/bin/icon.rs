//! Render the SciDraw mark at each native icon size using macOS Quartz.
use objc2::AnyThread;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    kCGColorSpaceSRGB, CGBitmapContextCreate, CGBitmapContextCreateImage, CGColor, CGColorSpace,
    CGContext as C, CGGradient, CGGradientDrawingOptions as Extent, CGImageAlphaInfo, CGLineCap,
    CGLineJoin,
};
use objc2_foundation::NSDictionary;
use scidraw_dev::write_atomic;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    ptr,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn rgba(rgb: u32, alpha: f64) -> [f64; 4] {
    let channel = |n| f64::from((rgb >> n) & 0xff_u32) / 255.;
    [channel(16), channel(8), channel(0), alpha]
}

fn ink(rgb: u32, alpha: f64) -> CFRetained<CGColor> {
    let [r, g, b, a] = rgba(rgb, alpha);
    CGColor::new_srgb(r, g, b, a)
}

// All geometry is in a 1024-unit square with a top-left origin.
fn tile(c: Option<&C>, lo: f64) {
    let hi = 1024. - lo;
    let (r, k) = (242., 64.);
    C::move_to_point(c, lo + r, lo);
    C::add_line_to_point(c, hi - r, lo);
    C::add_curve_to_point(c, hi - k, lo, hi, lo + k, hi, lo + r);
    C::add_line_to_point(c, hi, hi - r);
    C::add_curve_to_point(c, hi, hi - k, hi - k, hi, hi - r, hi);
    C::add_line_to_point(c, lo + r, hi);
    C::add_curve_to_point(c, lo + k, hi, lo, hi - k, lo, hi - r);
    C::add_line_to_point(c, lo, lo + r);
    C::add_curve_to_point(c, lo, lo + k, lo + k, lo, lo + r, lo);
    C::close_path(c);
}

fn sheet(c: Option<&C>, y: f64) {
    C::move_to_point(c, 470., y - 151.);
    C::add_quad_curve_to_point(c, 512., y - 173., 554., y - 151.);
    C::add_line_to_point(c, 803., y - 25.);
    C::add_quad_curve_to_point(c, 851., y, 803., y + 25.);
    C::add_line_to_point(c, 554., y + 151.);
    C::add_quad_curve_to_point(c, 512., y + 173., 470., y + 151.);
    C::add_line_to_point(c, 221., y + 25.);
    C::add_quad_curve_to_point(c, 173., y, 221., y - 25.);
    C::close_path(c);
}

fn artwork(pixels: usize) -> Result<Vec<u8>> {
    let scale = pixels as f64 / 1024.;
    let small = pixels < 64;
    // SAFETY: kCGColorSpaceSRGB is a constant from the linked framework.
    // Passing a null buffer lets Quartz allocate and own the RGBA storage.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).ok_or("no sRGB")?;
    let bitmap = unsafe {
        CGBitmapContextCreate(
            ptr::null_mut(),
            pixels,
            pixels,
            8,
            0,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .ok_or("icon allocation failed")?;
    let c = Some(&*bitmap);
    C::translate_ctm(c, 0., pixels as f64);
    C::scale_ctm(c, scale, -scale);
    C::set_line_join(c, CGLineJoin::Round);
    C::set_line_cap(c, CGLineCap::Round);

    let gradient = |colors: &[u32], a: CGPoint, b: CGPoint| -> Result<()> {
        let components: Vec<_> = colors.iter().flat_map(|&rgb| rgba(rgb, 1.)).collect();
        // SAFETY: four consecutive sRGB+alpha components for every stop,
        // passed to the copying constructor with evenly spaced locations.
        let ramp = unsafe {
            CGGradient::with_color_components(
                Some(&space),
                components.as_ptr(),
                ptr::null(),
                colors.len(),
            )
        }
        .ok_or("gradient creation failed")?;
        C::save_g_state(c);
        C::clip(c);
        C::draw_linear_gradient(
            c,
            Some(&ramp),
            a,
            b,
            Extent::DrawsBeforeStartLocation | Extent::DrawsAfterEndLocation,
        );
        C::restore_g_state(c);
        Ok(())
    };
    let outline = |color: &CGColor, width| {
        C::set_stroke_color_with_color(c, Some(color));
        C::set_line_width(c, width);
        C::stroke_path(c);
    };
    let shadow = |offset: f64, blur: f64, color: &CGColor| {
        C::set_shadow_with_color(
            c,
            CGSize::new(0., -offset * scale),
            blur * scale,
            Some(color),
        );
    };
    let elevation = |offset, blur, color: &CGColor, base| {
        C::save_g_state(c);
        shadow(offset, blur, color);
        C::set_fill_color_with_color(c, Some(&ink(base, 1.)));
        C::fill_path(c);
        C::restore_g_state(c);
    };
    tile(c, 100.);
    elevation(16., 26., &ink(0x10244F, 0.28), 0xF8FBFF);
    tile(c, 100.);
    elevation(3., 5., &ink(0x152856, 0.15), 0xF8FBFF);
    tile(c, 100.);
    gradient(
        &[0xffffff, 0xF6FAFF, 0xD1E2FF],
        CGPoint::new(402., 122.),
        CGPoint::new(624., 981.),
    )?;
    tile(c, 104.);
    outline(&ink(0xffffff, 0.84), 6.);

    let layer = |y, colors: &[u32; 3], sides: &[u32; 5], depth| -> Result<()> {
        sheet(c, y + depth);
        elevation(22., 40., &ink(0x183A91, 0.31), sides[0]);
        sheet(c, y + depth);
        C::add_rect(
            c,
            CGRect::new(CGPoint::new(197., y), CGSize::new(630., depth)),
        );
        gradient(sides, CGPoint::new(197., y), CGPoint::new(827., y))?;
        sheet(c, y);
        gradient(
            colors,
            CGPoint::new(340., y - 155.),
            CGPoint::new(655., y + 167.),
        )?;
        sheet(c, y);
        outline(
            &ink(0xF7FDFF, if small { 0.9 } else { 0.68 }),
            if small { 16. } else { 5. },
        );
        Ok(())
    };
    layer(
        646.,
        &[0x496CFF, 0x413FD5, 0x29209D],
        &[0x3936AB, 0x26209B, 0x4646CB, 0x211A93, 0x1B1479],
        22.,
    )?;
    layer(
        508.,
        &[0x4CACFF, 0x326CFF, 0x2C45E1],
        &[0x2763E3, 0x2142DC, 0x416BFF, 0x182FCC, 0x151FAD],
        20.,
    )?;
    layer(
        370.,
        &[0x52CEFF, 0x1789FA, 0x234FDF],
        &[0x237BEE, 0x2154DB, 0x3B83FF, 0x214BD0, 0x1631A8],
        17.,
    )?;

    let nodes = [(351., 398.), (465., 332.), (560., 408.), (675., 342.)];
    let r = if small { 42. } else { 32. };
    shadow(5., 9., &ink(0x073EA6, 0.38));
    // SAFETY: no auxiliary dictionary, layer balanced below.
    unsafe {
        C::begin_transparency_layer(c, None);
    }
    C::move_to_point(c, nodes[0].0, nodes[0].1);
    for &(x, y) in &nodes[1..] {
        C::add_line_to_point(c, x, y);
    }
    let white = ink(0xffffff, 1.);
    outline(&white, if small { 34. } else { 22. });
    C::set_fill_color_with_color(c, Some(&white));
    for (x, y) in nodes {
        C::fill_ellipse_in_rect(
            c,
            CGRect::new(CGPoint::new(x - r, y - r), CGSize::new(2. * r, 2. * r)),
        );
    }
    C::end_transparency_layer(c);

    let image = CGBitmapContextCreateImage(c).ok_or("icon image creation failed")?;
    let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
    // SAFETY: NSBitmapImageRep accepts an empty properties dictionary for PNG.
    let png = unsafe {
        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("icon encoding failed")?;
    Ok(png.to_vec())
}

fn generate(root: &Path, tmp: &Path) -> Result<()> {
    let icons = tmp.join("SciDraw.iconset");
    fs::create_dir(&icons)?;
    for size in [16, 32, 128, 256, 512] {
        for (factor, suffix) in [(1, ""), (2, "@2x")] {
            let name = format!("icon_{size}x{size}{suffix}.png");
            fs::write(icons.join(name), artwork(size * factor)?)?;
        }
    }
    let icns = tmp.join("SciDraw.icns");
    if !Command::new("/usr/bin/iconutil")
        .args(["--convert", "icns", "--output"])
        .arg(&icns)
        .arg(&icons)
        .status()?
        .success()
    {
        return Err("iconutil failed".into());
    }
    for (source, target) in [
        (&icns, "resources/SciDraw.icns"),
        (&icns, "apps/desktop/src-tauri/icons/SciDraw.icns"),
        (&icons.join("icon_256x256.png"), "docs/icon.png"),
    ] {
        let output = root.join(target);
        fs::create_dir_all(output.parent().unwrap())?;
        write_atomic(&output, &fs::read(source)?)?;
        println!("{}", output.display());
    }
    Ok(())
}

fn main() -> Result<()> {
    let root = PathBuf::from(env::args_os().nth(1).ok_or("usage: icon OUTPUT_ROOT")?);
    let tmp = env::temp_dir().join(format!("scidraw-icon-{}", std::process::id()));
    fs::create_dir(&tmp)?;
    let result = generate(&root, &tmp);
    fs::remove_dir_all(tmp)?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_and_large_marks_use_requested_bitmap_size() {
        for dimension in [16, 256] {
            let png = artwork(dimension).unwrap();
            assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
            let expected = (dimension as u32).to_be_bytes();
            assert_eq!(&png[16..20], &expected);
            assert_eq!(&png[20..24], &expected);
        }
    }
}

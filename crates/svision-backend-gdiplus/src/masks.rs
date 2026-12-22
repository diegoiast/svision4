//! Text from glyph masks, for the cosmic-text option: the text system lays
//! the text out and gives each glyph's coverage; the coverage is composed
//! into one premultiplied image, which GDI+ draws (so its world transform,
//! such as the rotation of vertical text, applies).

use std::ptr::null_mut;

use svision_core::{Color, FontSpec, Point};
use svision_raster_soft::TextSystem;
use windows::Win32::Graphics::GdiPlus::{
    GdipCreateBitmapFromScan0, GdipDisposeImage, GdipDrawImageRectI, GpBitmap, GpGraphics, GpImage,
    Ok as GdipOk,
};

/// GDI+'s `PixelFormat32bppPARGB`: premultiplied 32-bit pixels, bytes B G R A.
const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;

/// Draws `text` with its top left corner at `origin`, in `color`.
pub fn draw(
    system: &std::cell::RefCell<dyn TextSystem>,
    graphics: *mut GpGraphics,
    text: &str,
    origin: Point,
    font: &FontSpec,
    color: Color,
) {
    let masks = system.borrow_mut().glyphs(text, font);
    if masks.is_empty() {
        return;
    }
    // The bounds of all the glyphs, relative to the text's top left corner.
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for mask in &masks {
        let left = mask.pen_x + mask.left;
        let top = mask.baseline - mask.top;
        x0 = x0.min(left);
        y0 = y0.min(top);
        x1 = x1.max(left + mask.width as i32);
        y1 = y1.max(top + mask.height as i32);
    }
    let (width, height) = ((x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize);
    if width == 0 || height == 0 {
        return;
    }

    // Each glyph's coverage, scaled by the colour's alpha, composed over the
    // pixels already there (premultiplied).
    let mut pixels = vec![0u8; width * height * 4];
    for mask in &masks {
        let left = (mask.pen_x + mask.left - x0) as usize;
        let top = (mask.baseline - mask.top - y0) as usize;
        for row in 0..mask.height as usize {
            for column in 0..mask.width as usize {
                let coverage = mask.alpha.get(row * mask.width as usize + column).copied();
                let alpha = u32::from(coverage.unwrap_or(0)) * u32::from(color.a) / 255;
                if alpha == 0 {
                    continue;
                }
                let x = left + column;
                let y = top + row;
                if x >= width || y >= height {
                    continue;
                }
                let at = (y * width + x) * 4;
                let source = [
                    (u32::from(color.b) * alpha / 255) as u8,
                    (u32::from(color.g) * alpha / 255) as u8,
                    (u32::from(color.r) * alpha / 255) as u8,
                    alpha as u8,
                ];
                for (channel, value) in source.iter().enumerate() {
                    let behind = u32::from(pixels[at + channel]) * (255 - alpha) / 255;
                    pixels[at + channel] = (u32::from(*value) + behind).min(255) as u8;
                }
            }
        }
    }

    let mut bitmap: *mut GpBitmap = null_mut();
    unsafe {
        let status = GdipCreateBitmapFromScan0(
            width as i32,
            height as i32,
            (width * 4) as i32,
            PIXEL_FORMAT_32BPP_PARGB,
            Some(pixels.as_ptr()),
            &mut bitmap,
        );
        if status != GdipOk || bitmap.is_null() {
            return;
        }
        let image = bitmap as *mut GpImage;
        GdipDrawImageRectI(
            graphics,
            image,
            origin.x.round() as i32 + x0,
            origin.y.round() as i32 + y0,
            width as i32,
            height as i32,
        );
        GdipDisposeImage(image);
    }
}

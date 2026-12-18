// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Drawing images with the tiny-skia rasterizer.

use svision_core::{Color, Image, ImageFilter, Painter, Rect, Size};
use svision_raster_soft::SoftRasterizer;

const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};

/// A 2×2 image: red, green / blue, half-transparent black.
fn checker() -> Image {
    Image::new(
        2,
        2,
        vec![
            255, 0, 0, 255, /**/ 0, 255, 0, 255, //
            0, 0, 255, 255, /**/ 0, 0, 0, 128,
        ],
    )
    .unwrap()
}

/// The frame's pixel at (x, y), as straight RGBA.
fn pixel(painter: &SoftRasterizer, x: u32, y: u32) -> [u8; 4] {
    let p = painter.pixmap().pixel(x, y).unwrap().demultiply();
    [p.red(), p.green(), p.blue(), p.alpha()]
}

fn frame() -> SoftRasterizer {
    let mut painter = SoftRasterizer::new();
    painter.begin_frame(Size::new(20.0, 20.0));
    painter.clear(WHITE);
    painter
}

#[test]
fn pixelated_images_scale_into_sharp_squares() {
    let mut painter = frame();
    painter.draw_image(
        &checker(),
        Rect::new(4.0, 4.0, 8.0, 8.0),
        ImageFilter::Pixelated,
    );
    assert_eq!(pixel(&painter, 4, 4), [255, 0, 0, 255]);
    assert_eq!(pixel(&painter, 7, 7), [255, 0, 0, 255], "a 4×4 square");
    assert_eq!(pixel(&painter, 8, 4), [0, 255, 0, 255]);
    assert_eq!(pixel(&painter, 4, 11), [0, 0, 255, 255]);
    assert_eq!(pixel(&painter, 3, 3), [255, 255, 255, 255], "outside");
    assert_eq!(pixel(&painter, 12, 12), [255, 255, 255, 255], "outside");
}

#[test]
fn transparency_blends_over_what_is_there() {
    let mut painter = frame();
    painter.draw_image(
        &checker(),
        Rect::new(0.0, 0.0, 2.0, 2.0),
        ImageFilter::Pixelated,
    );
    let [r, g, b, a] = pixel(&painter, 1, 1);
    assert_eq!(a, 255);
    assert!((125..=129).contains(&r) && r == g && g == b, "gray: {r}");
}

#[test]
fn images_respect_the_clip() {
    let mut painter = frame();
    painter.push_clip(Rect::new(0.0, 0.0, 6.0, 20.0));
    painter.draw_image(
        &checker(),
        Rect::new(4.0, 4.0, 8.0, 8.0),
        ImageFilter::Pixelated,
    );
    painter.pop_clip();
    assert_eq!(pixel(&painter, 5, 5), [255, 0, 0, 255]);
    assert_eq!(pixel(&painter, 6, 5), [255, 255, 255, 255], "clipped");
}

#[test]
fn smooth_images_blend_neighbouring_pixels() {
    let mut painter = frame();
    let image = Image::new(2, 1, vec![0, 0, 0, 255, 255, 255, 255, 255]).unwrap();
    painter.draw_image(&image, Rect::new(0.0, 0.0, 20.0, 1.0), ImageFilter::Smooth);
    let middle = pixel(&painter, 10, 0)[0];
    assert!(
        (60..=200).contains(&middle),
        "a blend, not black or white: {middle}"
    );
}

#[test]
fn the_same_image_draws_again_in_later_frames() {
    let image = checker();
    let mut painter = frame();
    for _ in 0..3 {
        painter.begin_frame(Size::new(20.0, 20.0));
        painter.clear(WHITE);
        painter.draw_image(
            &image,
            Rect::new(0.0, 0.0, 4.0, 4.0),
            ImageFilter::Pixelated,
        );
        assert_eq!(pixel(&painter, 0, 0), [255, 0, 0, 255]);
    }
}

#[test]
fn every_pixel_shows_the_nearest_image_pixel() {
    let mut painter = frame();
    // Not on whole pixels, and cut by a clip on the left and bottom.
    let dest = Rect::new(2.4, 3.6, 13.0, 9.0);
    painter.push_clip(Rect::new(4.0, 0.0, 20.0, 10.0));
    painter.draw_image(&checker(), dest, ImageFilter::Pixelated);
    painter.pop_clip();
    let colours = [
        [[255, 0, 0, 255], [0, 255, 0, 255]],
        // Half-transparent black over white.
        [[0, 0, 255, 255], [127, 127, 127, 255]],
    ];
    for y in 0..20u32 {
        for x in 0..20u32 {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let shown = (4.0..dest.right()).contains(&cx)
                && (dest.y..10.0).contains(&cy)
                && cx >= dest.x
                && cy < dest.bottom();
            let expected = if shown {
                let column = ((cx - dest.x) / dest.width * 2.0) as usize;
                let row = ((cy - dest.y) / dest.height * 2.0) as usize;
                colours[row][column]
            } else {
                [255, 255, 255, 255]
            };
            let got = pixel(&painter, x, y);
            let close = got.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1);
            assert!(close, "({x}, {y}): {got:?}, not {expected:?}");
        }
    }
}

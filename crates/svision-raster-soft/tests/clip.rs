// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Clipping in the tiny-skia rasterizer: rectangles are cut to the clip,
//! shapes crossing its edge are masked, and either way nothing is drawn
//! outside it.

use svision_core::{Color, Image, ImageFilter, Painter, Point, Rect, Size};
use svision_raster_soft::SoftRasterizer;

const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};
const RED: Color = Color {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};

fn pixel(painter: &SoftRasterizer, x: u32, y: u32) -> [u8; 4] {
    let p = painter.pixmap().pixel(x, y).unwrap().demultiply();
    [p.red(), p.green(), p.blue(), p.alpha()]
}

fn frame() -> SoftRasterizer {
    let mut painter = SoftRasterizer::new();
    painter.begin_frame(Size::new(40.0, 40.0));
    painter.clear(WHITE);
    painter
}

/// The pixels that are red, as a bounding rectangle `(x0, y0, x1, y1)`,
/// exclusive at the end.
fn red_area(painter: &SoftRasterizer) -> Option<(u32, u32, u32, u32)> {
    let mut area: Option<(u32, u32, u32, u32)> = None;
    for y in 0..40 {
        for x in 0..40 {
            if pixel(painter, x, y) != [255, 255, 255, 255] {
                area = Some(match area {
                    None => (x, y, x + 1, y + 1),
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)),
                });
            }
        }
    }
    area
}

#[test]
fn rectangles_are_cut_to_the_clip() {
    let mut painter = frame();
    painter.push_clip(Rect::new(10.0, 10.0, 10.0, 10.0));
    painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 15.0), RED);
    painter.pop_clip();
    assert_eq!(red_area(&painter), Some((10, 10, 20, 15)));
}

#[test]
fn shapes_crossing_the_clip_are_masked() {
    let mut painter = frame();
    painter.push_clip(Rect::new(10.0, 10.0, 10.0, 10.0));
    painter.fill_ellipse(Rect::new(0.0, 0.0, 40.0, 40.0), RED);
    painter.draw_line(Point::new(0.0, 15.0), Point::new(40.0, 15.0), RED, 3.0);
    painter.pop_clip();
    assert_eq!(red_area(&painter), Some((10, 10, 20, 20)));
}

#[test]
fn shapes_inside_the_clip_are_drawn_whole() {
    let mut painter = frame();
    painter.push_clip(Rect::new(5.0, 5.0, 30.0, 30.0));
    painter.fill_round_rect(Rect::new(10.0, 10.0, 10.0, 10.0), 2.0, RED);
    painter.pop_clip();
    assert_eq!(red_area(&painter), Some((10, 10, 20, 20)));
}

#[test]
fn shapes_outside_the_clip_are_not_drawn() {
    let mut painter = frame();
    painter.push_clip(Rect::new(0.0, 0.0, 10.0, 10.0));
    painter.fill_ellipse(Rect::new(20.0, 20.0, 10.0, 10.0), RED);
    painter.stroke_rect(Rect::new(20.0, 20.0, 10.0, 10.0), RED, 2.0);
    painter.fill_rect(Rect::new(20.0, 20.0, 10.0, 10.0), RED);
    painter.pop_clip();
    assert_eq!(red_area(&painter), None);
}

#[test]
fn nested_clips_intersect_and_popping_restores() {
    let mut painter = frame();
    painter.push_clip(Rect::new(0.0, 0.0, 20.0, 40.0));
    painter.push_clip(Rect::new(10.0, 0.0, 30.0, 10.0));
    painter.fill_ellipse(Rect::new(-10.0, -10.0, 60.0, 60.0), RED);
    painter.pop_clip();
    assert_eq!(red_area(&painter), Some((10, 0, 20, 10)));

    // Back to the outer clip, whose mask must be rebuilt.
    painter.fill_ellipse(Rect::new(-10.0, 30.0, 60.0, 60.0), RED);
    painter.pop_clip();
    let (x0, _, x1, y1) = red_area(&painter).unwrap();
    assert_eq!((x0, x1, y1), (0, 20, 40));
}

#[test]
fn images_are_cut_to_the_clip() {
    let mut painter = frame();
    let image = Image::filled(4, 4, RED);
    painter.push_clip(Rect::new(10.0, 10.0, 10.0, 10.0));
    // Copied, enlarged from a cached copy, and enlarged each frame.
    painter.draw_image(&image, Rect::new(8.0, 8.0, 4.0, 4.0), ImageFilter::Smooth);
    painter.draw_image(
        &image,
        Rect::new(16.0, 16.0, 8.0, 8.0),
        ImageFilter::Pixelated,
    );
    painter.pop_clip();
    assert_eq!(red_area(&painter), Some((10, 10, 20, 20)));
    assert_eq!(pixel(&painter, 15, 15), [255, 255, 255, 255]);
    assert_eq!(pixel(&painter, 11, 11), [255, 0, 0, 255]);
    assert_eq!(pixel(&painter, 19, 19), [255, 0, 0, 255]);
}

#[test]
fn the_checkerboard_repeats_from_its_origin_within_the_clip() {
    let light = Color {
        r: 230,
        g: 230,
        b: 230,
        a: 255,
    };
    let dark = Color {
        r: 179,
        g: 179,
        b: 179,
        a: 255,
    };
    let mut painter = frame();
    painter.push_clip(Rect::new(0.0, 0.0, 30.0, 40.0));
    painter.fill_checkerboard(
        Rect::new(2.0, 2.0, 36.0, 36.0),
        Point::new(3.0, -2.0),
        5.0,
        light,
        dark,
    );
    painter.pop_clip();
    for y in 0..40u32 {
        for x in 0..40u32 {
            let inside = (2..30).contains(&x) && (2..38).contains(&y);
            let expected = if !inside {
                [255, 255, 255, 255]
            } else {
                let column = (x as i32 - 3).div_euclid(5);
                let row = (y as i32 + 2).div_euclid(5);
                if (row + column).rem_euclid(2) == 1 {
                    [179, 179, 179, 255]
                } else {
                    [230, 230, 230, 255]
                }
            };
            assert_eq!(pixel(&painter, x, y), expected, "({x}, {y})");
        }
    }
}

#[test]
fn a_see_through_checkerboard_blends_within_the_clip() {
    let mut painter = frame();
    let light = Color {
        r: 0,
        g: 0,
        b: 255,
        a: 128,
    };
    painter.push_clip(Rect::new(10.0, 10.0, 10.0, 10.0));
    painter.fill_checkerboard(
        Rect::new(0.0, 0.0, 40.0, 40.0),
        Point::new(0.0, 0.0),
        5.0,
        light,
        RED,
    );
    painter.pop_clip();
    assert_eq!(red_area(&painter), Some((10, 10, 20, 20)));
    let blended = pixel(&painter, 10, 10);
    assert!(blended[0] > 100 && blended[2] > 200, "{blended:?}");
    assert_eq!(pixel(&painter, 15, 10), [255, 0, 0, 255]);
}

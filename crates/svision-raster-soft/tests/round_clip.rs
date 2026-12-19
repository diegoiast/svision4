// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Rounded clips in the tiny-skia rasterizer: whatever is drawn (shapes,
//! rectangles, checkerboards, images, text) stays inside the rounded
//! rectangle, its corners included.

use svision_core::{
    Color, FontSpec, Image, ImageFilter, Painter, Point, Rect, Size, TextRasterizer,
};
use svision_raster_soft::SoftRasterizer;

const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: Color = Color {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};
const BLUE: Color = Color {
    r: 0,
    g: 0,
    b: 255,
    a: 255,
};

/// The clip: 10, 10 to 30, 30, its corners rounded by 8.
const CLIP: Rect = Rect::new(10.0, 10.0, 20.0, 20.0);
const RADIUS: f32 = 8.0;

// Helpers used by the tests below; not tests themselves.

fn pixel(painter: &SoftRasterizer, x: u32, y: u32) -> [u8; 4] {
    let p = painter.pixmap().pixel(x, y).unwrap().demultiply();
    [p.red(), p.green(), p.blue(), p.alpha()]
}

/// Helper: a white 40×40 frame, clipped to [`CLIP`].
fn clipped() -> SoftRasterizer {
    let mut painter = SoftRasterizer::new();
    painter.begin_frame(Size::new(40.0, 40.0));
    painter.clear(Color::WHITE);
    painter.push_round_clip(CLIP, RADIUS);
    painter
}

/// Helper: whether pixel `x`, `y` is more than a pixel outside `rect`
/// rounded by `radius` (antialiasing may touch the pixels on the curve).
fn well_outside(rect: Rect, radius: f32, x: u32, y: u32) -> bool {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    if px < rect.x - 1.0 || px > rect.right() + 1.0 {
        return true;
    }
    if py < rect.y - 1.0 || py > rect.bottom() + 1.0 {
        return true;
    }
    let cx = px.clamp(rect.x + radius, rect.right() - radius);
    let cy = py.clamp(rect.y + radius, rect.bottom() - radius);
    let (dx, dy) = (px - cx, py - cy);
    (dx * dx + dy * dy).sqrt() > radius + 1.0
}

/// Helper: asserts nothing was drawn well outside the clip, and something
/// was drawn inside.
fn assert_within_clip(painter: &SoftRasterizer, what: &str) {
    let mut inside = 0;
    for y in 0..40 {
        for x in 0..40 {
            let drawn = pixel(painter, x, y) != WHITE;
            if well_outside(CLIP, RADIUS, x, y) {
                assert!(!drawn, "{what}: drawn at {x}, {y}, outside the clip");
            } else if drawn {
                inside += 1;
            }
        }
    }
    assert!(inside > 0, "{what}: nothing drawn");
}

#[test]
fn a_rectangle_is_cut_to_the_rounded_corners() {
    let mut painter = clipped();
    painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 40.0), RED);
    painter.pop_clip();
    assert_within_clip(&painter, "fill_rect");
    assert_eq!(pixel(&painter, 10, 10), WHITE, "the corner");
    assert_eq!(pixel(&painter, 11, 11), WHITE, "still the corner");
    assert_eq!(pixel(&painter, 20, 20), [255, 0, 0, 255], "the middle");
    assert_eq!(pixel(&painter, 10, 20), [255, 0, 0, 255], "a side");
}

#[test]
fn a_rectangle_clear_of_the_corners_is_cut_as_before() {
    let mut painter = clipped();
    painter.fill_rect(Rect::new(0.0, 19.0, 40.0, 2.0), RED);
    painter.pop_clip();
    assert_eq!(pixel(&painter, 9, 19), WHITE);
    assert_eq!(pixel(&painter, 10, 19), [255, 0, 0, 255]);
    assert_eq!(pixel(&painter, 29, 20), [255, 0, 0, 255]);
    assert_eq!(pixel(&painter, 30, 20), WHITE);
}

#[test]
fn shapes_are_masked_by_the_corners() {
    let mut painter = clipped();
    painter.fill_round_rect(Rect::new(0.0, 0.0, 40.0, 40.0), 2.0, RED);
    painter.draw_line(Point::new(0.0, 0.0), Point::new(40.0, 40.0), BLUE, 3.0);
    painter.pop_clip();
    assert_within_clip(&painter, "shapes");
    assert_eq!(pixel(&painter, 11, 11), WHITE);
}

#[test]
fn a_checkerboard_is_cut_to_the_corners() {
    for (light, dark) in [(Color::BLACK, RED), (RED.with_alpha(128), BLUE)] {
        let mut painter = clipped();
        painter.fill_checkerboard(
            Rect::new(0.0, 0.0, 40.0, 40.0),
            Point::ZERO,
            2.0,
            light,
            dark,
        );
        painter.pop_clip();
        assert_within_clip(&painter, "checkerboard");
        assert_eq!(pixel(&painter, 10, 10), WHITE);
    }
}

#[test]
fn an_image_is_cut_to_the_corners() {
    let image = Image::filled(4, 4, RED);
    for filter in [ImageFilter::Smooth, ImageFilter::Pixelated] {
        let mut painter = clipped();
        painter.draw_image(&image, Rect::new(0.0, 0.0, 40.0, 40.0), filter);
        painter.pop_clip();
        assert_within_clip(&painter, "image");
        assert_eq!(pixel(&painter, 10, 10), WHITE, "{filter:?}");
        assert_eq!(pixel(&painter, 20, 20), [255, 0, 0, 255], "{filter:?}");
    }
}

#[test]
fn text_is_cut_to_the_corners() {
    let mut painter = clipped();
    if painter.font().is_none() {
        return; // no font to draw with
    }
    let font = FontSpec::new(30.0);
    for y in [0.0, 12.0] {
        painter.draw_text("MMMM", Point::new(0.0, y), &font, RED);
    }
    painter.pop_clip();
    assert_within_clip(&painter, "text");
}

#[test]
fn a_clip_inside_a_rounded_one_keeps_its_corners() {
    let mut painter = clipped();
    painter.push_clip(Rect::new(0.0, 0.0, 20.0, 40.0));
    painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 40.0), RED);
    painter.pop_clip();
    assert_eq!(pixel(&painter, 10, 10), WHITE, "the rounded corner");
    assert_eq!(pixel(&painter, 15, 20), [255, 0, 0, 255]);
    assert_eq!(pixel(&painter, 22, 20), WHITE, "the inner clip");

    // Popped back to the rounded clip, then to none.
    painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 40.0), BLUE);
    assert_eq!(pixel(&painter, 22, 20), [0, 0, 255, 255]);
    assert_eq!(pixel(&painter, 10, 10), WHITE);
    painter.pop_clip();
    painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 40.0), RED);
    assert_eq!(pixel(&painter, 10, 10), [255, 0, 0, 255], "no clip");
}

#[test]
fn two_rounded_clips_round_both() {
    let mut painter = clipped();
    // 15, 15 to 35, 35, rounded by 6.
    painter.push_round_clip(Rect::new(15.0, 15.0, 20.0, 20.0), 6.0);
    painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 40.0), RED);
    painter.pop_clip();
    painter.pop_clip();
    assert_eq!(pixel(&painter, 20, 20), [255, 0, 0, 255]);
    assert_eq!(pixel(&painter, 16, 20), [255, 0, 0, 255], "inside both");
    assert_eq!(pixel(&painter, 15, 15), WHITE, "the inner clip's corner");
    assert_eq!(pixel(&painter, 29, 29), WHITE, "the outer clip's corner");
    assert_eq!(pixel(&painter, 31, 20), WHITE, "right of the outer clip");
}

#[test]
fn a_radius_of_zero_is_a_plain_clip() {
    let mut painter = SoftRasterizer::new();
    painter.begin_frame(Size::new(40.0, 40.0));
    painter.clear(Color::WHITE);
    painter.push_round_clip(CLIP, 0.0);
    painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 40.0), RED);
    painter.pop_clip();
    assert_eq!(pixel(&painter, 10, 10), [255, 0, 0, 255]);
    assert_eq!(pixel(&painter, 9, 10), WHITE);
}

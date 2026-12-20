// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com
// SPDX-License-Identifier: MIT

use crate::{Color, Image, ImageFilter, Point, Rect, Size};

/// Pluggable drawing surface.
///
/// A backend owns (or borrows) one of these and feeds it to
/// [`Ui::paint`](crate::Ui::paint). Implementations can be CPU rasterizers,
/// GDI+, OpenGL/Skia, etc.
///
/// The painter owns the surface and draws the primitives (clearing, fills,
/// strokes, lines, clip). Text rendering is layered on top through a
/// [`TextRasterizer`](crate::TextRasterizer).
pub trait Painter {
    /// Sets how many device pixels one logical pixel takes. Every rectangle,
    /// point, width and font size the painter is given is in logical pixels,
    /// and drawn at this scale. A painter that cannot scale draws them one to
    /// one.
    fn set_scale(&mut self, scale: f32) {
        let _ = scale;
    }

    /// Prepares the surface for a new frame. Called once before painting.
    fn begin_frame(&mut self, size: Size);

    /// Clears the whole surface, ignoring the current clip.
    fn clear(&mut self, color: Color);

    fn fill_rect(&mut self, rect: Rect, color: Color);

    fn stroke_rect(&mut self, rect: Rect, color: Color, width: f32);

    fn fill_round_rect(&mut self, rect: Rect, radius: f32, color: Color);

    fn stroke_round_rect(&mut self, rect: Rect, radius: f32, color: Color, width: f32);

    fn fill_ellipse(&mut self, rect: Rect, color: Color);

    fn draw_line(&mut self, from: Point, to: Point, color: Color, width: f32);

    fn push_clip(&mut self, rect: Rect);

    /// Clips to `rect` with its corners rounded by `radius`, within the
    /// current clip, until the matching [`pop_clip`](Self::pop_clip): a
    /// list's rows stay inside its rounded frame. A painter that cannot
    /// round a clip clips to the rectangle.
    fn push_round_clip(&mut self, rect: Rect, radius: f32) {
        let _ = radius;
        self.push_clip(rect);
    }

    /// Draws `image` scaled to fill `dest`, blended over what is there
    /// (respecting the clip). Only the part inside the clip needs to cost
    /// anything. Painters that cannot draw images draw nothing.
    ///
    /// Images never change ([`Image::id`] names the pixels), so a painter
    /// may keep a converted copy between frames.
    fn draw_image(&mut self, image: &Image, dest: Rect, filter: ImageFilter) {
        let _ = (image, dest, filter);
    }

    /// Fills `area` with a checkerboard of `square`-sized squares: `light`
    /// ones, and `dark` ones, the first dark square right of and below
    /// `origin`, so moving `origin` scrolls the pattern.
    ///
    /// This draws each dark square; a painter that can repeat a tile
    /// should do that instead.
    fn fill_checkerboard(
        &mut self,
        area: Rect,
        origin: Point,
        square: f32,
        light: Color,
        dark: Color,
    ) {
        if area.width <= 0.0 || area.height <= 0.0 || square <= 0.0 {
            return;
        }
        self.fill_rect(area, light);
        self.push_clip(area);
        // Only the squares that show.
        let first_column = ((area.x - origin.x) / square).floor() as i64;
        let first_row = ((area.y - origin.y) / square).floor() as i64;
        let last_column = ((area.right() - origin.x) / square).ceil() as i64;
        let last_row = ((area.bottom() - origin.y) / square).ceil() as i64;
        for row in first_row..last_row {
            for column in first_column..last_column {
                if (row + column).rem_euclid(2) == 1 {
                    let square = Rect::new(
                        origin.x + column as f32 * square,
                        origin.y + row as f32 * square,
                        square,
                        square,
                    );
                    self.fill_rect(square, dark);
                }
            }
        }
        self.pop_clip();
    }

    fn pop_clip(&mut self);
}

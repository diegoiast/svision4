// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Scale: the painter takes logical pixels and draws them at the screen's
//! scale, so a logical rectangle covers twice as many device pixels at 2x,
//! and the Ui measures text the same in logical pixels at either scale.

use std::{cell::Cell, rc::Rc};

use svision_core::{Color, FontSpec, Painter, Rect, Size, TextRasterizer, Ui};
use svision_raster_soft::SoftRasterizer;

const RED: Color = Color {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};

/// The red channel of device pixel (x, y), in a frame cleared to black.
fn red_at(rasterizer: &SoftRasterizer, x: u32, y: u32) -> u8 {
    let pixmap = rasterizer.pixmap();
    let index = ((y * pixmap.width() + x) * 4) as usize;
    pixmap.data()[index]
}

#[test]
fn a_logical_rectangle_covers_scale_squared_more_pixels_at_2x() {
    let mut rasterizer = SoftRasterizer::new();
    rasterizer.set_scale(2.0);
    rasterizer.begin_frame(Size::new(100.0, 50.0));
    assert_eq!(
        (rasterizer.pixmap().width(), rasterizer.pixmap().height()),
        (200, 100),
        "the frame is the logical size in device pixels"
    );
    rasterizer.clear(Color::rgb(0, 0, 0));
    // Logical 10..20 horizontally: device 20..40.
    rasterizer.fill_rect(Rect::new(10.0, 10.0, 10.0, 10.0), RED);
    assert_eq!(red_at(&rasterizer, 19, 25), 0);
    assert_eq!(red_at(&rasterizer, 20, 25), 255);
    assert_eq!(red_at(&rasterizer, 39, 25), 255);
    assert_eq!(red_at(&rasterizer, 40, 25), 0);
}

#[test]
fn text_measures_the_same_in_logical_pixels_at_any_scale() {
    let rasterizer = SoftRasterizer::new();
    let Some(engine) = rasterizer.text_engine() else {
        return; // No font on this system.
    };
    let font = FontSpec::new(13.0);
    let measure = |scale: f32| {
        let ui = Ui::new();
        ui.set_text_engine(engine.clone());
        ui.set_scale_factor(scale);
        ui.measure_text("Scale me", &font)
    };
    let (one, two) = (measure(1.0), measure(2.0));
    assert!(
        (one.width - two.width).abs() <= 1.5,
        "1x {} and 2x {} differ",
        one.width,
        two.width
    );
    assert!((one.height - two.height).abs() <= 1.5);
}

#[test]
fn a_scale_change_calls_the_handler_once_per_change() {
    let ui = Ui::new();
    let seen = Rc::new(Cell::new(0.0_f32));
    let calls = Rc::new(Cell::new(0));
    let (seen_in, calls_in) = (seen.clone(), calls.clone());
    ui.on_scale_change(move |scale| {
        seen_in.set(scale);
        calls_in.set(calls_in.get() + 1);
    });
    ui.set_scale_factor(2.0);
    ui.set_scale_factor(2.0);
    assert_eq!(seen.get(), 2.0);
    assert_eq!(calls.get(), 1);
}

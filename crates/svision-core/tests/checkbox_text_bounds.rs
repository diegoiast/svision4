// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A checkbox's label starts where its widget reserved room for the box, so
//! it never runs past the widget's own edge, whatever the text size.

use svision_core::prelude::*;

/// Helper: records where text is drawn; draws nothing.
#[derive(Default)]
struct Texts {
    origins: Vec<(String, Point)>,
}

impl Painter for Texts {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for Texts {
    fn draw_text(&mut self, text: &str, origin: Point, _font: &FontSpec, _color: Color) {
        self.origins.push((text.to_string(), origin));
    }
}

#[test]
fn a_checkbox_label_starts_within_the_room_reserved_for_its_box() {
    for size in [13.333, 16.0, 26.667, 40.0] {
        let ui = Ui::new();
        let theme = Style::Plasma.theme_sized(false, size);
        ui.set_theme(theme.clone());
        ui.set_size(Size::new(600.0, 200.0));
        let root = ui.set_root(Column::new());
        let checkbox = ui.add_child(&root, Checkbox::new("Enable notifications"));
        ui.layout();
        let bounds = checkbox.bounds();
        let mut painter = Texts::default();
        ui.paint(&mut painter);
        let (_, origin) = painter
            .origins
            .iter()
            .find(|(text, _)| text == "Enable notifications")
            .expect("the label is drawn");
        let reserved = bounds.x + theme.checkbox_side() + theme.checkbox_gap();
        assert!(
            origin.x <= reserved + 0.001,
            "{size}px: label at {} starts past the reserved {reserved}",
            origin.x
        );
    }
}

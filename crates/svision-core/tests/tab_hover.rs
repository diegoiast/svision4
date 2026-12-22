// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A tab bar's hover ends when the pointer goes into another widget, not only
//! when it moves over the tab widget again.

use svision_core::prelude::*;

/// Records what is filled, for comparing two paints.
#[derive(Default)]
struct Fills {
    fills: Vec<(Rect, Color)>,
}

impl Painter for Fills {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.fills.push((rect, color));
    }
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, rect: Rect, _radius: f32, color: Color) {
        self.fills.push((rect, color));
    }
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for Fills {
    fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
}

/// The fills inside `area`, as the window paints them now.
fn fills_in(ui: &Ui, area: Rect) -> Vec<(Rect, Color)> {
    let mut fills = Fills::default();
    ui.paint(&mut fills);
    fills
        .fills
        .into_iter()
        .filter(|(rect, _)| area.contains_rect(*rect))
        .collect()
}

#[test]
fn leaving_the_tab_widget_for_a_sibling_clears_the_tab_hover() {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let root = ui.set_root(Column::new());
    let tabs = ui
        .add_child(&root, TabWidget::new(["A", "B"]))
        .cast::<TabWidget>()
        .expect("tab widget");
    for title in ["A", "B"] {
        ui.add_child(&tabs.handle(), Label::new(title));
    }
    let button = ui.add_child(&root, Button::new("Go"));
    ui.layout();

    let area = tabs.bounds();
    let strip = Point::new(area.x + 20.0, area.y + 10.0);
    let below = button.bounds().center();
    let before = fills_in(&ui, area);

    ui.dispatch(Event::CursorMoved { position: strip });
    let over_tab = fills_in(&ui, area);
    assert_ne!(over_tab, before, "the hovered tab should look different");

    ui.dispatch(Event::CursorMoved { position: below });
    assert_eq!(
        fills_in(&ui, area),
        before,
        "the tab stayed hovered after the pointer went into the button"
    );
}

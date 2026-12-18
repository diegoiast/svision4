// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A tab widget's page background can be turned off per tab.

use svision_core::prelude::*;

/// Records the colours filled over page-sized areas: the whole width, most
/// of the height.
#[derive(Default)]
struct FillRecorder {
    fills: Vec<Color>,
}

impl Painter for FillRecorder {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, rect: Rect, color: Color) {
        if rect.width == 400.0 && rect.height > 200.0 {
            self.fills.push(color);
        }
    }
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for FillRecorder {
    fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
}

fn tabs() -> (Ui, TypedWidgetHandle<TabWidget>) {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let tabs = ui
        .set_root(TabWidget::new(["One", "Two", "Three"]).draw_page_background(1, false))
        .cast::<TabWidget>()
        .unwrap();
    for _ in 0..3 {
        ui.add_child(&tabs.handle(), Column::new());
    }
    ui.layout();
    (ui, tabs)
}

/// Whether painting fills the selected page with the background.
fn page_filled(ui: &Ui) -> bool {
    let mut painter = FillRecorder::default();
    ui.paint(&mut painter);
    painter.fills.contains(&ui.theme().tab_content_background())
}

#[test]
fn pages_get_the_background_unless_turned_off() {
    let (ui, tabs) = tabs();
    assert!(page_filled(&ui));
    tabs.edit(|t| t.set_selected(1));
    assert!(!page_filled(&ui));
    tabs.edit(|t| t.set_selected(2));
    assert!(page_filled(&ui));
    assert!(!tabs.with(|t| t.draws_page_background(1)));
    assert!(tabs.with(|t| t.draws_page_background(0)));
}

#[test]
fn the_setting_moves_with_its_tab() {
    let (_ui, tabs) = tabs();
    assert!(tabs.move_tab(1, 2));
    assert!(tabs.with(|t| t.draws_page_background(1)));
    assert!(!tabs.with(|t| t.draws_page_background(2)));
}

#[test]
fn it_can_be_turned_back_on() {
    let (ui, tabs) = tabs();
    tabs.edit(|t| t.set_selected(1));
    assert!(tabs.edit(|t| t.set_draw_page_background(1, true)));
    assert!(page_filled(&ui));
    assert!(
        !tabs.edit(|t| t.set_draw_page_background(7, false)),
        "no such tab"
    );
}

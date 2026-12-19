// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A tab's close button is a button: a press shows it pressed, the tab
//! closes on release over it, and a release elsewhere closes nothing.

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: closable tabs A, B and C, each with a page.
fn tabs() -> (Ui, TypedWidgetHandle<TabWidget>) {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 400.0));
    let tabs = ui
        .set_root(TabWidget::new(["A", "B", "C"]).closable(true))
        .cast::<TabWidget>()
        .expect("tab widget");
    for title in ["A", "B", "C"] {
        ui.add_child(&tabs.handle(), Label::new(title));
    }
    ui.layout();
    (ui, tabs)
}

fn close_rect(tabs: &TypedWidgetHandle<TabWidget>, index: usize) -> Rect {
    tabs.with(|t: &TabWidget| t.close_rect(index))
        .expect("close button")
}

fn titles(tabs: &TypedWidgetHandle<TabWidget>) -> Vec<String> {
    tabs.with(|t: &TabWidget| t.titles().to_vec())
}

fn press(ui: &Ui, position: Point) {
    ui.dispatch(Event::CursorMoved { position });
    ui.dispatch(Event::MouseDown {
        position,
        button: MouseButton::Left,
    });
}

fn release(ui: &Ui, position: Point) {
    ui.dispatch(Event::CursorMoved { position });
    ui.dispatch(Event::MouseUp {
        position,
        button: MouseButton::Left,
    });
}

/// Helper: records the colours filled where `rect` is.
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

/// Helper: the colour the close button's tile is filled with, if any.
fn tile(ui: &Ui, close: Rect) -> Option<Color> {
    let mut fills = Fills::default();
    ui.paint(&mut fills);
    fills
        .fills
        .iter()
        .rev()
        .find(|(rect, _)| *rect == close)
        .map(|(_, color)| *color)
}

const HOVERED: Color = Color::rgb(229, 51, 51);
const PRESSED: Color = Color::rgb(176, 32, 32);

#[test]
fn a_press_on_close_closes_nothing_yet() {
    let (ui, tabs) = tabs();
    let close = close_rect(&tabs, 1);
    press(&ui, close.center());
    assert_eq!(titles(&tabs), ["A", "B", "C"]);
    assert_eq!(tile(&ui, close), Some(PRESSED), "shown pressed");
}

#[test]
fn the_release_over_it_closes_the_tab() {
    let (ui, tabs) = tabs();
    let close = close_rect(&tabs, 1);
    press(&ui, close.center());
    release(&ui, close.center());
    assert_eq!(titles(&tabs), ["A", "C"]);
    assert_eq!(tabs.with(|t: &TabWidget| t.selected()), 0, "B not selected");
}

#[test]
fn a_release_elsewhere_closes_nothing() {
    let (ui, tabs) = tabs();
    let close = close_rect(&tabs, 1);
    press(&ui, close.center());
    // Off it: no longer shown pressed.
    let away = Point::new(300.0, 300.0);
    ui.dispatch(Event::CursorMoved { position: away });
    assert_ne!(tile(&ui, close), Some(PRESSED));
    release(&ui, away);
    assert_eq!(titles(&tabs), ["A", "B", "C"]);

    // Nor on another tab's close button.
    press(&ui, close.center());
    release(&ui, close_rect(&tabs, 2).center());
    assert_eq!(titles(&tabs), ["A", "B", "C"]);
    assert_eq!(tile(&ui, close_rect(&tabs, 1)), None, "released");
}

#[test]
fn coming_back_before_the_release_closes_it() {
    let (ui, tabs) = tabs();
    let close = close_rect(&tabs, 1);
    press(&ui, close.center());
    ui.dispatch(Event::CursorMoved {
        position: Point::new(300.0, 300.0),
    });
    ui.dispatch(Event::CursorMoved {
        position: close.center(),
    });
    assert_eq!(tile(&ui, close), Some(PRESSED), "pressed again");
    release(&ui, close.center());
    assert_eq!(titles(&tabs), ["A", "C"]);
}

#[test]
fn hovering_without_a_press_is_only_hovered() {
    let (ui, tabs) = tabs();
    let close = close_rect(&tabs, 1);
    ui.dispatch(Event::CursorMoved {
        position: close.center(),
    });
    assert_eq!(tile(&ui, close), Some(HOVERED));
}

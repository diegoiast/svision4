// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The widget inspector: size guides on every widget, and the one under
//! the pointer described.

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: records the text and lines drawn.
#[derive(Default)]
struct Recorder {
    texts: Vec<(String, Color)>,
    lines: Vec<(Point, Point, Color)>,
}

impl Painter for Recorder {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, from: Point, to: Point, color: Color, _width: f32) {
        self.lines.push((from, to, color));
    }
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for Recorder {
    fn draw_text(&mut self, text: &str, _origin: Point, _font: &FontSpec, color: Color) {
        self.texts.push((text.to_string(), color));
    }
}

impl Recorder {
    fn has_text(&self, prefix: &str) -> bool {
        self.texts.iter().any(|(text, _)| text.starts_with(prefix))
    }

    fn has_line_of(&self, color: Color) -> bool {
        self.lines.iter().any(|(_, _, line)| *line == color)
    }

    /// The colour of the line from `from` that `matches` its other end.
    fn line_from(&self, from: Point, matches: impl Fn(Point) -> bool) -> Option<Color> {
        self.lines
            .iter()
            .find(|(start, end, _)| *start == from && matches(*end))
            .map(|(_, _, color)| *color)
    }
}

/// Helper: a window with a padded column holding an "Open" button.
fn window() -> (Ui, WidgetHandle) {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let column = ui.set_root(Column::new().padding(12.0));
    let button = ui.add_child(&column, Button::new("Open"));
    ui.layout();
    (ui, button)
}

fn point_at(ui: &Ui, position: Point) {
    ui.dispatch(Event::CursorMoved { position });
}

fn paint(ui: &Ui) -> Recorder {
    let mut recorder = Recorder::default();
    ui.paint(&mut recorder);
    recorder
}

#[test]
fn off_it_draws_nothing() {
    let (ui, button) = window();
    point_at(&ui, button.bounds().center());
    assert!(!ui.inspector());
    let recorder = paint(&ui);
    assert!(!recorder.has_text("Button  "));
    assert!(!recorder.has_text("min: "));
}

#[test]
fn it_describes_the_widget_under_the_pointer() {
    let (ui, button) = window();
    ui.set_inspector(true);
    point_at(&ui, button.bounds().center());
    let recorder = paint(&ui);
    let bounds = button.bounds();
    let header = format!(
        "Button  {:.0}x{:.0} @ {:.0},{:.0}",
        bounds.width, bounds.height, bounds.x, bounds.y
    );
    assert!(recorder.has_text(&header), "{:?}", recorder.texts);
    assert!(recorder.has_text("min: "));
    assert!(recorder.has_text("padding: "));
    assert!(recorder.has_text("text: Open"));
    // The window's own attributes are not repeated as properties.
    assert!(!recorder.has_text("type: "));
    assert!(!recorder.has_text("rect: "));
}

#[test]
fn between_widgets_it_describes_their_container_and_its_padding() {
    let (ui, _) = window();
    ui.set_inspector(true);
    point_at(&ui, Point::new(5.0, 290.0));
    let recorder = paint(&ui);
    assert!(recorder.has_text("Column  "), "{:?}", recorder.texts);
    assert!(recorder.has_text("padding: 12 12 12 12"));
}

#[test]
fn outside_the_window_only_the_guides_show() {
    let (ui, button) = window();
    ui.set_inspector(true);
    point_at(&ui, button.bounds().center());
    ui.dispatch(Event::CursorLeft);
    let recorder = paint(&ui);
    assert!(!recorder.has_text("Button  "));
    assert!(!recorder.lines.is_empty(), "the guides");
}

#[test]
fn a_hidden_widget_is_not_described() {
    let (ui, button) = window();
    ui.set_inspector(true);
    button.set_visible(false);
    ui.layout();
    point_at(&ui, Point::new(30.0, 30.0));
    let recorder = paint(&ui);
    assert!(!recorder.has_text("Button  "));
    assert!(!recorder.texts.iter().any(|(text, _)| text == "text: Open"));
}

#[test]
fn a_widget_squeezed_below_its_minimum_shows_red() {
    let red = Color::rgba(255, 38, 38, 230);
    // Room to spare: no red guide.
    let (ui, _) = window();
    ui.set_inspector(true);
    assert!(!paint(&ui).has_line_of(red));

    // A window narrower than the button's text.
    let ui = Ui::new();
    ui.set_size(Size::new(20.0, 10.0));
    ui.set_root(Button::new("A long button"));
    ui.layout();
    ui.set_inspector(true);
    assert!(paint(&ui).has_line_of(red));
}

#[test]
fn each_guide_shows_the_room_its_own_way() {
    let blue = Color::rgba(51, 140, 255, 140);
    let orange = Color::rgba(255, 166, 26, 230);
    // In a column, the button takes the whole width but only the height it
    // needs: room across, none down.
    let (ui, button) = window();
    ui.set_inspector(true);
    let recorder = paint(&ui);
    let bounds = button.bounds();
    // The bars, 20 px off its top and left edges.
    let width_bar = Point::new(bounds.x, bounds.y - 20.0);
    let height_bar = Point::new(bounds.x - 20.0, bounds.y);
    let across = recorder.line_from(width_bar, |end| end.y == width_bar.y && end.x > width_bar.x);
    let down = recorder.line_from(height_bar, |end| {
        end.x == height_bar.x && end.y > height_bar.y
    });
    assert_eq!(across, Some(blue));
    assert_eq!(down, Some(orange));
}

/// Helper: a type no loader knows.
struct Gauge;

impl Widget for Gauge {
    fn measure(&mut self, _ctx: &mut MeasureCtx, _available: Size) -> Size {
        Size::new(10.0, 10.0)
    }

    impl_widget_any!();
}

#[test]
fn a_type_that_cannot_load_is_named_in_red() {
    let ui = Ui::new();
    ui.set_size(Size::new(100.0, 100.0));
    ui.set_root(Gauge);
    ui.layout();
    ui.set_inspector(true);
    point_at(&ui, Point::new(50.0, 50.0));
    let recorder = paint(&ui);
    let red = Color::rgb(255, 38, 38);
    assert!(
        recorder
            .texts
            .iter()
            .any(|(text, color)| text.starts_with("Gauge  ") && *color == red)
    );
    assert!(recorder.has_text("no factory"));
}

#[test]
fn moving_the_pointer_repaints_while_it_shows() {
    let (ui, button) = window();
    let center = button.bounds().center();
    point_at(&ui, center);
    ui.take_dirty();
    // Off: moving within the same widget changes nothing to draw.
    point_at(&ui, center + Point::new(1.0, 0.0));
    assert!(!ui.is_dirty());

    ui.set_inspector(true);
    ui.take_dirty();
    point_at(&ui, center);
    assert!(ui.is_dirty(), "the box follows the pointer");
}

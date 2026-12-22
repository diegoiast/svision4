// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The input's caret blinks while the field has focus.

use std::{rc::Rc, time::Duration};

use svision_core::{ManualClock, prelude::*};

/// Half a blink: the caret is on for this long, then off for as long.
const HALF_BLINK: Duration = Duration::from_millis(500);

/// Counts the caret: a vertical line, drawn by a focused input.
#[derive(Default)]
struct Carets {
    lines: usize,
}

impl Painter for Carets {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, from: Point, to: Point, _color: Color, width: f32) {
        if from.x == to.x && width == 1.0 {
            self.lines += 1;
        }
    }
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for Carets {
    fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
}

/// Whether the caret is drawn in the window's next paint.
fn caret_drawn(ui: &Ui) -> bool {
    let mut carets = Carets::default();
    ui.paint(&mut carets);
    carets.lines > 0
}

/// A window with a text field, focused, on a clock the test moves.
fn focused_field() -> (Ui, WidgetHandle, Rc<ManualClock>) {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    ui.set_size(Size::new(300.0, 100.0));
    let root = ui.set_root(Column::new());
    let input = ui.add_child(&root, Input::with_text("text"));
    ui.layout();
    ui.set_focus(Some(input.id()));
    (ui, input, clock)
}

/// Moves the clock by `by` and runs the timers that are due.
fn advance(ui: &Ui, clock: &ManualClock, by: Duration) {
    clock.advance(by);
    ui.process_timers(clock.now());
}

#[test]
fn a_focused_field_shows_its_caret_then_blinks_it_off_and_on() {
    let (ui, _input, clock) = focused_field();
    assert!(caret_drawn(&ui), "the caret shows at once");

    advance(&ui, &clock, HALF_BLINK);
    assert!(!caret_drawn(&ui), "off in the second half of the blink");

    advance(&ui, &clock, HALF_BLINK);
    assert!(caret_drawn(&ui), "on again");
}

#[test]
fn an_unfocused_field_draws_no_caret_and_does_not_blink() {
    let (ui, _input, clock) = focused_field();
    ui.set_focus(None);
    assert!(!caret_drawn(&ui));
    assert_eq!(
        ui.process_timers(clock.now() + Duration::from_secs(5)),
        None,
        "no blink timer without focus"
    );
}

#[test]
fn typing_shows_the_caret_at_once_and_starts_the_blink_over() {
    let (ui, input, clock) = focused_field();
    advance(&ui, &clock, HALF_BLINK);
    assert!(!caret_drawn(&ui), "off before typing");

    ui.dispatch(Event::TextInput("x".to_string()));
    assert!(caret_drawn(&ui), "typing shows the caret");
    assert_eq!(
        input
            .cast::<Input>()
            .unwrap()
            .with(|input: &Input| input.text().to_string()),
        "textx",
        "the text was typed"
    );
}

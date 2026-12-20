// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Tooltips: when they show and hide, and where they go.

use std::rc::Rc;

use svision_core::{
    ManualClock, Tooltip,
    prelude::*,
    tooltip::{self, DELAY, QUICK_DELAY, place},
};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A column holding a label (no tooltip of its own) and two buttons with
/// tooltips; the column has one too.
struct Form {
    ui: Ui,
    clock: Rc<ManualClock>,
    column: WidgetHandle,
    label: WidgetHandle,
    first: WidgetHandle,
    second: WidgetHandle,
}

fn form() -> Form {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let label = ui.add_child(&column, Label::new("Name"));
    let first = ui.add_child(&column, Button::new("First"));
    let second = ui.add_child(&column, Button::new("Second"));
    ui.layout();
    column.set_tooltip("The form");
    first.set_tooltip("Does the first thing");
    second.set_tooltip("Does the second thing");
    Form {
        ui,
        clock,
        column,
        label,
        first,
        second,
    }
}

impl Form {
    fn move_to(&self, position: Point) {
        self.ui.dispatch(Event::CursorMoved { position });
    }

    /// Lets `by` pass, and shows what is due.
    fn wait(&self, by: Duration) -> Option<Tooltip> {
        self.clock.advance(by);
        self.ui.process_tooltip(self.ui.now());
        self.ui.tooltip()
    }

    fn text(&self) -> Option<String> {
        self.ui.tooltip().map(|tooltip| tooltip.text)
    }
}

#[test]
fn shows_after_the_pointer_rests() {
    let form = form();
    let point = form.first.bounds().center();
    form.move_to(point);
    assert_eq!(form.wait(DELAY - ms(1)), None);
    let shown = form.wait(ms(1)).expect("shown");
    assert_eq!(shown.text, "Does the first thing");
    assert_eq!(shown.anchor.origin(), point, "at the pointer");
}

#[test]
fn process_tooltip_says_when_it_is_due() {
    let form = form();
    form.move_to(form.first.bounds().center());
    let start = form.ui.now();
    assert_eq!(form.ui.process_tooltip(start), Some(start + DELAY));
    assert_eq!(form.ui.process_tooltip(start + DELAY), None);
    assert!(form.ui.tooltip().is_some());
}

#[test]
fn a_widget_without_one_shows_its_parents() {
    let form = form();
    form.move_to(form.label.bounds().center());
    form.wait(DELAY);
    assert_eq!(form.text().as_deref(), Some("The form"));
}

#[test]
fn stays_put_while_the_pointer_moves_within_the_widget() {
    let form = form();
    let bounds = form.first.bounds();
    form.move_to(bounds.center());
    let shown = form.wait(DELAY).unwrap();
    form.move_to(Point::new(bounds.x + 2.0, bounds.y + 2.0));
    assert_eq!(form.wait(ms(10)), Some(shown));
}

#[test]
fn moving_to_another_widget_shows_its_tooltip_quickly() {
    let form = form();
    form.move_to(form.first.bounds().center());
    form.wait(DELAY);
    form.move_to(form.second.bounds().center());
    assert_eq!(form.text(), None, "the first hides at once");
    assert_eq!(
        form.wait(QUICK_DELAY).unwrap().text,
        "Does the second thing"
    );
}

#[test]
fn after_a_while_the_next_takes_the_full_delay() {
    let form = form();
    form.move_to(form.first.bounds().center());
    form.wait(DELAY);
    form.move_to(Point::new(299.0, 199.0)); // the column: its own tooltip
    form.ui.dispatch(Event::CursorLeft);
    form.wait(tooltip::QUICK_AFTER);
    form.move_to(form.second.bounds().center());
    assert_eq!(form.wait(QUICK_DELAY), None);
    assert!(form.wait(DELAY - QUICK_DELAY).is_some());
}

#[test]
fn a_press_hides_it_until_the_pointer_moves_on() {
    let form = form();
    let point = form.first.bounds().center();
    form.move_to(point);
    form.wait(DELAY);
    form.ui.dispatch(Event::MouseDown {
        position: point,
        button: MouseButton::Left,
    });
    form.ui.dispatch(Event::MouseUp {
        position: point,
        button: MouseButton::Left,
    });
    assert_eq!(form.text(), None);
    form.move_to(Point::new(point.x + 1.0, point.y));
    assert_eq!(form.wait(DELAY * 2), None, "still over the same widget");
    form.move_to(form.second.bounds().center());
    assert!(form.wait(DELAY).is_some());
}

#[test]
fn a_key_or_the_wheel_hides_it() {
    let form = form();
    let point = form.first.bounds().center();
    form.move_to(point);
    form.wait(DELAY);
    form.ui.dispatch(Event::KeyDown {
        key: Key::Character('a'),
        modifiers: Modifiers::NONE,
    });
    assert_eq!(form.text(), None);

    form.move_to(form.second.bounds().center());
    form.wait(DELAY);
    form.ui.dispatch(Event::MouseWheel {
        position: form.second.bounds().center(),
        delta_x: 0.0,
        delta_y: 1.0,
    });
    assert_eq!(form.text(), None);
}

#[test]
fn leaving_the_window_or_losing_focus_hides_it() {
    let form = form();
    form.move_to(form.first.bounds().center());
    form.wait(DELAY);
    form.ui.dispatch(Event::CursorLeft);
    assert_eq!(form.text(), None);

    form.move_to(form.first.bounds().center());
    form.wait(DELAY);
    form.ui.dispatch(Event::FocusLost);
    assert_eq!(form.text(), None);
}

#[test]
fn a_pending_tooltip_is_cancelled_by_leaving() {
    let form = form();
    form.move_to(form.first.bounds().center());
    form.ui.dispatch(Event::CursorLeft);
    assert_eq!(form.wait(DELAY), None);
}

#[test]
fn changing_the_text_updates_it_in_place() {
    let form = form();
    form.move_to(form.first.bounds().center());
    let anchor = form.wait(DELAY).unwrap().anchor;
    form.first.set_tooltip("Something else");
    let shown = form.ui.tooltip().unwrap();
    assert_eq!(shown.text, "Something else");
    assert_eq!(shown.anchor, anchor);
    form.first.set_tooltip("");
    assert_eq!(form.text(), None, "empty: none");
    assert_eq!(form.first.tooltip(), None);
}

#[test]
fn removing_the_widget_hides_it() {
    let form = form();
    form.move_to(form.first.bounds().center());
    form.wait(DELAY);
    form.ui.remove(&form.first);
    assert_eq!(form.text(), None);
}

#[test]
fn widgets_without_tooltips_show_none() {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let button = ui.add_child(&column, Button::new("Plain"));
    ui.layout();
    ui.dispatch(Event::CursorMoved {
        position: button.bounds().center(),
    });
    clock.advance(DELAY * 2);
    assert_eq!(ui.process_tooltip(ui.now()), None);
    assert_eq!(ui.tooltip(), None);
    assert_eq!(button.tooltip(), None);
}

#[test]
fn size_fits_every_line() {
    let form = form();
    let one = Tooltip {
        text: "A line".into(),
        anchor: Rect::new(0.0, 0.0, 1.0, 1.0),
    };
    let two = Tooltip {
        text: "A line\nand a much longer second line".into(),
        anchor: one.anchor,
    };
    let (one, two) = (form.ui.tooltip_size(&one), form.ui.tooltip_size(&two));
    assert!(one.width > 0.0 && one.height > 0.0);
    assert!(two.width > one.width);
    assert!(two.height > one.height);
    let _ = &form.column;
}

#[test]
fn placed_below_the_anchor() {
    let screen = Rect::new(0.0, 0.0, 1000.0, 800.0);
    let anchor = Rect::new(100.0, 100.0, 24.0, 24.0);
    let at = place(anchor, Size::new(200.0, 30.0), screen);
    assert_eq!(at, Point::new(100.0, 124.0));
}

#[test]
fn placed_above_without_room_below() {
    let screen = Rect::new(0.0, 0.0, 1000.0, 800.0);
    let anchor = Rect::new(100.0, 780.0, 24.0, 24.0);
    let at = place(anchor, Size::new(200.0, 30.0), screen);
    assert_eq!(at, Point::new(100.0, 750.0));
}

#[test]
fn slid_to_stay_on_the_screen() {
    let screen = Rect::new(-1920.0, 0.0, 1920.0, 1080.0);
    let anchor = Rect::new(-50.0, 100.0, 24.0, 24.0);
    let at = place(anchor, Size::new(200.0, 30.0), screen);
    assert_eq!(at, Point::new(-200.0, 124.0));
}

/// A column with a progress bar and a spin box, which give their values.
fn values() -> (Ui, Rc<ManualClock>, WidgetHandle, WidgetHandle) {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let progress = ui.add_child(&column, ProgressBar::new().value(0.42));
    let spin = ui.add_child(&column, SpinBox::new().value(7));
    ui.layout();
    (ui, clock, progress, spin)
}

fn rest_on(ui: &Ui, clock: &ManualClock, widget: &WidgetHandle) -> Option<String> {
    ui.dispatch(Event::CursorMoved {
        position: widget.bounds().center(),
    });
    clock.advance(DELAY);
    ui.process_tooltip(ui.now());
    ui.tooltip().map(|tooltip| tooltip.text)
}

#[test]
fn a_progress_bar_shows_its_percentage() {
    let (ui, clock, progress, _) = values();
    assert_eq!(rest_on(&ui, &clock, &progress).as_deref(), Some("42%"));
    let anchor = ui.tooltip().unwrap().anchor;

    // It follows the value while it shows.
    progress.edit(|bar: &mut ProgressBar| bar.set_value(0.5));
    ui.process_tooltip(ui.now());
    let shown = ui.tooltip().unwrap();
    assert_eq!(shown.text, "50%");
    assert_eq!(shown.anchor, anchor, "in place");
}

#[test]
fn a_spin_box_shows_its_value() {
    let (ui, clock, _, spin) = values();
    assert_eq!(rest_on(&ui, &clock, &spin).as_deref(), Some("7"));
    spin.edit(|spin: &mut SpinBox| spin.set_value(9));
    ui.process_tooltip(ui.now());
    assert_eq!(ui.tooltip().unwrap().text, "9");
}

#[test]
fn a_tooltip_the_program_sets_wins_over_the_value() {
    let (ui, clock, progress, _) = values();
    progress.set_tooltip("Downloading");
    assert_eq!(
        rest_on(&ui, &clock, &progress).as_deref(),
        Some("Downloading")
    );
    progress.edit(|bar: &mut ProgressBar| bar.set_value(0.9));
    ui.process_tooltip(ui.now());
    assert_eq!(ui.tooltip().unwrap().text, "Downloading");
}

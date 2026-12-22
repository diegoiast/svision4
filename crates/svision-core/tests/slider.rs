// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT
//! The slider's mouse wheel, and a touchpad's two-finger scroll (which comes
//! as wheel events too): one step per event, up or right to increase.
use svision_core::prelude::*;
use svision_core::{Orientation, Slider, WidgetHandle};

/// A window of `size` with a slider from 0 to 100, starting at `value`.
fn window(value: f32) -> (Ui, WidgetHandle) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 40.0));
    let slider = ui.set_root(
        Slider::new(Orientation::Horizontal)
            .range(0.0, 100.0)
            .value(value),
    );
    ui.layout();
    (ui, slider)
}

fn value(slider: &WidgetHandle) -> f32 {
    slider
        .cast::<Slider>()
        .expect("a slider")
        .with(|slider: &Slider| slider.current_value())
}

fn wheel(ui: &Ui, position: Point, delta_x: f32, delta_y: f32) {
    ui.dispatch(Event::MouseWheel {
        position,
        delta_x,
        delta_y,
    });
}

#[test]
fn the_wheel_up_increases_and_down_decreases_by_a_key_step() {
    let (ui, slider) = window(50.0);
    let over = Point::new(150.0, 20.0);
    wheel(&ui, over, 0.0, 1.0);
    assert_eq!(value(&slider), 55.0, "one twentieth of the range up");
    wheel(&ui, over, 0.0, -1.0);
    wheel(&ui, over, 0.0, -1.0);
    assert_eq!(value(&slider), 45.0);
}

#[test]
fn a_touchpad_scroll_steps_once_per_event_whatever_its_size() {
    let (ui, slider) = window(0.0);
    let over = Point::new(150.0, 20.0);
    // A touchpad sends many small deltas: each is one step, not a fraction.
    for _ in 0..3 {
        wheel(&ui, over, 0.0, 0.2);
    }
    assert_eq!(value(&slider), 15.0);
}

#[test]
fn a_horizontal_scroll_also_steps() {
    let (ui, slider) = window(50.0);
    wheel(&ui, Point::new(150.0, 20.0), 1.0, 0.0);
    assert_eq!(value(&slider), 55.0);
}

#[test]
fn the_wheel_stops_at_the_ends_and_ignores_the_outside() {
    let (ui, slider) = window(98.0);
    wheel(&ui, Point::new(150.0, 20.0), 0.0, 1.0);
    wheel(&ui, Point::new(150.0, 20.0), 0.0, 1.0);
    assert_eq!(value(&slider), 100.0, "clamped at the maximum");
    wheel(&ui, Point::new(900.0, 900.0), 0.0, -1.0);
    assert_eq!(
        value(&slider),
        100.0,
        "outside the slider, the wheel does nothing"
    );
}

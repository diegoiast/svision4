// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A combo box and a line input are as tall as a push button in the same
//! row, whatever the theme's text size.

use svision_core::prelude::*;

fn heights(size: f32) -> (f32, f32, f32) {
    let ui = Ui::new();
    ui.set_theme(Style::Plasma.theme_sized(false, size));
    ui.set_size(Size::new(800.0, 200.0));
    let row = ui.set_root(Row::new());
    let button = ui.add_child(&row, Button::new("Button"));
    let combo = ui.add_child(&row, ComboBox::new(["One", "Two"]));
    let input = ui.add_child(&row, Input::new());
    ui.layout();
    (
        button.bounds().height,
        combo.bounds().height,
        input.bounds().height,
    )
}

#[test]
fn combo_box_and_input_are_as_tall_as_a_button() {
    for size in [13.333, 16.0, 26.667] {
        let (button, combo, input) = heights(size);
        assert_eq!(combo, button, "combo box at {size}px");
        assert_eq!(input, button, "line input at {size}px");
    }
}

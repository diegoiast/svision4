// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The mouse cursor's shape: the widget's own, the program's, inherited.

use svision_core::prelude::*;

fn move_to(ui: &Ui, position: Point) {
    ui.dispatch(Event::CursorMoved { position });
}

/// A column with a label, a text field with some text and a clear button,
/// and a spin box.
struct Form {
    ui: Ui,
    column: WidgetHandle,
    label: WidgetHandle,
    input: WidgetHandle,
    spin: WidgetHandle,
}

fn form() -> Form {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let label = ui.add_child(&column, Label::new("Name"));
    let input = ui.add_child(&column, Input::with_text("text").clear_button(true));
    let spin = ui.add_child(&column, SpinBox::new());
    ui.layout();
    Form {
        ui,
        column,
        label,
        input,
        spin,
    }
}

/// Where the text field's clear button is.
fn clear_button(form: &Form) -> Point {
    let bounds = form.input.bounds();
    let theme = form.ui.theme();
    let input = form.input.cast::<Input>().unwrap();
    let rects = input.with(|input: &Input| input.button_rects(bounds, theme.as_ref(), false));
    rects[0].1.center()
}

#[test]
fn the_arrow_is_the_default() {
    let form = form();
    assert_eq!(form.ui.cursor_shape(), CursorShape::Default, "no pointer");
    move_to(&form.ui, form.label.bounds().center());
    assert_eq!(form.ui.cursor_shape(), CursorShape::Default);
}

#[test]
fn text_fields_show_an_i_beam_but_not_over_their_buttons() {
    let form = form();
    let text = form.input.bounds();
    move_to(&form.ui, Point::new(text.x + 10.0, text.center().y));
    assert_eq!(form.ui.cursor_shape(), CursorShape::Text);
    move_to(&form.ui, clear_button(&form));
    assert_eq!(form.ui.cursor_shape(), CursorShape::Default);
}

#[test]
fn disabled_text_fields_show_the_arrow() {
    let form = form();
    form.input.set_enabled(false);
    move_to(&form.ui, form.input.bounds().center());
    assert_eq!(form.ui.cursor_shape(), CursorShape::Default);
}

#[test]
fn spin_boxes_show_an_i_beam_over_the_field_only() {
    let form = form();
    let (field, up, _) = form.ui.theme().spinbox_rects(form.spin.bounds());
    move_to(&form.ui, field.center());
    assert_eq!(form.ui.cursor_shape(), CursorShape::Text);
    move_to(&form.ui, up.center());
    assert_eq!(form.ui.cursor_shape(), CursorShape::Default);
}

#[test]
fn a_pressed_spin_button_keeps_the_arrow() {
    let form = form();
    let (_, up, _) = form.ui.theme().spinbox_rects(form.spin.bounds());
    move_to(&form.ui, up.center());
    form.ui.dispatch(Event::MouseDown {
        position: up.center(),
        button: MouseButton::Left,
    });
    assert_eq!(
        form.ui.cursor_shape(),
        CursorShape::Default,
        "held on the button"
    );
    form.ui.dispatch(Event::MouseUp {
        position: up.center(),
        button: MouseButton::Left,
    });
}

#[test]
fn a_shape_set_on_a_widget_wins_over_its_own() {
    let form = form();
    form.input.set_cursor_shape(Some(CursorShape::NotAllowed));
    assert_eq!(form.input.cursor_shape(), Some(CursorShape::NotAllowed));
    move_to(&form.ui, form.input.bounds().center());
    assert_eq!(form.ui.cursor_shape(), CursorShape::NotAllowed);
    form.input.set_cursor_shape(None);
    assert_eq!(form.ui.cursor_shape(), CursorShape::Text, "back to its own");
}

#[test]
fn a_shape_set_on_a_container_applies_inside_it() {
    let form = form();
    form.column.set_cursor_shape(Some(CursorShape::Help));
    move_to(&form.ui, form.label.bounds().center());
    assert_eq!(
        form.ui.cursor_shape(),
        CursorShape::Help,
        "the label has none"
    );
    let text = form.input.bounds();
    move_to(&form.ui, Point::new(text.x + 10.0, text.center().y));
    assert_eq!(
        form.ui.cursor_shape(),
        CursorShape::Text,
        "the field has its own"
    );
}

#[test]
fn a_drag_keeps_the_shape_of_the_widget_pressed() {
    let form = form();
    let text = form.input.bounds();
    let inside = Point::new(text.x + 10.0, text.center().y);
    move_to(&form.ui, inside);
    form.ui.dispatch(Event::MouseDown {
        position: inside,
        button: MouseButton::Left,
    });
    move_to(&form.ui, form.label.bounds().center());
    assert_eq!(form.ui.cursor_shape(), CursorShape::Text, "still selecting");
    form.ui.dispatch(Event::MouseUp {
        position: form.label.bounds().center(),
        button: MouseButton::Left,
    });
    assert_eq!(form.ui.cursor_shape(), CursorShape::Default, "released");
}

#[test]
fn leaving_the_window_goes_back_to_the_arrow() {
    let form = form();
    move_to(&form.ui, form.input.bounds().center());
    form.ui.dispatch(Event::CursorLeft);
    assert_eq!(form.ui.cursor_shape(), CursorShape::Default);
}

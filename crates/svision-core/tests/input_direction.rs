// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Text direction of an input field: Ctrl+Shift switches it, as on Windows
//! (left Shift for left to right, right Shift for right to left).

use std::{cell::Cell, rc::Rc};

use svision_core::prelude::*;
use svision_core::{ShiftSide, TextDirection};

fn field(text: &str) -> (Ui, TypedWidgetHandle<Input>) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new());
    let input = ui
        .add_child(&root, Input::with_text(text))
        .cast::<Input>()
        .unwrap();
    ui.layout();
    ui.set_focus(Some(input.id()));
    (ui, input)
}

fn direction(input: &TypedWidgetHandle<Input>) -> TextDirection {
    let out = Rc::new(Cell::new(TextDirection::Auto));
    let sink = out.clone();
    input.edit(move |i: &mut Input| sink.set(i.text_direction()));
    out.get()
}

fn shift_ctrl(ui: &Ui, side: ShiftSide) {
    ui.dispatch(Event::ModifiersChanged(Modifiers {
        ctrl: true,
        shift: true,
        shift_side: side,
        ..Modifiers::NONE
    }));
}

#[test]
fn left_shift_with_ctrl_makes_the_text_left_to_right() {
    let (ui, input) = field("abc");
    input.edit(|i: &mut Input| i.set_direction(TextDirection::RightToLeft));
    shift_ctrl(&ui, ShiftSide::Left);
    assert_eq!(direction(&input), TextDirection::LeftToRight);
}

#[test]
fn right_shift_with_ctrl_makes_the_text_right_to_left() {
    let (ui, input) = field("abc");
    shift_ctrl(&ui, ShiftSide::Right);
    assert_eq!(direction(&input), TextDirection::RightToLeft);
}

#[test]
fn without_the_side_ctrl_shift_toggles_the_direction() {
    let (ui, input) = field("abc");
    // Auto is left to right for Latin text: the first press makes it right
    // to left, the next one back.
    shift_ctrl(&ui, ShiftSide::Unspecified);
    assert_eq!(direction(&input), TextDirection::RightToLeft);
    ui.dispatch(Event::ModifiersChanged(Modifiers::NONE));
    shift_ctrl(&ui, ShiftSide::Unspecified);
    assert_eq!(direction(&input), TextDirection::LeftToRight);
}

#[test]
fn shift_alone_does_not_change_the_direction() {
    let (ui, input) = field("abc");
    ui.dispatch(Event::ModifiersChanged(Modifiers {
        shift: true,
        shift_side: ShiftSide::Right,
        ..Modifiers::NONE
    }));
    assert_eq!(direction(&input), TextDirection::Auto);
}

#[test]
fn holding_both_keys_switches_once() {
    let (ui, input) = field("abc");
    shift_ctrl(&ui, ShiftSide::Right);
    // The same two keys still held: no second switch.
    shift_ctrl(&ui, ShiftSide::Left);
    assert_eq!(direction(&input), TextDirection::RightToLeft);
}

fn click_at_left_edge(ui: &Ui, input: &TypedWidgetHandle<Input>) {
    let bounds = input.bounds();
    ui.dispatch(Event::MouseDown {
        position: Point::new(bounds.x + 6.0, bounds.y + bounds.height * 0.5),
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position: Point::new(bounds.x + 6.0, bounds.y + bounds.height * 0.5),
        button: MouseButton::Left,
    });
}

#[test]
fn left_to_right_text_sits_at_the_left_edge_of_the_field() {
    let (ui, input) = field("hello world");
    input.edit(|i: &mut Input| i.set_direction(TextDirection::LeftToRight));
    ui.layout();
    click_at_left_edge(&ui, &input);
    let cursor = Rc::new(Cell::new(usize::MAX));
    let sink = cursor.clone();
    input.edit(move |i: &mut Input| sink.set(i.cursor()));
    assert_eq!(cursor.get(), 0);
}

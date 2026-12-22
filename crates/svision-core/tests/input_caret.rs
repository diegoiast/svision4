// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Cursor movement and deletion in an input field work by grapheme cluster: a
//! letter with a combining accent is one step, not two.

use std::{cell::Cell, rc::Rc};

use svision_core::prelude::*;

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

fn key(ui: &Ui, key: Key) {
    ui.dispatch(Event::KeyDown {
        key,
        modifiers: Modifiers::default(),
    });
}

#[test]
fn backspace_removes_a_letter_with_its_accent() {
    // "a", then "e" with a combining acute accent: two letters, three
    // characters in the text.
    let (ui, input) = field("ae\u{301}");
    key(&ui, Key::Backspace);
    let text = Rc::new(Cell::new(String::new()));
    let sink = text.clone();
    input.edit(move |i: &mut Input| sink.set(i.text().to_string()));
    assert_eq!(text.take(), "a");
}

#[test]
fn the_left_arrow_steps_over_a_letter_with_its_accent() {
    let (ui, input) = field("ae\u{301}");
    key(&ui, Key::Left);
    let cursor = Rc::new(Cell::new(usize::MAX));
    let sink = cursor.clone();
    input.edit(move |i: &mut Input| sink.set(i.cursor()));
    // The accented letter starts at byte 1: one step from the end.
    assert_eq!(cursor.get(), 1);
}

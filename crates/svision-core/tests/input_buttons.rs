// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The side buttons of an input field keep their places: a button that comes
//! or goes (caps lock, clear, the text being empty) does not move the others,
//! so the text does not jump.

use std::{cell::RefCell, rc::Rc};

use svision_core::InputButtonKind;
use svision_core::prelude::*;

fn field(text: &str, password: bool) -> (Ui, TypedWidgetHandle<Input>) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new());
    let input = ui
        .add_child(&root, Input::with_text(text).password(password))
        .cast::<Input>()
        .unwrap();
    ui.layout();
    ui.set_focus(Some(input.id()));
    (ui, input)
}

/// The visible buttons with their rectangles, as the field lays them out.
fn buttons(ui: &Ui, input: &TypedWidgetHandle<Input>) -> Vec<(InputButtonKind, Rect)> {
    let theme = ui.theme();
    let bounds = input.bounds();
    let caps = ui.caps_lock();
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    input.edit(move |i: &mut Input| {
        *sink.borrow_mut() = i.button_rects(bounds, theme.as_ref(), caps);
    });
    out.take()
}

fn rect_of(buttons: &[(InputButtonKind, Rect)], kind: InputButtonKind) -> Option<Rect> {
    buttons.iter().find(|(k, _)| *k == kind).map(|(_, r)| *r)
}

#[test]
fn the_caps_lock_icon_does_not_move_the_reveal_button() {
    let (ui, input) = field("", true);
    ui.set_caps_lock(false);
    let off = buttons(&ui, &input);
    ui.set_caps_lock(true);
    let on = buttons(&ui, &input);
    let reveal_off = rect_of(&off, InputButtonKind::Reveal).expect("reveal shown");
    let reveal_on = rect_of(&on, InputButtonKind::Reveal).expect("reveal shown");
    assert_eq!(reveal_off, reveal_on);
    assert!(rect_of(&off, InputButtonKind::CapsLock).is_none());
    let caps = rect_of(&on, InputButtonKind::CapsLock).expect("caps lock shown");
    assert!(
        caps.x < reveal_on.x,
        "the indicator sits left of the reveal button"
    );
}

#[test]
fn the_clear_button_coming_and_going_does_not_move_the_others() {
    let (ui, input) = field("", true);
    ui.set_caps_lock(true);
    let empty = buttons(&ui, &input);
    assert!(
        rect_of(&empty, InputButtonKind::Clear).is_none(),
        "no clear on empty text"
    );
    let reveal_empty = rect_of(&empty, InputButtonKind::Reveal).unwrap();
    let caps_empty = rect_of(&empty, InputButtonKind::CapsLock).unwrap();

    input.edit(|i: &mut Input| i.set_text("secret"));
    let typed = buttons(&ui, &input);
    assert!(rect_of(&typed, InputButtonKind::Clear).is_some());
    assert_eq!(
        rect_of(&typed, InputButtonKind::Reveal).unwrap(),
        reveal_empty
    );
    assert_eq!(
        rect_of(&typed, InputButtonKind::CapsLock).unwrap(),
        caps_empty
    );
}

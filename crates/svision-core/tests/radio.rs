// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Radio button groups chosen by the program.

use std::{cell::RefCell, rc::Rc};

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: a group of Light and Dark, Light checked, recording `on_change`.
fn scheme() -> (Ui, WidgetHandle, Rc<RefCell<Vec<String>>>) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new());
    let changes = Rc::new(RefCell::new(Vec::new()));
    let record = changes.clone();
    let group = ui.add_child(
        &root,
        RadioButtonGroup::new().on_change(move |id| record.borrow_mut().push(id)),
    );
    ui.add_child(&group, RadioButton::new("Light").id("light").selected(true));
    ui.add_child(&group, RadioButton::new("Dark").id("dark"));
    ui.layout();
    changes.borrow_mut().clear();
    (ui, group, changes)
}

/// Helper: which radios are checked, in order.
fn checked(group: &WidgetHandle) -> Vec<bool> {
    group
        .children()
        .iter()
        .map(|radio| {
            let radio = radio.cast::<RadioButton>().unwrap();
            radio.with(|radio| radio.is_checked())
        })
        .collect()
}

#[test]
fn selecting_through_a_handle_shows_at_the_next_layout() {
    let (ui, group, changes) = scheme();
    let selected = group.edit(|group: &mut RadioButtonGroup| {
        group.select("dark", &Ui::new());
        group.selected_id().map(str::to_string)
    });
    assert_eq!(selected.flatten().as_deref(), Some("dark"));
    ui.layout();
    assert_eq!(checked(&group), [false, true]);
    assert!(
        changes.borrow().is_empty(),
        "the program's choice: no on_change"
    );
}

#[test]
fn a_click_after_the_programs_choice_still_counts() {
    let (ui, group, changes) = scheme();
    group.edit(|group: &mut RadioButtonGroup| group.select("dark", &Ui::new()));
    ui.layout();
    let light = group.children()[0].clone();
    let position = light.bounds().center();
    let button = MouseButton::Left;
    ui.dispatch(Event::MouseDown { position, button });
    ui.dispatch(Event::MouseUp { position, button });
    ui.layout();
    assert_eq!(checked(&group), [true, false]);
    assert_eq!(*changes.borrow(), ["light"]);
}

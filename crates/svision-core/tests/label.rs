// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A label's buddy: a click on the label focuses it.

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: a column with a label, the field it names and a button.
fn form() -> (Ui, WidgetHandle, WidgetHandle, WidgetHandle) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let label = ui.add_child(&column, Label::new("Username"));
    let input = ui.add_child(&column, Input::new());
    let button = ui.add_child(&column, Button::new("OK"));
    label.edit(|label: &mut Label| label.set_buddy(Some(input.id())));
    ui.layout();
    (ui, label, input, button)
}

/// Helper: a left click on `widget`.
fn click(ui: &Ui, widget: &WidgetHandle) {
    let position = widget.bounds().center();
    let button = MouseButton::Left;
    ui.dispatch(Event::MouseDown { position, button });
    ui.dispatch(Event::MouseUp { position, button });
}

#[test]
fn clicking_the_label_focuses_its_buddy() {
    let (ui, label, input, button) = form();
    ui.set_focus(Some(button.id()));
    click(&ui, &label);
    assert_eq!(ui.focused(), Some(input.id()));
    ui.dispatch(Event::TextInput("diego".to_string()));
    let text = input.cast::<Input>().unwrap();
    assert_eq!(text.with(|input| input.text().to_string()), "diego");
}

#[test]
fn a_label_without_a_buddy_takes_no_focus() {
    let (ui, label, _, button) = form();
    label.edit(|label: &mut Label| label.set_buddy(None));
    ui.set_focus(Some(button.id()));
    click(&ui, &label);
    assert_ne!(ui.focused(), Some(label.id()));
}

#[test]
fn a_disabled_or_hidden_buddy_is_not_focused() {
    let (ui, label, input, _) = form();
    input.set_enabled(false);
    click(&ui, &label);
    assert_ne!(ui.focused(), Some(input.id()));

    input.set_enabled(true);
    input.set_visible(false);
    ui.layout();
    click(&ui, &label);
    assert_ne!(ui.focused(), Some(input.id()));
}

#[test]
fn a_removed_buddy_is_forgotten() {
    let (ui, label, input, _) = form();
    input.remove();
    ui.layout();
    click(&ui, &label);
    assert_eq!(ui.focused(), None);
}

/// Helper: presses `key` with `modifiers`, a key down then a key up.
fn press(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

/// Helper: the form, its label marked `&Username`.
fn mnemonic_form() -> (Ui, WidgetHandle, WidgetHandle, WidgetHandle) {
    let (ui, label, input, button) = form();
    label.edit(|label: &mut Label| label.set_text("&Username"));
    ui.layout();
    ui.set_focus(Some(button.id()));
    (ui, label, input, button)
}

/// Helper: the text the label shows, from the drawn frame.
fn label_text(label: &WidgetHandle) -> (String, Option<char>) {
    label
        .with(|widget| {
            let label = widget.as_any().downcast_ref::<Label>().unwrap();
            (label.text().to_string(), widget.mnemonic())
        })
        .unwrap()
}

#[test]
fn alt_and_the_mnemonic_focus_the_buddy() {
    let (ui, _, input, _) = mnemonic_form();
    press(&ui, Key::Character('u'), Modifiers::ALT);
    assert_eq!(ui.focused(), Some(input.id()));
    let text = input.cast::<Input>().unwrap();
    assert_eq!(
        text.with(|input| input.text().to_string()),
        "",
        "nothing typed"
    );
}

#[test]
fn the_mnemonic_needs_alt_alone() {
    let (ui, _, input, button) = mnemonic_form();
    press(&ui, Key::Character('u'), Modifiers::NONE);
    press(&ui, Key::Character('u'), Modifiers::CTRL);
    press(&ui, Key::Character('x'), Modifiers::ALT);
    assert_eq!(ui.focused(), Some(button.id()));
    // Either case.
    press(&ui, Key::Character('U'), Modifiers::ALT);
    assert_eq!(ui.focused(), Some(input.id()));
}

#[test]
fn without_a_buddy_the_ampersand_is_text() {
    let (ui, label, _, button) = mnemonic_form();
    assert_eq!(label_text(&label), ("&Username".to_string(), Some('u')));
    label.edit(|label: &mut Label| label.set_buddy(None));
    assert_eq!(label_text(&label), ("&Username".to_string(), None));
    press(&ui, Key::Character('u'), Modifiers::ALT);
    assert_eq!(ui.focused(), Some(button.id()));
}

#[test]
fn a_disabled_buddy_leaves_the_key_to_another_label() {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 300.0));
    let column = ui.set_root(Column::new());
    let first = ui.add_child(&column, Label::new("&User"));
    let first_input = ui.add_child(&column, Input::new());
    let second = ui.add_child(&column, Label::new("&Url"));
    let second_input = ui.add_child(&column, Input::new());
    first.edit(|label: &mut Label| label.set_buddy(Some(first_input.id())));
    second.edit(|label: &mut Label| label.set_buddy(Some(second_input.id())));
    ui.layout();

    press(&ui, Key::Character('u'), Modifiers::ALT);
    assert_eq!(
        ui.focused(),
        Some(first_input.id()),
        "the first in the tree"
    );
    first_input.set_enabled(false);
    press(&ui, Key::Character('u'), Modifiers::ALT);
    assert_eq!(ui.focused(), Some(second_input.id()));
}

#[test]
fn the_programs_mnemonic_comes_first() {
    let (ui, _, input, _) = mnemonic_form();
    let ran = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = ran.clone();
    ui.add_action(Action::new("app.update", "&Update").on_trigger(move |_| flag.set(true)));
    press(&ui, Key::Character('u'), Modifiers::ALT);
    assert!(ran.get());
    assert_ne!(ui.focused(), Some(input.id()));
}

#[test]
fn a_hidden_label_has_no_mnemonic() {
    let (ui, label, input, _) = mnemonic_form();
    label.set_visible(false);
    ui.layout();
    press(&ui, Key::Character('u'), Modifiers::ALT);
    assert_ne!(ui.focused(), Some(input.id()));
}

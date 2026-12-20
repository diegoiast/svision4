// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The properties the JSON carries beyond a widget's own: the actions and
//! cursor a program gave a widget, its context menu, a menu's kind and
//! width, and an input's peek duration and key bindings.

use std::time::Duration;

use svision_core::{
    json::{WidgetLoader, serde_json::Value},
    prelude::*,
};

// Helpers used by the tests below; not tests themselves.

/// Helper: the JSON of the widget at child `index` of the root, without its
/// rectangle (a loaded window is not laid out until it is shown).
fn child(json: &Value, index: usize) -> Value {
    let mut child = json["root"]["children"][index].clone();
    child.as_object_mut().unwrap().remove("rect");
    child
}

/// Helper: a window of one widget, saved, loaded again; the widget's JSON
/// before and after.
fn round_trip(build: impl FnOnce(&Ui)) -> (Value, Value) {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    build(&ui);
    ui.layout();
    let saved = ui.to_json();
    let copy = Ui::new();
    let loader = WidgetLoader::new();
    copy.load_json(&saved, &loader).expect("loads");
    assert!(loader.warnings().is_empty(), "{:?}", loader.warnings());
    (child(&saved, 0), child(&copy.to_json(), 0))
}

#[test]
fn a_widgets_added_actions_cursor_and_context_menu_round_trip() {
    let (before, after) = round_trip(|ui| {
        let root = ui.set_root(Column::new());
        let label = ui.add_child(&root, Label::new("a label"));
        label.add_action(Action::new("app.go", "&Go").shortcut(Shortcut::parse("Ctrl+G").unwrap()));
        label.set_cursor_shape(Some(CursorShape::Pointer));
        label.set_context_menu(PopupMenu::new().action(Action::new("app.copy", "Copy")));
    });
    assert!(before.get("actions").is_some());
    assert_eq!(before["cursor"], "pointer");
    assert!(before.get("context_menu").is_some());
    assert_eq!(before, after);
}

#[test]
fn a_widgets_own_actions_are_not_saved() {
    let (before, _) = round_trip(|ui| {
        let root = ui.set_root(Column::new());
        ui.add_child(&root, Input::with_text("text"));
    });
    assert!(
        before.get("actions").is_none(),
        "the field's own edit actions"
    );
}

#[test]
fn a_list_menu_with_a_width_round_trips() {
    let (before, after) = round_trip(|ui| {
        let root = ui.set_root(Column::new());
        let menu = PopupMenu::new()
            .kind(MenuKind::List)
            .min_width(120.0)
            .action(Action::new("pick.one", "One"));
        ui.add_child(&root, Button::new("Pick").menu(menu));
    });
    assert_eq!(before["menu"]["kind"], "list");
    assert_eq!(before["menu"]["min_width"], 120.0);
    assert_eq!(before, after);
}

#[test]
fn a_plain_menu_is_saved_as_before() {
    let (before, _) = round_trip(|ui| {
        let root = ui.set_root(Column::new());
        let menu = PopupMenu::new().action(Action::new("pick.one", "One"));
        ui.add_child(&root, Button::new("Pick").menu(menu));
    });
    assert!(before["menu"].is_array(), "the list of items, as before");
}

#[test]
fn an_inputs_peek_duration_and_key_bindings_round_trip() {
    let bindings = TextKeyBindings::empty()
        .bind(Key::Left, Modifiers::NONE, EditAction::MoveLeft)
        .bind(Key::Character('z'), Modifiers::CTRL, EditAction::Undo);
    let (before, after) = round_trip(|ui| {
        let root = ui.set_root(Column::new());
        ui.add_child(
            &root,
            Input::with_text("text")
                .reveal_peek(Duration::from_millis(2500))
                .key_bindings(bindings.clone()),
        );
    });
    assert_eq!(before["reveal_peek"], 2.5);
    assert_eq!(before["key_bindings"].as_array().map(Vec::len), Some(2));
    assert_eq!(before, after);
}

#[test]
fn an_input_with_the_defaults_saves_neither() {
    let (before, _) = round_trip(|ui| {
        let root = ui.set_root(Column::new());
        ui.add_child(&root, Input::with_text("text"));
    });
    assert!(before.get("reveal_peek").is_none());
    assert!(before.get("key_bindings").is_none());
}

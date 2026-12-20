// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Actions the program adds to any widget (`WidgetHandle::add_action`).

use std::{cell::Cell, rc::Rc};

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: presses `key` with `modifiers`, a key down then a key up.
fn press(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

/// Helper: an action with `shortcut`, counting its runs.
fn counted(id: &'static str, shortcut: &str) -> (Action, Rc<Cell<u32>>) {
    let runs = Rc::new(Cell::new(0));
    let counter = runs.clone();
    let action = Action::new(id, id)
        .shortcut(Shortcut::parse(shortcut).unwrap())
        .on_trigger(move |_| counter.set(counter.get() + 1));
    (action, runs)
}

/// Helper: a window with two groups, each a column with a button and a
/// text field.
struct Window {
    ui: Ui,
    left: WidgetHandle,
    left_button: WidgetHandle,
    left_field: WidgetHandle,
    right_field: WidgetHandle,
}

fn window() -> Window {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let root = ui.set_root(Row::new());
    let left = ui.add_child(&root, Column::new());
    let left_button = ui.add_child(&left, Button::new("Left"));
    let left_field = ui.add_child(
        &left,
        Input::with_text("left").key_bindings(TextKeyBindings::for_platform(KeyPlatform::Linux)),
    );
    let right = ui.add_child(&root, Column::new());
    let right_field = ui.add_child(&right, Input::with_text("right"));
    ui.layout();
    Window {
        ui,
        left,
        left_button,
        left_field,
        right_field,
    }
}

#[test]
fn any_widget_takes_actions() {
    let w = window();
    let (action, runs) = counted("button.go", "Ctrl+G");
    w.left_button.add_action(action);
    w.ui.set_focus(Some(w.left_button.id()));
    press(&w.ui, Key::Character('g'), Modifiers::CTRL);
    assert_eq!(runs.get(), 1);
    assert!(w.left_button.trigger_action("button.go"));
    assert_eq!(runs.get(), 2);
    let ids: Vec<String> = w
        .left_button
        .actions()
        .iter()
        .map(|action| action.id().to_string())
        .collect();
    assert_eq!(ids, ["button.go"]);
}

#[test]
fn a_containers_actions_work_while_focus_is_inside_it() {
    let w = window();
    let (action, runs) = counted("group.refresh", "Ctrl+R");
    w.left.add_action(action);

    w.ui.set_focus(Some(w.left_field.id()));
    press(&w.ui, Key::Character('r'), Modifiers::CTRL);
    assert_eq!(runs.get(), 1, "the field is inside the column");

    w.ui.set_focus(Some(w.right_field.id()));
    press(&w.ui, Key::Character('r'), Modifiers::CTRL);
    assert_eq!(runs.get(), 1, "the other column's field is not");
}

#[test]
fn the_callback_gets_the_widget() {
    let w = window();
    let seen = Rc::new(Cell::new(None));
    let record = seen.clone();
    let action = Action::new("Upper", "field.upper")
        .shortcut(Shortcut::parse("Ctrl+U").unwrap())
        .on_trigger(move |ctx| {
            record.set(ctx.widget.as_ref().map(|widget| widget.id()));
            ctx.with_widget(|input: &mut Input, ctx| {
                let upper = input.text().to_uppercase();
                input.set_text(upper);
                ctx.invalidate();
            });
        });
    w.left_field.add_action(action);
    w.ui.set_focus(Some(w.left_field.id()));
    press(&w.ui, Key::Character('u'), Modifiers::CTRL);
    assert_eq!(seen.get(), Some(w.left_field.id()));
    let text = w.left_field.cast::<Input>().unwrap();
    assert_eq!(text.with(|input| input.text().to_string()), "LEFT");
}

#[test]
fn an_added_action_takes_a_shortcut_over() {
    let w = window();
    let (mine, runs) = counted("my.copy", "Ctrl+C");
    w.left_field.add_action(mine.clone());
    w.ui.set_focus(Some(w.left_field.id()));
    press(&w.ui, Key::Character('a'), Modifiers::CTRL);
    press(&w.ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(runs.get(), 1);
    assert_eq!(
        w.ui.clipboard().text(),
        None,
        "the field's Copy did not run"
    );

    // Disabled, it leaves the key to the field's own.
    mine.set_enabled(false);
    press(&w.ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(w.ui.clipboard().text().as_deref(), Some("left"));
}

#[test]
fn the_widgets_own_actions_come_first_in_its_list() {
    let w = window();
    let (action, _) = counted("field.extra", "Ctrl+J");
    w.left_field.add_action(action);
    let ids: Vec<String> = w
        .left_field
        .actions()
        .iter()
        .map(|action| action.id().to_string())
        .collect();
    assert_eq!(ids.first().map(String::as_str), Some(StandardAction::UNDO));
    assert_eq!(ids.last().map(String::as_str), Some("field.extra"));
}

#[test]
fn adding_again_replaces_and_removing_removes() {
    let w = window();
    let (first, first_runs) = counted("go", "Ctrl+G");
    let (second, second_runs) = counted("go", "Ctrl+G");
    w.left_button.add_action(first);
    w.left_button.add_action(second);
    assert!(w.left_button.trigger_action("go"));
    assert_eq!((first_runs.get(), second_runs.get()), (0, 1));

    assert!(w.left_button.remove_action("go"));
    assert!(!w.left_button.remove_action("go"));
    assert!(!w.left_button.trigger_action("go"));
    // A widget's own actions cannot be removed this way.
    assert!(!w.left_field.remove_action(StandardAction::COPY));
    assert!(w.left_field.action(StandardAction::COPY).is_some());
}

#[test]
fn actions_go_with_their_widget() {
    let w = window();
    let (action, runs) = counted("group.refresh", "Ctrl+R");
    w.left.add_action(action.clone());
    w.ui.set_focus(Some(w.left_field.id()));
    w.left.remove();
    press(&w.ui, Key::Character('r'), Modifiers::CTRL);
    assert_eq!(runs.get(), 0);
    assert!(w.left.actions().is_empty());
}

#[test]
fn the_window_and_a_widget_with_one_shortcut() {
    let w = window();
    let (window_action, window_runs) = counted("window.find", "Ctrl+F");
    let (field_action, field_runs) = counted("field.find", "Ctrl+F");
    w.ui.add_action(window_action);
    w.right_field.add_action(field_action);

    w.ui.set_focus(Some(w.right_field.id()));
    press(&w.ui, Key::Character('f'), Modifiers::CTRL);
    assert_eq!(
        (field_runs.get(), window_runs.get()),
        (1, 0),
        "nearest first"
    );

    w.ui.set_focus(Some(w.left_field.id()));
    press(&w.ui, Key::Character('f'), Modifiers::CTRL);
    assert_eq!((field_runs.get(), window_runs.get()), (1, 1));
}

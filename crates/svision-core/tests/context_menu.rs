// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Context menus: a right click opens the menu of the widget under it, or
//! of its nearest parent with one; the program's menu wins over the
//! widget's own; Shift+F10 opens the focused widget's; and a menu bar with
//! its context menus is saved and loads back.

use std::cell::Cell;
use std::rc::Rc;

use svision_core::{
    json::{WidgetLoader, serde_json},
    prelude::*,
};

// Helpers used by the tests below; not tests themselves.

/// Helper: the labels of the menu showing; "none" when none is.
fn labels(ui: &Ui) -> Vec<String> {
    ui.menu()
        .map(|menu| {
            menu.items()
                .iter()
                .map(|item| match item {
                    MenuItem::Action(action) => action.label(),
                    MenuItem::Submenu(submenu) => submenu.label(),
                    MenuItem::Separator => "-".to_string(),
                })
                .collect()
        })
        .unwrap_or_else(|| vec!["none".to_string()])
}

/// Helper: a menu of one action, titled `title`.
fn menu(title: &str) -> PopupMenu {
    PopupMenu::new().action(Action::new(title, "test.item"))
}

/// Helper: a right click at `at`: pressed, then released.
fn right_click(ui: &Ui, at: Point) {
    ui.dispatch(Event::MouseDown {
        position: at,
        button: MouseButton::Right,
    });
    ui.dispatch(Event::MouseUp {
        position: at,
        button: MouseButton::Right,
    });
}

/// Helper: the centre of a widget.
fn center(handle: &WidgetHandle) -> Point {
    handle.bounds().center()
}

/// Helper: a column holding a label, in a window.
fn window() -> (Ui, WidgetHandle, WidgetHandle) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new());
    let label = ui.add_child(&root, Label::new("a label"));
    ui.layout();
    (ui, root, label)
}

#[test]
fn a_right_click_opens_the_menu_of_the_widget_under_it() {
    let (ui, root, label) = window();
    root.set_context_menu(menu("Parent"));
    label.set_context_menu(menu("Own"));
    right_click(&ui, center(&label));
    assert_eq!(labels(&ui), ["Own"]);
    assert!(ui.menu().is_some());
}

#[test]
fn the_nearest_parent_with_a_menu_is_used_when_the_widget_has_none() {
    let (ui, root, label) = window();
    root.set_context_menu(menu("Parent"));
    right_click(&ui, center(&label));
    assert_eq!(labels(&ui), ["Parent"]);
}

#[test]
fn a_widget_without_any_menu_opens_none() {
    let (ui, _, label) = window();
    right_click(&ui, center(&label));
    assert_eq!(labels(&ui), ["none"]);
}

#[test]
fn a_right_click_keeps_the_focus_where_it_was() {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new());
    let field = ui.add_child(&root, Input::with_text("text"));
    ui.layout();
    ui.set_focus(Some(field.id()));
    right_click(&ui, center(&field));
    assert_eq!(ui.focused(), Some(field.id()));
    assert_ne!(labels(&ui), ["none"], "the field's own menu opened");
}

#[test]
fn shift_f10_opens_the_focused_widgets_menu_at_it() {
    let (ui, _, label) = window();
    label.set_context_menu(menu("Own"));
    ui.set_focus(Some(label.id()));
    ui.dispatch(Event::KeyDown {
        key: Key::F10,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::NONE
        },
    });
    assert_eq!(labels(&ui), ["Own"]);
    let rect = ui.menu_item_rect(0).unwrap();
    assert!(rect.width > 0.0);
}

#[test]
fn a_program_menu_wins_over_the_widgets_own() {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new());
    let field = ui.add_child(&root, Input::with_text("text"));
    ui.layout();
    field.set_context_menu(menu("Program"));
    right_click(&ui, center(&field));
    assert_eq!(labels(&ui), ["Program"]);
}

#[test]
fn a_menu_bar_triggers_its_actions_from_the_context_menu_of_the_window() {
    let triggered = Rc::new(Cell::new(0));
    let count = triggered.clone();
    let save = Action::new("Save", "test.save").on_trigger(move |_| count.set(count.get() + 1));
    let (ui, root, label) = window();
    root.set_context_menu(PopupMenu::new().action(save));
    right_click(&ui, center(&label));
    assert_eq!(labels(&ui), ["Save"], "the window's menu opened");
    // Where Save is, before the menu may close under the pointer.
    let at = ui.menu_item_rect(0).unwrap().center();
    ui.menu_event(Event::MouseDown {
        position: at,
        button: MouseButton::Left,
    });
    ui.menu_event(Event::MouseUp {
        position: at,
        button: MouseButton::Left,
    });
    assert_eq!(triggered.get(), 1);
}

#[test]
fn a_menu_bar_with_submenus_and_context_menus_loads_back_as_it_was() {
    let file = PopupMenu::new()
        .action(Action::new("&Open", "file.open"))
        .separator()
        .submenu("&Recent", menu("Notes"));
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new());
    ui.add_child(&root, MenuBar::new().menu("&File", file));
    let label = ui.add_child(&root, Label::new("a label"));
    label.set_context_menu(menu("Own"));
    ui.layout();

    let saved = ui.to_json();
    let loaded = Ui::new();
    loaded.set_size(Size::new(300.0, 200.0));
    loaded
        .load_json(&saved, &WidgetLoader::new())
        .expect("loads");
    loaded.layout();
    let again = loaded.to_json();
    assert_eq!(
        serde_json::to_string(&saved).unwrap(),
        serde_json::to_string(&again).unwrap()
    );
}

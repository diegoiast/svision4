// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Popup menus: a text field's context menu, the keyboard and the pointer
//! in it.

use std::{cell::Cell, rc::Rc};

use svision_core::{menu::place, prelude::*};

// Helpers used by the tests below; not tests themselves.

/// Helper: presses `key` with `modifiers`, a key down then a key up.
fn press(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

/// Helper: a focused text field with Linux keys holding `text`, all
/// selected.
fn field(text: &str) -> (Ui, TypedWidgetHandle<Input>) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 100.0));
    let column = ui.set_root(Column::new());
    let input = ui
        .add_child(
            &column,
            Input::with_text(text).key_bindings(TextKeyBindings::for_platform(KeyPlatform::Linux)),
        )
        .cast::<Input>()
        .unwrap();
    ui.layout();
    ui.set_focus(Some(input.id()));
    press(&ui, Key::Character('a'), Modifiers::CTRL);
    (ui, input)
}

/// Helper: the field's text.
fn text(input: &TypedWidgetHandle<Input>) -> String {
    input.with(|input| input.text().to_string())
}

/// Helper: a point of the field: `x` from its left, in the middle.
fn in_field(input: &TypedWidgetHandle<Input>, x: f32) -> Point {
    let bounds = input.bounds();
    Point::new(bounds.x + x, bounds.y + bounds.height / 2.0)
}

/// Helper: right clicks at `at`.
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

/// Helper: the titles of the menu showing; separators as "-".
fn titles(ui: &Ui) -> Vec<String> {
    ui.menu()
        .unwrap()
        .items()
        .iter()
        .map(|item| match item {
            MenuItem::Action(action) => action.title(),
            MenuItem::Separator => "-".to_string(),
            MenuItem::Submenu(submenu) => submenu.label(),
        })
        .collect()
}

/// Helper: the middle of the menu's item `index`, in its window.
fn item_center(ui: &Ui, index: usize) -> Point {
    let rect = ui.menu_item_rect(index).unwrap();
    Point::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
}

/// Helper: clicks the menu's item `index`, in the menu's window.
fn click_item(ui: &Ui, index: usize) {
    let at = item_center(ui, index);
    ui.menu_event(Event::CursorMoved { position: at });
    ui.menu_event(Event::MouseDown {
        position: at,
        button: MouseButton::Left,
    });
    ui.menu_event(Event::MouseUp {
        position: at,
        button: MouseButton::Left,
    });
}

const UNDO: usize = 0;
const REDO: usize = 1;
const CUT: usize = 3;
const COPY: usize = 4;
const PASTE: usize = 5;
const SELECT_ALL: usize = 8;
const DIRECTION: usize = 10;

#[test]
fn a_right_click_opens_the_fields_menu() {
    let (ui, input) = field("abc");
    assert_eq!(ui.popup(), None);
    let at = in_field(&input, 5.0);
    right_click(&ui, at);
    let popup = ui.popup().expect("a menu");
    assert_eq!(popup.at, at);
    assert_eq!(
        titles(&ui),
        [
            "&Undo",
            "&Redo",
            "-",
            "Cu&t",
            "&Copy",
            "&Paste",
            "&Delete",
            "-",
            "Select &All",
            "-",
            "Text direction",
            "Insert Unicode control"
        ]
    );
    let size = ui.menu_size().unwrap();
    assert!(size.width > 0.0 && size.height > 0.0);
    assert!(ui.take_menu_dirty(), "the host paints it");
    assert!(!ui.take_menu_dirty());
}

#[test]
fn the_menu_shows_what_can_run() {
    let (ui, input) = field("abc");
    input.edit(|input| input.set_readonly(true));
    right_click(&ui, in_field(&input, 5.0));
    let menu = ui.menu().unwrap();
    let enabled: Vec<bool> = (0..9).map(|index| menu.is_enabled(index)).collect();
    // Undo, Redo, the separator, Cut, Copy, Paste, Delete, the separator,
    // Select All.
    assert_eq!(
        enabled,
        [false, false, false, false, true, false, false, false, true]
    );
}

#[test]
fn a_right_click_outside_the_selection_moves_the_cursor() {
    let (ui, input) = field("abc def");
    press(&ui, Key::Home, Modifiers::NONE);
    press(&ui, Key::Right, Modifiers::SHIFT);
    // After the text, outside "a".
    right_click(&ui, in_field(&input, 150.0));
    assert_eq!(input.with(|input| input.selection()), None);
    assert_eq!(input.with(|input| input.cursor()), 7);
    assert!(!ui.menu().unwrap().is_enabled(COPY), "nothing selected");
}

#[test]
fn a_right_click_in_the_selection_keeps_it() {
    let (ui, input) = field("abc def");
    right_click(&ui, in_field(&input, 10.0));
    assert_eq!(input.with(|input| input.selection()), Some(0..7));
}

#[test]
fn clicking_an_item_triggers_it_and_closes_the_menu() {
    let (ui, input) = field("abc");
    right_click(&ui, in_field(&input, 5.0));
    click_item(&ui, CUT);
    assert_eq!(ui.popup(), None);
    assert_eq!(text(&input), "");
    assert_eq!(ui.clipboard().text().as_deref(), Some("abc"));

    right_click(&ui, in_field(&input, 5.0));
    click_item(&ui, PASTE);
    assert_eq!(text(&input), "abc");
}

#[test]
fn the_pointer_highlights_enabled_items_only() {
    let (ui, input) = field("abc");
    input.edit(|input| input.set_readonly(true));
    right_click(&ui, in_field(&input, 5.0));
    ui.take_menu_dirty();
    ui.menu_event(Event::CursorMoved {
        position: item_center(&ui, COPY),
    });
    assert_eq!(ui.menu_highlighted(), Some(COPY));
    assert!(ui.take_menu_dirty(), "repainted");
    ui.menu_event(Event::CursorMoved {
        position: item_center(&ui, CUT),
    });
    assert_eq!(ui.menu_highlighted(), None, "Cut is disabled");
    ui.menu_event(Event::CursorMoved {
        position: item_center(&ui, 2),
    });
    assert_eq!(ui.menu_highlighted(), None, "a separator");

    // A release on a disabled item does nothing.
    let at = item_center(&ui, CUT);
    ui.menu_event(Event::MouseUp {
        position: at,
        button: MouseButton::Left,
    });
    assert!(ui.popup().is_some());
    assert_eq!(text(&input), "abc");
}

#[test]
fn arrows_move_over_the_enabled_items() {
    let (ui, input) = field("abc");
    press(&ui, Key::End, Modifiers::NONE);
    right_click(&ui, in_field(&input, 150.0));
    // Nothing selected: Paste and Select All only.
    press(&ui, Key::Down, Modifiers::NONE);
    assert_eq!(ui.menu_highlighted(), Some(PASTE));
    press(&ui, Key::Down, Modifiers::NONE);
    assert_eq!(ui.menu_highlighted(), Some(SELECT_ALL));
    // The submenus are enabled items too: Text direction comes next.
    press(&ui, Key::Down, Modifiers::NONE);
    assert_eq!(ui.menu_highlighted(), Some(DIRECTION), "the submenu");
    press(&ui, Key::Up, Modifiers::NONE);
    assert_eq!(ui.menu_highlighted(), Some(SELECT_ALL));
    press(&ui, Key::Home, Modifiers::NONE);
    assert_eq!(ui.menu_highlighted(), Some(PASTE));

    press(&ui, Key::Down, Modifiers::NONE);
    press(&ui, Key::Enter, Modifiers::NONE);
    assert_eq!(ui.popup(), None);
    assert_eq!(input.with(|input| input.selection()), Some(0..3));
}

#[test]
fn a_letter_triggers_its_item() {
    let (ui, input) = field("abc");
    right_click(&ui, in_field(&input, 5.0));
    press(&ui, Key::Character('c'), Modifiers::NONE);
    assert_eq!(ui.popup(), None);
    assert_eq!(ui.clipboard().text().as_deref(), Some("abc"));
    assert_eq!(text(&input), "abc", "not typed");

    right_click(&ui, in_field(&input, 5.0));
    press(&ui, Key::Character('D'), Modifiers::SHIFT);
    assert_eq!(text(&input), "", "&Delete");
}

#[test]
fn a_letter_of_a_disabled_item_does_nothing() {
    let (ui, input) = field("abc");
    input.edit(|input| input.set_readonly(true));
    right_click(&ui, in_field(&input, 5.0));
    press(&ui, Key::Character('t'), Modifiers::NONE);
    assert!(ui.popup().is_some());
    assert_eq!(text(&input), "abc");
}

#[test]
fn escape_closes_the_menu() {
    let (ui, input) = field("abc");
    right_click(&ui, in_field(&input, 5.0));
    press(&ui, Key::Escape, Modifiers::NONE);
    assert_eq!(ui.popup(), None);
    assert_eq!(text(&input), "abc");
    // Keys reach the field again.
    press(&ui, Key::Character('x'), Modifiers::NONE);
    assert_eq!(text(&input), "x");
}

#[test]
fn keys_do_not_reach_the_field_while_the_menu_shows() {
    let (ui, input) = field("abc");
    right_click(&ui, in_field(&input, 5.0));
    press(&ui, Key::Character('x'), Modifiers::CTRL);
    press(&ui, Key::Backspace, Modifiers::NONE);
    ui.dispatch(Event::TextInput("q".to_string()));
    assert_eq!(text(&input), "abc");
    assert!(ui.popup().is_some());
}

#[test]
fn a_press_elsewhere_closes_the_menu_and_does_nothing_more() {
    let (ui, input) = field("abc def");
    right_click(&ui, in_field(&input, 5.0));
    ui.dispatch(Event::MouseDown {
        position: in_field(&input, 150.0),
        button: MouseButton::Left,
    });
    assert_eq!(ui.popup(), None);
    assert_eq!(
        input.with(|input| input.selection()),
        Some(0..7),
        "the press did not reach the field"
    );
}

#[test]
fn a_new_menu_has_a_new_serial() {
    let (ui, input) = field("abc");
    let at = in_field(&input, 5.0);
    right_click(&ui, at);
    let first = ui.popup().unwrap();
    ui.close_menu();
    right_click(&ui, at);
    assert_ne!(ui.popup().unwrap().serial, first.serial);
}

#[test]
fn the_program_opens_its_own_menu() {
    let ui = Ui::new();
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let save = Action::new("&Save", "file.save").on_trigger(move |ctx| {
        assert!(ctx.widget.is_none());
        counter.set(counter.get() + 1);
    });
    ui.popup_menu(PopupMenu::new(), Point::ZERO, None);
    assert_eq!(ui.popup(), None, "an empty menu does not open");
    ui.popup_menu(PopupMenu::new().action(save), Point::new(5.0, 5.0), None);
    press(&ui, Key::Character('s'), Modifiers::NONE);
    assert_eq!(calls.get(), 1);
}

#[test]
fn menus_stay_on_the_screen() {
    let screen = Rect::new(0.0, 0.0, 1000.0, 800.0);
    let size = Size::new(200.0, 150.0);
    assert_eq!(
        place(Point::new(10.0, 10.0), size, screen),
        Point::new(10.0, 10.0)
    );
    assert_eq!(
        place(Point::new(900.0, 700.0), size, screen),
        Point::new(700.0, 550.0),
        "flipped left and up"
    );
    assert_eq!(
        place(Point::new(900.0, 100.0), Size::new(950.0, 100.0), screen),
        Point::new(0.0, 100.0),
        "too wide either way: kept on it"
    );
}

#[test]
fn alt_repaints_the_menu() {
    // Themes may underline mnemonics only while Alt is held.
    let (ui, input) = field("abc");
    right_click(&ui, in_field(&input, 5.0));
    ui.take_menu_dirty();
    ui.dispatch(Event::ModifiersChanged(Modifiers::ALT));
    assert!(ui.take_menu_dirty());
    assert!(ui.popup().is_some());
}

#[test]
fn undo_and_redo_from_the_menu() {
    let (ui, input) = field("abc");
    right_click(&ui, in_field(&input, 5.0));
    let menu = ui.menu().unwrap();
    assert!(!menu.is_enabled(UNDO), "nothing to undo yet");
    assert!(!menu.is_enabled(REDO));
    click_item(&ui, CUT);
    assert_eq!(text(&input), "");

    right_click(&ui, in_field(&input, 5.0));
    let menu = ui.menu().unwrap();
    assert!(menu.is_enabled(UNDO));
    assert!(!menu.is_enabled(REDO));
    click_item(&ui, UNDO);
    assert_eq!(text(&input), "abc");

    right_click(&ui, in_field(&input, 5.0));
    assert!(ui.menu().unwrap().is_enabled(REDO));
    // &Redo, by its letter.
    press(&ui, Key::Character('r'), Modifiers::NONE);
    assert_eq!(text(&input), "");
}

#[test]
fn a_read_only_field_cannot_undo() {
    let (ui, input) = field("abc");
    press(&ui, Key::Character('x'), Modifiers::CTRL);
    input.edit(|input| input.set_readonly(true));
    right_click(&ui, in_field(&input, 5.0));
    assert!(!ui.menu().unwrap().is_enabled(UNDO));
}

#[test]
fn a_menu_item_toggles_its_action() {
    let ui = Ui::new();
    let wrap = Action::new("&Word Wrap", "view.wrap").checkable();
    let menu = PopupMenu::new().action(wrap.clone());
    ui.popup_menu(menu.clone(), Point::new(5.0, 5.0), None);
    click_item(&ui, 0);
    assert!(wrap.is_checked());
    assert!(ui.menu().is_none(), "it closes, as for any item");
    ui.popup_menu(menu, Point::new(5.0, 5.0), None);
    press(&ui, Key::Character('w'), Modifiers::NONE);
    assert!(!wrap.is_checked());
}

#[test]
fn a_checkable_item_makes_room_for_its_check() {
    let ui = Ui::new();
    ui.set_theme(std::rc::Rc::new(GnomeTheme::light()));
    let width = |action: Action| {
        ui.popup_menu(PopupMenu::new().action(action), Point::ZERO, None);
        let width = ui.menu_size().unwrap().width;
        ui.close_menu();
        width
    };
    let plain = width(Action::new("&Word Wrap", "view.wrap"));
    let checkable = width(Action::new("&Word Wrap", "view.wrap").checkable());
    assert_eq!(
        checkable - plain,
        GnomeTheme::light().menu_metrics().check_width
    );

    // macOS leaves room always.
    ui.set_theme(std::rc::Rc::new(MacOSTheme::light()));
    let plain = width(Action::new("&Word Wrap", "view.wrap"));
    let checkable = width(Action::new("&Word Wrap", "view.wrap").checked(true));
    assert_eq!(checkable, plain);
}

#[test]
fn hidden_actions_and_the_separators_they_leave_are_not_shown() {
    let action = |id, visible| Action::new(id, id).visible(visible);
    let menu = PopupMenu::new()
        .separator()
        .action(action("a", true))
        .separator()
        .action(action("hidden", false))
        .separator()
        .action(action("b", true))
        .separator()
        .action(action("also-hidden", false));
    let shown: Vec<String> = menu
        .shown()
        .items()
        .iter()
        .map(|item| match item {
            MenuItem::Action(action) => action.id().to_string(),
            MenuItem::Separator => "-".to_string(),
            MenuItem::Submenu(submenu) => submenu.label(),
        })
        .collect();
    assert_eq!(shown, ["a", "-", "b"]);

    let ui = Ui::new();
    ui.popup_menu(
        PopupMenu::new().action(action("hidden", false)),
        Point::ZERO,
        None,
    );
    assert!(ui.menu().is_none(), "nothing to show: it does not open");
}

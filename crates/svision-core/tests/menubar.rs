// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The menu bar: its titles with the pointer and the keys, Alt and F10,
//! stepping between menus, focus, and the shortcuts of its actions.

use std::{cell::Cell, rc::Rc};

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: the bar's menus: File (New, Open), Edit (Copy), Help (About).
fn menus() -> MenuBar {
    let open = Action::new("&Open", "test.open");
    let file = PopupMenu::new()
        .action(Action::new("&New", "test.new"))
        .action(open);
    let edit = PopupMenu::new().action(Action::new("&Copy", "test.copy"));
    let help = PopupMenu::new().action(Action::new("&About", "test.about"));
    MenuBar::new()
        .menu("&File", file)
        .menu("&Edit", edit)
        .menu("&Help", help)
}

/// Helper: a window with a text field and the bar above it, the field
/// focused, if `focus_field`.
fn window(bar: MenuBar) -> (Ui, TypedWidgetHandle<MenuBar>, TypedWidgetHandle<Input>) {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 200.0));
    let root = ui.set_root(Column::new());
    let bar = ui.add_child(&root, bar).cast::<MenuBar>().unwrap();
    let input = ui
        .add_child(&root, Input::with_text("text"))
        .cast::<Input>()
        .unwrap();
    ui.layout();
    ui.set_focus(Some(input.id()));
    (ui, bar, input)
}

/// Helper: the centre of title `index` of the bar.
fn title(bar: &TypedWidgetHandle<MenuBar>, index: usize) -> Point {
    bar.with(|bar| bar.title_rect(index).expect("a shown title").center())
}

/// Helper: a left click at `at`.
fn click(ui: &Ui, at: Point) {
    ui.dispatch(Event::MouseDown {
        position: at,
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position: at,
        button: MouseButton::Left,
    });
}

/// Helper: a key pressed, with `modifiers`.
fn press(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

/// Helper: the labels of the root menu showing.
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
        .unwrap_or_default()
}

#[test]
fn a_press_on_a_title_opens_its_menu_and_on_the_open_one_closes_it() {
    let (ui, bar, _) = window(menus());
    click(&ui, title(&bar, 0));
    assert_eq!(labels(&ui), ["&New", "&Open"].map(|l| l.replace('&', "")));
    click(&ui, title(&bar, 0));
    assert!(ui.popup().is_none(), "the open title closes it");
}

#[test]
fn a_press_on_another_title_switches_at_once() {
    let (ui, bar, _) = window(menus());
    click(&ui, title(&bar, 0));
    click(&ui, title(&bar, 1));
    assert_eq!(labels(&ui), ["Copy"]);
}

#[test]
fn the_pointer_over_another_title_switches_only_while_a_menu_is_open() {
    let (ui, bar, _) = window(menus());
    ui.dispatch(Event::CursorMoved {
        position: title(&bar, 1),
    });
    assert!(ui.popup().is_none(), "a hover alone opens nothing");
    click(&ui, title(&bar, 0));
    ui.dispatch(Event::CursorMoved {
        position: title(&bar, 2),
    });
    assert_eq!(labels(&ui), ["About"]);
}

#[test]
fn alt_and_a_letter_open_the_title_with_its_first_item_highlighted() {
    let (ui, _, _) = window(menus());
    press(&ui, Key::Character('e'), Modifiers::ALT);
    assert_eq!(labels(&ui), ["Copy"]);
    assert_eq!(ui.menu_highlighted(), Some(0));
}

#[test]
fn f10_takes_the_keyboard_to_the_bar_and_down_opens_the_title() {
    let (ui, bar, _) = window(menus());
    press(&ui, Key::F10, Modifiers::NONE);
    assert_eq!(ui.focused(), Some(bar.id()), "the bar has the focus");
    press(&ui, Key::Right, Modifiers::NONE);
    press(&ui, Key::Down, Modifiers::NONE);
    assert_eq!(
        labels(&ui),
        ["Copy"],
        "Edit: the arrow moved along the titles"
    );
}

#[test]
fn alt_alone_takes_the_keyboard_and_alt_with_a_key_does_not() {
    let (ui, bar, _) = window(menus());
    let alt = Modifiers::ALT;
    ui.dispatch(Event::ModifiersChanged(alt));
    ui.dispatch(Event::ModifiersChanged(Modifiers::NONE));
    assert_eq!(ui.focused(), Some(bar.id()));

    let (ui, bar, _) = window(menus());
    ui.dispatch(Event::ModifiersChanged(alt));
    press(&ui, Key::Character('x'), alt);
    ui.dispatch(Event::ModifiersChanged(Modifiers::NONE));
    assert_ne!(ui.focused(), Some(bar.id()), "a chord is not Alt alone");
}

#[test]
fn escape_from_a_menu_returns_to_the_bar_on_its_title() {
    let (ui, bar, _) = window(menus());
    press(&ui, Key::F10, Modifiers::NONE);
    press(&ui, Key::Down, Modifiers::NONE);
    assert_eq!(labels(&ui), ["New", "Open"]);
    press(&ui, Key::Escape, Modifiers::NONE);
    assert!(ui.popup().is_none());
    assert_eq!(ui.focused(), Some(bar.id()));
    // Still on File: Right moves to Edit.
    press(&ui, Key::Right, Modifiers::NONE);
    press(&ui, Key::Down, Modifiers::NONE);
    assert_eq!(labels(&ui), ["Copy"]);
}

#[test]
fn the_keys_step_from_an_open_menu_to_the_neighbour_in_both_directions() {
    for (direction, forward, back) in [
        (LayoutDirection::LeftToRight, Key::Right, Key::Left),
        (LayoutDirection::RightToLeft, Key::Left, Key::Right),
    ] {
        let (ui, _, _) = window(menus());
        ui.set_layout_direction(direction);
        press(&ui, Key::Character('f'), Modifiers::ALT);
        assert_eq!(labels(&ui), ["New", "Open"]);
        // Forward on the first item, which opens nothing: the next menu.
        press(&ui, forward, Modifiers::NONE);
        assert_eq!(labels(&ui), ["Copy"], "{direction:?}: forward to Edit");
        // Back on its first item: the previous menu.
        press(&ui, back, Modifiers::NONE);
        assert_eq!(labels(&ui), ["New", "Open"], "{direction:?}: back to File");
    }
}

#[test]
fn the_bar_gives_the_focus_back_when_the_keyboard_leaves_it() {
    let (ui, _, input) = window(menus());
    press(&ui, Key::F10, Modifiers::NONE);
    assert_ne!(ui.focused(), Some(input.id()));
    press(&ui, Key::Escape, Modifiers::NONE);
    assert_eq!(ui.focused(), Some(input.id()), "the field has it again");
}

#[test]
fn an_action_of_the_bar_has_its_shortcut_wherever_the_focus_is() {
    let triggered = Rc::new(Cell::new(0));
    let count = triggered.clone();
    let quit = Action::new("&Quit", "app.quit")
        .shortcut(Shortcut::parse("Ctrl+Q").unwrap())
        .on_trigger(move |_| count.set(count.get() + 1));
    let bar = MenuBar::new().menu("&File", PopupMenu::new().action(quit));
    let (ui, _, _) = window(bar);
    // The field has the focus; the bar is shown.
    press(&ui, Key::Character('q'), Modifiers::CTRL);
    assert_eq!(triggered.get(), 1);
}

#[test]
fn a_title_letter_opens_its_menu_from_anywhere() {
    let (ui, _, _) = window(menus());
    press(&ui, Key::Character('h'), Modifiers::ALT);
    assert_eq!(labels(&ui), ["About"]);
}

#[test]
fn right_to_left_puts_the_first_title_at_the_right() {
    let (ui, bar, _) = window(menus());
    let ltr = (title(&bar, 0).x, title(&bar, 1).x);
    assert!(ltr.0 < ltr.1);
    ui.set_layout_direction(LayoutDirection::RightToLeft);
    ui.layout();
    let rtl = (title(&bar, 0).x, title(&bar, 1).x);
    assert!(rtl.0 > rtl.1, "File is at the right");
    // And a click on its mirrored box opens it.
    click(&ui, title(&bar, 0));
    assert_eq!(labels(&ui), ["New", "Open"]);
}

#[test]
fn a_title_without_anything_to_show_is_skipped_by_the_keys() {
    let bar = MenuBar::new()
        .menu("&File", PopupMenu::new().action(Action::new("A", "a")))
        .menu(
            "&Empty",
            PopupMenu::new().action(Action::new("B", "b").visible(false)),
        )
        .menu("&Help", PopupMenu::new().action(Action::new("C", "c")));
    let (ui, _, _) = window(bar);
    press(&ui, Key::Character('e'), Modifiers::ALT);
    assert!(ui.popup().is_none(), "nothing to show, nothing opens");
    press(&ui, Key::F10, Modifiers::NONE);
    press(&ui, Key::Right, Modifiers::NONE);
    press(&ui, Key::Down, Modifiers::NONE);
    assert_eq!(labels(&ui), ["C"], "the keys skip Empty");
}

#[test]
fn a_bar_that_loses_the_focus_leaves_the_keyboard_and_its_title_is_no_longer_active() {
    let (ui, bar, input) = window(menus());
    // The keyboard takes the focus to the bar; Escape from its open menu
    // returns it there, on its title.
    press(&ui, Key::F10, Modifiers::NONE);
    press(&ui, Key::Down, Modifiers::NONE);
    press(&ui, Key::Escape, Modifiers::NONE);
    assert_eq!(ui.focused(), Some(bar.id()), "the bar has the keyboard");
    assert!(bar.with(|bar| bar.focusable()));
    // A click on the field moves the focus away: the bar is no longer on the
    // keyboard.
    click(&ui, input.bounds().center());
    assert_eq!(ui.focused(), Some(input.id()));
    assert!(!bar.with(|bar| bar.focusable()));
}

#[test]
fn the_pointer_on_a_title_takes_the_highlight_from_the_keyboard() {
    let (ui, bar, _) = window(menus());
    press(&ui, Key::F10, Modifiers::NONE);
    press(&ui, Key::Right, Modifiers::NONE);
    assert!(
        bar.with(|bar| bar.focusable()),
        "the keyboard is on the bar"
    );
    // The pointer comes onto Help: one highlight, the pointer's.
    ui.dispatch(Event::CursorMoved {
        position: title(&bar, 2),
    });
    assert!(
        !bar.with(|bar| bar.focusable()),
        "the keyboard left the bar"
    );
    assert_ne!(ui.focused(), Some(bar.id()), "and the focus went back");
}

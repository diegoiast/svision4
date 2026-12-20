// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Submenus: opened by the pointer after a rest, and by the keys; closed
//! by Back, Escape, a press elsewhere or an item; the keys in both
//! directions, and placement and mirroring of the menus.

use std::{cell::Cell, rc::Rc};

use svision_core::{menu::place_beside, prelude::*};

// Helpers used by the tests below; not tests themselves.

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// Helper: a window with a clock the test moves, and no widgets.
fn window() -> (Ui, Rc<ManualClock>) {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    (ui, clock)
}

/// Helper: a menu with a submenu "&Recent" of two actions (the second one
/// counting its triggers), after "&New".
fn file_menu(triggered: Rc<Cell<u32>>) -> PopupMenu {
    let open = Action::new("&Open", "test.open").on_trigger(move |_| {
        triggered.set(triggered.get() + 1);
    });
    let recent = PopupMenu::new()
        .action(Action::new("A", "test.a"))
        .action(open);
    PopupMenu::new()
        .action(Action::new("&New", "test.new"))
        .submenu("&Recent", recent)
}

/// Helper: a key pressed.
fn press(ui: &Ui, key: Key) {
    ui.dispatch(Event::KeyDown {
        key,
        modifiers: Modifiers::NONE,
    });
    ui.dispatch(Event::KeyUp {
        key,
        modifiers: Modifiers::NONE,
    });
}

/// Helper: the keys highlight row `row` of the root menu.
fn select(ui: &Ui, row: usize) {
    for _ in 0..8 {
        if ui.menu_highlighted() == Some(row) {
            return;
        }
        press(&ui, Key::Down);
    }
    panic!("row {row} is not reached");
}

/// Helper: the middle of row `index` of the menu at `level`.
fn row_center(ui: &Ui, level: usize, index: usize) -> Point {
    let rect = ui.menu_item_rect_at(level, index).unwrap();
    Point::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
}

/// Helper: the pointer rests over row `index` of the menu at `level`, and
/// the time passes for the submenu to open or close.
fn rest_on(ui: &Ui, clock: &ManualClock, level: usize, index: usize) {
    ui.menu_event_at(
        level,
        Event::CursorMoved {
            position: row_center(ui, level, index),
        },
    );
    clock.advance(ms(300));
    ui.process_timers(ui.now());
}

/// Helper: the number of menus showing.
fn levels(ui: &Ui) -> usize {
    ui.popups().len()
}

#[test]
fn a_submenu_opens_once_the_pointer_has_rested_on_its_row() {
    let (ui, clock) = window();
    ui.popup_menu(
        file_menu(Rc::new(Cell::new(0))),
        Point::new(10.0, 10.0),
        None,
    );
    ui.menu_event_at(
        0,
        Event::CursorMoved {
            position: row_center(&ui, 0, 1),
        },
    );
    clock.advance(ms(200));
    ui.process_timers(ui.now());
    assert_eq!(levels(&ui), 1, "not yet");
    clock.advance(ms(100));
    ui.process_timers(ui.now());
    assert_eq!(levels(&ui), 2);
    assert_eq!(ui.popups()[1].level, 1);
    assert_eq!(ui.menu_highlighted_at(1), Some(0), "its first item");
}

#[test]
fn moving_to_another_row_closes_the_submenu_after_the_delay() {
    let (ui, clock) = window();
    ui.popup_menu(
        file_menu(Rc::new(Cell::new(0))),
        Point::new(10.0, 10.0),
        None,
    );
    rest_on(&ui, &clock, 0, 1);
    assert_eq!(levels(&ui), 2);
    rest_on(&ui, &clock, 0, 0);
    assert_eq!(levels(&ui), 1);
}

#[test]
fn the_keys_open_and_go_back_in_each_direction() {
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
        let (ui, _) = window();
        ui.set_layout_direction(direction);
        ui.popup_menu(
            file_menu(Rc::new(Cell::new(0))),
            Point::new(10.0, 10.0),
            None,
        );
        select(&ui, 1);
        press(&ui, direction.forward_key());
        assert_eq!(levels(&ui), 2, "{direction:?}: forward opens it");
        press(&ui, direction.back_key());
        assert_eq!(levels(&ui), 1, "{direction:?}: back closes only it");
        assert_eq!(ui.menu_highlighted(), Some(1), "its row stays highlighted");
    }
}

#[test]
fn escape_closes_only_the_submenu() {
    let (ui, _) = window();
    ui.popup_menu(
        file_menu(Rc::new(Cell::new(0))),
        Point::new(10.0, 10.0),
        None,
    );
    select(&ui, 1);
    press(&ui, Key::Right);
    assert_eq!(levels(&ui), 2);
    press(&ui, Key::Escape);
    assert_eq!(levels(&ui), 1);
}

#[test]
fn triggering_an_item_of_a_submenu_closes_all_and_triggers_it_once() {
    let (ui, _) = window();
    let triggered = Rc::new(Cell::new(0));
    ui.popup_menu(file_menu(triggered.clone()), Point::new(10.0, 10.0), None);
    select(&ui, 1);
    press(&ui, Key::Right);
    assert_eq!(levels(&ui), 2);
    assert_eq!(ui.menu_highlighted_at(1), Some(0), "A, the first item");
    // Down to Open, the submenu's second item; Enter triggers it.
    press(&ui, Key::Down);
    assert_eq!(triggered.get(), 0);
    press(&ui, Key::Enter);
    assert_eq!(levels(&ui), 0, "every level closed");
    assert_eq!(triggered.get(), 1, "once");
}

#[test]
fn on_close_runs_once_for_each_level_when_they_close() {
    let (ui, _) = window();
    let closed = Rc::new(Cell::new(0));
    let (root_count, sub_count) = (closed.clone(), Rc::new(Cell::new(0)));
    let sub_again = sub_count.clone();
    let recent = PopupMenu::new()
        .action(Action::new("A", "test.a"))
        .on_close(move || sub_again.set(sub_again.get() + 1));
    let menu = PopupMenu::new()
        .action(Action::new("&New", "test.new"))
        .submenu("&Recent", recent)
        .on_close(move || root_count.set(root_count.get() + 1));
    ui.popup_menu(menu, Point::new(10.0, 10.0), None);
    select(&ui, 1);
    press(&ui, Key::Right);
    assert_eq!(levels(&ui), 2);
    ui.close_menu();
    assert_eq!(closed.get(), 1, "the root once");
    assert_eq!(sub_count.get(), 1, "its submenu once");
}

#[test]
fn hidden_and_empty_submenus_are_not_shown_and_disabled_ones_do_not_open() {
    let hidden = Action::new("Hidden", "test.hidden").visible(false);
    let empty = PopupMenu::new().action(hidden.clone());
    let disabled = PopupMenu::new().action(Action::new("Off", "test.off").enabled(false));
    let menu = PopupMenu::new()
        .action(Action::new("&New", "test.new"))
        .submenu("&Empty", empty)
        .submenu("&Disabled", disabled);
    let shown = menu.shown();
    assert_eq!(shown.items().len(), 2, "the empty submenu is gone");
    assert!(!shown.is_enabled(1), "the disabled one is greyed");

    let (ui, clock) = window();
    ui.popup_menu(menu, Point::new(10.0, 10.0), None);
    // A disabled row cannot be highlighted: the keys never reach it, nor the
    // pointer rest on it.
    for _ in 0..4 {
        press(&ui, Key::Down);
        assert_ne!(ui.menu_highlighted(), Some(1));
    }
    rest_on(&ui, &clock, 0, 1);
    assert_eq!(levels(&ui), 1, "a disabled submenu does not open");
}

#[test]
fn a_submenu_is_enabled_when_an_item_in_it_is() {
    let off = PopupMenu::new().action(Action::new("Off", "test.off").enabled(false));
    assert!(!PopupMenu::new().submenu("&Off", off.clone()).is_enabled(0));
    let on = off.action(Action::new("On", "test.on"));
    assert!(PopupMenu::new().submenu("&On", on).is_enabled(0));
}

#[test]
fn a_menu_beside_its_row_flips_at_the_screen_edges_in_both_directions() {
    let screen = Rect::new(0.0, 0.0, 400.0, 300.0);
    let size = Size::new(100.0, 80.0);
    let ltr = LayoutDirection::LeftToRight;
    let rtl = LayoutDirection::RightToLeft;
    // After the row: forward is right, so a row at the right edge flips left.
    assert_eq!(
        place_beside(
            Rect::new(250.0, 100.0, 100.0, 20.0),
            PopupSide::After,
            ltr,
            size,
            screen
        ),
        Point::new(150.0, 100.0)
    );
    // Forward is left in right-to-left: the same row has room there.
    assert_eq!(
        place_beside(
            Rect::new(250.0, 100.0, 100.0, 20.0),
            PopupSide::After,
            rtl,
            size,
            screen
        ),
        Point::new(150.0, 100.0)
    );
    // And a row at the left edge flips right in right-to-left.
    assert_eq!(
        place_beside(
            Rect::new(20.0, 100.0, 100.0, 20.0),
            PopupSide::After,
            rtl,
            size,
            screen
        ),
        Point::new(120.0, 100.0)
    );
    // Below a title, start edges lined up: flips to the end edge at the
    // right, and above the anchor at the bottom.
    assert_eq!(
        place_beside(
            Rect::new(350.0, 10.0, 50.0, 20.0),
            PopupSide::Below,
            ltr,
            size,
            screen
        ),
        Point::new(300.0, 30.0)
    );
    assert_eq!(
        place_beside(
            Rect::new(20.0, 250.0, 50.0, 20.0),
            PopupSide::Below,
            rtl,
            size,
            screen
        ),
        Point::new(20.0, 170.0)
    );
}

#[test]
fn right_to_left_mirrors_the_rows_and_a_click_hits_the_same_item() {
    let (ui, _) = window();
    ui.popup_menu(
        file_menu(Rc::new(Cell::new(0))),
        Point::new(10.0, 10.0),
        None,
    );
    let width = ui.menu_size().unwrap().width;
    let ltr = ui.menu_item_rect(1).unwrap();
    ui.set_layout_direction(LayoutDirection::RightToLeft);
    ui.popup_menu(
        file_menu(Rc::new(Cell::new(0))),
        Point::new(10.0, 10.0),
        None,
    );
    let rtl = ui.menu_item_rect(1).unwrap();
    // Mirrored about the menu's centre line.
    assert!((rtl.right() - (width - ltr.x)).abs() < 0.5);
    assert!((rtl.width - ltr.width).abs() < 0.5);
    // A press on the mirrored row opens its submenu.
    ui.menu_event_at(
        0,
        Event::MouseUp {
            position: Point::new(rtl.x + rtl.width / 2.0, rtl.y + rtl.height / 2.0),
            button: MouseButton::Left,
        },
    );
    assert_eq!(levels(&ui), 2);
}

// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT
//! A list's selection: one row, or several with Ctrl and Shift, as svision3's
//! song list.

use std::cell::RefCell;
use std::rc::Rc;

use svision_core::prelude::*;
use svision_core::{ListView, Modifiers, WidgetHandle};

/// A window with a list of `count` rows, `multi` or not, all rows visible.
fn window(count: usize, multi: bool) -> (Ui, WidgetHandle) {
    let ui = Ui::new();
    let list =
        ui.set_root(ListView::new((0..count).map(|i| format!("Song {i}"))).multi_select(multi));
    ui.set_size(Size::new(300.0, 400.0));
    ui.layout();
    (ui, list)
}

fn row_centre(ui: &Ui, handle: &WidgetHandle, row: usize) -> Point {
    let bounds = handle.bounds();
    let row_height = ui.theme().list_item_height();
    Point::new(bounds.x + 10.0, bounds.y + row_height * (row as f32 + 0.5))
}

fn with_modifiers(ui: &Ui, ctrl: bool, shift: bool) {
    ui.dispatch(Event::ModifiersChanged(Modifiers {
        ctrl,
        shift,
        ..Modifiers::NONE
    }));
}

fn press(ui: &Ui, at: Point) {
    ui.dispatch(Event::MouseDown {
        position: at,
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position: at,
        button: MouseButton::Left,
    });
}

fn selected(handle: &WidgetHandle) -> Vec<usize> {
    handle
        .cast::<ListView>()
        .unwrap()
        .with(|l: &ListView| l.selected_indices())
}

#[test]
fn a_plain_click_selects_one_row() {
    let (ui, handle) = window(5, true);
    press(&ui, row_centre(&ui, &handle, 1));
    press(&ui, row_centre(&ui, &handle, 3));
    assert_eq!(selected(&handle), vec![3]);
}

#[test]
fn ctrl_click_adds_and_removes_rows() {
    let (ui, handle) = window(5, true);
    press(&ui, row_centre(&ui, &handle, 1));
    with_modifiers(&ui, true, false);
    press(&ui, row_centre(&ui, &handle, 3));
    assert_eq!(selected(&handle), vec![1, 3]);
    press(&ui, row_centre(&ui, &handle, 1));
    assert_eq!(selected(&handle), vec![3]);
}

#[test]
fn shift_click_selects_the_range_from_the_last_row() {
    let (ui, handle) = window(6, true);
    press(&ui, row_centre(&ui, &handle, 1));
    with_modifiers(&ui, false, true);
    press(&ui, row_centre(&ui, &handle, 4));
    assert_eq!(selected(&handle), vec![1, 2, 3, 4]);
}

#[test]
fn ctrl_a_selects_every_row_when_several_can_be_selected() {
    let (ui, handle) = window(4, true);
    ui.set_focus(Some(handle.id()));
    with_modifiers(&ui, true, false);
    ui.dispatch(Event::KeyDown {
        key: Key::Character('a'),
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    });
    assert_eq!(selected(&handle), vec![0, 1, 2, 3]);
}

#[test]
fn a_single_list_ignores_ctrl_and_shift() {
    let (ui, handle) = window(5, false);
    press(&ui, row_centre(&ui, &handle, 1));
    with_modifiers(&ui, true, false);
    press(&ui, row_centre(&ui, &handle, 3));
    assert_eq!(selected(&handle), vec![3]);
}

#[test]
fn the_callback_reports_the_cursor_when_the_selection_moves() {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let ui = Ui::new();
    let log = reports.clone();
    let handle = ui.set_root(
        ListView::new((0..4).map(|i| format!("Song {i}")))
            .multi_select(true)
            .on_selection_changed(move |index| log.borrow_mut().push(index)),
    );
    ui.set_size(Size::new(300.0, 400.0));
    ui.layout();
    press(&ui, row_centre(&ui, &handle, 2));
    press(&ui, row_centre(&ui, &handle, 2));
    assert_eq!(
        *reports.borrow(),
        vec![Some(2)],
        "same row again: no report"
    );
}

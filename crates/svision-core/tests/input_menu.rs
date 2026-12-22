// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The input's context menu: the text direction (checkable: Auto, left to
//! right, right to left) and the Unicode control characters.

use std::{cell::RefCell, rc::Rc};

use svision_core::prelude::*;
use svision_core::{MenuItem, Submenu, TextDirection};

fn field(text: &str) -> (Ui, TypedWidgetHandle<Input>) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new());
    let input = ui
        .add_child(&root, Input::with_text(text))
        .cast::<Input>()
        .unwrap();
    ui.layout();
    ui.set_focus(Some(input.id()));
    (ui, input)
}

fn menu_of(input: &TypedWidgetHandle<Input>) -> PopupMenu {
    let out = Rc::new(RefCell::new(None));
    let sink = out.clone();
    input.edit(move |i: &mut Input| *sink.borrow_mut() = Some(i.context_menu()));
    out.take().unwrap()
}

fn submenu<'a>(menu: &'a PopupMenu, title: &str) -> Option<&'a Submenu> {
    menu.items().iter().find_map(|item| match item {
        MenuItem::Submenu(sub) if sub.title() == title => Some(sub),
        _ => None,
    })
}

fn item<'a>(menu: &'a PopupMenu, id: &str) -> Action {
    menu.items()
        .iter()
        .find_map(|item| match item {
            MenuItem::Action(action) if action.id() == id => Some(action.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no action {id}"))
}

#[test]
fn the_direction_items_are_checkable_and_show_the_one_in_effect() {
    let (_ui, input) = field("abc");
    let direction = submenu(&menu_of(&input), "Text direction")
        .expect("a text direction submenu")
        .menu()
        .clone();
    assert!(item(&direction, "input.direction.auto").is_checked());
    assert!(!item(&direction, "input.direction.ltr").is_checked());
    assert!(!item(&direction, "input.direction.rtl").is_checked());
    assert!(item(&direction, "input.direction.ltr").is_checkable());
}

#[test]
fn choosing_a_direction_sets_it_and_the_menu_follows() {
    let (ui, input) = field("abc");
    let direction = submenu(&menu_of(&input), "Text direction")
        .unwrap()
        .menu()
        .clone();
    assert!(item(&direction, "input.direction.rtl").trigger(&ui, Some(input.handle())));
    assert_eq!(
        input.edit(|i: &mut Input| i.text_direction()),
        TextDirection::RightToLeft
    );
    let direction = submenu(&menu_of(&input), "Text direction")
        .unwrap()
        .menu()
        .clone();
    assert!(item(&direction, "input.direction.rtl").is_checked());
    assert!(!item(&direction, "input.direction.auto").is_checked());
}

#[test]
fn the_unicode_control_inserts_at_the_cursor() {
    let (ui, input) = field("abc");
    let unicode = submenu(&menu_of(&input), "Insert Unicode control")
        .expect("the Unicode submenu")
        .menu()
        .clone();
    assert!(item(&unicode, "input.unicode.lrm").trigger(&ui, Some(input.handle())));
    let text = Rc::new(RefCell::new(String::new()));
    let sink = text.clone();
    input.edit(move |i: &mut Input| *sink.borrow_mut() = i.text().to_owned());
    assert!(text.borrow().contains('\u{200E}'), "LRM inserted");
    assert_eq!(text.borrow().chars().count(), 4);
}

#[test]
fn no_unicode_submenu_when_read_only_or_a_password() {
    let (ui, _input) = field("abc");
    let ro = ui.add_child(&ui.root().unwrap(), Input::with_text("abc").readonly(true));
    let ro = ro.cast::<Input>().unwrap();
    assert!(submenu(&menu_of(&ro), "Insert Unicode control").is_none());
    let pw = ui.add_child(&ui.root().unwrap(), Input::with_text("abc").password(true));
    let pw = pw.cast::<Input>().unwrap();
    assert!(submenu(&menu_of(&pw), "Insert Unicode control").is_none());
    // The direction submenu is there regardless.
    assert!(submenu(&menu_of(&pw), "Text direction").is_some());
}

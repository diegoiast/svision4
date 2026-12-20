// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A button with a menu attached opens it instead of clicking: on a
//! press, Enter, Space or its mnemonic; it shows an arrow, and stays
//! pressed while the menu shows.

use std::{cell::Cell, rc::Rc};

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: counts calls into a shared counter.
fn counter() -> (Rc<Cell<u32>>, impl Fn() + Clone + 'static) {
    let count = Rc::new(Cell::new(0));
    let counted = count.clone();
    (count, move || counted.set(counted.get() + 1))
}

/// Helper: a window with a field, and a "&File" button carrying a menu of
/// Save and Export; the counters: clicks on the button, Export triggered.
fn window() -> (Ui, WidgetHandle, Rc<Cell<u32>>, Rc<Cell<u32>>) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    ui.add_child(&column, Input::new());
    let (clicks, click) = counter();
    let (exports, export) = counter();
    let menu = PopupMenu::new()
        .action(Action::new("&Save", "file.save"))
        .action(Action::new("&Export", "file.export").on_trigger(move |_| export()));
    let button = ui.add_child(
        &column,
        Button::new("&File").menu(menu).on_click(move |_| click()),
    );
    ui.layout();
    (ui, button, clicks, exports)
}

fn open(button: &WidgetHandle) -> bool {
    button.cast::<Button>().unwrap().with(Button::is_menu_open)
}

fn press(ui: &Ui, position: Point) {
    ui.dispatch(Event::MouseDown {
        position,
        button: MouseButton::Left,
    });
}

fn release(ui: &Ui, position: Point) {
    ui.dispatch(Event::MouseUp {
        position,
        button: MouseButton::Left,
    });
}

fn key(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

#[test]
fn a_press_opens_the_menu_below_the_button() {
    let (ui, button, clicks, _) = window();
    let bounds = button.bounds();
    press(&ui, bounds.center());
    let popup = ui.popup().expect("the menu shows");
    assert_eq!(popup.at, Point::new(bounds.x, bounds.bottom()));
    assert!(open(&button));
    assert_eq!(ui.focused(), Some(button.id()));

    // The release that follows is no click.
    release(&ui, bounds.center());
    assert!(ui.popup().is_some(), "still showing");
    assert_eq!(clicks.get(), 0);
}

#[test]
fn choosing_an_item_runs_it_and_closes_the_menu() {
    let (ui, button, clicks, exports) = window();
    press(&ui, button.bounds().center());
    release(&ui, button.bounds().center());
    key(&ui, Key::Character('e'), Modifiers::NONE);
    assert_eq!(exports.get(), 1);
    assert!(ui.popup().is_none());
    assert!(!open(&button), "no longer pressed");
    assert_eq!(clicks.get(), 0);
}

#[test]
fn a_press_on_the_button_while_it_shows_closes_it() {
    let (ui, button, _, _) = window();
    let center = button.bounds().center();
    press(&ui, center);
    release(&ui, center);
    press(&ui, center);
    assert!(ui.popup().is_none(), "closed, not opened again");
    assert!(!open(&button));
    release(&ui, center);
    assert!(ui.popup().is_none());
}

#[test]
fn escape_closes_it() {
    let (ui, button, _, _) = window();
    press(&ui, button.bounds().center());
    key(&ui, Key::Escape, Modifiers::NONE);
    assert!(ui.popup().is_none());
    assert!(!open(&button));
}

#[test]
fn enter_space_and_the_mnemonic_open_it() {
    for (pressed, modifiers) in [
        (Key::Enter, Modifiers::NONE),
        (Key::Space, Modifiers::NONE),
        (Key::Character('f'), Modifiers::ALT),
    ] {
        let (ui, button, clicks, _) = window();
        if modifiers == Modifiers::NONE {
            ui.set_focus(Some(button.id()));
        }
        key(&ui, pressed, modifiers);
        assert!(ui.popup().is_some(), "{pressed:?}");
        assert!(open(&button), "{pressed:?}");
        assert_eq!(ui.focused(), Some(button.id()), "{pressed:?}");
        assert_eq!(clicks.get(), 0, "{pressed:?}");
    }
}

#[test]
fn the_programs_close_callback_still_runs() {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let (closes, close) = counter();
    let menu = PopupMenu::new()
        .action(Action::new("&Save", "file.save"))
        .on_close(close);
    let button = ui.add_child(&column, Button::new("File").menu(menu));
    ui.layout();
    press(&ui, button.bounds().center());
    ui.close_menu();
    assert_eq!(closes.get(), 1);
    assert!(!open(&button));
}

#[test]
fn an_empty_menu_does_not_open() {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let button = ui.add_child(&column, Button::new("File").menu(PopupMenu::new()));
    ui.layout();
    press(&ui, button.bounds().center());
    assert!(ui.popup().is_none());
    assert!(!open(&button));
}

#[test]
fn the_menu_can_be_taken_away() {
    let (ui, button, clicks, _) = window();
    button
        .cast::<Button>()
        .unwrap()
        .edit(|button| button.set_menu(None));
    ui.layout();
    press(&ui, button.bounds().center());
    release(&ui, button.bounds().center());
    assert!(ui.popup().is_none());
    assert_eq!(clicks.get(), 1, "clicks again");
}

/// Helper: records the lines drawn.
#[derive(Default)]
struct Lines {
    lines: Vec<(Point, Point)>,
}

impl Painter for Lines {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, from: Point, to: Point, _color: Color, _width: f32) {
        self.lines.push((from, to));
    }
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for Lines {
    fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
}

#[test]
fn every_theme_draws_the_arrow_in_the_room_it_adds() {
    for style in Style::ALL {
        for flat in [false, true] {
            let ui = Ui::new();
            ui.set_theme(style.theme(false));
            ui.set_size(Size::new(600.0, 200.0));
            // Side by side, each as wide as it measures.
            let row = ui.set_root(Row::new());
            let menu = PopupMenu::new().action(Action::new("Save", "file.save"));
            let plain = ui.add_child(&row, Button::new("File").flat(flat));
            let with_menu = ui.add_child(&row, Button::new("File").flat(flat).menu(menu));
            ui.layout();
            let room = ui.theme().menu_indicator_width();
            let (plain, with_menu) = (plain.bounds(), with_menu.bounds());
            assert_eq!(with_menu.width, plain.width + room, "{style:?}");

            let mut painter = Lines::default();
            ui.paint(&mut painter);
            let end = Rect::new(
                with_menu.right() - room - 4.0,
                with_menu.y,
                room + 4.0,
                with_menu.height,
            );
            let arrow = painter
                .lines
                .iter()
                .filter(|(from, to)| end.contains(*from) && end.contains(*to))
                .count();
            assert!(arrow >= 2, "{style:?} flat {flat}: the arrow");
        }
    }
}

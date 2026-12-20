// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Combo boxes: the list is a popup menu under the combo box, the current
//! item drawn as it is, without a marker.

use std::{cell::RefCell, rc::Rc};

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: presses `key` with `modifiers`, a key down then a key up.
fn press(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

/// Helper: a window with a combo box of `items`, `B` selected, above a
/// button; records each `on_change`.
struct Window {
    ui: Ui,
    combo: TypedWidgetHandle<ComboBox>,
    below: WidgetHandle,
    changes: Rc<RefCell<Vec<usize>>>,
}

fn window(items: &[&str]) -> Window {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let record = changes.clone();
    let combo = ui
        .add_child(
            &root,
            ComboBox::new(items.iter().copied())
                .selected(1)
                .on_change(move |index, _| record.borrow_mut().push(index)),
        )
        .cast::<ComboBox>()
        .unwrap();
    let below = ui.add_child(&root, Button::new("Below"));
    ui.layout();
    Window {
        ui,
        combo,
        below,
        changes,
    }
}

impl Window {
    fn click_combo(&self) {
        let position = self.combo.bounds().center();
        let button = MouseButton::Left;
        self.ui.dispatch(Event::MouseDown { position, button });
        self.ui.dispatch(Event::MouseUp { position, button });
    }

    fn selected(&self) -> Option<usize> {
        self.combo.with(|combo| combo.selected_index())
    }

    fn is_open(&self) -> bool {
        self.combo.with(|combo| combo.is_open())
    }

    /// The labels of the menu showing.
    fn labels(&self) -> Vec<String> {
        let menu = self.ui.menu().expect("a menu shows");
        let labels = menu.items().iter().map(|item| match item {
            MenuItem::Action(action) => action.label(),
            MenuItem::Separator => "-".to_string(),
            MenuItem::Submenu(submenu) => submenu.label(),
        });
        labels.collect()
    }

    /// Clicks the menu's item `index`, in the menu's window.
    fn click_item(&self, index: usize) {
        let rect = self.ui.menu_item_rect(index).unwrap();
        let position = rect.center();
        let button = MouseButton::Left;
        self.ui.menu_event(Event::CursorMoved { position });
        self.ui.menu_event(Event::MouseDown { position, button });
        self.ui.menu_event(Event::MouseUp { position, button });
    }
}

#[test]
fn a_click_opens_the_list_as_a_popup_under_the_combo_box() {
    let w = window(&["A", "B", "C"]);
    let bounds = w.combo.bounds();
    let below = w.below.bounds();
    w.click_combo();

    assert!(w.is_open());
    let popup = w.ui.popup().expect("a popup");
    assert_eq!(popup.at, Point::new(bounds.x, bounds.bottom()));
    assert_eq!(w.labels(), ["A", "B", "C"]);
    assert_eq!(w.ui.menu_highlighted(), Some(1), "on the current item");
    let size = w.ui.menu_size().unwrap();
    assert!(size.width >= bounds.width, "as wide as the combo box");

    w.ui.layout();
    assert_eq!(w.combo.bounds(), bounds, "the combo box does not grow");
    assert_eq!(w.below.bounds(), below, "nor push what is below");
}

#[test]
fn choosing_an_item_selects_it_and_closes_the_list() {
    let w = window(&["A", "B", "C"]);
    w.click_combo();
    w.click_item(2);
    assert_eq!(w.selected(), Some(2));
    assert_eq!(*w.changes.borrow(), [2]);
    assert!(w.ui.popup().is_none());
    assert!(!w.is_open());
}

#[test]
fn choosing_the_current_item_changes_nothing() {
    let w = window(&["A", "B", "C"]);
    w.click_combo();
    w.click_item(1);
    assert_eq!(w.selected(), Some(1));
    assert!(w.changes.borrow().is_empty());
    assert!(!w.is_open());
}

#[test]
fn escape_or_a_press_elsewhere_closes_the_list_unchanged() {
    let w = window(&["A", "B", "C"]);
    w.click_combo();
    press(&w.ui, Key::Escape, Modifiers::NONE);
    assert!(!w.is_open());
    assert!(w.ui.popup().is_none());

    w.click_combo();
    let position = Point::new(390.0, 290.0);
    w.ui.dispatch(Event::MouseDown {
        position,
        button: MouseButton::Left,
    });
    assert!(!w.is_open());
    assert_eq!(w.selected(), Some(1));
    assert!(w.changes.borrow().is_empty());
}

#[test]
fn a_click_on_the_combo_box_while_open_closes_the_list() {
    let w = window(&["A", "B", "C"]);
    w.click_combo();
    w.click_combo();
    assert!(!w.is_open(), "the press closes the list, and does no more");
    assert!(w.ui.popup().is_none());
}

#[test]
fn the_keyboard_opens_the_list_and_chooses() {
    let w = window(&["A", "B", "C"]);
    w.ui.set_focus(Some(w.combo.id()));
    for (key, modifiers) in [
        (Key::Enter, Modifiers::NONE),
        (Key::Space, Modifiers::NONE),
        (Key::F4, Modifiers::NONE),
        (Key::Down, Modifiers::ALT),
    ] {
        press(&w.ui, key, modifiers);
        assert!(w.is_open(), "{key:?}");
        press(&w.ui, Key::Escape, Modifiers::NONE);
        assert!(!w.is_open());
    }
    press(&w.ui, Key::Enter, Modifiers::NONE);
    press(&w.ui, Key::Up, Modifiers::NONE);
    press(&w.ui, Key::Enter, Modifiers::NONE);
    assert_eq!(w.selected(), Some(0));
    assert_eq!(*w.changes.borrow(), [0]);
}

#[test]
fn closed_the_arrows_home_and_end_change_the_selection() {
    let w = window(&["A", "B", "C"]);
    w.ui.set_focus(Some(w.combo.id()));
    press(&w.ui, Key::Down, Modifiers::NONE);
    assert_eq!(w.selected(), Some(2));
    press(&w.ui, Key::Down, Modifiers::NONE);
    assert_eq!(w.selected(), Some(2), "stays at the end");
    press(&w.ui, Key::Home, Modifiers::NONE);
    assert_eq!(w.selected(), Some(0));
    press(&w.ui, Key::Up, Modifiers::NONE);
    press(&w.ui, Key::End, Modifiers::NONE);
    assert_eq!(w.selected(), Some(2));
    assert_eq!(*w.changes.borrow(), [2, 0, 2]);
    assert!(!w.is_open());
}

#[test]
fn an_ampersand_in_an_item_shows_as_written() {
    let w = window(&["R&D", "Q&&A", "Sales"]);
    w.click_combo();
    assert_eq!(w.labels(), ["R&D", "Q&&A", "Sales"]);
    press(&w.ui, Key::Character('d'), Modifiers::NONE);
    assert!(w.is_open(), "no mnemonics");
}

#[test]
fn an_empty_combo_box_does_not_open() {
    let w = window(&[]);
    w.click_combo();
    assert!(!w.is_open());
    assert!(w.ui.popup().is_none());
}

#[test]
fn a_disabled_combo_box_does_not_open() {
    let w = window(&["A", "B"]);
    w.combo.handle().set_enabled(false);
    w.click_combo();
    assert!(!w.is_open());
}

/// Records the text drawn, and its colour.
#[derive(Default)]
struct Texts(Vec<(String, Color)>);

impl Painter for Texts {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for Texts {
    fn draw_text(&mut self, text: &str, _origin: Point, _font: &FontSpec, color: Color) {
        self.0.push((text.to_string(), color));
    }
}

#[test]
fn the_current_item_is_drawn_without_a_marker() {
    let w = window(&["A", "B", "C"]);
    let mut texts = Texts::default();
    w.ui.paint(&mut texts);
    let theme = w.ui.theme();
    assert!(
        texts.0.contains(&("B".to_string(), theme.text())),
        "{:?}",
        texts.0
    );
    assert!(texts.0.iter().all(|(text, _)| !text.contains('•')));
}

#[test]
fn the_placeholder_is_muted() {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let root = ui.set_root(Column::new());
    ui.add_child(&root, ComboBox::new(["A"]).placeholder("Pick one"));
    ui.layout();
    let mut texts = Texts::default();
    ui.paint(&mut texts);
    let muted = ui.theme().text_muted();
    assert!(
        texts.0.contains(&("Pick one".to_string(), muted)),
        "{:?}",
        texts.0
    );
}

#[test]
fn a_menu_tells_when_it_closes_however_it_does() {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    ui.set_root(Column::new());
    let closed = Rc::new(RefCell::new(0));
    let menu = |closed: &Rc<RefCell<i32>>| {
        let closed = closed.clone();
        let action = Action::new("A", "a").on_trigger(|_| {});
        PopupMenu::new()
            .action(action)
            .on_close(move || *closed.borrow_mut() += 1)
    };
    ui.popup_menu(menu(&closed), Point::ZERO, None);
    ui.close_menu();
    assert_eq!(*closed.borrow(), 1, "closed");
    ui.popup_menu(menu(&closed), Point::ZERO, None);
    ui.popup_menu(menu(&closed), Point::ZERO, None);
    assert_eq!(*closed.borrow(), 2, "replaced");
    press(&ui, Key::Escape, Modifiers::NONE);
    assert_eq!(*closed.borrow(), 3, "escape");
    ui.popup_menu(menu(&closed), Point::ZERO, None);
    press(&ui, Key::Down, Modifiers::NONE);
    press(&ui, Key::Enter, Modifiers::NONE);
    assert_eq!(*closed.borrow(), 4, "an item triggered");
}

#[test]
fn a_menu_opens_on_its_highlighted_item_and_is_at_least_its_least_width() {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    ui.set_root(Column::new());
    let item = |title: &str| Action::new(title, "a").on_trigger(|_| {});
    let disabled = Action::new("B", "b").enabled(false);
    let menu = PopupMenu::new()
        .action(item("A"))
        .action(disabled.clone())
        .action(item("C"));
    ui.popup_menu(
        menu.clone().highlighted(2).min_width(300.0),
        Point::ZERO,
        None,
    );
    assert_eq!(ui.menu_highlighted(), Some(2));
    assert_eq!(ui.menu_size().unwrap().width, 300.0);
    ui.popup_menu(menu.highlighted(1), Point::ZERO, None);
    assert_eq!(ui.menu_highlighted(), None, "not a disabled item");
}

/// Records every drawing call of a popup's window.
#[derive(Default, Debug, PartialEq)]
struct Calls(Vec<String>);

impl Painter for Calls {
    fn begin_frame(&mut self, size: Size) {
        self.0.push(format!("frame {size:?}"));
    }
    fn clear(&mut self, color: Color) {
        self.0.push(format!("clear {color:?}"));
    }
    fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.0.push(format!("fill {rect:?} {color:?}"));
    }
    fn stroke_rect(&mut self, rect: Rect, color: Color, width: f32) {
        self.0.push(format!("stroke {rect:?} {color:?} {width}"));
    }
    fn fill_round_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        self.0
            .push(format!("fill round {rect:?} {radius} {color:?}"));
    }
    fn stroke_round_rect(&mut self, rect: Rect, radius: f32, color: Color, width: f32) {
        self.0
            .push(format!("stroke round {rect:?} {radius} {color:?} {width}"));
    }
    fn fill_ellipse(&mut self, rect: Rect, color: Color) {
        self.0.push(format!("ellipse {rect:?} {color:?}"));
    }
    fn draw_line(&mut self, from: Point, to: Point, color: Color, width: f32) {
        self.0
            .push(format!("line {from:?} {to:?} {color:?} {width}"));
    }
    fn push_clip(&mut self, rect: Rect) {
        self.0.push(format!("clip {rect:?}"));
    }
    fn pop_clip(&mut self) {
        self.0.push("unclip".into());
    }
}

impl TextRasterizer for Calls {
    fn draw_text(&mut self, text: &str, origin: Point, _font: &FontSpec, color: Color) {
        self.0.push(format!("text {text} {origin:?} {color:?}"));
    }
}

/// Helper: a window in `style`, with `menu` open; what its popup paints.
fn paint_popup(style: Style, menu: PopupMenu) -> Calls {
    let ui = Ui::new();
    ui.set_theme(style.theme(false));
    ui.set_size(Size::new(400.0, 300.0));
    ui.set_root(Column::new());
    ui.popup_menu(menu, Point::ZERO, None);
    let mut calls = Calls::default();
    ui.paint_menu(&mut calls);
    calls
}

fn items() -> PopupMenu {
    let item = |title: &str| Action::new(title, "a").on_trigger(|_| {});
    PopupMenu::new()
        .action(item("One"))
        .action(item("Two"))
        .highlighted(1)
}

#[test]
fn the_list_is_a_list_kind_of_menu() {
    let w = window(&["A", "B", "C"]);
    w.click_combo();
    let menu = w.ui.menu().unwrap();
    assert_eq!(menu.menu_kind(), MenuKind::List);
    assert_eq!(
        PopupMenu::new().menu_kind(),
        MenuKind::Menu,
        "menus by default"
    );
}

#[test]
fn a_list_is_drawn_as_a_menu_unless_the_theme_says_otherwise() {
    for style in Style::ALL {
        // A theme says when its lists differ from its menus: its list metrics
        // or its list background. Only then may they be painted differently.
        let theme = style.theme(false);
        let list_is_its_own = theme.list_metrics() != theme.menu_metrics()
            || theme.list_background() != theme.menu_background();
        if list_is_its_own {
            continue;
        }
        let list = paint_popup(style, items().kind(MenuKind::List));
        assert_eq!(list, paint_popup(style, items()), "{style:?}");
    }
}

#[test]
fn a_windows95_list_is_a_white_list_box() {
    let theme = Windows95Theme::light();
    let p = theme.palette();
    let list = paint_popup(Style::Windows95, items().kind(MenuKind::List));
    let menu = paint_popup(Style::Windows95, items());
    assert_ne!(list, menu);
    assert_eq!(list.0[1], format!("clear {:?}", p.surface), "white");

    let ui = Ui::new();
    ui.set_theme(Style::Windows95.theme(false));
    ui.set_size(Size::new(400.0, 300.0));
    ui.set_root(Column::new());
    ui.popup_menu(items().kind(MenuKind::List), Point::ZERO, None);
    let size = ui.menu_size().unwrap();
    let first = ui.menu_item_rect(0).unwrap();
    let second = ui.menu_item_rect(1).unwrap();
    assert_eq!((first.x, first.y), (1.0, 1.0), "inside a one-pixel line");
    assert_eq!(second.y, first.bottom(), "no separators, no gaps");
    assert_eq!(first.width, size.width - 2.0);

    // The frame: a one-pixel line in the text colour (black), all round.
    let line = |rect: Rect| format!("fill {rect:?} {:?}", p.text);
    let (w, h) = (size.width, size.height);
    for edge in [
        Rect::new(0.0, 0.0, w, 1.0),
        Rect::new(0.0, 0.0, 1.0, h),
        Rect::new(0.0, h - 1.0, w, 1.0),
        Rect::new(w - 1.0, 0.0, 1.0, h),
    ] {
        assert!(list.0.contains(&line(edge)), "{edge:?} in {:?}", list.0);
    }

    // The text 3 px from the item's left, no check column; the current
    // item highlighted in the selection colour.
    let text = list
        .0
        .iter()
        .find(|call| call.starts_with("text One"))
        .unwrap();
    assert!(text.contains(&format!("x: {:?}", first.x + 3.0)), "{text}");
    let highlight = format!("fill {second:?} {:?}", theme.menu_highlight());
    assert!(list.0.contains(&highlight), "{:?}", list.0);
}

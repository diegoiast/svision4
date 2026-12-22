// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use svision_core::{next_word_boundary, prelude::*, prev_word_start};

fn build_counter(ui: &Ui) -> (TypedWidgetHandle<Label>, Rc<Cell<i32>>) {
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let label = ui
        .add_child(&root, Label::new("0"))
        .cast::<Label>()
        .expect("label");
    let count = Rc::new(Cell::new(0));

    let callback_count = count.clone();
    let callback_label = label.clone();
    ui.add_child(
        &root,
        Button::new("Increment").on_click(move |_ctx| {
            let value = callback_count.get() + 1;
            callback_count.set(value);
            callback_label.edit(|label: &mut Label| {
                label.set_text(value.to_string());
            });
        }),
    );

    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();
    (label, count)
}

fn click(ui: &Ui, position: Point) {
    ui.dispatch(Event::MouseDown {
        position,
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position,
        button: MouseButton::Left,
    });
}

#[test]
fn nested_west_tab_is_glued_to_parent_end_like_demo() {
    let ui = Ui::new();
    ui.set_size(Size::new(800.0, 600.0));
    let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));

    let tabs = ui
        .add_child(
            &root,
            TabWidget::new(["Main", "Tab styles"]).orientation(TabOrientation::WestVertical),
        )
        .cast::<TabWidget>()
        .expect("tabs");

    let _page_main = ui.add_child(
        &tabs.handle(),
        Column::new().spacing(0.0).padding(0.0).margin(0.0),
    );

    let tab = ui.add_child(
        &tabs.handle(),
        Column::new().spacing(0.0).padding(0.0).margin(0.0),
    );
    // Regression: Row defaults to theme padding; without padding(0.0) the west/east
    // tab widgets are inset from the parent's ends.
    let side = ui.add_child(&tab, Row::new().spacing(0.0).padding(0.0).margin(0.0));

    let west = ui
        .add_child(
            &side,
            TabWidget::new(["West 1", "West 2", "West 3", "West 4", "West 5"])
                .orientation(TabOrientation::West),
        )
        .cast::<TabWidget>()
        .expect("west");
    for i in 1..=5 {
        let page = ui.add_child(
            &west.handle(),
            Column::new().padding(0.0).spacing(0.0).margin(0.0),
        );
        ui.add_child(&page, Label::new(format!("West tab {i} content")));
    }

    let east = ui
        .add_child(
            &side,
            TabWidget::new(["East 1", "East 2", "East 3", "East 4", "East 5"])
                .orientation(TabOrientation::East),
        )
        .cast::<TabWidget>()
        .expect("east");
    for i in 1..=5 {
        let page = ui.add_child(
            &east.handle(),
            Column::new().padding(0.0).spacing(0.0).margin(0.0),
        );
        ui.add_child(&page, Label::new(format!("East tab {i} content")));
    }

    let south = ui
        .add_child(
            &tab,
            TabWidget::new(["South 1", "South 2"]).orientation(TabOrientation::South),
        )
        .cast::<TabWidget>()
        .expect("south");
    for i in 1..=2 {
        let page = ui.add_child(
            &south.handle(),
            Column::new().padding(0.0).spacing(0.0).margin(0.0),
        );
        ui.add_child(&page, Label::new(format!("South tab {i} content")));
    }

    tabs.edit(|t: &mut TabWidget| {
        t.set_selected(1);
    });
    ui.layout();

    let parent = side.bounds();
    let west_bounds = west.handle().bounds();
    let east_bounds = east.handle().bounds();
    assert_eq!(west_bounds.x, parent.x, "west should start at parent left");
    assert_eq!(west_bounds.y, parent.y, "west should start at parent top");
    assert_eq!(
        west_bounds.bottom(),
        parent.bottom(),
        "west should reach parent bottom (side={parent:?} west={west_bounds:?})"
    );
    assert_eq!(
        east_bounds.right(),
        parent.right(),
        "east should reach parent right (side={parent:?} east={east_bounds:?})"
    );
    assert_eq!(
        east_bounds.bottom(),
        parent.bottom(),
        "east should reach parent bottom (side={parent:?} east={east_bounds:?})"
    );
}

#[test]
fn top_level_west_vertical_tab_widget_fills_root() {
    let ui = Ui::new();
    ui.set_size(Size::new(500.0, 300.0));
    let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));

    let tabs = ui
        .add_child(
            &root,
            TabWidget::new(["Main", "Inputs"]).orientation(TabOrientation::WestVertical),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    ui.add_child(&tabs.handle(), Label::new("Main page"));
    ui.add_child(&tabs.handle(), Label::new("Inputs page"));

    ui.layout();

    let root_bounds = root.bounds();
    let tabs_bounds = tabs.handle().bounds();
    assert_eq!(tabs_bounds.x, root_bounds.x);
    assert_eq!(tabs_bounds.y, root_bounds.y);
    assert_eq!(
        tabs_bounds.bottom(),
        root_bounds.bottom(),
        "top-level west-vertical tabs should reach root bottom (root={root_bounds:?} tabs={tabs_bounds:?})"
    );
    assert_eq!(
        tabs_bounds.right(),
        root_bounds.right(),
        "top-level west-vertical tabs should reach root right (root={root_bounds:?} tabs={tabs_bounds:?})"
    );
}

#[test]
fn west_tab_widget_is_glued_to_parent_end() {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 300.0));
    let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));
    let side = ui.add_child(&root, Row::new().spacing(0.0).padding(0.0).margin(0.0));

    let west = ui
        .add_child(
            &side,
            TabWidget::new(["West 1", "West 2", "West 3"]).orientation(TabOrientation::West),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    ui.add_child(&west.handle(), Label::new("page 1"));
    ui.add_child(&west.handle(), Label::new("page 2"));
    ui.add_child(&west.handle(), Label::new("page 3"));

    ui.layout();

    let parent = side.bounds();
    let child = west.handle().bounds();
    assert_eq!(child.x, parent.x, "west tab should start at parent left");
    assert_eq!(child.y, parent.y, "west tab should start at parent top");
    assert_eq!(
        child.bottom(),
        parent.bottom(),
        "west tab should be glued to parent bottom (parent={parent:?} child={child:?})"
    );
    assert_eq!(
        child.right(),
        parent.right(),
        "west tab should be glued to parent right end (parent={parent:?} child={child:?})"
    );
}

#[test]
fn button_click_runs_callback_and_mutates_handle() {
    let ui = Ui::new();
    let (label, count) = build_counter(&ui);
    let root = ui.root().expect("root");
    let button = root.children()[1].bounds();

    click(&ui, button.center());

    assert_eq!(count.get(), 1);
    assert_eq!(label.with(|label| label.text().to_string()), "1");
}

#[test]
fn click_outside_does_not_fire_and_button_receives_focus() {
    let ui = Ui::new();
    let (label, count) = build_counter(&ui);

    click(&ui, Point::new(5.0, 5.0));
    assert_eq!(count.get(), 0);

    let root = ui.root().expect("root");
    let button = root.children()[1].bounds();
    click(&ui, button.center());
    assert_eq!(count.get(), 1);

    ui.dispatch(Event::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });
    assert_eq!(count.get(), 2);
    assert_eq!(label.with(|label| label.text().to_string()), "2");
}

#[test]
fn mouse_up_outside_button_does_not_fire() {
    let ui = Ui::new();
    let (_label, count) = build_counter(&ui);
    let root = ui.root().expect("root");
    let button = root.children()[1].bounds();

    ui.dispatch(Event::MouseDown {
        position: button.center(),
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position: Point::new(5.0, 5.0),
        button: MouseButton::Left,
    });

    assert_eq!(count.get(), 0);
}

#[test]
fn disabled_button_does_not_fire() {
    let ui = Ui::new();
    let (_label, count) = build_counter(&ui);
    let root = ui.root().expect("root");
    let button = root.children()[1].clone();
    let bounds = button.bounds();
    button.set_enabled(false);

    click(&ui, bounds.center());

    assert_eq!(count.get(), 0);
}

#[test]
fn dragging_outside_and_back_fires_once_on_release() {
    let ui = Ui::new();
    let (_label, count) = build_counter(&ui);
    let root = ui.root().expect("root");
    let button = root.children()[1].bounds();

    ui.dispatch(Event::MouseDown {
        position: button.center(),
        button: MouseButton::Left,
    });
    ui.dispatch(Event::CursorMoved {
        position: Point::new(5.0, 5.0),
    });
    ui.dispatch(Event::CursorMoved {
        position: button.center(),
    });
    assert_eq!(count.get(), 0);
    ui.dispatch(Event::MouseUp {
        position: button.center(),
        button: MouseButton::Left,
    });

    assert_eq!(count.get(), 1);
}

#[test]
fn release_outside_cancels_and_next_click_still_works() {
    let ui = Ui::new();
    let (_label, count) = build_counter(&ui);
    let root = ui.root().expect("root");
    let button = root.children()[1].bounds();

    ui.dispatch(Event::MouseDown {
        position: button.center(),
        button: MouseButton::Left,
    });
    ui.dispatch(Event::CursorMoved {
        position: Point::new(5.0, 5.0),
    });
    ui.dispatch(Event::MouseUp {
        position: Point::new(5.0, 5.0),
        button: MouseButton::Left,
    });
    assert_eq!(count.get(), 0);

    click(&ui, button.center());
    assert_eq!(count.get(), 1);
}

#[test]
fn toggle_button_fires_and_toggles_state() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let toggle = ui.add_child(&root, Button::new("Toggle").toggle(true));
    let handle = toggle.cast::<Button>().expect("button");

    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();
    let bounds = handle.bounds();
    click(&ui, bounds.center());
    assert!(handle.with(|button: &Button| button.is_checked()));

    click(&ui, bounds.center());
    assert!(!handle.with(|button: &Button| button.is_checked()));
}

#[test]
fn layout_supports_four_different_padding_and_margin_values() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 240.0));
    let root = ui.set_root(
        VBoxLayout::new()
            .insets(Insets::new(1.0, 2.0, 3.0, 4.0))
            .margins(Insets::new(4.0, 3.0, 2.0, 1.0)),
    );
    ui.add_child(&root, Label::new("content"));
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let bounds = root.bounds();
    assert!(bounds.width > 0.0);
    assert!(bounds.height > 0.0);
    assert!(ui.min_size().width > 0.0);
}

#[test]
fn listview_selects_and_scrolls() {
    let ui = Ui::new();
    ui.set_size(Size::new(200.0, 80.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let list = ui
        .add_child(
            &root,
            ListView::new((0..10).map(|i| format!("Item {i}"))).selected(0),
        )
        .cast::<ListView>()
        .expect("list");
    // Ten rows of 16 px do not fit in 100 px: the list scrolls.
    ui.set_size(Size::new(200.0, 100.0));
    ui.layout();

    assert_eq!(list.with(|l: &ListView| l.selected_index()), Some(0));
    let bounds = list.bounds();
    // Within the second row: the rows are 16 px tall.
    click(
        &ui,
        Point::new(
            bounds.x + 4.0,
            bounds.y + ui.theme().list_item_height() * 1.5,
        ),
    );
    assert_eq!(list.with(|l: &ListView| l.selected_index()), Some(1));

    ui.set_focus(Some(list.id()));
    ui.dispatch(Event::KeyDown {
        key: Key::Down,
        modifiers: Modifiers::default(),
    });
    assert_eq!(list.with(|l: &ListView| l.selected_index()), Some(2));

    ui.dispatch(Event::KeyDown {
        key: Key::End,
        modifiers: Modifiers::default(),
    });
    assert_eq!(list.with(|l: &ListView| l.selected_index()), Some(9));
    assert!(list.with(|l: &ListView| l.scroll_offset()) > 0.0);
}

#[test]
fn scrollbar_horizontal_value_changes() {
    let ui = Ui::new();
    ui.set_size(Size::new(200.0, 40.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let bar = ui
        .add_child(&root, ScrollBar::horizontal().range(0.0, 100.0).value(0.0))
        .cast::<ScrollBar>()
        .expect("scrollbar");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.set_focus(Some(bar.id()));
    ui.dispatch(Event::KeyDown {
        key: Key::Right,
        modifiers: Modifiers::default(),
    });
    assert_eq!(bar.with(|s: &ScrollBar| s.value_ref()), 1.0);

    ui.dispatch(Event::KeyDown {
        key: Key::End,
        modifiers: Modifiers::default(),
    });
    assert_eq!(bar.with(|s: &ScrollBar| s.value_ref()), 100.0);
}

#[test]
fn scrollbar_vertical_track_click_pages() {
    let ui = Ui::new();
    ui.set_size(Size::new(40.0, 200.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let bar = ui
        .add_child(
            &root,
            ScrollBar::vertical()
                .range(0.0, 100.0)
                .value(0.0)
                .step_page(10.0),
        )
        .cast::<ScrollBar>()
        .expect("scrollbar");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let bounds = bar.bounds();
    let thumb = bar.with(|s: &ScrollBar| s.value_ref());
    let _ = thumb;
    click(
        &ui,
        Point::new(bounds.x + bounds.width * 0.5, bounds.bottom() - 8.0),
    );
    assert!(bar.with(|s: &ScrollBar| s.value_ref()) > 0.0);
}

#[test]
fn combobox_opens_selects_and_closes() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 240.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let combo = ui
        .add_child(&root, ComboBox::new(["A", "B", "C"]).selected(0))
        .cast::<ComboBox>()
        .expect("combo");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    assert_eq!(combo.with(|c: &ComboBox| c.selected_index()), Some(0));
    assert!(!combo.with(|c: &ComboBox| c.is_open()));

    let bounds = combo.bounds();
    click(&ui, bounds.center());
    assert!(combo.with(|c: &ComboBox| c.is_open()));

    let item = Rect::new(bounds.x + 1.0, bounds.y + 36.0, bounds.width - 2.0, 32.0);
    click(&ui, item.center());
    assert_eq!(combo.with(|c: &ComboBox| c.selected_index()), Some(0));
    assert!(!combo.with(|c: &ComboBox| c.is_open()));
}

#[test]
fn combobox_closes_on_click_outside() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 240.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let combo = ui
        .add_child(&root, ComboBox::new(["A", "B"]).selected(0))
        .cast::<ComboBox>()
        .expect("combo");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let bounds = combo.bounds();
    click(&ui, bounds.center());
    assert!(combo.with(|c: &ComboBox| c.is_open()));

    click(&ui, Point::new(300.0, 200.0));
    assert!(!combo.with(|c: &ComboBox| c.is_open()));
}

#[test]
fn combobox_keyboard_navigation() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 240.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let combo = ui
        .add_child(&root, ComboBox::new(["A", "B", "C"]).selected(0))
        .cast::<ComboBox>()
        .expect("combo");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.set_focus(Some(combo.id()));
    ui.dispatch(Event::KeyDown {
        key: Key::Down,
        modifiers: Modifiers::default(),
    });
    assert_eq!(combo.with(|c: &ComboBox| c.selected_index()), Some(1));

    ui.dispatch(Event::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });
    assert!(combo.with(|c: &ComboBox| c.is_open()));

    ui.dispatch(Event::KeyDown {
        key: Key::Down,
        modifiers: Modifiers::default(),
    });
    ui.dispatch(Event::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });
    assert_eq!(combo.with(|c: &ComboBox| c.selected_index()), Some(2));
    assert!(!combo.with(|c: &ComboBox| c.is_open()));
}

fn build_two_buttons(ui: &Ui) -> (TypedWidgetHandle<Button>, TypedWidgetHandle<Button>) {
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let first = ui
        .add_child(&root, Button::new("First"))
        .cast::<Button>()
        .expect("first button");
    let second = ui
        .add_child(&root, Button::new("Second"))
        .cast::<Button>()
        .expect("second button");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();
    (first, second)
}

#[test]
fn tab_moves_focus_to_the_first_button() {
    let ui = Ui::new();
    let (first, _second) = build_two_buttons(&ui);

    ui.dispatch(Event::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::default(),
    });

    assert!(first.is_focused());
    assert_eq!(ui.focus().map(|handle| handle.id()), Some(first.id()));
}

#[test]
fn tab_moves_focus_forward_between_buttons() {
    let ui = Ui::new();
    let (first, second) = build_two_buttons(&ui);

    ui.dispatch(Event::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::default(),
    });
    ui.dispatch(Event::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::default(),
    });

    assert!(!first.is_focused());
    assert!(second.is_focused());
}

#[test]
fn shift_tab_moves_focus_backward_between_buttons() {
    let ui = Ui::new();
    let (first, second) = build_two_buttons(&ui);

    ui.dispatch(Event::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::default(),
    });
    ui.dispatch(Event::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::default(),
    });
    ui.dispatch(Event::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    });

    assert!(first.is_focused());
    assert!(!second.is_focused());
}

#[test]
fn shift_tab_from_no_focus_selects_the_last_button() {
    let ui = Ui::new();
    let (_first, second) = build_two_buttons(&ui);

    ui.dispatch(Event::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    });

    assert!(second.is_focused());
}

#[test]
fn tab_skips_disabled_buttons() {
    let ui = Ui::new();
    let (first, second) = build_two_buttons(&ui);
    first.set_enabled(false);

    ui.dispatch(Event::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::default(),
    });

    assert!(!first.is_focused());
    assert!(second.is_focused());
}

#[test]
fn focused_button_fires_on_enter() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let count = Rc::new(Cell::new(0));
    let callback_count = count.clone();
    let button = ui
        .add_child(
            &root,
            Button::new("Press").on_click(move |_ctx| {
                callback_count.set(callback_count.get() + 1);
            }),
        )
        .cast::<Button>()
        .expect("button");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.set_focus(Some(button.id()));
    assert!(button.is_focused());

    ui.dispatch(Event::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });

    assert_eq!(count.get(), 1);
}

#[test]
fn theme_focus_color_is_exposed() {
    let light = Style::Windows11.theme(false);
    let dark = Style::Windows11.theme(true);
    assert_ne!(light.focus(), light.surface());
    assert_ne!(dark.focus(), dark.surface());
}

#[test]
fn combobox_keyboard_change_fires_callback() {
    use std::cell::Cell;
    use std::rc::Rc;
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let called = Rc::new(Cell::new(false));
    let callback_called = called.clone();
    let combo = ui
        .add_child(
            &root,
            ComboBox::new(["A", "B"])
                .selected(0)
                .on_change(move |index, _ctx| {
                    callback_called.set(true);
                    assert_eq!(index, 1);
                }),
        )
        .cast::<ComboBox>()
        .expect("combo");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.set_focus(Some(combo.id()));
    ui.dispatch(Event::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });
    ui.dispatch(Event::KeyDown {
        key: Key::Down,
        modifiers: Modifiers::default(),
    });
    ui.dispatch(Event::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });

    assert!(called.get());
}

#[test]
fn listview_click_center_selects_item() {
    let ui = Ui::new();
    ui.set_size(Size::new(200.0, 80.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let list = ui
        .add_child(
            &root,
            ListView::new((0..10).map(|i| format!("Item {i}"))).selected(0),
        )
        .cast::<ListView>()
        .expect("list");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let bounds = list.bounds();
    click(
        &ui,
        Point::new(
            bounds.x + bounds.width * 0.5,
            bounds.y + ui.theme().list_item_height() * 1.5,
        ),
    );
    assert_eq!(list.with(|l: &ListView| l.selected_index()), Some(1));
}

#[test]
fn listview_click_item_does_not_scroll() {
    let ui = Ui::new();
    ui.set_size(Size::new(200.0, 80.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let list = ui
        .add_child(
            &root,
            ListView::new((0..10).map(|i| format!("Item {i}"))).selected(0),
        )
        .cast::<ListView>()
        .expect("list");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let before = list.with(|l: &ListView| l.scroll_offset());
    let bounds = list.bounds();
    click(
        &ui,
        Point::new(
            bounds.x + 4.0,
            bounds.y + ui.theme().list_item_height() * 1.5,
        ),
    );
    let after = list.with(|l: &ListView| l.scroll_offset());
    assert_eq!(before, after);
    assert_eq!(list.with(|l: &ListView| l.selected_index()), Some(1));
}

#[test]
fn listview_click_second_item_after_scroll_selects() {
    let ui = Ui::new();
    ui.set_size(Size::new(200.0, 80.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let list = ui
        .add_child(
            &root,
            ListView::new((0..10).map(|i| format!("Item {i}"))).selected(0),
        )
        .cast::<ListView>()
        .expect("list");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();
    let row = ui.theme().list_item_height();
    list.edit(|l: &mut ListView| l.set_scroll_offset(row));
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let bounds = list.bounds();
    click(
        &ui,
        Point::new(
            bounds.x + 4.0,
            bounds.y + ui.theme().list_item_height() * 1.5,
        ),
    );
    assert_eq!(list.with(|l: &ListView| l.selected_index()), Some(2));
}

#[test]
fn listview_click_scrollbar_track_does_not_scroll_if_item_row() {
    let ui = Ui::new();
    ui.set_size(Size::new(200.0, 80.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let list = ui
        .add_child(
            &root,
            ListView::new((0..4).map(|i| format!("Item {i}"))).selected(0),
        )
        .cast::<ListView>()
        .expect("list");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let before = list.with(|l: &ListView| l.scroll_offset());
    let bounds = list.bounds();
    click(
        &ui,
        Point::new(
            bounds.x + bounds.width - 8.0,
            bounds.y + ui.theme().list_item_height() * 2.5,
        ),
    );
    let after = list.with(|l: &ListView| l.scroll_offset());
    assert_eq!(before, after);
}

#[test]
fn listview_resize_then_click_does_not_scroll_up() {
    let ui = Ui::new();
    ui.set_size(Size::new(200.0, 80.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let list = ui
        .add_child(
            &root,
            ListView::new((0..10).map(|i| format!("Item {i}"))).selected(0),
        )
        .cast::<ListView>()
        .expect("list");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();
    list.edit(|l: &mut ListView| l.set_scroll_offset(240.0));
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.set_size(Size::new(200.0, 200.0));
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let bounds = list.bounds();
    let before = list.with(|l: &ListView| l.scroll_offset());
    click(
        &ui,
        Point::new(
            bounds.x + 4.0,
            bounds.y + ui.theme().list_item_height() * 2.5,
        ),
    );
    let after = list.with(|l: &ListView| l.scroll_offset());
    assert_eq!(before, after);
}

#[test]
fn listview_scrollbar_button_auto_repeats() {
    use std::time::{Duration, Instant};
    // A theme with arrow buttons (Plasma's bars have none).
    let ui = Ui::new();
    ui.set_theme(Rc::new(Windows11Theme::light()));
    ui.set_size(Size::new(200.0, 80.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let list = ui
        .add_child(
            &root,
            ListView::new((0..20).map(|i| format!("Item {i}"))).selected(0),
        )
        .cast::<ListView>()
        .expect("list");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let bounds = list.bounds();
    let scrollbar = list.with(|l: &ListView| l.scroll_offset());
    let _ = scrollbar;
    let sb_bounds = {
        // approximate right 16px
        Rect::new(bounds.right() - 16.0, bounds.y, 16.0, bounds.height)
    };
    let end_center = Point::new(sb_bounds.x + 8.0, sb_bounds.y + sb_bounds.height - 8.0);
    ui.dispatch(Event::MouseDown {
        position: end_center,
        button: MouseButton::Left,
    });
    let after_press = list.with(|l: &ListView| l.scroll_offset());
    // process auto repeat after delay
    let deadline = ui.process_auto_repeat(Instant::now() + Duration::from_millis(600));
    assert!(deadline.is_some());
    let after_repeat = list.with(|l: &ListView| l.scroll_offset());
    assert!(after_repeat != after_press);
}

#[test]
fn checkbox_is_focusable_via_tab() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let checkbox = ui
        .add_child(&root, Checkbox::new("Agree"))
        .cast::<Checkbox>()
        .expect("checkbox");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.dispatch(Event::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::default(),
    });

    assert!(checkbox.is_focused());
    assert_eq!(ui.focus().map(|handle| handle.id()), Some(checkbox.id()));
}

#[test]
fn input_accepts_spaces() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let input_handle = ui.add_child(&root, Input::new());
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.set_focus(Some(input_handle.id()));

    ui.dispatch(Event::KeyDown {
        key: Key::Space,
        modifiers: Modifiers::default(),
    });
    ui.dispatch(Event::KeyDown {
        key: Key::Space,
        modifiers: Modifiers::default(),
    });

    assert_eq!(
        input_handle.with_concrete(|input: &Input| input.text().to_string()),
        Some("  ".to_string())
    );
}

#[test]
fn ctrl_left_moves_to_word_start() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let input_handle = ui.add_child(&root, Input::with_text("hello world foo"));
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.set_focus(Some(input_handle.id()));
    // Cursor starts at end. Ctrl+Left jumps to start of "foo".
    ui.dispatch(Event::KeyDown {
        key: Key::Left,
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    });
    assert_eq!(
        input_handle.with_concrete(|input: &Input| input.cursor()),
        Some(12)
    );
}

#[test]
fn checkbox_toggles_on_space_and_enter() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let checkbox_handle = ui
        .add_child(&root, Checkbox::new("Agree"))
        .cast::<Checkbox>()
        .expect("checkbox");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.set_focus(Some(checkbox_handle.id()));
    assert!(!checkbox_handle.with(|c: &Checkbox| c.is_checked()));

    ui.dispatch(Event::KeyDown {
        key: Key::Space,
        modifiers: Modifiers::default(),
    });
    assert!(checkbox_handle.with(|c: &Checkbox| c.is_checked()));

    ui.dispatch(Event::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });
    assert!(!checkbox_handle.with(|c: &Checkbox| c.is_checked()));
}

#[test]
fn radiobutton_checks_on_space() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let radio_handle = ui
        .add_child(&root, RadioButton::new("Option").id("a"))
        .cast::<RadioButton>()
        .expect("radio");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    ui.set_focus(Some(radio_handle.id()));
    assert!(!radio_handle.with(|r: &RadioButton| r.is_checked()));

    ui.dispatch(Event::KeyDown {
        key: Key::Space,
        modifiers: Modifiers::default(),
    });
    assert!(radio_handle.with(|r: &RadioButton| r.is_checked()));
}

#[test]
fn listview_selected_item_has_visible_frame() {
    let ui = Ui::new();
    ui.set_size(Size::new(200.0, 80.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let list_handle = ui
        .add_child(
            &root,
            ListView::new((0..5).map(|i| format!("Item {i}"))).selected(2),
        )
        .cast::<ListView>()
        .expect("list");
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    assert_eq!(list_handle.with(|l: &ListView| l.selected_index()), Some(2));
}

#[test]
fn button_auto_repeat_fires_repeatedly_while_held() {
    use std::time::{Duration, Instant};
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let count = Rc::new(Cell::new(0));
    let callback_count = count.clone();
    ui.add_child(
        &root,
        Button::new("Repeat")
            .auto_repeat(true)
            .auto_repeat_delay(0.1)
            .auto_repeat_interval(0.1)
            .on_click(move |_ctx| {
                callback_count.set(callback_count.get() + 1);
            }),
    );
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let bounds = root.children()[0].bounds();
    ui.dispatch(Event::MouseDown {
        position: bounds.center(),
        button: MouseButton::Left,
    });
    // fires once on press
    assert_eq!(count.get(), 1);

    let base = Instant::now();
    // before delay: no repeat
    let deadline = ui.process_auto_repeat(base + Duration::from_millis(50));
    assert!(deadline.is_some());
    assert_eq!(count.get(), 1);

    // after delay: repeats
    let deadline = ui.process_auto_repeat(base + Duration::from_millis(250));
    assert!(deadline.is_some());
    assert!(count.get() > 1, "expected repeats, got {}", count.get());

    ui.dispatch(Event::MouseUp {
        position: bounds.center(),
        button: MouseButton::Left,
    });
    let after_release = count.get();

    // no more repeats after release
    ui.process_auto_repeat(base + Duration::from_secs(5));
    assert_eq!(count.get(), after_release);
}

#[test]
fn button_auto_repeat_resumes_when_pointer_comes_back() {
    use std::time::{Duration, Instant};
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let count = Rc::new(Cell::new(0));
    let callback_count = count.clone();
    ui.add_child(
        &root,
        Button::new("Repeat")
            .auto_repeat(true)
            .auto_repeat_delay(0.1)
            .auto_repeat_interval(0.1)
            .on_click(move |_ctx| {
                callback_count.set(callback_count.get() + 1);
            }),
    );
    ui.set_size(Size::new(200.0, 200.0));
    ui.layout();

    let bounds = root.children()[0].bounds();
    let center = bounds.center();
    let outside = Point::new(center.x, bounds.bottom() + 20.0);

    ui.dispatch(Event::MouseDown {
        position: center,
        button: MouseButton::Left,
    });
    assert_eq!(count.get(), 1);

    let base = Instant::now();
    ui.process_auto_repeat(base + Duration::from_millis(250));
    let after_repeat = count.get();
    assert!(after_repeat > 1, "expected repeats, got {after_repeat}");

    // pointer leaves the button while it is held down: repeating pauses
    ui.dispatch(Event::CursorMoved { position: outside });
    let paused = ui.process_auto_repeat(base + Duration::from_millis(500));
    assert!(paused.is_none());
    assert_eq!(count.get(), after_repeat);

    // pointer comes back while the button is still held: repeating resumes
    ui.dispatch(Event::CursorMoved { position: center });
    let deadline = ui.process_auto_repeat(base + Duration::from_millis(600));
    assert!(deadline.is_some());
    ui.process_auto_repeat(base + Duration::from_millis(800));
    assert!(
        count.get() > after_repeat,
        "expected repeat after re-entering, got {}",
        count.get()
    );

    // releasing outside ends the repeat for good
    ui.dispatch(Event::MouseUp {
        position: outside,
        button: MouseButton::Left,
    });
    let after_release = count.get();
    ui.dispatch(Event::CursorMoved { position: center });
    ui.process_auto_repeat(base + Duration::from_secs(5));
    assert_eq!(count.get(), after_release);
}

#[test]
fn input_on_change_fires_when_text_is_edited() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let seen = Rc::new(std::cell::RefCell::new(String::new()));
    let seen_cb = seen.clone();
    let input = ui
        .add_child(
            &root,
            Input::with_text("").on_change(move |input, _ctx| {
                *seen_cb.borrow_mut() = input.text().to_string();
            }),
        )
        .cast::<Input>()
        .expect("input");
    ui.layout();

    let bounds = input.bounds();
    click(&ui, bounds.center());

    ui.dispatch(Event::KeyDown {
        key: Key::Character('h'),
        modifiers: Modifiers::default(),
    });
    ui.dispatch(Event::KeyDown {
        key: Key::Character('i'),
        modifiers: Modifiers::default(),
    });
    assert_eq!(seen.borrow().as_str(), "hi");
    assert_eq!(input.with(|input: &Input| input.text().to_string()), "hi");

    // A cursor move must not report a change.
    ui.dispatch(Event::KeyDown {
        key: Key::Left,
        modifiers: Modifiers::default(),
    });
    assert_eq!(seen.borrow().as_str(), "hi");
}

#[test]
fn input_shows_placeholder_while_empty() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let input = ui
        .add_child(&root, Input::with_text("").placeholder("Search songs"))
        .cast::<Input>()
        .expect("input");
    ui.layout();

    assert_eq!(
        input.with(|input: &Input| input.placeholder_text().map(str::to_string)),
        Some("Search songs".to_string())
    );
    assert_eq!(input.with(|input: &Input| input.text().to_string()), "");
}

#[test]
fn stack_shows_only_the_current_child() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let stack = ui.add_child(&root, Stack::new());
    let first = ui.add_child(&stack, Label::new("first"));
    let second = ui.add_child(&stack, Label::new("second"));
    ui.layout();

    assert!(first.is_visible());
    assert!(!second.is_visible());

    stack.edit(|stack: &mut Stack| stack.set_current(1));
    ui.layout();

    assert!(!first.is_visible());
    assert!(second.is_visible());
}

#[test]
fn stack_children_share_the_same_bounds() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let stack = ui.add_child(&root, Stack::new());
    let first = ui.add_child(&stack, Label::new("first"));
    let second = ui.add_child(&stack, Label::new("second"));
    ui.layout();

    let stack_bounds = stack.bounds();
    assert_eq!(first.bounds(), stack_bounds);
    assert_eq!(second.bounds(), stack_bounds);
}

#[test]
fn tab_bar_selects_the_clicked_tab() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let bar = ui
        .add_child(&root, TabBar::new(["One", "Two", "Three"]))
        .cast::<TabBar>()
        .expect("tab bar");
    ui.layout();

    assert_eq!(bar.with(|bar: &TabBar| bar.selected()), 0);

    let second = bar
        .with(|bar: &TabBar| bar.tab_rect(1))
        .expect("second tab");
    click(&ui, second.center());

    assert_eq!(bar.with(|bar: &TabBar| bar.selected()), 1);
}

#[test]
fn tab_bar_arrow_keys_wrap_around() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let bar = ui
        .add_child(&root, TabBar::new(["One", "Two"]))
        .cast::<TabBar>()
        .expect("tab bar");
    ui.layout();

    ui.set_focus(Some(bar.id()));

    ui.dispatch(Event::KeyDown {
        key: Key::Left,
        modifiers: Modifiers::default(),
    });
    assert_eq!(bar.with(|bar: &TabBar| bar.selected()), 1);

    ui.dispatch(Event::KeyDown {
        key: Key::Right,
        modifiers: Modifiers::default(),
    });
    assert_eq!(bar.with(|bar: &TabBar| bar.selected()), 0);
}

#[test]
fn tab_widget_switches_pages_when_a_tab_is_clicked() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let tabs = ui
        .add_child(&root, TabWidget::new(["Songs", "Albums"]))
        .cast::<TabWidget>()
        .expect("tab widget");
    let songs = ui.add_child(&tabs.handle(), Label::new("songs page"));
    let albums = ui.add_child(&tabs.handle(), Label::new("albums page"));
    ui.layout();

    assert!(songs.is_visible());
    assert!(!albums.is_visible());
    assert_eq!(tabs.with(|tabs: &TabWidget| tabs.selected()), 0);

    let second_tab = tabs
        .with(|tabs: &TabWidget| tabs.tab_rect(1))
        .expect("second tab");
    click(&ui, second_tab.center());

    assert_eq!(tabs.with(|tabs: &TabWidget| tabs.selected()), 1);
    ui.layout();
    assert!(!songs.is_visible());
    assert!(albums.is_visible());
}

#[test]
fn tab_widget_reports_tab_changes() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let selected = Rc::new(Cell::new(usize::MAX));
    let callback_selected = selected.clone();
    let tabs = ui
        .add_child(
            &root,
            TabWidget::new(["Songs", "Albums"]).on_change(move |index, _ctx| {
                callback_selected.set(index);
            }),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    ui.add_child(&tabs.handle(), Label::new("songs page"));
    ui.add_child(&tabs.handle(), Label::new("albums page"));
    ui.layout();

    let second_tab = tabs
        .with(|tabs: &TabWidget| tabs.tab_rect(1))
        .expect("second tab");
    click(&ui, second_tab.center());

    assert_eq!(selected.get(), 1);
}

#[test]
fn tab_widget_with_more_tabs_than_pages_stays_consistent() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let tabs = ui
        .add_child(&root, TabWidget::new(["One", "Two", "Three"]))
        .cast::<TabWidget>()
        .expect("tab widget");
    let only = ui.add_child(&tabs.handle(), Label::new("only page"));
    ui.layout();

    let third = tabs
        .with(|tabs: &TabWidget| tabs.tab_rect(2))
        .expect("third tab");
    click(&ui, third.center());
    ui.layout();

    assert!(only.is_visible());
    assert_eq!(tabs.with(|tabs: &TabWidget| tabs.selected()), 0);
}

#[test]
fn tab_widget_as_root_widget_measures_its_tabs() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    // The root widget is arranged without ever being measured, so the tab widget
    // has to measure its tab titles itself.
    let tabs = ui
        .set_root(TabWidget::new(["Main", "Second"]))
        .cast::<TabWidget>()
        .expect("tab widget");
    ui.add_child(&tabs.handle(), Label::new("content"));
    ui.layout();

    let tab = tabs.with(|tabs: &TabWidget| tabs.tab_rect(0)).expect("tab");
    assert!(tab.width > 0.0, "tab should have a width");
    assert!(tab.height > 0.0, "tab should have a height");
}

#[test]
fn list_view_filter_is_case_insensitive() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let list = ui
        .add_child(
            &root,
            ListView::new(["Love Me Do", "Please Please Me", "Help!"]),
        )
        .cast::<ListView>()
        .expect("list");
    ui.layout();

    // Uppercase query matches a lowercase item.
    list.edit(|list: &mut ListView| list.set_filter("LOVE"));
    assert_eq!(
        list.with(|list: &ListView| list.visible_items()),
        vec!["Love Me Do".to_string()]
    );

    // Lowercase query matches a mixed-case item.
    list.edit(|list: &mut ListView| list.set_filter("please"));
    assert_eq!(
        list.with(|list: &ListView| list.visible_items()),
        vec!["Please Please Me".to_string()]
    );

    // Mixed case query matches too.
    list.edit(|list: &mut ListView| list.set_filter("hElP"));
    assert_eq!(
        list.with(|list: &ListView| list.visible_items()),
        vec!["Help!".to_string()]
    );

    // An empty filter shows everything again.
    list.edit(|list: &mut ListView| list.clear_filter());
    assert_eq!(
        list.with(|list: &ListView| list.visible_items()),
        vec![
            "Love Me Do".to_string(),
            "Please Please Me".to_string(),
            "Help!".to_string()
        ]
    );
}

#[test]
fn list_view_filter_survives_an_item_change() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let list = ui
        .add_child(&root, ListView::new(["Love Me Do", "Help!"]))
        .cast::<ListView>()
        .expect("list");
    ui.layout();

    list.edit(|list: &mut ListView| list.set_filter("love"));
    list.edit(|list: &mut ListView| list.set_items(["Love Me Do", "Help!", "Love For Sale"]));

    assert_eq!(
        list.with(|list: &ListView| list.visible_items()),
        vec!["Love Me Do".to_string(), "Love For Sale".to_string()]
    );
}

#[test]
fn list_view_filter_matches_a_substring() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let list = ui
        .add_child(&root, ListView::new(["I Saw Her Standing There", "Misery"]))
        .cast::<ListView>()
        .expect("list");
    ui.layout();

    list.edit(|list: &mut ListView| list.set_filter("standing"));
    assert_eq!(
        list.with(|list: &ListView| list.visible_items()),
        vec!["I Saw Her Standing There".to_string()]
    );
}

#[test]
fn themes_expose_a_default_palette_per_light_dark_request() {
    let light = Style::Windows11.palette(false);
    let dark = Style::Windows11.palette(true);
    assert_ne!(light, dark);
    assert_eq!(light, Style::Windows11.theme(false).palette());
    assert_eq!(dark, Style::Windows11.theme(true).palette());
}

#[test]
fn windows95_is_a_single_theme() {
    let theme = Style::Windows95.theme(false);
    // Windows 95 has square corners and its own palette.
    assert_eq!(theme.radius(), 0.0);
    assert_ne!(theme.palette(), Style::Windows11.theme(false).palette());
    assert_ne!(theme.palette(), Style::Windows11.theme(true).palette());
}

#[test]
fn windows95_has_light_and_dark_variants() {
    // Windows 95 shipped with a high-contrast black scheme as well.
    assert_ne!(
        Style::Windows95.palette(false),
        Style::Windows95.palette(true)
    );
    assert_eq!(Style::Windows95.radius(), 0.0);
}

#[test]
fn windows11_has_light_and_dark_variants() {
    assert_ne!(
        Style::Windows11.theme(false).palette(),
        Style::Windows11.theme(true).palette()
    );
    assert_eq!(Style::Windows11.radius(), 5.0);
}

#[test]
fn a_theme_can_be_built_from_a_palette() {
    let theme = Windows11Theme::with_palette(Style::Windows11.palette(true));
    assert_eq!(theme.palette(), Style::Windows11.palette(true));
    assert_eq!(theme.radius(), Style::Windows11.radius());
}

#[test]
fn with_palette_keeps_the_corner_radius() {
    let theme = Windows95Theme::with_palette(Style::Windows11.palette(false));
    assert_eq!(theme.palette(), Style::Windows11.palette(false));
    assert_eq!(theme.radius(), Style::Windows95.radius());
}

#[test]
fn disabled_checkbox_ignores_clicks() {
    let ui = Ui::new();
    ui.set_size(Size::new(320.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0).spacing(8.0));
    let toggled = Rc::new(Cell::new(0usize));
    let toggled_cb = toggled.clone();
    let checkbox = ui
        .add_child(
            &root,
            Checkbox::new("Light theme")
                .selected(true)
                .on_click(move |_ctx| {
                    toggled_cb.set(toggled_cb.get() + 1);
                }),
        )
        .cast::<Checkbox>()
        .expect("checkbox");
    ui.layout();

    let bounds = checkbox.bounds();
    click(&ui, bounds.center());
    assert_eq!(toggled.get(), 1);
    // The checkbox started checked, so the click cleared it.
    assert!(!checkbox.with(|checkbox: &Checkbox| checkbox.is_checked()));

    // A disabled checkbox ignores clicks entirely.
    checkbox.set_enabled(false);
    ui.layout();
    click(&ui, bounds.center());
    assert_eq!(toggled.get(), 1, "disabled checkbox must not fire");
    assert!(!checkbox.with(|checkbox: &Checkbox| checkbox.is_checked()));
}

#[test]
fn tab_widget_resizes_and_overflow_scrolls_horizontally() {
    let ui = Ui::new();
    ui.set_size(Size::new(900.0, 200.0));
    let titles: Vec<String> = (0..8).map(|i| format!("Tab {i}")).collect();
    let tabs = ui
        .set_root(TabWidget::new(titles))
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 0..8 {
        ui.add_child(&tabs.handle(), Label::new(format!("Page {i}")));
    }
    ui.layout();

    let first_wide = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    let last_wide = tabs.with(|t: &TabWidget| t.tab_rect(7)).expect("tab 7");
    assert_eq!(first_wide.x, 0.0, "no prev nav button when all tabs fit");
    assert!(last_wide.right() <= 900.0);

    // Resize narrow so tabs overflow.
    ui.set_size(Size::new(260.0, 200.0));
    ui.layout();

    let first_narrow = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    let last_narrow = tabs.with(|t: &TabWidget| t.tab_rect(7)).expect("tab 7");
    assert!(
        first_narrow.x > 0.0,
        "prev nav button should reserve space on the left when overflowing"
    );
    assert!(last_narrow.right() > 260.0, "last tab should overflow");

    // Click next nav button on the right edge of the strip.
    let strip_y = first_narrow.center().y;
    click(&ui, Point::new(260.0 - 10.0, strip_y));
    let after_next = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    assert!(
        after_next.x < first_narrow.x,
        "clicking > should scroll tabs left (before={}, after={})",
        first_narrow.x,
        after_next.x
    );

    // Re-layout must preserve the manual scroll position rather than snapping back to tab 0.
    ui.layout();
    let after_relayout = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    assert_eq!(
        after_relayout.x, after_next.x,
        "scroll position should persist across layout"
    );

    // Click prev nav button on the left edge of the strip.
    click(&ui, Point::new(10.0, strip_y));
    let after_prev = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    assert!(after_prev.x > after_relayout.x);

    // Resize wide again: scroll resets and nav buttons disappear.
    ui.set_size(Size::new(900.0, 200.0));
    ui.layout();
    let restored = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    assert_eq!(restored.x, 0.0);
}

#[test]
fn tab_widget_mouse_wheel_scrolls_overflowing_tabs() {
    let ui = Ui::new();
    ui.set_size(Size::new(260.0, 200.0));
    let titles: Vec<String> = (0..8).map(|i| format!("Tab {i}")).collect();
    let tabs = ui
        .set_root(TabWidget::new(titles))
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 0..8 {
        ui.add_child(&tabs.handle(), Label::new(format!("Page {i}")));
    }
    ui.layout();

    let before = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    ui.dispatch(Event::MouseWheel {
        position: Point::new(130.0, before.center().y),
        delta_x: 0.0,
        delta_y: -3.0,
    });
    let after = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    assert!(after.x < before.x, "wheel scroll should advance tabs");
}

#[test]
fn tab_widget_keyboard_navigation_scrolls_selected_tab_into_view() {
    let ui = Ui::new();
    ui.set_size(Size::new(260.0, 200.0));
    let titles: Vec<String> = (0..8).map(|i| format!("Tab {i}")).collect();
    let tabs = ui
        .set_root(TabWidget::new(titles))
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 0..8 {
        ui.add_child(&tabs.handle(), Label::new(format!("Page {i}")));
    }
    ui.layout();

    ui.set_focus(Some(tabs.id()));
    ui.dispatch(Event::KeyDown {
        key: Key::End,
        modifiers: Modifiers::default(),
    });
    ui.layout();

    assert_eq!(tabs.with(|t: &TabWidget| t.selected()), 7);
    let last = tabs.with(|t: &TabWidget| t.tab_rect(7)).expect("tab 7");
    assert!(
        last.x >= 0.0 && last.right() <= 260.0,
        "last tab should be scrolled into view: {last:?}"
    );
}

#[test]
fn tab_widget_leading_and_trailing_buttons_fire_on_click() {
    let ui = Ui::new();
    ui.set_size(Size::new(260.0, 200.0));
    let lead_clicks = Rc::new(Cell::new(0));
    let trail_clicks = Rc::new(Cell::new(0));
    let lead_cb = lead_clicks.clone();
    let trail_cb = trail_clicks.clone();
    let titles: Vec<String> = (0..8).map(|i| format!("Tab {i}")).collect();
    let tabs = ui
        .set_root(
            TabWidget::new(titles)
                .leading(Button::new("+").on_click(move |_ctx| {
                    lead_cb.set(lead_cb.get() + 1);
                }))
                .trailing(Button::new("x").on_click(move |_ctx| {
                    trail_cb.set(trail_cb.get() + 1);
                })),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 0..8 {
        ui.add_child(&tabs.handle(), Label::new(format!("Page {i}")));
    }
    ui.layout();

    let first = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    let y = first.center().y;
    click(&ui, Point::new(8.0, y));
    click(&ui, Point::new(260.0 - 8.0, y));

    assert_eq!(lead_clicks.get(), 1, "leading button should fire on_click");
    assert_eq!(
        trail_clicks.get(),
        1,
        "trailing button should fire on_click"
    );
}

#[test]
fn tab_widget_paint_clips_and_draws_correct_selected_when_scrolled() {
    #[derive(Default)]
    struct RecordingRasterizer {
        clips: Vec<Rect>,
        active_clips: Vec<Rect>,
        drawn_texts: Vec<(String, bool, Option<Rect>)>,
    }

    impl Painter for RecordingRasterizer {
        fn begin_frame(&mut self, _size: Size) {}
        fn clear(&mut self, _color: Color) {}
        fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
        fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
        fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
        fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
        fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
        fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
        fn push_clip(&mut self, rect: Rect) {
            self.clips.push(rect);
            self.active_clips.push(rect);
        }
        fn pop_clip(&mut self) {
            self.active_clips.pop();
        }
    }

    impl TextRasterizer for RecordingRasterizer {
        fn draw_text(&mut self, text: &str, _origin: Point, font: &FontSpec, _color: Color) {
            self.drawn_texts.push((
                text.to_string(),
                font.bold,
                self.active_clips.last().copied(),
            ));
        }
    }

    let ui = Ui::new();
    ui.set_size(Size::new(260.0, 200.0));
    let titles: Vec<String> = (0..8).map(|i| format!("Tab {i}")).collect();
    let tabs = ui
        .set_root(TabWidget::new(titles))
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 0..8 {
        ui.add_child(&tabs.handle(), Label::new(format!("Page {i}")));
    }
    tabs.edit(|t: &mut TabWidget| {
        t.set_selected(5);
    });
    ui.layout();

    let mut rasterizer = RecordingRasterizer::default();
    ui.paint(&mut rasterizer);

    assert!(
        rasterizer.active_clips.is_empty(),
        "push_clip/pop_clip must be balanced"
    );
    assert!(
        !rasterizer.drawn_texts.iter().any(|(t, _, _)| t == "Tab 0"),
        "offscreen Tab 0 must not be drawn"
    );
    let tab5 = rasterizer
        .drawn_texts
        .iter()
        .find(|(t, _, _)| t == "Tab 5")
        .expect("Tab 5 should be drawn");
    assert!(tab5.1, "selected Tab 5 must be drawn bold");
    assert!(tab5.2.is_some(), "tab text must be clipped to tabs_area");
    for (t, bold, _) in &rasterizer.drawn_texts {
        if t.starts_with("Tab ") && t != "Tab 5" {
            assert!(!bold, "non-selected tab {t} must not be drawn bold");
        }
    }
}

#[test]
fn label_rows_stay_compact_while_tab_widget_grows_vertically() {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 300.0));
    let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));

    let header = ui.add_child(&root, Row::new().padding_xy(6.0, 2.0).margin(0.0));
    ui.add_child(&header, Label::new("Header"));

    let tabs = ui.add_child(&root, TabWidget::new(["One", "Two"]));
    ui.add_child(&tabs, Label::new("Page 1"));
    ui.add_child(&tabs, Label::new("Page 2"));

    let footer = ui.add_child(&root, Row::new().padding_xy(6.0, 2.0).margin(0.0));
    ui.add_child(&footer, Label::new("Footer"));

    ui.layout();
    let h_before = header.bounds().height;
    let f_before = footer.bounds().height;
    let tabs_before = tabs.bounds().height;

    ui.set_size(Size::new(600.0, 600.0));
    ui.layout();

    assert_eq!(
        header.bounds().height,
        h_before,
        "header row should not grow vertically"
    );
    assert_eq!(
        footer.bounds().height,
        f_before,
        "footer row should not grow vertically"
    );
    assert!(
        (tabs.bounds().height - (tabs_before + 300.0)).abs() < 0.5,
        "tab widget should absorb all extra vertical space (before={tabs_before}, after={})",
        tabs.bounds().height
    );
}

fn many_titles(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("Tab number {i}")).collect()
}

fn add_tab_pages(ui: &Ui, tabs: &WidgetHandle, titles: &[String]) {
    for title in titles {
        ui.add_child(tabs, Label::new(title.clone()));
    }
}

#[test]
fn column_shrinks_children_between_min_and_preferred_size() {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 600.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let header = ui.add_child(&root, Label::new("header"));
    let titles = many_titles(12);
    let tabs = ui.add_child(
        &root,
        TabWidget::new(titles.clone()).orientation(TabOrientation::WestVertical),
    );
    add_tab_pages(&ui, &tabs, &titles);
    ui.layout();
    let preferred = tabs.bounds().height;

    let min = ui.min_size();
    let height = min.height + 40.0;
    assert!(
        height < preferred,
        "test needs a window below the preferred size"
    );
    ui.set_size(Size::new(600.0, height));
    ui.layout();

    assert!(
        tabs.bounds().bottom() <= height + 0.5,
        "tab widget must fit in the window (bottom={}, window={height})",
        tabs.bounds().bottom()
    );
    assert!(header.bounds().height > 0.0, "header keeps its size");
}

#[test]
fn row_shrinks_children_between_min_and_preferred_size() {
    let ui = Ui::new();
    ui.set_size(Size::new(2000.0, 300.0));
    let root = ui.set_root(Row::new().padding(0.0).spacing(0.0));
    let titles = many_titles(12);
    let tabs = ui.add_child(&root, TabWidget::new(titles.clone()));
    add_tab_pages(&ui, &tabs, &titles);
    let label = ui.add_child(&root, Label::new("side"));
    ui.layout();

    let width = ui.min_size().width + 60.0;
    ui.set_size(Size::new(width, 300.0));
    ui.layout();

    assert!(
        label.bounds().right() <= width + 0.5,
        "all children must fit in the row (right={}, window={width})",
        label.bounds().right()
    );
    assert!(tabs.bounds().right() <= label.bounds().x + 0.5);
}

#[test]
fn shrinking_takes_space_from_children_with_room_to_shrink() {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 2000.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let label = ui.add_child(&root, Label::new("fixed"));
    let titles = many_titles(12);
    let tabs = ui.add_child(
        &root,
        TabWidget::new(titles.clone()).orientation(TabOrientation::WestVertical),
    );
    add_tab_pages(&ui, &tabs, &titles);
    ui.layout();
    let label_height = label.bounds().height;

    ui.set_size(Size::new(600.0, ui.min_size().height + 20.0));
    ui.layout();
    assert_eq!(
        label.bounds().height,
        label_height,
        "a label is at its minimum already and must not shrink"
    );
}

#[test]
fn vertical_tab_widget_in_column_overflows_into_scroll_buttons() {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 600.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    ui.add_child(&root, Label::new("header"));
    let titles = many_titles(12);
    let tabs = ui
        .add_child(
            &root,
            TabWidget::new(titles.clone()).orientation(TabOrientation::WestVertical),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    add_tab_pages(&ui, &tabs.handle(), &titles);

    ui.set_size(Size::new(600.0, 200.0));
    ui.layout();

    let bounds = tabs.handle().bounds();
    let first = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    let last = tabs.with(|t: &TabWidget| t.tab_rect(11)).expect("tab 11");
    assert!(
        first.y > bounds.y,
        "prev button reserves space above the tabs"
    );
    assert!(
        last.bottom() > bounds.bottom(),
        "the last tab is scrolled out of view"
    );
}

#[test]
fn tab_widget_min_size_does_not_depend_on_tab_titles() {
    let min_for = |first: &str| {
        let ui = Ui::new();
        ui.set_size(Size::new(800.0, 400.0));
        let tabs = ui.set_root(TabWidget::new([first, "B"]));
        ui.add_child(&tabs, Label::new("x"));
        ui.add_child(&tabs, Label::new("y"));
        ui.min_size()
    };
    let short = min_for("A");
    let long = min_for("A very very very long first tab title that is wide");
    assert_eq!(short, long);
}

#[test]
fn tab_count_does_not_inflate_tab_widget_preferred_size() {
    let ui = Ui::new();
    ui.set_size(Size::new(3000.0, 300.0));
    let root = ui.set_root(Row::new().padding(0.0).spacing(0.0));
    let many = many_titles(20);
    let few = many_titles(2);
    let a = ui.add_child(&root, TabWidget::new(many.clone()));
    for _ in &many {
        ui.add_child(&a, Label::new("page"));
    }
    let b = ui.add_child(&root, TabWidget::new(few.clone()));
    for _ in &few {
        ui.add_child(&b, Label::new("page"));
    }
    ui.layout();

    assert!(
        (a.bounds().width - b.bounds().width).abs() < 0.5,
        "equal pages should share space equally (a={}, b={})",
        a.bounds().width,
        b.bounds().width
    );
}

#[test]
fn tab_widget_min_size_follows_the_selected_page() {
    let ui = Ui::new();
    ui.set_size(Size::new(800.0, 800.0));
    let tabs = ui
        .set_root(TabWidget::new(["Small", "Big"]))
        .cast::<TabWidget>()
        .expect("tab widget");
    ui.add_child(&tabs.handle(), Label::new("x"));
    let big = ui.add_child(&tabs.handle(), Column::new());
    for i in 0..10 {
        ui.add_child(
            &big,
            Label::new(format!("line {i} with a rather long text")),
        );
    }
    ui.layout();
    let on_small = ui.min_size();
    tabs.edit(|t: &mut TabWidget| {
        t.set_selected(1);
    });
    ui.layout();
    let on_big = ui.min_size();
    assert!(
        on_small.width < on_big.width && on_small.height < on_big.height,
        "a hidden page must not raise the minimum (small={on_small:?}, big={on_big:?})"
    );
}

#[test]
fn tab_widget_with_preferred_height_leaves_space_to_expanding_siblings() {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 600.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let top = ui.add_child(&root, TabWidget::new(["Top"]));
    ui.add_child(&top, Label::new("top page"));
    let bottom = ui.add_child(
        &root,
        TabWidget::new(["Bottom"])
            .orientation(TabOrientation::South)
            .with_size_policy(SizePolicy2D::new(
                SizePolicy::Expanding,
                SizePolicy::Preferred,
            )),
    );
    ui.add_child(&bottom, Label::new("bottom page"));
    ui.layout();
    let bottom_height = bottom.bounds().height;

    ui.set_size(Size::new(600.0, 900.0));
    ui.layout();
    assert_eq!(
        bottom.bounds().height,
        bottom_height,
        "bottom keeps its preferred height"
    );
    assert!(
        top.bounds().height > bottom_height,
        "top takes the extra space"
    );
    assert!((bottom.bounds().bottom() - 900.0).abs() < 0.5);
}

// ---- Tab reordering ----

fn press(ui: &Ui, position: Point) {
    ui.dispatch(Event::MouseDown {
        position,
        button: MouseButton::Left,
    });
}

fn move_to(ui: &Ui, position: Point) {
    ui.dispatch(Event::CursorMoved { position });
}

fn release(ui: &Ui, position: Point) {
    ui.dispatch(Event::MouseUp {
        position,
        button: MouseButton::Left,
    });
}

/// A root `Row` holding a four-tab widget (pages labelled like their tabs)
/// and a label to its right, so the pointer can leave the tab widget.
fn build_movable_tabs(ui: &Ui) -> (TypedWidgetHandle<TabWidget>, Vec<WidgetHandle>) {
    ui.set_size(Size::new(800.0, 300.0));
    let root = ui.set_root(Row::new().padding(0.0).spacing(0.0));
    let tabs = ui
        .add_child(&root, TabWidget::new(["A", "B", "C", "D"]))
        .cast::<TabWidget>()
        .expect("tab widget");
    let pages = ["A", "B", "C", "D"]
        .iter()
        .map(|title| ui.add_child(&tabs.handle(), Label::new(format!("page {title}"))))
        .collect();
    ui.add_child(&root, Label::new("outside"));
    ui.layout();
    (tabs, pages)
}

fn titles_of(tabs: &TypedWidgetHandle<TabWidget>) -> Vec<String> {
    tabs.with(|t: &TabWidget| t.titles().to_vec())
}

fn page_ids(tabs: &TypedWidgetHandle<TabWidget>) -> Vec<WidgetId> {
    tabs.children().iter().map(|page| page.id()).collect()
}

#[test]
fn move_tab_moves_title_and_page_and_keeps_selection() {
    let ui = Ui::new();
    let (tabs, pages) = build_movable_tabs(&ui);
    tabs.edit(|t: &mut TabWidget| t.set_selected(1));

    assert!(tabs.move_tab(0, 2));
    assert_eq!(titles_of(&tabs), ["B", "C", "A", "D"]);
    assert_eq!(
        page_ids(&tabs),
        [pages[1].id(), pages[2].id(), pages[0].id(), pages[3].id()]
    );
    assert_eq!(
        tabs.with(|t: &TabWidget| t.selected()),
        0,
        "B stays selected"
    );

    assert!(tabs.move_tab(3, 0));
    assert_eq!(titles_of(&tabs), ["D", "B", "C", "A"]);
    assert_eq!(
        tabs.with(|t: &TabWidget| t.selected()),
        1,
        "B stays selected"
    );

    // The stack still shows B's page.
    ui.layout();
    assert_eq!(tabs.with(|t: &TabWidget| t.selected()), 1);
}

#[test]
fn move_tab_rejects_out_of_range_indices() {
    let ui = Ui::new();
    let (tabs, _) = build_movable_tabs(&ui);
    assert!(!tabs.move_tab(0, 4));
    assert!(!tabs.move_tab(7, 0));
    assert_eq!(titles_of(&tabs), ["A", "B", "C", "D"]);
}

#[test]
fn dragging_a_tab_past_the_threshold_reorders_it() {
    let ui = Ui::new();
    let (tabs, pages) = build_movable_tabs(&ui);
    let moves = Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = moves.clone();
    tabs.edit(|t: &mut TabWidget| {
        t.set_on_tab_moved(move |from, to, _| log.borrow_mut().push((from, to)));
    });

    let a = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab A");
    let c = tabs.with(|t: &TabWidget| t.tab_rect(2)).expect("tab C");
    // The tab lags the pointer by the threshold, so aim past C's middle.
    let target = Point::new(c.center().x + DRAG_THRESHOLD + 4.0, a.center().y);
    press(&ui, a.center());
    move_to(&ui, target);
    release(&ui, target);

    assert_eq!(titles_of(&tabs), ["B", "C", "A", "D"]);
    assert_eq!(
        page_ids(&tabs),
        [pages[1].id(), pages[2].id(), pages[0].id(), pages[3].id()]
    );
    assert_eq!(
        tabs.with(|t: &TabWidget| t.selected()),
        2,
        "the dragged tab stays selected"
    );
    assert_eq!(*moves.borrow(), [(0, 1), (1, 2)]);

    // After the release the tab snaps back into its slot.
    ui.layout();
    let b = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab B");
    let moved = tabs.with(|t: &TabWidget| t.tab_rect(2)).expect("tab A");
    let after_c = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab C");
    assert_eq!(b.x, a.x);
    assert_eq!(moved.x, after_c.right());
}

#[test]
fn small_pointer_movement_does_not_start_a_drag() {
    let ui = Ui::new();
    let (tabs, _) = build_movable_tabs(&ui);
    let b = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab B");
    let before = b;

    press(&ui, b.center());
    move_to(
        &ui,
        Point::new(b.center().x + DRAG_THRESHOLD - 1.0, b.center().y),
    );
    let during = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab B");
    assert_eq!(during, before, "the tab must not move within the threshold");
    release(
        &ui,
        Point::new(b.center().x + DRAG_THRESHOLD - 1.0, b.center().y),
    );

    assert_eq!(titles_of(&tabs), ["A", "B", "C", "D"]);
    assert_eq!(tabs.with(|t: &TabWidget| t.selected()), 1, "it was a click");
}

#[test]
fn dragged_tab_follows_the_pointer_without_jumping_the_threshold() {
    let ui = Ui::new();
    let (tabs, _) = build_movable_tabs(&ui);
    let b = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab B");

    press(&ui, b.center());
    move_to(
        &ui,
        Point::new(b.center().x + DRAG_THRESHOLD + 3.0, b.center().y),
    );
    let dragged = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab B");
    assert!(
        (dragged.x - (b.x + 3.0)).abs() < 0.01,
        "moved {}",
        dragged.x - b.x
    );
    release(
        &ui,
        Point::new(b.center().x + DRAG_THRESHOLD + 3.0, b.center().y),
    );
}

#[test]
fn drag_keeps_tracking_when_the_pointer_leaves_the_tab_widget() {
    let ui = Ui::new();
    let (tabs, _) = build_movable_tabs(&ui);
    let a = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab A");
    let outside = Point::new(tabs.bounds().right() + 20.0, a.center().y);
    assert!(
        outside.x < 800.0,
        "the test needs room right of the tab widget"
    );

    press(&ui, a.center());
    move_to(&ui, Point::new(a.center().x + 10.0, a.center().y));
    move_to(&ui, outside);
    release(&ui, outside);

    assert_eq!(titles_of(&tabs), ["B", "C", "D", "A"]);
}

#[test]
fn tabs_do_not_move_when_not_movable() {
    let ui = Ui::new();
    let (tabs, _) = build_movable_tabs(&ui);
    tabs.edit(|t: &mut TabWidget| t.set_movable(false));
    let a = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab A");
    let c = tabs.with(|t: &TabWidget| t.tab_rect(2)).expect("tab C");

    press(&ui, a.center());
    move_to(&ui, c.center());
    release(&ui, c.center());

    assert_eq!(titles_of(&tabs), ["A", "B", "C", "D"]);
}

#[test]
fn vertical_tabs_reorder_along_y() {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 600.0));
    let tabs = ui
        .set_root(TabWidget::new(["A", "B", "C"]).orientation(TabOrientation::West))
        .cast::<TabWidget>()
        .expect("tab widget");
    for title in ["A", "B", "C"] {
        ui.add_child(&tabs.handle(), Label::new(title));
    }
    ui.layout();
    let a = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab A");
    let b = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab B");

    press(&ui, a.center());
    move_to(&ui, Point::new(a.center().x, b.bottom() - 2.0));
    release(&ui, Point::new(a.center().x, b.bottom() - 2.0));

    assert_eq!(titles_of(&tabs), ["B", "A", "C"]);
}

// ---- Tab background colors ----

const TAB_RED: Color = Color::rgb(220, 50, 50);

/// Records every filled rectangle (plain or rounded) and its color.
#[derive(Default)]
struct FillRecorder {
    fills: Vec<(Rect, Color)>,
}

impl Painter for FillRecorder {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.fills.push((rect, color));
    }
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, rect: Rect, _radius: f32, color: Color) {
        self.fills.push((rect, color));
    }
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for FillRecorder {
    fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
}

fn colored_tabs(ui: &Ui, orientation: TabOrientation) -> TypedWidgetHandle<TabWidget> {
    ui.set_size(Size::new(600.0, 400.0));
    let tabs = ui
        .set_root(
            TabWidget::new(["One", "Two", "Three"])
                .orientation(orientation)
                .with_tab_background(1, TAB_RED),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    for title in ["One", "Two", "Three"] {
        ui.add_child(&tabs.handle(), Label::new(title));
    }
    ui.layout();
    tabs
}

fn red_fills_inside(ui: &Ui, area: Rect) -> usize {
    let mut recorder = FillRecorder::default();
    ui.paint(&mut recorder);
    recorder
        .fills
        .iter()
        // Themes may inset or bevel a tab, so only the centre must be inside.
        .filter(|(rect, color)| *color == TAB_RED && area.contains(rect.center()))
        .count()
}

#[test]
fn tab_background_is_painted_in_every_theme() {
    let themes: Vec<(&str, Rc<dyn Theme>)> = vec![
        ("plasma", Rc::new(PlasmaTheme::light())),
        ("gnome", Rc::new(GnomeTheme::light())),
        ("macos", Rc::new(MacOSTheme::light())),
        ("material", Rc::new(MaterialTheme::light())),
        ("windows11", Rc::new(Windows11Theme::light())),
        ("windows95", Rc::new(Windows95Theme::light())),
    ];
    for (name, theme) in themes {
        for orientation in [
            TabOrientation::West,
            TabOrientation::East,
            TabOrientation::North,
        ] {
            let ui = Ui::new();
            ui.set_theme(theme.clone());
            let tabs = colored_tabs(&ui, orientation);
            let two = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab 1");
            let one = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
            assert!(
                red_fills_inside(&ui, two) > 0,
                "{name} {orientation:?}: the second tab must be red"
            );
            assert_eq!(
                red_fills_inside(&ui, one),
                0,
                "{name} {orientation:?}: other tabs keep the theme color"
            );
        }
    }
}

#[test]
fn selected_tab_keeps_its_background() {
    let ui = Ui::new();
    let tabs = colored_tabs(&ui, TabOrientation::West);
    tabs.edit(|t: &mut TabWidget| t.set_selected(1));
    ui.layout();
    let two = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab 1");
    assert!(red_fills_inside(&ui, two) > 0);
}

#[test]
fn tab_background_moves_with_its_tab() {
    let ui = Ui::new();
    let tabs = colored_tabs(&ui, TabOrientation::North);
    assert!(tabs.move_tab(1, 2));
    tabs.with(|t: &TabWidget| {
        assert_eq!(t.tab_background(1), None);
        assert_eq!(t.tab_background(2), Some(TAB_RED));
    });
}

#[test]
fn tab_background_can_be_cleared_and_rejects_missing_tabs() {
    let ui = Ui::new();
    let tabs = colored_tabs(&ui, TabOrientation::North);
    tabs.edit(|t: &mut TabWidget| {
        assert!(t.set_tab_background(1, None));
        assert!(!t.set_tab_background(3, Some(TAB_RED)));
    });
    tabs.with(|t: &TabWidget| assert_eq!(t.tab_background(1), None));
    let two = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab 1");
    assert_eq!(red_fills_inside(&ui, two), 0);
}

// ---- Adding and closing tabs ----

fn three_tabs(ui: &Ui) -> (TypedWidgetHandle<TabWidget>, Vec<WidgetHandle>) {
    ui.set_size(Size::new(600.0, 300.0));
    let tabs = ui
        .set_root(TabWidget::new(["A", "B", "C"]))
        .cast::<TabWidget>()
        .expect("tab widget");
    let pages = ["A", "B", "C"]
        .iter()
        .map(|title| ui.add_child(&tabs.handle(), Label::new(*title)))
        .collect();
    ui.layout();
    (tabs, pages)
}

fn selected_of(tabs: &TypedWidgetHandle<TabWidget>) -> usize {
    tabs.with(|t: &TabWidget| t.selected())
}

#[test]
fn add_tab_appends_title_and_page() {
    let ui = Ui::new();
    let (tabs, pages) = three_tabs(&ui);
    tabs.edit(|t: &mut TabWidget| t.set_selected(1));

    let page = tabs.add_tab("D", Label::new("D"));
    assert_eq!(titles_of(&tabs), ["A", "B", "C", "D"]);
    assert_eq!(
        page_ids(&tabs),
        [pages[0].id(), pages[1].id(), pages[2].id(), page.id()]
    );
    assert_eq!(
        selected_of(&tabs),
        1,
        "adding does not change the selection"
    );
}

#[test]
fn insert_tab_keeps_the_selected_tab_selected() {
    let ui = Ui::new();
    let (tabs, pages) = three_tabs(&ui);
    tabs.edit(|t: &mut TabWidget| t.set_selected(1));

    let page = tabs.insert_tab(0, "Z", Label::new("Z"));
    assert_eq!(titles_of(&tabs), ["Z", "A", "B", "C"]);
    assert_eq!(page_ids(&tabs)[0], page.id());
    assert_eq!(page_ids(&tabs)[2], pages[1].id());
    assert_eq!(selected_of(&tabs), 2, "B stays selected");
}

#[test]
fn add_tab_to_an_empty_tab_widget_selects_it() {
    let ui = Ui::new();
    let tabs = ui
        .set_root(TabWidget::new(Vec::<String>::new()))
        .cast::<TabWidget>()
        .expect("tab widget");
    tabs.add_tab("Only", Label::new("only"));
    ui.layout();
    assert_eq!(titles_of(&tabs), ["Only"]);
    assert_eq!(selected_of(&tabs), 0);
    assert!(
        tabs.with(|t: &TabWidget| t.tab_rect(0)).is_some(),
        "the tab is laid out"
    );
}

#[test]
fn remove_tab_removes_title_and_page() {
    let ui = Ui::new();
    let (tabs, pages) = three_tabs(&ui);
    tabs.edit(|t: &mut TabWidget| t.set_selected(2));

    assert!(tabs.remove_tab(0));
    assert_eq!(titles_of(&tabs), ["B", "C"]);
    assert_eq!(page_ids(&tabs), [pages[1].id(), pages[2].id()]);
    assert!(!pages[0].is_valid(), "the page is gone from the tree");
    assert_eq!(selected_of(&tabs), 1, "C stays selected");
}

#[test]
fn removing_the_selected_tab_selects_its_neighbour() {
    let ui = Ui::new();
    let (tabs, _) = three_tabs(&ui);
    tabs.edit(|t: &mut TabWidget| t.set_selected(1));
    assert!(tabs.remove_tab(1));
    assert_eq!(titles_of(&tabs), ["A", "C"]);
    assert_eq!(selected_of(&tabs), 1, "C takes B's place");

    assert!(tabs.remove_tab(1));
    assert_eq!(titles_of(&tabs), ["A"]);
    assert_eq!(
        selected_of(&tabs),
        0,
        "the last tab went, the new last is selected"
    );

    assert!(tabs.remove_tab(0));
    assert!(titles_of(&tabs).is_empty());
    ui.layout();
    assert!(!tabs.remove_tab(0));
}

#[test]
fn remove_tab_rejects_a_missing_tab() {
    let ui = Ui::new();
    let (tabs, _) = three_tabs(&ui);
    assert!(!tabs.remove_tab(3));
    assert_eq!(titles_of(&tabs), ["A", "B", "C"]);
}

#[test]
fn leading_and_trailing_buttons_add_and_close_tabs_via_defer() {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 300.0));
    let tabs = ui
        .set_root(
            TabWidget::new(Vec::<String>::new())
                .leading(Button::new("+").on_click(|ctx| {
                    let tabs = ctx.handle();
                    ctx.ui().defer(move |_| {
                        let tabs = tabs.cast::<TabWidget>().expect("tab widget");
                        let n = tabs.children().len();
                        tabs.add_tab(format!("Tab {n}"), Label::new("page"));
                        tabs.edit(|t: &mut TabWidget| t.set_selected(n));
                    });
                }))
                .trailing(Button::new("x").on_click(|ctx| {
                    let tabs = ctx.handle();
                    ctx.ui().defer(move |_| {
                        let tabs = tabs.cast::<TabWidget>().expect("tab widget");
                        let selected = tabs.with(|t: &TabWidget| t.selected());
                        tabs.remove_tab(selected);
                    });
                })),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    tabs.add_tab("Tab 0", Label::new("page"));
    ui.layout();

    let first = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    let plus = Point::new(first.x / 2.0, first.center().y);
    let close = Point::new(tabs.bounds().right() - 4.0, first.center().y);

    click(&ui, plus);
    ui.layout();
    click(&ui, plus);
    ui.layout();
    assert_eq!(titles_of(&tabs), ["Tab 0", "Tab 1", "Tab 2"]);
    assert_eq!(selected_of(&tabs), 2, "the new tab is selected");

    click(&ui, close);
    ui.layout();
    assert_eq!(titles_of(&tabs), ["Tab 0", "Tab 1"]);
    assert_eq!(tabs.children().len(), 2);
}

#[test]
fn deferred_work_runs_after_the_event() {
    let ui = Ui::new();
    let (tabs, _) = three_tabs(&ui);
    let order = Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = order.clone();
    tabs.edit(|t: &mut TabWidget| {
        t.set_trailing(Button::new("x").on_click(move |ctx| {
            let log2 = log.clone();
            ctx.ui().defer(move |_| log2.borrow_mut().push("deferred"));
            log.borrow_mut().push("click");
        }));
    });
    ui.layout();
    let first = tabs.with(|t: &TabWidget| t.tab_rect(0)).expect("tab 0");
    click(
        &ui,
        Point::new(tabs.bounds().right() - 4.0, first.center().y),
    );
    assert_eq!(*order.borrow(), ["click", "deferred"]);
}

#[test]
fn set_tab_title_renames_one_tab_and_relayouts_it() {
    let ui = Ui::new();
    let (tabs, _) = three_tabs(&ui);
    let narrow = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab B");

    tabs.edit(|t: &mut TabWidget| {
        assert!(t.set_tab_title(1, "A much longer title for B"));
        assert!(!t.set_tab_title(3, "missing"));
    });
    assert_eq!(titles_of(&tabs), ["A", "A much longer title for B", "C"]);
    tabs.with(|t: &TabWidget| {
        assert_eq!(t.tab_title(1), Some("A much longer title for B"));
        assert_eq!(t.tab_title(3), None);
    });

    ui.layout();
    let wide = tabs.with(|t: &TabWidget| t.tab_rect(1)).expect("tab B");
    assert!(wide.width > narrow.width, "the tab is measured again");
    let c = tabs.with(|t: &TabWidget| t.tab_rect(2)).expect("tab C");
    assert_eq!(c.x, wide.right(), "the next tab moves over");
}

// ---- Centred labels ----

#[test]
fn expanding_label_fills_its_page_and_centres_its_text() {
    #[derive(Default)]
    struct TextRecorder {
        texts: Vec<(String, Point)>,
    }
    impl Painter for TextRecorder {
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
    impl TextRasterizer for TextRecorder {
        fn draw_text(&mut self, text: &str, origin: Point, _font: &FontSpec, _color: Color) {
            self.texts.push((text.to_string(), origin));
        }
    }

    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let page = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let label = ui.add_child(
        &page,
        Label::new("centred")
            .align(TextAlign::Center)
            .with_size_policy(SizePolicy2D::new(
                SizePolicy::Expanding,
                SizePolicy::Expanding,
            )),
    );
    ui.layout();
    assert_eq!(
        label.bounds(),
        Rect::new(0.0, 0.0, 400.0, 300.0),
        "the label fills the page"
    );

    let mut recorder = TextRecorder::default();
    ui.paint(&mut recorder);
    let (_, origin) = recorder
        .texts
        .iter()
        .find(|(text, _)| text == "centred")
        .expect("label text drawn");
    // A short line in a 400x300 page: the text starts a bit left of and
    // above the centre, by half its size.
    assert!(
        origin.x > 140.0 && origin.x < 200.0,
        "centred across, x={}",
        origin.x
    );
    assert!(
        origin.y > 120.0 && origin.y < 150.0,
        "centred down, y={}",
        origin.y
    );
}

#[test]
fn labels_keep_their_text_size_by_default() {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let page = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let label = ui.add_child(&page, Label::new("plain"));
    ui.layout();
    assert!(label.bounds().height < 50.0, "a plain label does not grow");
}

// ---- Flat buttons ----

fn button_fills(ui: &Ui, button: &WidgetHandle) -> usize {
    let mut recorder = FillRecorder::default();
    ui.paint(&mut recorder);
    let bounds = button.bounds();
    recorder
        .fills
        .iter()
        .filter(|(rect, _)| *rect == bounds)
        .count()
}

fn single_button(ui: &Ui, button: Button) -> WidgetHandle {
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0));
    let handle = ui.add_child(&root, button);
    ui.layout();
    handle
}

#[test]
fn flat_button_has_no_background_until_hovered() {
    let ui = Ui::new();
    // The default flat drawing (Plasma draws Breeze's outline instead).
    ui.set_theme(Style::Windows11.theme(false));
    let button = single_button(&ui, Button::new("x").flat(true));
    assert_eq!(
        button_fills(&ui, &button),
        0,
        "idle flat button draws no background"
    );

    move_to(&ui, button.bounds().center());
    assert!(button_fills(&ui, &button) > 0, "hovering shows it");

    move_to(&ui, Point::new(290.0, 190.0));
    assert_eq!(button_fills(&ui, &button), 0, "and leaving hides it again");
}

#[test]
fn normal_button_always_has_a_background() {
    let ui = Ui::new();
    let button = single_button(&ui, Button::new("x"));
    assert!(button_fills(&ui, &button) > 0);
}

#[test]
fn checked_flat_toggle_shows_its_state() {
    let ui = Ui::new();
    // The default flat drawing (Plasma draws Breeze's outline instead).
    ui.set_theme(Style::Windows11.theme(false));
    let button = single_button(&ui, Button::new("x").flat(true).toggle(true));
    click(&ui, button.bounds().center());
    move_to(&ui, Point::new(290.0, 190.0));
    assert!(
        button_fills(&ui, &button) > 0,
        "a checked toggle stays visible"
    );
}

#[test]
fn flat_button_still_clicks() {
    let ui = Ui::new();
    let clicks = Rc::new(Cell::new(0));
    let count = clicks.clone();
    let button = single_button(
        &ui,
        Button::new("x")
            .flat(true)
            .on_click(move |_| count.set(count.get() + 1)),
    );
    click(&ui, button.bounds().center());
    assert_eq!(clicks.get(), 1);
}

// ---- Closable tabs ----

fn closable_tabs(
    ui: &Ui,
    orientation: TabOrientation,
    closable: bool,
) -> (TypedWidgetHandle<TabWidget>, Vec<WidgetHandle>) {
    ui.set_size(Size::new(600.0, 400.0));
    let tabs = ui
        .set_root(
            TabWidget::new(["A", "B", "C"])
                .orientation(orientation)
                .closable(closable),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    let pages = ["A", "B", "C"]
        .iter()
        .map(|title| ui.add_child(&tabs.handle(), Label::new(*title)))
        .collect();
    ui.layout();
    (tabs, pages)
}

fn close_rect_of(tabs: &TypedWidgetHandle<TabWidget>, index: usize) -> Option<Rect> {
    tabs.with(|t: &TabWidget| t.close_rect(index))
}

fn tab_rect_of(tabs: &TypedWidgetHandle<TabWidget>, index: usize) -> Rect {
    tabs.with(|t: &TabWidget| t.tab_rect(index))
        .expect("tab laid out")
}

fn inside(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

#[test]
fn tabs_are_not_closable_by_default() {
    let ui = Ui::new();
    let (tabs, _) = closable_tabs(&ui, TabOrientation::North, false);
    assert!(close_rect_of(&tabs, 0).is_none());
    assert!(!tabs.with(|t: &TabWidget| t.is_tab_closable(0)));
}

#[test]
fn closable_tab_makes_room_for_its_close_button() {
    let plain_ui = Ui::new();
    let (plain, _) = closable_tabs(&plain_ui, TabOrientation::North, false);
    let ui = Ui::new();
    let (tabs, _) = closable_tabs(&ui, TabOrientation::North, true);

    // A long title, so the minimum tab width does not hide the extra room.
    for (ui, handle) in [(&plain_ui, &plain), (&ui, &tabs)] {
        handle.edit(|t: &mut TabWidget| t.set_tab_title(0, "A rather long title"));
        ui.layout();
    }
    assert!(
        tab_rect_of(&tabs, 0).width > tab_rect_of(&plain, 0).width,
        "the close button widens the tab"
    );

    for index in 0..3 {
        let tab = tab_rect_of(&tabs, index);
        let close = close_rect_of(&tabs, index).expect("close button");
        assert!(
            inside(tab, close),
            "tab {index}: close button inside its tab"
        );
        assert!(close.center().x > tab.center().x, "after the label");
    }
}

#[test]
fn close_button_sits_at_the_end_of_the_label_for_each_orientation() {
    for orientation in [
        TabOrientation::West,
        TabOrientation::East,
        TabOrientation::WestVertical,
        TabOrientation::EastVertical,
        TabOrientation::South,
    ] {
        let ui = Ui::new();
        let (tabs, _) = closable_tabs(&ui, orientation, true);
        let tab = tab_rect_of(&tabs, 1);
        let close = close_rect_of(&tabs, 1).expect("close button");
        assert!(inside(tab, close), "{orientation:?}: inside the tab");
        match orientation {
            TabOrientation::West => assert!(close.center().y < tab.center().y, "West: top"),
            TabOrientation::East => assert!(close.center().y > tab.center().y, "East: bottom"),
            _ => assert!(close.center().x > tab.center().x, "{orientation:?}: right"),
        }
    }
}

#[test]
fn closable_rotated_tabs_are_longer() {
    let plain_ui = Ui::new();
    let (plain, _) = closable_tabs(&plain_ui, TabOrientation::West, false);
    let ui = Ui::new();
    let (tabs, _) = closable_tabs(&ui, TabOrientation::West, true);
    assert!(tab_rect_of(&tabs, 0).height > tab_rect_of(&plain, 0).height);
}

#[test]
fn clicking_close_removes_the_tab_and_its_page() {
    let ui = Ui::new();
    let (tabs, pages) = closable_tabs(&ui, TabOrientation::North, true);
    let close = close_rect_of(&tabs, 1).expect("close button");

    click(&ui, close.center());

    assert_eq!(titles_of(&tabs), ["A", "C"]);
    assert_eq!(page_ids(&tabs), [pages[0].id(), pages[2].id()]);
    assert!(!pages[1].is_valid());
    assert_eq!(selected_of(&tabs), 0, "the close click did not select B");
}

#[test]
fn on_tab_close_can_keep_the_tab() {
    let ui = Ui::new();
    let (tabs, _) = closable_tabs(&ui, TabOrientation::North, true);
    let asked = Rc::new(Cell::new(None));
    let seen = asked.clone();
    tabs.edit(|t: &mut TabWidget| {
        t.set_on_tab_close(move |index, _| {
            seen.set(Some(index));
            index != 2
        });
    });

    click(&ui, close_rect_of(&tabs, 2).expect("close C").center());
    assert_eq!(asked.get(), Some(2));
    assert_eq!(titles_of(&tabs), ["A", "B", "C"], "C was kept");

    click(&ui, close_rect_of(&tabs, 0).expect("close A").center());
    ui.layout();
    assert_eq!(titles_of(&tabs), ["B", "C"], "A was allowed to close");
}

#[test]
fn clicking_a_closable_tab_body_still_selects_it() {
    let ui = Ui::new();
    let (tabs, _) = closable_tabs(&ui, TabOrientation::North, true);
    let tab = tab_rect_of(&tabs, 2);
    click(&ui, Point::new(tab.x + 6.0, tab.center().y));
    assert_eq!(selected_of(&tabs), 2);
    assert_eq!(titles_of(&tabs).len(), 3);
}

#[test]
fn a_tab_can_opt_out_of_its_close_button() {
    let ui = Ui::new();
    let (tabs, _) = closable_tabs(&ui, TabOrientation::North, true);
    tabs.edit(|t: &mut TabWidget| assert!(t.set_tab_closable(0, false)));
    ui.layout();
    assert!(close_rect_of(&tabs, 0).is_none());
    assert!(close_rect_of(&tabs, 1).is_some());
}

#[test]
fn hovered_close_button_is_highlighted() {
    let ui = Ui::new();
    let (tabs, _) = closable_tabs(&ui, TabOrientation::North, true);
    let close = close_rect_of(&tabs, 1).expect("close button");
    let red = Color::rgb(229, 51, 51);
    let highlighted = |ui: &Ui| {
        let mut recorder = FillRecorder::default();
        ui.paint(&mut recorder);
        recorder
            .fills
            .iter()
            .any(|(rect, color)| *rect == close && *color == red)
    };

    assert!(!highlighted(&ui));
    move_to(&ui, close.center());
    assert!(highlighted(&ui));
    move_to(&ui, Point::new(close.x - 30.0, close.center().y));
    assert!(!highlighted(&ui));
}

// ---- Middle click ----

fn middle_press(ui: &Ui, position: Point) {
    ui.dispatch(Event::MouseDown {
        position,
        button: MouseButton::Middle,
    });
}

fn middle_release(ui: &Ui, position: Point) {
    ui.dispatch(Event::MouseUp {
        position,
        button: MouseButton::Middle,
    });
}

fn middle_clicks(tabs: &TypedWidgetHandle<TabWidget>) -> Rc<std::cell::RefCell<Vec<usize>>> {
    let clicks = Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = clicks.clone();
    tabs.edit(|t: &mut TabWidget| {
        t.set_on_tab_middle_click(move |index, _| log.borrow_mut().push(index));
    });
    clicks
}

#[test]
fn middle_click_on_a_tab_fires_the_callback() {
    let ui = Ui::new();
    let (tabs, _) = three_tabs(&ui);
    let clicks = middle_clicks(&tabs);
    let c = tab_rect_of(&tabs, 2);

    middle_press(&ui, c.center());
    middle_release(&ui, c.center());

    assert_eq!(*clicks.borrow(), [2]);
    assert_eq!(selected_of(&tabs), 0, "a middle click does not select");
}

#[test]
fn middle_click_released_on_another_tab_is_ignored() {
    let ui = Ui::new();
    let (tabs, _) = three_tabs(&ui);
    let clicks = middle_clicks(&tabs);

    middle_press(&ui, tab_rect_of(&tabs, 0).center());
    middle_release(&ui, tab_rect_of(&tabs, 1).center());
    middle_press(&ui, tab_rect_of(&tabs, 0).center());
    middle_release(&ui, Point::new(590.0, 290.0));

    assert!(clicks.borrow().is_empty());
}

#[test]
fn middle_click_outside_the_tabs_is_ignored() {
    let ui = Ui::new();
    let (tabs, _) = three_tabs(&ui);
    let clicks = middle_clicks(&tabs);
    let page = Point::new(300.0, 200.0);

    middle_press(&ui, page);
    middle_release(&ui, page);

    assert!(clicks.borrow().is_empty());
}

#[test]
fn middle_click_can_close_a_tab_via_defer() {
    let ui = Ui::new();
    let (tabs, pages) = three_tabs(&ui);
    tabs.edit(|t: &mut TabWidget| {
        t.set_on_tab_middle_click(|index, ctx| {
            let tabs = ctx.handle();
            ctx.ui().defer(move |_| {
                tabs.cast::<TabWidget>()
                    .expect("tab widget")
                    .remove_tab(index);
            });
        });
    });
    let b = tab_rect_of(&tabs, 1);

    middle_press(&ui, b.center());
    middle_release(&ui, b.center());

    assert_eq!(titles_of(&tabs), ["A", "C"]);
    assert!(!pages[1].is_valid());
}

// ---- Progress bar ----

#[test]
fn progress_bar_clamps_its_value() {
    let mut bar = ProgressBar::new();
    assert_eq!(bar.current_value(), 0.0);
    assert!(bar.set_value(0.5));
    assert_eq!(bar.current_value(), 0.5);
    assert!(!bar.set_value(0.5), "same value is no change");
    bar.set_value(-0.5);
    assert_eq!(bar.current_value(), 0.0);
    bar.set_value(1.5);
    assert_eq!(bar.current_value(), 1.0);
    bar.set_value(f32::NAN);
    assert_eq!(bar.current_value(), 0.0);
    assert_eq!(ProgressBar::new().value(2.0).current_value(), 1.0);
}

#[test]
fn progress_bar_is_not_focusable() {
    assert!(!ProgressBar::new().focusable());
}

/// A 104px wide bar (100px inside Windows95's 2px bevel) in a padded column.
fn single_progress_bar(ui: &Ui, value: f32) -> TypedWidgetHandle<ProgressBar> {
    ui.set_size(Size::new(124.0, 100.0));
    let root = ui.set_root(Column::new().padding(10.0));
    let bar = ui
        .add_child(&root, ProgressBar::new().value(value))
        .cast::<ProgressBar>()
        .expect("progress bar");
    ui.layout();
    bar
}

#[test]
fn progress_bar_fills_the_width_at_the_theme_height() {
    let ui = Ui::new();
    let bar = single_progress_bar(&ui, 0.3);
    assert_eq!(bar.bounds().width, 104.0);
    assert_eq!(bar.bounds().height, ui.theme().progress_bar_height());

    let ui = Ui::new();
    ui.set_theme(Rc::new(Windows95Theme::light()));
    let bar = single_progress_bar(&ui, 0.3);
    assert_eq!(
        bar.bounds().height,
        ui.theme().progress_bar_height(),
        "the Windows95 bar's own height"
    );
}

fn accent_fills(ui: &Ui, color: Color) -> Vec<Rect> {
    let mut recorder = FillRecorder::default();
    ui.paint(&mut recorder);
    recorder
        .fills
        .into_iter()
        .filter(|(_, c)| *c == color)
        .map(|(rect, _)| rect)
        .collect()
}

#[test]
fn progress_bar_fills_its_value() {
    let ui = Ui::new();
    let bar = single_progress_bar(&ui, 0.25);
    let accent = ui.theme().accent();
    let bounds = bar.bounds();

    let fills = accent_fills(&ui, accent);
    assert_eq!(fills.len(), 1);
    assert_eq!(fills[0], Rect::new(bounds.x, bounds.y, 26.0, bounds.height));

    bar.edit(|b: &mut ProgressBar| b.set_value(0.0));
    assert!(
        accent_fills(&ui, accent).is_empty(),
        "nothing done, nothing filled"
    );
}

#[test]
fn disabled_progress_bar_is_not_drawn_in_the_accent_color() {
    let ui = Ui::new();
    let bar = single_progress_bar(&ui, 0.5);
    bar.set_enabled(false);
    assert!(accent_fills(&ui, ui.theme().accent()).is_empty());
    assert!(!accent_fills(&ui, ui.theme().text_muted()).is_empty());
}

#[test]
fn windows95_progress_bar_draws_whole_blocks() {
    let ui = Ui::new();
    ui.set_theme(Rc::new(Windows95Theme::light()));
    let bar = single_progress_bar(&ui, 0.5);
    let accent = ui.theme().accent();

    // 50px done in 8px blocks with 2px gaps: blocks end at 8, 18, .. 48.
    let blocks = accent_fills(&ui, accent);
    assert_eq!(blocks.len(), 5);
    assert!(blocks.iter().all(|b| b.width == 8.0));

    bar.edit(|b: &mut ProgressBar| b.set_value(1.0));
    assert_eq!(accent_fills(&ui, accent).len(), 10, "a full bar");
    bar.edit(|b: &mut ProgressBar| b.set_value(0.0));
    assert!(accent_fills(&ui, accent).is_empty());
}

// ---- Timers ----

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn counting_timer(ui: &Ui, start: Instant, every: u64, repeats: bool) -> (TimerId, Rc<Cell<u32>>) {
    let fired = Rc::new(Cell::new(0));
    let count = fired.clone();
    let id = ui.start_timer_at(start, ms(every), repeats, move |_| {
        count.set(count.get() + 1)
    });
    (id, fired)
}

#[test]
fn one_shot_timer_fires_once_when_due() {
    let ui = Ui::new();
    let t0 = Instant::now();
    let (id, fired) = counting_timer(&ui, t0, 100, false);

    assert_eq!(ui.process_timers(t0 + ms(99)), Some(t0 + ms(100)));
    assert_eq!(fired.get(), 0, "not yet");
    assert_eq!(ui.process_timers(t0 + ms(100)), None, "nothing left");
    assert_eq!(fired.get(), 1);
    ui.process_timers(t0 + ms(500));
    assert_eq!(fired.get(), 1, "only once");
    assert!(!ui.is_timer_active(id));
}

#[test]
fn repeating_timer_fires_every_interval() {
    let ui = Ui::new();
    let t0 = Instant::now();
    let (id, fired) = counting_timer(&ui, t0, 100, true);

    for tick in 1..=3 {
        let next = ui.process_timers(t0 + ms(100 * tick));
        assert_eq!(next, Some(t0 + ms(100 * (tick + 1))));
    }
    assert_eq!(fired.get(), 3);
    assert!(ui.is_timer_active(id));
}

#[test]
fn late_repeating_timer_skips_missed_ticks() {
    let ui = Ui::new();
    let t0 = Instant::now();
    let (_, fired) = counting_timer(&ui, t0, 100, true);

    let late = t0 + ms(1050);
    assert_eq!(ui.process_timers(late), Some(late + ms(100)));
    assert_eq!(fired.get(), 1, "one tick, not ten");
}

#[test]
fn stopped_timer_does_not_fire() {
    let ui = Ui::new();
    let t0 = Instant::now();
    let (id, fired) = counting_timer(&ui, t0, 100, true);

    assert!(ui.stop_timer(id));
    assert!(!ui.stop_timer(id), "already stopped");
    assert_eq!(ui.process_timers(t0 + ms(300)), None);
    assert_eq!(fired.get(), 0);
}

#[test]
fn timer_callback_can_stop_itself() {
    let ui = Ui::new();
    let t0 = Instant::now();
    let fired = Rc::new(Cell::new(0));
    let own_id = Rc::new(Cell::new(None));
    let (count, id_slot) = (fired.clone(), own_id.clone());
    let id = ui.start_timer_at(t0, ms(100), true, move |ui| {
        count.set(count.get() + 1);
        if count.get() == 2 {
            ui.stop_timer(id_slot.get().expect("id set"));
        }
    });
    own_id.set(Some(id));

    for tick in 1..=5 {
        ui.process_timers(t0 + ms(100 * tick));
    }
    assert_eq!(fired.get(), 2);
    assert!(!ui.is_timer_active(id));
}

#[test]
fn timer_can_drive_a_progress_bar() {
    let ui = Ui::new();
    let bar = single_progress_bar(&ui, 0.0);
    ui.take_dirty();
    let t0 = Instant::now();
    let handle = bar.clone();
    ui.start_timer_at(t0, ms(50), true, move |_| {
        handle.edit(|b: &mut ProgressBar| {
            let next = b.current_value() + 0.1;
            b.set_value(next);
        });
    });

    for tick in 1..=4 {
        ui.process_timers(t0 + ms(50 * tick));
    }
    assert!((bar.with(|b: &ProgressBar| b.current_value()) - 0.4).abs() < 1e-5);
    assert!(ui.take_dirty(), "the change asks for a repaint");
}

// ---- Slider ----

#[test]
fn slider_defaults_and_clamping() {
    let mut slider = Slider::horizontal();
    assert_eq!((slider.minimum(), slider.maximum()), (0.0, 100.0));
    assert_eq!(slider.current_value(), 0.0);
    assert!(slider.set_value(50.0));
    assert!(!slider.set_value(50.0), "same value is no change");
    slider.set_value(150.0);
    assert_eq!(slider.current_value(), 100.0);
    slider.set_value(-50.0);
    assert_eq!(slider.current_value(), 0.0);
    slider.set_value(f32::NAN);
    assert_eq!(slider.current_value(), 0.0);

    slider.set_range(10.0, 20.0);
    assert_eq!(slider.current_value(), 10.0, "clamped into the new range");
    slider.set_range(5.0, 1.0);
    assert_eq!((slider.minimum(), slider.maximum()), (1.0, 5.0), "swapped");
    assert_eq!(slider.current_value(), 5.0);
}

/// A slider in a padded column, plus the values its callback reported.
fn single_slider(ui: &Ui, slider: Slider) -> (TypedWidgetHandle<Slider>, Rc<RefCell<Vec<f32>>>) {
    ui.set_size(Size::new(220.0, 220.0));
    // Start, not Stretch, so a vertical slider keeps its own width.
    let root = ui.set_root(Column::new().padding(10.0).align(Align::Start));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let log = changes.clone();
    let slider = ui
        .add_child(
            &root,
            slider.on_change(move |value, _| log.borrow_mut().push(value)),
        )
        .cast::<Slider>()
        .expect("slider");
    ui.layout();
    (slider, changes)
}

fn slider_value(slider: &TypedWidgetHandle<Slider>) -> f32 {
    slider.with(|s: &Slider| s.current_value())
}

#[test]
fn slider_size_comes_from_the_theme() {
    let ui = Ui::new();
    let (slider, _) = single_slider(&ui, Slider::horizontal());
    let metrics = ui.theme().slider_metrics();
    assert_eq!(slider.bounds().height, metrics.thickness);
    assert_eq!(slider.bounds().width, 200.0, "expands along its axis");

    let ui = Ui::new();
    let (slider, _) = single_slider(&ui, Slider::vertical());
    assert_eq!(slider.bounds().width, metrics.thickness);

    let ui = Ui::new();
    ui.set_theme(Rc::new(Windows95Theme::light()));
    let (slider, _) = single_slider(&ui, Slider::horizontal());
    assert_eq!(slider.bounds().height, 24.0, "Windows95 trackbar");
}

#[test]
fn slider_click_and_drag_set_the_value() {
    let ui = Ui::new();
    let (slider, changes) = single_slider(&ui, Slider::horizontal());
    let b = slider.bounds();
    let y = b.center().y;

    press(&ui, b.center());
    let middle = slider_value(&slider);
    assert!(
        (middle - 50.0).abs() < 0.5,
        "middle click is about 50, got {middle}"
    );
    assert_eq!(ui.focused(), Some(slider.id()), "clicking focuses");

    // Dragging keeps working past the ends, clamped.
    move_to(&ui, Point::new(b.right() + 50.0, y));
    assert_eq!(slider_value(&slider), 100.0);
    move_to(&ui, Point::new(b.x - 50.0, y));
    assert_eq!(slider_value(&slider), 0.0);
    release(&ui, Point::new(b.x - 50.0, y));

    // After release, moving does nothing.
    move_to(&ui, b.center());
    assert_eq!(slider_value(&slider), 0.0);
    assert_eq!(changes.borrow().as_slice(), &[middle, 100.0, 0.0]);
}

#[test]
fn vertical_slider_grows_upwards() {
    let ui = Ui::new();
    let (slider, _) = single_slider(&ui, Slider::vertical());
    let b = slider.bounds();
    click(&ui, Point::new(b.center().x, b.y + 1.0));
    assert_eq!(slider_value(&slider), 100.0, "top is the maximum");
    click(&ui, Point::new(b.center().x, b.bottom() - 1.0));
    assert_eq!(slider_value(&slider), 0.0, "bottom is the minimum");
}

#[test]
fn slider_handle_follows_the_value() {
    let ui = Ui::new();
    let (slider, _) = single_slider(&ui, Slider::horizontal().value(25.0));
    let metrics = ui.theme().slider_metrics();
    let b = slider.bounds();
    let handle = slider.with(|s: &Slider| s.handle_rect(b, metrics));
    let travel = b.width - metrics.handle_length;
    assert_eq!(handle.x, b.x + travel * 0.25);

    // Clicking the handle's centre keeps the value.
    click(&ui, handle.center());
    assert!((slider_value(&slider) - 25.0).abs() < 0.01);
}

fn key(ui: &Ui, key: Key) {
    ui.dispatch(Event::KeyDown {
        key,
        modifiers: Modifiers::default(),
    });
}

#[test]
fn slider_keyboard() {
    let ui = Ui::new();
    let (slider, changes) = single_slider(&ui, Slider::horizontal().value(50.0));
    key(&ui, Key::Right);
    assert_eq!(slider_value(&slider), 50.0, "keys need focus");

    ui.set_focus(Some(slider.id()));
    key(&ui, Key::Right);
    assert_eq!(slider_value(&slider), 55.0);
    key(&ui, Key::Down);
    assert_eq!(slider_value(&slider), 50.0);
    key(&ui, Key::PageUp);
    assert_eq!(slider_value(&slider), 70.0);
    key(&ui, Key::End);
    assert_eq!(slider_value(&slider), 100.0);
    key(&ui, Key::Up);
    key(&ui, Key::Home);
    assert_eq!(slider_value(&slider), 0.0);
    assert_eq!(
        changes.borrow().as_slice(),
        &[55.0, 50.0, 70.0, 100.0, 0.0],
        "only changes"
    );
}

#[test]
fn disabled_slider_ignores_input() {
    let ui = Ui::new();
    let (slider, changes) = single_slider(&ui, Slider::horizontal());
    slider.set_enabled(false);
    click(&ui, slider.bounds().center());
    assert_eq!(slider_value(&slider), 0.0);
    assert!(changes.borrow().is_empty());
}

#[test]
fn set_value_does_not_fire_on_change() {
    let ui = Ui::new();
    let (slider, changes) = single_slider(&ui, Slider::horizontal());
    slider.edit(|s: &mut Slider| s.set_value(30.0));
    assert_eq!(slider_value(&slider), 30.0);
    assert!(changes.borrow().is_empty());
}

// ---- Input: password mode and side buttons ----

/// Records the strings drawn, and where.
#[derive(Default)]
struct TextRecorder {
    texts: Vec<String>,
    origins: Vec<Point>,
}

impl Painter for TextRecorder {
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

impl TextRasterizer for TextRecorder {
    fn draw_text(&mut self, text: &str, origin: Point, _font: &FontSpec, _color: Color) {
        self.texts.push(text.to_string());
        self.origins.push(origin);
    }
}

fn drawn_texts(ui: &Ui) -> Vec<String> {
    let mut recorder = TextRecorder::default();
    ui.paint(&mut recorder);
    recorder.texts
}

/// An input in a padded column, plus how many times it reported a change.
fn single_input(ui: &Ui, input: Input) -> (TypedWidgetHandle<Input>, Rc<Cell<u32>>) {
    ui.set_size(Size::new(300.0, 120.0));
    let root = ui.set_root(Column::new().padding(10.0));
    let changes = Rc::new(Cell::new(0));
    let count = changes.clone();
    let input = ui
        .add_child(
            &root,
            input.on_change(move |_, _| count.set(count.get() + 1)),
        )
        .cast::<Input>()
        .expect("input");
    ui.layout();
    (input, changes)
}

fn input_button(ui: &Ui, input: &TypedWidgetHandle<Input>, kind: InputButtonKind) -> Option<Rect> {
    let bounds = input.bounds();
    let theme = ui.theme();
    input.with(|i: &Input| {
        let caps_lock = ui.caps_lock() && ui.focused() == Some(input.id());
        i.button_rects(bounds, theme.as_ref(), caps_lock)
            .into_iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, rect)| rect)
    })
}

fn input_text(input: &TypedWidgetHandle<Input>) -> String {
    input.with(|i: &Input| i.text().to_string())
}

#[test]
fn password_input_draws_masked_text() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("héllo").password(true));
    assert!(input.with(|i: &Input| i.is_masked()));
    let mask = ui.theme().password_mask();
    let texts = drawn_texts(&ui);
    assert!(
        texts.contains(&mask.to_string().repeat(5)),
        "one mask per character: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.contains("héllo")),
        "never the password"
    );

    input.edit(|i: &mut Input| i.set_revealed(true));
    assert!(drawn_texts(&ui).contains(&"héllo".to_string()));
}

#[test]
fn windows95_masks_with_asterisks() {
    let ui = Ui::new();
    ui.set_theme(Rc::new(Windows95Theme::light()));
    let (_input, _) = single_input(&ui, Input::with_text("abc").password(true));
    assert!(drawn_texts(&ui).contains(&"***".to_string()));
}

#[test]
fn typing_into_a_password_field_keeps_the_real_text() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::new().password(true));
    click(&ui, input.bounds().center());
    ui.dispatch(Event::TextInput("sécret".into()));
    key(&ui, Key::Left);
    key(&ui, Key::Backspace);
    assert_eq!(input_text(&input), "sécrt");
    assert_eq!(input.with(|i: &Input| i.cursor()), "sécr".len());
}

#[test]
fn reveal_button_shows_the_password_only_while_held() {
    let ui = Ui::new();
    let (input, changes) = single_input(&ui, Input::with_text("pw").password(true));
    assert!(
        !input.with(|i: &Input| i.is_reveal_sticky()),
        "not sticky by default"
    );
    let reveal = input_button(&ui, &input, InputButtonKind::Reveal).expect("reveal button");

    press(&ui, reveal.center());
    assert!(input.with(|i: &Input| i.is_revealed()), "shown while held");
    assert!(drawn_texts(&ui).contains(&"pw".to_string()));
    move_to(&ui, input.bounds().center());
    assert!(input.with(|i: &Input| i.is_revealed()), "still held");
    release(&ui, input.bounds().center());
    assert!(
        input.with(|i: &Input| i.is_masked()),
        "hidden on release, anywhere"
    );

    click(&ui, reveal.center());
    assert!(
        input.with(|i: &Input| i.is_masked()),
        "a click does not keep it shown"
    );
    assert_eq!(changes.get(), 0);
}

#[test]
fn sticky_reveal_button_toggles_the_mask() {
    let ui = Ui::new();
    let (input, changes) = single_input(
        &ui,
        Input::with_text("pw").password(true).reveal_sticky(true),
    );
    let reveal = input_button(&ui, &input, InputButtonKind::Reveal).expect("reveal button");
    assert!(reveal.right() <= input.bounds().right(), "inside the field");

    click(&ui, reveal.center());
    assert!(input.with(|i: &Input| i.is_revealed()));
    click(&ui, reveal.center());
    assert!(input.with(|i: &Input| i.is_masked()));
    assert_eq!(input_text(&input), "pw", "the text is untouched");
    assert_eq!(changes.get(), 0);
}

#[test]
fn normal_inputs_have_no_reveal_button() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("text"));
    assert!(input_button(&ui, &input, InputButtonKind::Reveal).is_none());
    assert!(!input.with(|i: &Input| i.is_masked()));
}

#[test]
fn clear_button_empties_the_field() {
    let ui = Ui::new();
    let (input, changes) = single_input(&ui, Input::with_text("some text"));
    let clear = input_button(&ui, &input, InputButtonKind::Clear).expect("clear button");

    click(&ui, clear.center());
    assert_eq!(input_text(&input), "");
    assert_eq!(input.with(|i: &Input| i.cursor()), 0);
    assert_eq!(changes.get(), 1);
    assert!(
        input_button(&ui, &input, InputButtonKind::Clear).is_none(),
        "nothing left to clear"
    );
}

#[test]
fn clear_button_shows_only_with_text_and_when_editable() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::new());
    assert!(
        input_button(&ui, &input, InputButtonKind::Clear).is_none(),
        "empty"
    );

    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("x").readonly(true));
    assert!(
        input_button(&ui, &input, InputButtonKind::Clear).is_none(),
        "read-only"
    );
}

#[test]
fn side_button_click_needs_press_and_release_on_it() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("keep"));
    let clear = input_button(&ui, &input, InputButtonKind::Clear).expect("clear button");
    press(&ui, clear.center());
    release(&ui, input.bounds().center());
    assert_eq!(input_text(&input), "keep", "released elsewhere");
}

#[test]
fn clear_button_is_always_last() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("pw").password(true));
    let reveal = input_button(&ui, &input, InputButtonKind::Reveal).expect("reveal");
    let clear = input_button(&ui, &input, InputButtonKind::Clear).expect("clear");
    assert!(reveal.right() <= clear.x, "clear is rightmost");

    // With the field emptied the clear button goes, and the reveal button
    // stays in its place: the buttons do not move.
    input.edit(|i: &mut Input| i.set_text(""));
    let alone = input_button(&ui, &input, InputButtonKind::Reveal).expect("reveal");
    assert_eq!(alone, reveal);
}

#[test]
fn turning_sticky_off_hides_a_shown_password() {
    let ui = Ui::new();
    let (input, _) = single_input(
        &ui,
        Input::with_text("pw").password(true).reveal_sticky(true),
    );
    input.edit(|i: &mut Input| i.set_revealed(true));
    input.edit(|i: &mut Input| i.set_reveal_sticky(false));
    assert!(input.with(|i: &Input| i.is_masked()));
}

#[test]
fn side_buttons_can_be_disabled() {
    let ui = Ui::new();
    let (input, _) = single_input(
        &ui,
        Input::with_text("pw")
            .password(true)
            .clear_button(false)
            .reveal_button(false),
    );
    assert!(input_button(&ui, &input, InputButtonKind::Clear).is_none());
    assert!(input_button(&ui, &input, InputButtonKind::Reveal).is_none());
    assert!(
        input.with(|i: &Input| i.is_masked()),
        "still a password field"
    );

    input.edit(|i: &mut Input| {
        i.set_clear_button(true);
        i.set_reveal_button(true);
    });
    assert!(input_button(&ui, &input, InputButtonKind::Clear).is_some());
    assert!(input_button(&ui, &input, InputButtonKind::Reveal).is_some());
}

#[test]
fn clicking_text_left_of_the_buttons_still_moves_the_cursor() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("abcdef"));
    let b = input.bounds();
    click(&ui, Point::new(b.x + 2.0, b.center().y));
    assert_eq!(input.with(|i: &Input| i.cursor()), 0);
    assert_eq!(input_text(&input), "abcdef");
}

// ---- Input: read-only ----

#[test]
fn readonly_input_blocks_edits() {
    let ui = Ui::new();
    let (input, changes) = single_input(&ui, Input::with_text("fixed").readonly(true));
    click(&ui, input.bounds().center());
    assert_eq!(ui.focused(), Some(input.id()), "still takes focus");

    ui.dispatch(Event::TextInput("x".into()));
    key(&ui, Key::Character('y'));
    key(&ui, Key::Space);
    key(&ui, Key::Backspace);
    key(&ui, Key::End);
    key(&ui, Key::Backspace);
    key(&ui, Key::Home);
    key(&ui, Key::Delete);
    assert_eq!(input_text(&input), "fixed");
    assert_eq!(changes.get(), 0);
}

#[test]
fn readonly_input_cursor_still_moves() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("one two").readonly(true));
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Home);
    assert_eq!(input.with(|i: &Input| i.cursor()), 0);
    key(&ui, Key::Right);
    assert_eq!(input.with(|i: &Input| i.cursor()), 1);
    key(&ui, Key::End);
    assert_eq!(input.with(|i: &Input| i.cursor()), "one two".len());

    let b = input.bounds();
    click(&ui, Point::new(b.x + 2.0, b.center().y));
    assert_eq!(
        input.with(|i: &Input| i.cursor()),
        0,
        "clicks place the cursor"
    );
}

#[test]
fn readonly_can_be_switched_and_text_set_from_code() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("abc"));
    assert!(input_button(&ui, &input, InputButtonKind::Clear).is_some());

    input.edit(|i: &mut Input| i.set_readonly(true));
    assert!(input.with(|i: &Input| i.is_readonly()));
    assert!(
        input_button(&ui, &input, InputButtonKind::Clear).is_none(),
        "nothing to clear"
    );
    input.edit(|i: &mut Input| i.set_text("from code"));
    assert_eq!(input_text(&input), "from code");

    input.edit(|i: &mut Input| i.set_readonly(false));
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Backspace);
    assert_eq!(input_text(&input), "from cod", "editable again");
}

#[test]
fn readonly_password_can_still_be_revealed() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("pw").password(true).readonly(true));
    let reveal = input_button(&ui, &input, InputButtonKind::Reveal).expect("reveal");
    press(&ui, reveal.center());
    assert!(input.with(|i: &Input| i.is_revealed()));
    release(&ui, reveal.center());
}

#[test]
fn readonly_input_is_drawn_as_the_theme_says() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("x").readonly(true));
    let theme = ui.theme();
    let mut recorder = FillRecorder::default();
    ui.paint(&mut recorder);
    let bounds = input.bounds();
    let field = |color: Color| {
        recorder
            .fills
            .iter()
            .any(|(r, c)| *r == bounds && *c == color)
    };
    assert!(field(theme.input_background(true, true)));

    input.edit(|i: &mut Input| i.set_readonly(false));
    let mut recorder = FillRecorder::default();
    ui.paint(&mut recorder);
    assert!(
        recorder
            .fills
            .iter()
            .any(|(r, c)| *r == bounds && *c == theme.input_background(false, true))
    );
}

#[test]
fn right_arrow_and_delete_step_over_one_character() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("héllo"));
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Home);
    key(&ui, Key::Right);
    key(&ui, Key::Right);
    assert_eq!(
        input.with(|i: &Input| i.cursor()),
        "hé".len(),
        "over a two-byte char"
    );
    key(&ui, Key::Delete);
    assert_eq!(input_text(&input), "hélo");
}

// ---- Input: caps lock indicator ----

#[test]
fn caps_lock_indicator_shows_on_the_focused_input_only() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::new().password(true));
    ui.set_caps_lock(true);
    assert!(
        input_button(&ui, &input, InputButtonKind::CapsLock).is_none(),
        "not focused"
    );

    ui.set_focus(Some(input.id()));
    let caps = input_button(&ui, &input, InputButtonKind::CapsLock).expect("indicator");
    let reveal = input_button(&ui, &input, InputButtonKind::Reveal).expect("reveal");
    assert!(caps.right() <= reveal.x, "nearest the text, before the eye");

    ui.set_caps_lock(false);
    assert!(
        input_button(&ui, &input, InputButtonKind::CapsLock).is_none(),
        "caps off"
    );
}

#[test]
fn caps_lock_indicator_can_be_disabled_and_hides_when_readonly() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::new().caps_lock_icon(false));
    ui.set_caps_lock(true);
    ui.set_focus(Some(input.id()));
    assert!(input_button(&ui, &input, InputButtonKind::CapsLock).is_none());

    input.edit(|i: &mut Input| i.set_caps_lock_icon(true));
    assert!(input_button(&ui, &input, InputButtonKind::CapsLock).is_some());
    input.edit(|i: &mut Input| i.set_readonly(true));
    assert!(
        input_button(&ui, &input, InputButtonKind::CapsLock).is_none(),
        "nothing to type"
    );
}

#[test]
fn caps_lock_indicator_is_not_clickable() {
    let ui = Ui::new();
    let (input, changes) = single_input(&ui, Input::with_text("abc"));
    ui.set_caps_lock(true);
    click(&ui, input.bounds().center());
    let caps = input_button(&ui, &input, InputButtonKind::CapsLock).expect("indicator");
    let clear = input_button(&ui, &input, InputButtonKind::Clear).expect("clear");
    assert!(caps.right() <= clear.x);
    click(&ui, caps.center());
    assert_eq!(input_text(&input), "abc");
    assert_eq!(changes.get(), 0);
    let theme = ui.theme();
    assert_eq!(
        input.with(|i: &Input| i.button_at(caps.center(), input.bounds(), theme.as_ref())),
        None
    );
}

#[test]
fn caps_lock_change_asks_for_a_repaint() {
    let ui = Ui::new();
    ui.take_dirty();
    ui.set_caps_lock(true);
    assert!(ui.take_dirty());
    ui.set_caps_lock(true);
    assert!(!ui.take_dirty(), "no change, no repaint");
}

/// Fills drawn inside the caps lock indicator of a focused input.
fn caps_lock_tile_fills(ui: &Ui) -> Vec<(Rect, Color)> {
    let (input, _) = single_input(ui, Input::new());
    ui.set_caps_lock(true);
    ui.set_focus(Some(input.id()));
    let caps = input_button(ui, &input, InputButtonKind::CapsLock).expect("indicator");
    let mut recorder = FillRecorder::default();
    ui.paint(&mut recorder);
    recorder
        .fills
        .into_iter()
        .filter(|(rect, _)| inside(caps, *rect))
        .collect()
}

#[test]
fn macos_caps_lock_indicator_is_a_grey_tile() {
    let ui = Ui::new();
    ui.set_theme(Rc::new(MacOSTheme::light()));
    let fills = caps_lock_tile_fills(&ui);
    assert!(
        fills
            .iter()
            .any(|(_, color)| *color == ui.theme().text_muted()),
        "macOS draws the glyph on a tile: {fills:?}"
    );

    let ui = Ui::new();
    assert!(
        caps_lock_tile_fills(&ui).is_empty(),
        "the default glyph is just lines"
    );
}

// ---- Input: validation ----

fn digits_only(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_digit())
}

#[test]
fn block_validation_refuses_invalid_edits() {
    let ui = Ui::new();
    let (input, changes) = single_input(
        &ui,
        Input::with_text("12")
            .validator(digits_only)
            .validation_mode(ValidationMode::Block),
    );
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Character('a'));
    key(&ui, Key::Space);
    ui.dispatch(Event::TextInput("3x".into()));
    assert_eq!(input_text(&input), "12", "nothing invalid got in");
    assert_eq!(input.with(|i: &Input| i.cursor()), 2, "cursor stays");
    assert_eq!(changes.get(), 0, "refused edits are not changes");

    key(&ui, Key::Character('3'));
    ui.dispatch(Event::TextInput("45".into()));
    assert_eq!(input_text(&input), "12345");
    assert_eq!(changes.get(), 2);
}

#[test]
fn block_validation_also_guards_deleting_and_clearing() {
    let ui = Ui::new();
    let (input, changes) = single_input(
        &ui,
        Input::with_text("ab")
            .validator(|text| !text.is_empty())
            .validation_mode(ValidationMode::Block),
    );
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Backspace);
    assert_eq!(input_text(&input), "a");
    key(&ui, Key::Backspace);
    assert_eq!(input_text(&input), "a", "would leave it empty");
    key(&ui, Key::Home);
    key(&ui, Key::Delete);
    assert_eq!(input_text(&input), "a");

    let clear = input_button(&ui, &input, InputButtonKind::Clear).expect("clear");
    click(&ui, clear.center());
    assert_eq!(input_text(&input), "a", "clearing is an edit too");
    assert_eq!(changes.get(), 1);
}

#[test]
fn notify_validation_allows_edits_and_reports_validity() {
    let ui = Ui::new();
    let (input, changes) = single_input(
        &ui,
        Input::new()
            .validator(digits_only)
            .validation_mode(ValidationMode::Notify),
    );
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Character('1'));
    assert!(input.with(|i: &Input| i.is_valid()));
    key(&ui, Key::Character('x'));
    assert_eq!(input_text(&input), "1x", "notify never blocks");
    assert!(!input.with(|i: &Input| i.is_valid()));
    assert_eq!(changes.get(), 2);
}

fn field_fill(ui: &Ui, input: &TypedWidgetHandle<Input>) -> Color {
    let mut recorder = FillRecorder::default();
    ui.paint(&mut recorder);
    recorder
        .fills
        .iter()
        .find(|(rect, _)| *rect == input.bounds())
        .map(|(_, color)| *color)
        .expect("field background")
}

#[test]
fn notify_validation_marks_invalid_text() {
    let ui = Ui::new();
    let (input, _) = single_input(
        &ui,
        Input::with_text("12")
            .validator(digits_only)
            .validation_mode(ValidationMode::Notify),
    );
    let valid = field_fill(&ui, &input);
    assert_eq!(valid, ui.theme().surface());
    input.edit(|i: &mut Input| i.set_text("12a"));
    assert_ne!(field_fill(&ui, &input), valid, "invalid text is tinted");
}

#[test]
fn validator_without_a_mode_changes_nothing() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::new().validator(digits_only));
    assert_eq!(
        input.with(|i: &Input| i.current_validation_mode()),
        ValidationMode::None
    );
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Character('x'));
    assert_eq!(input_text(&input), "x");
    assert!(
        !input.with(|i: &Input| i.is_valid()),
        "but it still answers"
    );
    assert_eq!(
        field_fill(&ui, &input),
        ui.theme().surface(),
        "and is not marked"
    );
}

#[test]
fn set_text_is_not_validated_and_validators_can_be_removed() {
    let ui = Ui::new();
    let (input, _) = single_input(
        &ui,
        Input::new()
            .validator(digits_only)
            .validation_mode(ValidationMode::Block),
    );
    input.edit(|i: &mut Input| i.set_text("abc"));
    assert_eq!(input_text(&input), "abc");
    assert!(!input.with(|i: &Input| i.is_valid()));
    input.edit(|i: &mut Input| i.clear_validator());
    assert!(input.with(|i: &Input| i.is_valid()));
}

// ---- Input: text area and scrolling ----

/// Records, for each text drawn, the clip it was drawn in.
#[derive(Default)]
struct ClipRecorder {
    clips: Vec<Rect>,
    texts: Vec<(String, Point, Option<Rect>)>,
}

impl Painter for ClipRecorder {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, rect: Rect) {
        self.clips.push(rect);
    }
    fn pop_clip(&mut self) {
        self.clips.pop();
    }
}

impl TextRasterizer for ClipRecorder {
    fn draw_text(&mut self, text: &str, origin: Point, _font: &FontSpec, _color: Color) {
        self.texts
            .push((text.to_string(), origin, self.clips.last().copied()));
    }
}

fn text_width(ui: &Ui, text: &str) -> f32 {
    ui.measure_text(text, &FontSpec::new(ui.theme().font_size()))
        .width
}

const LONG: &str = "the quick brown fox jumps over the lazy dog again and again";

/// Where `text` was drawn and the clip it was drawn in.
fn drawn(ui: &Ui, text: &str) -> (Point, Rect) {
    let mut recorder = ClipRecorder::default();
    ui.paint(&mut recorder);
    recorder
        .texts
        .into_iter()
        .find(|(t, _, _)| t == text)
        .map(|(_, origin, clip)| (origin, clip.expect("clipped")))
        .expect("text drawn")
}

#[test]
fn input_text_stops_before_the_side_buttons() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text(LONG).password(true));
    ui.set_caps_lock(true);
    ui.set_focus(Some(input.id()));
    let mask: String = LONG.chars().map(|_| ui.theme().password_mask()).collect();
    let (_, clip) = drawn(&ui, &mask);
    for kind in [
        InputButtonKind::CapsLock,
        InputButtonKind::Reveal,
        InputButtonKind::Clear,
    ] {
        let button = input_button(&ui, &input, kind).expect("button");
        assert!(
            clip.right() < button.x,
            "{kind:?}: text clip {clip:?} reaches {button:?}"
        );
    }
}

fn focused_long_input(ui: &Ui) -> TypedWidgetHandle<Input> {
    // No caps lock icon either: its reserved slot would leave a gap at the end.
    let (input, _) = single_input(
        ui,
        Input::with_text(LONG)
            .clear_button(false)
            .caps_lock_icon(false),
    );
    ui.set_focus(Some(input.id()));
    input
}

fn scroll_of(input: &TypedWidgetHandle<Input>) -> f32 {
    input.with(|i: &Input| i.scroll_offset())
}

#[test]
fn typing_at_the_end_scrolls_the_start_out_of_view() {
    let ui = Ui::new();
    let input = focused_long_input(&ui);
    key(&ui, Key::End);
    key(&ui, Key::Character('!'));
    let scroll = scroll_of(&input);
    assert!(scroll > 0.0, "long text scrolls");

    let text = format!("{LONG}!");
    let (origin, clip) = drawn(&ui, &text);
    assert!(origin.x < clip.x, "the start is left of the visible area");
    // The end of the text, where the cursor is, sits at the right edge.
    let width = text_width(&ui, &text);
    assert!((origin.x + width - clip.right()).abs() < 0.5);
}

#[test]
fn moving_home_scrolls_back() {
    let ui = Ui::new();
    let input = focused_long_input(&ui);
    key(&ui, Key::End);
    assert!(scroll_of(&input) > 0.0);
    key(&ui, Key::Home);
    assert_eq!(scroll_of(&input), 0.0);
    let (origin, clip) = drawn(&ui, LONG);
    assert_eq!(origin.x, clip.x);
}

#[test]
fn scroll_only_moves_as_far_as_the_cursor_needs() {
    let ui = Ui::new();
    let input = focused_long_input(&ui);
    key(&ui, Key::End);
    let at_end = scroll_of(&input);
    key(&ui, Key::Left);
    key(&ui, Key::Left);
    assert_eq!(scroll_of(&input), at_end, "still in view, no jump");
}

#[test]
fn deleting_does_not_leave_space_after_the_text() {
    let ui = Ui::new();
    let input = focused_long_input(&ui);
    key(&ui, Key::End);
    let before = scroll_of(&input);
    for _ in 0..10 {
        key(&ui, Key::Backspace);
    }
    let after = scroll_of(&input);
    assert!(after < before, "the text slides back as it gets shorter");
    let text = input_text(&input);
    let (origin, clip) = drawn(&ui, &text);
    let width = text_width(&ui, &text);
    assert!(
        origin.x + width >= clip.right() - 0.5,
        "no gap after the end"
    );
}

#[test]
fn short_text_never_scrolls() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("short"));
    ui.set_focus(Some(input.id()));
    key(&ui, Key::End);
    assert_eq!(scroll_of(&input), 0.0);
}

#[test]
fn clicking_a_scrolled_input_places_the_cursor_under_the_pointer() {
    let ui = Ui::new();
    let input = focused_long_input(&ui);
    key(&ui, Key::End);
    let (_, clip) = drawn(&ui, LONG);
    click(&ui, Point::new(clip.x + 1.0, clip.center().y));
    let cursor = input.with(|i: &Input| i.cursor());
    assert!(cursor > 0, "not the start of the text: it is scrolled out");
    assert!(scroll_of(&input) > 0.0, "clicking does not jump");
}

// ---- Key bindings ----

#[test]
fn platform_word_bindings() {
    let windows = TextKeyBindings::for_platform(KeyPlatform::Windows);
    let mac = TextKeyBindings::for_platform(KeyPlatform::MacOS);
    let linux = TextKeyBindings::for_platform(KeyPlatform::Linux);
    for bindings in [&windows, &linux] {
        assert_eq!(
            bindings.action(Key::Left, Modifiers::CTRL),
            Some(EditAction::MoveWordLeft)
        );
        assert_eq!(
            bindings.action(Key::Right, Modifiers::CTRL),
            Some(EditAction::MoveWordRight)
        );
        assert_eq!(
            bindings.action(Key::Backspace, Modifiers::CTRL),
            Some(EditAction::DeleteWordBackward)
        );
        assert_eq!(bindings.action(Key::Left, Modifiers::ALT), None);
    }
    assert_eq!(
        mac.action(Key::Left, Modifiers::ALT),
        Some(EditAction::MoveWordLeft)
    );
    assert_eq!(
        mac.action(Key::Left, Modifiers::META),
        Some(EditAction::MoveLineStart)
    );
    assert_eq!(
        mac.action(Key::Backspace, Modifiers::META),
        Some(EditAction::DeleteToLineStart)
    );
    assert_eq!(
        mac.action(Key::Character('e'), Modifiers::CTRL),
        Some(EditAction::MoveLineEnd)
    );
    assert_eq!(mac.action(Key::Left, Modifiers::CTRL), None);

    assert_eq!(windows.word_forward_stop(), WordStop::NextStart);
    assert_eq!(linux.word_forward_stop(), WordStop::End);
    assert_eq!(mac.word_forward_stop(), WordStop::End);
}

#[test]
fn bindings_match_shift_exactly_except_for_moves_and_can_be_changed() {
    let bindings = TextKeyBindings::for_platform(KeyPlatform::Windows)
        .bind(
            Key::Character('u'),
            Modifiers::CTRL,
            EditAction::DeleteToLineStart,
        )
        .unbind(Key::Left, Modifiers::CTRL);
    let shift_ctrl = Modifiers {
        shift: true,
        ctrl: true,
        ..Modifiers::NONE
    };
    assert_eq!(
        bindings.action(Key::Character('u'), Modifiers::CTRL),
        Some(EditAction::DeleteToLineStart)
    );
    assert_eq!(
        bindings.action(Key::Character('U'), shift_ctrl),
        None,
        "Shift is part of the binding"
    );
    assert_eq!(
        bindings.action(Key::Right, shift_ctrl),
        Some(EditAction::MoveWordRight),
        "except that Shift extends moves"
    );
    assert_eq!(bindings.action(Key::Left, Modifiers::CTRL), None, "unbound");
    assert_eq!(
        bindings
            .clone()
            .bind(Key::Home, Modifiers::NONE, EditAction::MoveLineEnd)
            .action(Key::Home, Modifiers::NONE),
        Some(EditAction::MoveLineEnd),
        "rebinding replaces"
    );
    assert_eq!(
        TextKeyBindings::native(),
        TextKeyBindings::for_platform(KeyPlatform::native())
    );
}

#[test]
fn word_boundaries() {
    let text = "hello, big  world";
    assert_eq!(prev_word_start(text, text.len()), 12);
    assert_eq!(
        prev_word_start(text, 12),
        7,
        "over the spaces, then the word"
    );
    assert_eq!(prev_word_start(text, 6), 5, "punctuation is its own word");
    assert_eq!(prev_word_start(text, 0), 0);

    assert_eq!(next_word_boundary(text, 0, WordStop::End), 5);
    assert_eq!(next_word_boundary(text, 5, WordStop::End), 6);
    assert_eq!(
        next_word_boundary(text, 6, WordStop::End),
        10,
        "skips the space first"
    );
    assert_eq!(next_word_boundary(text, 0, WordStop::NextStart), 5);
    assert_eq!(
        next_word_boundary(text, 7, WordStop::NextStart),
        12,
        "past the spaces"
    );
    assert_eq!(
        next_word_boundary(text, text.len(), WordStop::End),
        text.len()
    );
    assert_eq!(
        prev_word_start("héllo wörld", "héllo wörld".len()),
        "héllo ".len()
    );
}

fn input_with_keys(ui: &Ui, text: &str, platform: KeyPlatform) -> TypedWidgetHandle<Input> {
    let (input, _) = single_input(
        ui,
        Input::with_text(text).key_bindings(TextKeyBindings::for_platform(platform)),
    );
    ui.set_focus(Some(input.id()));
    input
}

fn press_with(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
}

fn cursor_of(input: &TypedWidgetHandle<Input>) -> usize {
    input.with(|i: &Input| i.cursor())
}

#[test]
fn windows_word_keys_in_an_input() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, "one two three", KeyPlatform::Windows);
    press_with(&ui, Key::Left, Modifiers::CTRL);
    assert_eq!(cursor_of(&input), 8);
    press_with(&ui, Key::Left, Modifiers::CTRL);
    assert_eq!(cursor_of(&input), 4);
    press_with(&ui, Key::Right, Modifiers::CTRL);
    assert_eq!(
        cursor_of(&input),
        8,
        "Windows stops at the next word's start"
    );
    press_with(&ui, Key::Backspace, Modifiers::CTRL);
    assert_eq!(input_text(&input), "one three");
    press_with(&ui, Key::Delete, Modifiers::CTRL);
    assert_eq!(input_text(&input), "one ");
}

#[test]
fn macos_word_and_line_keys_in_an_input() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, "one two three", KeyPlatform::MacOS);
    press_with(&ui, Key::Left, Modifiers::ALT);
    assert_eq!(cursor_of(&input), 8);
    press_with(&ui, Key::Left, Modifiers::META);
    assert_eq!(cursor_of(&input), 0);
    press_with(&ui, Key::Right, Modifiers::ALT);
    assert_eq!(cursor_of(&input), 3, "macOS stops at the word's end");
    press_with(&ui, Key::Left, Modifiers::CTRL);
    assert_eq!(cursor_of(&input), 3, "Ctrl+Left is not a Mac binding");
    press_with(&ui, Key::Character('k'), Modifiers::CTRL);
    assert_eq!(input_text(&input), "one");
    press_with(&ui, Key::Backspace, Modifiers::META);
    assert_eq!(input_text(&input), "");
}

#[test]
fn shortcuts_do_not_type() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, "x", KeyPlatform::Linux);
    press_with(&ui, Key::Character('s'), Modifiers::CTRL);
    press_with(&ui, Key::Character('q'), Modifiers::META);
    assert_eq!(input_text(&input), "x");
    let altgr = Modifiers {
        ctrl: true,
        alt: true,
        ..Modifiers::NONE
    };
    press_with(&ui, Key::Character('@'), altgr);
    assert_eq!(input_text(&input), "x@", "AltGr still types");
}

#[test]
fn masked_password_words_are_the_whole_text() {
    let ui = Ui::new();
    let (input, _) = single_input(
        &ui,
        Input::with_text("my secret pw")
            .password(true)
            .key_bindings(TextKeyBindings::for_platform(KeyPlatform::Windows)),
    );
    ui.set_focus(Some(input.id()));
    press_with(&ui, Key::Left, Modifiers::CTRL);
    assert_eq!(cursor_of(&input), 0, "no hint where the spaces are");
    press_with(&ui, Key::Right, Modifiers::CTRL);
    assert_eq!(cursor_of(&input), "my secret pw".len());
}

#[test]
fn readonly_blocks_word_deletes_but_not_word_moves() {
    let ui = Ui::new();
    let (input, _) = single_input(
        &ui,
        Input::with_text("one two")
            .readonly(true)
            .key_bindings(TextKeyBindings::for_platform(KeyPlatform::Windows)),
    );
    ui.set_focus(Some(input.id()));
    press_with(&ui, Key::Backspace, Modifiers::CTRL);
    assert_eq!(input_text(&input), "one two");
    press_with(&ui, Key::Left, Modifiers::CTRL);
    assert_eq!(cursor_of(&input), 4);
}

// ---- Input: copy and paste ----

fn clipboard_text(ui: &Ui) -> Option<String> {
    ui.clipboard().text()
}

#[test]
fn ctrl_c_copies_the_selection() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, "copy me", KeyPlatform::Linux);
    press_with(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(
        clipboard_text(&ui),
        None,
        "nothing selected, nothing copied"
    );

    press_with(&ui, Key::Left, Modifiers::SHIFT);
    press_with(&ui, Key::Left, Modifiers::SHIFT);
    press_with(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(clipboard_text(&ui).as_deref(), Some("me"));
    assert_eq!(input_text(&input), "copy me", "copying does not type");
}

#[test]
fn masked_passwords_are_not_copied() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("secret").password(true));
    ui.set_focus(Some(input.id()));
    press_with(&ui, Key::Character('a'), Modifiers::CTRL);
    press_with(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(clipboard_text(&ui), None);
    press_with(&ui, Key::Character('x'), Modifiers::CTRL);
    assert_eq!(input_text(&input), "secret", "nor cut");

    input.edit(|i: &mut Input| i.set_revealed(true));
    press_with(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(
        clipboard_text(&ui).as_deref(),
        Some("secret"),
        "shown, so copyable"
    );
}

#[test]
fn ctrl_v_pastes_at_the_cursor() {
    let ui = Ui::new();
    let (input, changes) = single_input(&ui, Input::with_text("ab"));
    ui.set_focus(Some(input.id()));
    ui.clipboard().set_text("XY");
    press_with(&ui, Key::Left, Modifiers::NONE);
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    assert_eq!(input_text(&input), "aXYb");
    assert_eq!(cursor_of(&input), 3, "after the pasted text");
    assert_eq!(changes.get(), 1);
}

#[test]
fn command_keys_work_too() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, "mac", KeyPlatform::MacOS);
    press_with(&ui, Key::Character('a'), Modifiers::META);
    press_with(&ui, Key::Character('c'), Modifiers::META);
    press_with(&ui, Key::Right, Modifiers::NONE);
    press_with(&ui, Key::Character('v'), Modifiers::META);
    assert_eq!(input_text(&input), "macmac");
}

#[test]
fn pasted_line_breaks_become_spaces() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, "", KeyPlatform::Linux);
    ui.clipboard().set_text("one\r\ntwo\nthree\rfour");
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    assert_eq!(input_text(&input), "one two three four");
}

#[test]
fn paste_respects_readonly_and_blocking_validation() {
    let ui = Ui::new();
    ui.clipboard().set_text("12a");
    let (readonly, _) = single_input(&ui, Input::with_text("x").readonly(true));
    ui.set_focus(Some(readonly.id()));
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    assert_eq!(input_text(&readonly), "x");

    let ui = Ui::new();
    ui.clipboard().set_text("12a");
    let (digits, changes) = single_input(
        &ui,
        Input::new()
            .validator(digits_only)
            .validation_mode(ValidationMode::Block),
    );
    ui.set_focus(Some(digits.id()));
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    assert_eq!(input_text(&digits), "", "the whole paste is refused");
    assert_eq!(changes.get(), 0);
    ui.clipboard().set_text("123");
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    assert_eq!(input_text(&digits), "123");
}

#[test]
fn empty_clipboard_pastes_nothing() {
    let ui = Ui::new();
    let (input, changes) = single_input(&ui, Input::with_text("keep"));
    ui.set_focus(Some(input.id()));
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    assert_eq!(input_text(&input), "keep");
    assert_eq!(changes.get(), 0);
}

#[test]
fn pasting_long_text_scrolls_to_the_cursor() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::new().clear_button(false));
    ui.set_focus(Some(input.id()));
    ui.clipboard().set_text(LONG);
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    assert!(scroll_of(&input) > 0.0);
}

#[test]
fn apps_can_install_their_own_clipboard() {
    #[derive(Default)]
    struct Fixed;
    impl Clipboard for Fixed {
        fn text(&self) -> Option<String> {
            Some("fixed".into())
        }
        fn set_text(&self, _text: &str) {}
    }
    let ui = Ui::new();
    ui.set_clipboard(Rc::new(Fixed));
    let (input, _) = single_input(&ui, Input::new());
    ui.set_focus(Some(input.id()));
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    assert_eq!(input_text(&input), "fixed");
}

// ---- Input: selection (UTF-8 throughout) ----

/// Mixed-width UTF-8: 2-byte é, 3-byte 世/界, 4-byte 🎉.
const MIXED: &str = "héllo 世界 🎉 wörld";

fn selection_of(input: &TypedWidgetHandle<Input>) -> Option<String> {
    input.with(|i: &Input| i.selected_text().map(str::to_string))
}

fn shift(key: Key) -> (Key, Modifiers) {
    (key, Modifiers::SHIFT)
}

fn press_all(ui: &Ui, keys: &[(Key, Modifiers)]) {
    for (key, modifiers) in keys {
        press_with(ui, *key, *modifiers);
    }
}

#[test]
fn shift_arrows_select_whole_characters() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, MIXED, KeyPlatform::Linux);
    press_with(&ui, Key::Home, Modifiers::NONE);
    press_all(&ui, &[shift(Key::Right), shift(Key::Right)]);
    assert_eq!(selection_of(&input).as_deref(), Some("hé"));

    press_with(&ui, Key::End, Modifiers::NONE);
    press_all(&ui, &[shift(Key::Left); 7]);
    assert_eq!(
        selection_of(&input).as_deref(),
        Some("🎉 wörld"),
        "a 4-byte emoji is one step"
    );
    let range = input.with(|i: &Input| i.selection()).expect("range");
    assert!(MIXED.is_char_boundary(range.start) && MIXED.is_char_boundary(range.end));
}

#[test]
fn shift_word_and_line_keys_select() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, MIXED, KeyPlatform::Linux);
    press_with(
        &ui,
        Key::Left,
        Modifiers {
            shift: true,
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(selection_of(&input).as_deref(), Some("wörld"));
    press_with(&ui, Key::Home, Modifiers::SHIFT);
    assert_eq!(selection_of(&input).as_deref(), Some(MIXED));
    press_with(&ui, Key::End, Modifiers::SHIFT);
    assert_eq!(
        selection_of(&input),
        None,
        "back to the anchor: nothing selected"
    );
}

#[test]
fn arrows_without_shift_collapse_the_selection() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, "abc世界", KeyPlatform::Linux);
    input.edit(|i: &mut Input| i.set_selection(1.."abc世".len()));
    press_with(&ui, Key::Left, Modifiers::NONE);
    assert_eq!(cursor_of(&input), 1, "to the selection's start");
    assert_eq!(selection_of(&input), None);

    input.edit(|i: &mut Input| i.set_selection(1.."abc世".len()));
    press_with(&ui, Key::Right, Modifiers::NONE);
    assert_eq!(cursor_of(&input), "abc世".len(), "to its end");
}

#[test]
fn select_all_by_platform() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, MIXED, KeyPlatform::Windows);
    press_with(&ui, Key::Character('a'), Modifiers::CTRL);
    assert_eq!(selection_of(&input).as_deref(), Some(MIXED));

    let ui = Ui::new();
    let input = input_with_keys(&ui, MIXED, KeyPlatform::MacOS);
    press_with(&ui, Key::Character('a'), Modifiers::META);
    assert_eq!(selection_of(&input).as_deref(), Some(MIXED));
    press_with(&ui, Key::Character('a'), Modifiers::CTRL);
    assert_eq!(cursor_of(&input), 0, "Ctrl+A on a Mac is line start");
}

#[test]
fn typing_replaces_the_selection() {
    let ui = Ui::new();
    let (input, changes) = single_input(&ui, Input::with_text("héllo 世界"));
    ui.set_focus(Some(input.id()));
    input.edit(|i: &mut Input| i.set_selection("héllo ".len().."héllo 世界".len()));
    press_with(&ui, Key::Character('ü'), Modifiers::NONE);
    assert_eq!(input_text(&input), "héllo ü");
    assert_eq!(selection_of(&input), None);
    ui.dispatch(Event::TextInput("🎉".into()));
    assert_eq!(input_text(&input), "héllo ü🎉");
    assert_eq!(changes.get(), 2);
}

#[test]
fn deleting_with_a_selection_deletes_only_it() {
    for (action, modifiers) in [
        (Key::Backspace, Modifiers::NONE),
        (Key::Delete, Modifiers::NONE),
        (Key::Backspace, Modifiers::CTRL),
    ] {
        let ui = Ui::new();
        let input = input_with_keys(&ui, "a世界b", KeyPlatform::Linux);
        input.edit(|i: &mut Input| i.set_selection(1.."a世界".len()));
        press_with(&ui, action, modifiers);
        assert_eq!(input_text(&input), "ab", "{action:?} {modifiers:?}");
        assert_eq!(cursor_of(&input), 1);
    }
}

#[test]
fn cut_and_paste_over_a_selection() {
    let ui = Ui::new();
    let input = input_with_keys(&ui, "one 🎉 two", KeyPlatform::Linux);
    input.edit(|i: &mut Input| i.set_selection("one ".len().."one 🎉".len()));
    press_with(&ui, Key::Character('x'), Modifiers::CTRL);
    assert_eq!(clipboard_text(&ui).as_deref(), Some("🎉"));
    assert_eq!(input_text(&input), "one  two");

    press_with(&ui, Key::Character('a'), Modifiers::CTRL);
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    assert_eq!(input_text(&input), "🎉", "paste replaces the selection");
}

#[test]
fn readonly_can_select_and_copy_but_not_cut() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("só lido").readonly(true));
    ui.set_focus(Some(input.id()));
    press_with(&ui, Key::Character('a'), Modifiers::CTRL);
    press_with(&ui, Key::Character('x'), Modifiers::CTRL);
    assert_eq!(input_text(&input), "só lido");
    press_with(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(clipboard_text(&ui).as_deref(), Some("só lido"));
}

#[test]
fn set_selection_snaps_to_character_boundaries() {
    let mut input = Input::with_text("a世b");
    // Byte 2 is inside 世 (bytes 1..4): it moves back to 1.
    input.set_selection(2..9);
    assert_eq!(input.selection(), Some(1.."a世b".len()));
    assert_eq!(input.selected_text(), Some("世b"));
    input.clear_selection();
    assert!(!input.has_selection());
    input.set_text("new");
    assert!(!input.has_selection(), "new text drops the selection");
}

/// Left of character `index` (in chars) of `text`, in an input laid out by
/// `single_input`, as the pointer would hit it.
fn point_before_char(ui: &Ui, input: &TypedWidgetHandle<Input>, text: &str, index: usize) -> Point {
    let (origin, _) = drawn(ui, text);
    let prefix: String = text.chars().take(index).collect();
    Point::new(
        origin.x + text_width(ui, &prefix) + 0.5,
        input.bounds().center().y,
    )
}

#[test]
fn dragging_selects() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("héllo 世界").clear_button(false));
    let from = point_before_char(&ui, &input, "héllo 世界", 1);
    let to = point_before_char(&ui, &input, "héllo 世界", 7);
    press(&ui, from);
    move_to(&ui, to);
    assert_eq!(selection_of(&input).as_deref(), Some("éllo 世"));
    release(&ui, to);
    move_to(&ui, from);
    assert_eq!(
        selection_of(&input).as_deref(),
        Some("éllo 世"),
        "released: no more dragging"
    );
}

#[test]
fn dragging_backwards_selects_too() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("abc世界").clear_button(false));
    let from = point_before_char(&ui, &input, "abc世界", 5);
    let to = point_before_char(&ui, &input, "abc世界", 2);
    press(&ui, from);
    move_to(&ui, to);
    release(&ui, to);
    assert_eq!(selection_of(&input).as_deref(), Some("c世界"));
    assert_eq!(cursor_of(&input), 2, "the cursor follows the pointer");
}

#[test]
fn dragging_past_the_end_scrolls_and_selects_to_the_end() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text(LONG).clear_button(false));
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Home);
    let b = input.bounds();
    press(&ui, Point::new(b.x + 6.0, b.center().y));
    move_to(&ui, Point::new(b.right() + 400.0, b.center().y));
    move_to(&ui, Point::new(b.right() + 800.0, b.center().y));
    release(&ui, Point::new(b.right() + 800.0, b.center().y));
    assert!(scroll_of(&input) > 0.0, "scrolled along");
    assert_eq!(cursor_of(&input), LONG.len());
}

#[test]
fn double_click_selects_a_word() {
    let ui = Ui::new();
    let (input, _) = single_input(
        &ui,
        Input::with_text("héllo wörld 世界").clear_button(false),
    );
    let at = point_before_char(&ui, &input, "héllo wörld 世界", 8);
    click(&ui, at);
    click(&ui, at);
    assert_eq!(selection_of(&input).as_deref(), Some("wörld"));
}

#[test]
fn double_click_on_a_password_selects_it_all() {
    let ui = Ui::new();
    let (input, _) = single_input(
        &ui,
        Input::with_text("my pass")
            .password(true)
            .clear_button(false),
    );
    let b = input.bounds();
    let at = Point::new(b.x + 12.0, b.center().y);
    click(&ui, at);
    click(&ui, at);
    assert_eq!(
        selection_of(&input).as_deref(),
        Some("my pass"),
        "no word hints"
    );
}

#[test]
fn selection_is_drawn_behind_and_over_the_text() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("héllo").clear_button(false));
    ui.set_focus(Some(input.id()));
    input.edit(|i: &mut Input| i.set_selection(0.."hé".len()));
    let accent = ui.theme().accent();
    let mut recorder = FillRecorder::default();
    ui.paint(&mut recorder);
    let highlight: Vec<Rect> = recorder
        .fills
        .iter()
        .filter(|(_, c)| *c == accent)
        .map(|(r, _)| *r)
        .collect();
    assert_eq!(highlight.len(), 1);
    let (origin, _) = drawn(&ui, "héllo");
    assert!((highlight[0].x - origin.x).abs() < 0.5);
    assert!((highlight[0].width - text_width(&ui, "hé")).abs() < 0.5);

    let mut clips = ClipRecorder::default();
    ui.paint(&mut clips);
    let draws = clips.texts.iter().filter(|(t, _, _)| t == "héllo").count();
    assert_eq!(draws, 2, "once normally, once in the selection's color");
}

// ---- Input: submit ----

#[test]
fn enter_submits_the_text() {
    let ui = Ui::new();
    let submitted = Rc::new(RefCell::new(Vec::new()));
    let log = submitted.clone();
    let (input, changes) = single_input(
        &ui,
        Input::with_text("diego")
            .on_submit(move |input, _| log.borrow_mut().push(input.text().to_string())),
    );
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Enter);
    key(&ui, Key::Character('!'));
    key(&ui, Key::Enter);
    assert_eq!(submitted.borrow().as_slice(), &["diego", "diego!"]);
    assert_eq!(changes.get(), 1, "submitting is not a change");
    assert_eq!(input_text(&input), "diego!", "Enter types nothing");
}

#[test]
fn enter_without_a_submit_callback_changes_nothing() {
    let ui = Ui::new();
    let (input, changes) = single_input(&ui, Input::with_text("x"));
    ui.set_focus(Some(input.id()));
    key(&ui, Key::Enter);
    assert_eq!(input_text(&input), "x");
    assert_eq!(changes.get(), 0);
}

#[test]
fn shift_click_extends_the_selection() {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    let text = "héllo wörld 世界";
    let (input, _) = single_input(&ui, Input::with_text(text).clear_button(false));
    let first = point_before_char(&ui, &input, text, 1);
    let second = point_before_char(&ui, &input, text, 9);
    click(&ui, first);
    ui.dispatch(Event::ModifiersChanged(Modifiers::SHIFT));
    assert_eq!(ui.modifiers(), Modifiers::SHIFT);
    click(&ui, second);
    assert_eq!(selection_of(&input).as_deref(), Some("éllo wör"));

    // Shift released: a plain click drops the selection again.
    ui.dispatch(Event::ModifiersChanged(Modifiers::NONE));
    let third = point_before_char(&ui, &input, text, 3);
    clock.advance(std::time::Duration::from_millis(450)); // not a double click
    click(&ui, third);
    assert_eq!(selection_of(&input), None);
    assert_eq!(cursor_of(&input), "hél".len());
}

// ---- Undo ----

/// Appends to a string; undo trims it back.
struct Append(String);

impl UndoCommand<String> for Append {
    fn undo(&self, text: &mut String) {
        text.truncate(text.len() - self.0.len());
    }
    fn redo(&self, text: &mut String) {
        text.push_str(&self.0);
    }
    fn merge(&mut self, next: &Self) -> bool {
        // Merge while the run stays short.
        let merges = self.0.len() + next.0.len() <= 3;
        if merges {
            self.0.push_str(&next.0);
        }
        merges
    }
    fn text(&self) -> String {
        format!("append {}", self.0)
    }
}

fn append(stack: &mut UndoStack<Append>, text: &mut String, piece: &str) {
    text.push_str(piece);
    stack.push(Append(piece.to_string()));
}

#[test]
fn undo_stack_undoes_and_redoes() {
    let mut text = String::new();
    let mut stack = UndoStack::new(0);
    append(&mut stack, &mut text, "ab");
    stack.seal();
    append(&mut stack, &mut text, "cd");
    assert_eq!(stack.undo_text().as_deref(), Some("append cd"));
    assert!(stack.undo(&mut text));
    assert_eq!(text, "ab");
    assert_eq!(stack.redo_text().as_deref(), Some("append cd"));
    assert!(stack.undo(&mut text));
    assert_eq!(text, "");
    assert!(!stack.undo(&mut text), "nothing left");
    assert!(stack.redo(&mut text));
    assert!(stack.redo(&mut text));
    assert_eq!(text, "abcd");
    assert!(!stack.redo(&mut text));
}

#[test]
fn undo_stack_merges_until_sealed() {
    let mut text = String::new();
    let mut stack = UndoStack::new(0);
    append(&mut stack, &mut text, "a");
    append(&mut stack, &mut text, "b");
    append(&mut stack, &mut text, "c");
    append(&mut stack, &mut text, "d"); // the run is full: a new step
    assert_eq!(stack.len(), 2);
    stack.seal();
    append(&mut stack, &mut text, "e"); // sealed: no merge into "d"
    assert_eq!(stack.len(), 3);
    stack.undo(&mut text);
    stack.undo(&mut text);
    assert_eq!(text, "abc");
}

#[test]
fn pushing_drops_the_redo_history() {
    let mut text = String::new();
    let mut stack = UndoStack::new(0);
    append(&mut stack, &mut text, "ab");
    stack.seal();
    append(&mut stack, &mut text, "cd");
    stack.undo(&mut text);
    append(&mut stack, &mut text, "x");
    assert!(!stack.can_redo());
    assert_eq!(text, "abx");
    stack.undo(&mut text);
    assert_eq!(text, "ab", "\"x\" did not merge into an undone step");
}

#[test]
fn undo_stack_keeps_its_limit() {
    let mut text = String::new();
    let mut stack = UndoStack::new(2);
    for piece in ["aaa", "bbb", "ccc"] {
        append(&mut stack, &mut text, piece);
    }
    assert_eq!(stack.len(), 2);
    while stack.undo(&mut text) {}
    assert_eq!(text, "aaa", "the oldest step was dropped");
    stack.set_limit(1);
    assert_eq!(stack.len(), 1);
    assert_eq!(UndoStack::<Append>::default().limit(), 100);
}

fn undo_input(ui: &Ui, text: &str) -> (TypedWidgetHandle<Input>, Rc<Cell<u32>>) {
    let (input, changes) = single_input(
        ui,
        Input::with_text(text).key_bindings(TextKeyBindings::for_platform(KeyPlatform::Linux)),
    );
    ui.set_focus(Some(input.id()));
    (input, changes)
}

fn type_text(ui: &Ui, text: &str) {
    for c in text.chars() {
        press_with(ui, Key::Character(c), Modifiers::NONE);
    }
}

fn undo_key(ui: &Ui) {
    press_with(ui, Key::Character('z'), Modifiers::CTRL);
}

fn redo_key(ui: &Ui) {
    press_with(ui, Key::Character('y'), Modifiers::CTRL);
}

#[test]
fn a_run_of_typing_undoes_at_once() {
    let ui = Ui::new();
    let (input, changes) = undo_input(&ui, "");
    type_text(&ui, "héllo 世界🎉");
    undo_key(&ui);
    assert_eq!(input_text(&input), "");
    assert_eq!(cursor_of(&input), 0);
    redo_key(&ui);
    assert_eq!(input_text(&input), "héllo 世界🎉");
    assert_eq!(
        cursor_of(&input),
        "héllo 世界🎉".len(),
        "cursor back after it"
    );
    assert_eq!(
        changes.get(),
        "héllo 世界🎉".chars().count() as u32 + 2,
        "undo and redo are changes"
    );
}

#[test]
fn moving_the_cursor_starts_a_new_undo_step() {
    let ui = Ui::new();
    let (input, _) = undo_input(&ui, "");
    type_text(&ui, "ab");
    press_with(&ui, Key::Left, Modifiers::NONE);
    press_with(&ui, Key::Right, Modifiers::NONE);
    type_text(&ui, "cd");
    undo_key(&ui);
    assert_eq!(input_text(&input), "ab");
    undo_key(&ui);
    assert_eq!(input_text(&input), "");
}

#[test]
fn backspaces_and_deletes_undo_as_runs() {
    let ui = Ui::new();
    let (input, _) = undo_input(&ui, "a世界🎉b");
    for _ in 0..3 {
        press_with(&ui, Key::Left, Modifiers::NONE);
    }
    // Cursor before 界: two backspaces left, then two deletes right.
    press_with(&ui, Key::Backspace, Modifiers::NONE);
    press_with(&ui, Key::Backspace, Modifiers::NONE);
    assert_eq!(input_text(&input), "界🎉b");
    undo_key(&ui);
    assert_eq!(input_text(&input), "a世界🎉b", "both backspaces at once");
    assert_eq!(cursor_of(&input), "a世".len());

    press_with(&ui, Key::Delete, Modifiers::NONE);
    press_with(&ui, Key::Delete, Modifiers::NONE);
    assert_eq!(input_text(&input), "a世b");
    undo_key(&ui);
    assert_eq!(input_text(&input), "a世界🎉b");
}

#[test]
fn undo_restores_a_replaced_selection() {
    let ui = Ui::new();
    let (input, _) = undo_input(&ui, "héllo wörld");
    input.edit(|i: &mut Input| i.set_selection("héllo ".len().."héllo wörld".len()));
    type_text(&ui, "世界");
    assert_eq!(input_text(&input), "héllo 世界");
    undo_key(&ui);
    assert_eq!(input_text(&input), "héllo wörld");
    assert_eq!(
        selection_of(&input).as_deref(),
        Some("wörld"),
        "selected again"
    );
}

#[test]
fn paste_cut_clear_and_word_deletes_are_their_own_steps() {
    let ui = Ui::new();
    let (input, _) = undo_input(&ui, "");
    type_text(&ui, "one");
    ui.clipboard().set_text(" two");
    press_with(&ui, Key::Character('v'), Modifiers::CTRL);
    type_text(&ui, "!");
    press_with(&ui, Key::Backspace, Modifiers::CTRL);
    assert_eq!(input_text(&input), "one two");
    undo_key(&ui);
    assert_eq!(input_text(&input), "one two!");
    undo_key(&ui);
    assert_eq!(input_text(&input), "one two");
    undo_key(&ui);
    assert_eq!(input_text(&input), "one");

    let clear = input_button(&ui, &input, InputButtonKind::Clear).expect("clear");
    click(&ui, clear.center());
    assert_eq!(input_text(&input), "");
    undo_key(&ui);
    assert_eq!(input_text(&input), "one", "clearing can be undone");
}

#[test]
fn ctrl_shift_z_redoes_and_macos_uses_command() {
    let ui = Ui::new();
    let (input, _) = undo_input(&ui, "");
    type_text(&ui, "x");
    undo_key(&ui);
    let ctrl_shift = Modifiers {
        shift: true,
        ..Modifiers::CTRL
    };
    press_with(&ui, Key::Character('Z'), ctrl_shift);
    assert_eq!(input_text(&input), "x");

    let ui = Ui::new();
    let input = input_with_keys(&ui, "", KeyPlatform::MacOS);
    type_text(&ui, "mac");
    press_with(&ui, Key::Character('z'), Modifiers::META);
    assert_eq!(input_text(&input), "");
    let cmd_shift = Modifiers {
        shift: true,
        ..Modifiers::META
    };
    press_with(&ui, Key::Character('z'), cmd_shift);
    assert_eq!(input_text(&input), "mac");
}

#[test]
fn new_edits_drop_the_redo_steps() {
    let ui = Ui::new();
    let (input, _) = undo_input(&ui, "");
    type_text(&ui, "ab");
    undo_key(&ui);
    type_text(&ui, "c");
    redo_key(&ui);
    assert_eq!(input_text(&input), "c");
    assert!(!input.with(|i: &Input| i.can_redo()));
}

#[test]
fn set_text_starts_a_new_history_and_readonly_cannot_undo() {
    let ui = Ui::new();
    let (input, _) = undo_input(&ui, "");
    type_text(&ui, "typed");
    input.edit(|i: &mut Input| i.set_text("from code"));
    assert!(!input.with(|i: &Input| i.can_undo()));
    undo_key(&ui);
    assert_eq!(input_text(&input), "from code");

    type_text(&ui, "!");
    input.edit(|i: &mut Input| i.set_readonly(true));
    assert!(!input.with(|i: &Input| i.can_undo()));
    undo_key(&ui);
    assert_eq!(input_text(&input), "from code!");
}

#[test]
fn undo_from_code_and_limits() {
    let mut input = Input::new();
    assert!(!input.undo());
    input.set_undo_limit(5);
    assert_eq!(input.undo_limit(), 5);
    assert_eq!(Input::new().undo_limit(), 100);
    input.clear_undo_history();
    assert!(!input.can_undo());
}

#[test]
fn on_change_sees_the_cached_validation() {
    let ui = Ui::new();
    let runs = Rc::new(Cell::new(0));
    let counted = runs.clone();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    ui.set_size(Size::new(300.0, 120.0));
    let root = ui.set_root(Column::new().padding(10.0));
    let input = ui
        .add_child(
            &root,
            Input::new()
                .validator(move |text| {
                    counted.set(counted.get() + 1);
                    text.len() <= 2
                })
                .validation_mode(ValidationMode::Notify)
                .on_change(move |input, _| {
                    log.borrow_mut()
                        .push((input.text().to_string(), input.is_valid()))
                }),
        )
        .cast::<Input>()
        .expect("input");
    ui.layout();
    ui.set_focus(Some(input.id()));
    for c in "abc".chars() {
        press_with(&ui, Key::Character(c), Modifiers::NONE);
    }
    press_with(&ui, Key::Backspace, Modifiers::NONE);
    assert_eq!(
        seen.borrow().as_slice(),
        &[
            ("a".to_string(), true),
            ("ab".to_string(), true),
            ("abc".to_string(), false),
            ("ab".to_string(), true),
        ]
    );
    let before = runs.get();
    for _ in 0..3 {
        assert!(input.with(|i: &Input| i.is_valid()));
        drawn_texts(&ui);
    }
    assert_eq!(runs.get(), before, "is_valid and painting reuse the result");

    input.edit(|i: &mut Input| i.set_text("long"));
    assert!(
        !input.with(|i: &Input| i.is_valid()),
        "set_text revalidates"
    );
    input.edit(|i: &mut Input| i.set_validator(|_| true));
    assert!(
        input.with(|i: &Input| i.is_valid()),
        "so does a new validator"
    );
}

// ---- SpinBox ----

/// A spin box (with an input after it, to move the focus to) and the
/// values its callback reported.
fn spin_box(ui: &Ui, spin: SpinBox) -> (TypedWidgetHandle<SpinBox>, Rc<RefCell<Vec<i64>>>) {
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let spin = ui
        .add_child(
            &root,
            spin.on_change(move |value, _| log.borrow_mut().push(value)),
        )
        .cast::<SpinBox>()
        .expect("spin box");
    ui.add_child(&root, Input::new());
    ui.layout();
    (spin, seen)
}

fn spin_rects(ui: &Ui, spin: &TypedWidgetHandle<SpinBox>) -> (Rect, Rect, Rect) {
    ui.theme().spinbox_rects(spin.bounds())
}

fn spin_value(spin: &TypedWidgetHandle<SpinBox>) -> i64 {
    spin.with(|s: &SpinBox| s.current_value())
}

fn spin_text(spin: &TypedWidgetHandle<SpinBox>) -> String {
    spin.with(|s: &SpinBox| s.text().to_string())
}

fn type_into(ui: &Ui, text: &str) {
    for c in text.chars() {
        press_with(ui, Key::Character(c), Modifiers::NONE);
    }
}

fn select_all_text(ui: &Ui) {
    press_with(ui, Key::Home, Modifiers::NONE);
    press_with(ui, Key::End, Modifiers::SHIFT);
}

#[test]
fn spin_box_buttons_step_and_stop_at_the_ends() {
    let ui = Ui::new();
    let (spin, seen) = spin_box(&ui, SpinBox::new().range(0, 12).value(2).step(5));
    let (field, up, down) = spin_rects(&ui, &spin);
    assert!(
        field.right() <= up.x && up.bottom() <= down.y,
        "+ above −, right of the text"
    );

    click(&ui, up.center());
    click(&ui, up.center());
    click(&ui, up.center());
    assert_eq!(spin_value(&spin), 12, "clamped to the maximum");
    assert_eq!(spin_text(&spin), "12");
    click(&ui, down.center());
    assert_eq!(
        seen.borrow().as_slice(),
        &[7, 12, 7],
        "no callback without a change"
    );
    assert_eq!(
        ui.focused(),
        Some(spin.id()),
        "the buttons focus the spin box"
    );
}

#[test]
fn spin_box_typing_commits_on_enter_and_clamps() {
    let ui = Ui::new();
    let (spin, seen) = spin_box(&ui, SpinBox::new().range(-50, 50));
    let (field, ..) = spin_rects(&ui, &spin);
    click(&ui, field.center());
    select_all_text(&ui);
    type_into(&ui, "4a2-");
    assert_eq!(spin_text(&spin), "42", "only digits");
    assert_eq!(spin_value(&spin), 0, "not committed yet");
    press_with(&ui, Key::Enter, Modifiers::NONE);
    assert_eq!(spin_value(&spin), 42);

    select_all_text(&ui);
    type_into(&ui, "-99");
    press_with(&ui, Key::Enter, Modifiers::NONE);
    assert_eq!(
        spin_value(&spin),
        -50,
        "a minus is allowed below zero; clamped"
    );
    assert_eq!(spin_text(&spin), "-50");
    assert_eq!(seen.borrow().as_slice(), &[42, -50]);
}

#[test]
fn spin_box_rejects_a_minus_when_the_range_is_positive() {
    let ui = Ui::new();
    let (spin, _) = spin_box(&ui, SpinBox::new().range(0, 10));
    let (field, ..) = spin_rects(&ui, &spin);
    click(&ui, field.center());
    press_with(&ui, Key::Home, Modifiers::NONE);
    type_into(&ui, "-");
    assert_eq!(spin_text(&spin), "0");
}

#[test]
fn spin_box_commits_when_it_loses_focus() {
    let ui = Ui::new();
    let (spin, seen) = spin_box(&ui, SpinBox::new());
    let (field, ..) = spin_rects(&ui, &spin);
    click(&ui, field.center());
    select_all_text(&ui);
    type_into(&ui, "77");
    press_with(&ui, Key::Tab, Modifiers::NONE);
    assert_ne!(ui.focused(), Some(spin.id()));
    assert_eq!(spin_value(&spin), 77);
    assert_eq!(seen.borrow().as_slice(), &[77]);
}

#[test]
fn spin_box_text_that_is_not_a_number_goes_back_to_the_value() {
    let ui = Ui::new();
    let (spin, seen) = spin_box(&ui, SpinBox::new().range(-5, 5).value(3));
    let (field, ..) = spin_rects(&ui, &spin);
    click(&ui, field.center());
    select_all_text(&ui);
    type_into(&ui, "-");
    press_with(&ui, Key::Enter, Modifiers::NONE);
    assert_eq!(spin_text(&spin), "3");
    select_all_text(&ui);
    press_with(&ui, Key::Backspace, Modifiers::NONE);
    ui.set_focus(None);
    assert_eq!(spin_text(&spin), "3");
    assert!(seen.borrow().is_empty());
}

#[test]
fn spin_box_keys_and_wheel_step() {
    let ui = Ui::new();
    let (spin, _) = spin_box(&ui, SpinBox::new().range(0, 1000).value(500).step(2));
    let (field, ..) = spin_rects(&ui, &spin);
    click(&ui, field.center());
    press_with(&ui, Key::Up, Modifiers::NONE);
    assert_eq!(spin_value(&spin), 502);
    press_with(&ui, Key::Down, Modifiers::NONE);
    press_with(&ui, Key::Down, Modifiers::NONE);
    assert_eq!(spin_value(&spin), 498);
    press_with(&ui, Key::PageUp, Modifiers::NONE);
    assert_eq!(spin_value(&spin), 518, "ten steps");

    // Typed text is committed before stepping.
    select_all_text(&ui);
    type_into(&ui, "100");
    press_with(&ui, Key::Up, Modifiers::NONE);
    assert_eq!(spin_value(&spin), 102);

    ui.dispatch(Event::MouseWheel {
        position: field.center(),
        delta_x: 0.0,
        delta_y: -1.0,
    });
    assert_eq!(spin_value(&spin), 100);
}

#[test]
fn spin_box_buttons_repeat_while_held() {
    let ui = Ui::new();
    let (spin, _) = spin_box(&ui, SpinBox::new());
    let (_, up, _) = spin_rects(&ui, &spin);
    ui.dispatch(Event::CursorMoved {
        position: up.center(),
    });
    ui.dispatch(Event::MouseDown {
        position: up.center(),
        button: MouseButton::Left,
    });
    assert_eq!(spin_value(&spin), 1);
    let start = std::time::Instant::now();
    ui.process_auto_repeat(start + std::time::Duration::from_millis(200));
    assert_eq!(spin_value(&spin), 1, "waits before repeating");
    ui.process_auto_repeat(start + std::time::Duration::from_millis(600));
    ui.process_auto_repeat(start + std::time::Duration::from_millis(800));
    assert_eq!(spin_value(&spin), 3);
    release(&ui, up.center());
    ui.process_auto_repeat(start + std::time::Duration::from_millis(1500));
    assert_eq!(spin_value(&spin), 3, "stops when released");
}

#[test]
fn spin_box_set_value_and_range_from_code() {
    let mut spin = SpinBox::new().range(10, -10).value(99).step(0);
    assert_eq!((spin.minimum(), spin.maximum()), (-10, 10), "swapped");
    assert_eq!(spin.current_value(), 10);
    assert_eq!(spin.current_step(), 1, "at least 1");
    assert!(spin.set_value(-3));
    assert!(!spin.set_value(-3));
    assert_eq!(spin.text(), "-3");
    spin.set_range(0, 5);
    assert_eq!(spin.current_value(), 0);
}

#[test]
fn losing_focus_sends_focus_out() {
    struct FocusOutCounter(Rc<Cell<u32>>);
    impl Widget for FocusOutCounter {
        fn measure(&mut self, _ctx: &mut MeasureCtx, _available: Size) -> Size {
            Size::new(20.0, 20.0)
        }
        fn event(&mut self, _ctx: &mut EventCtx, event: &Event) -> bool {
            if matches!(event, Event::FocusOut) {
                self.0.set(self.0.get() + 1);
            }
            false
        }
        fn focusable(&self) -> bool {
            true
        }
        impl_widget_any!();
    }
    let ui = Ui::new();
    ui.set_size(Size::new(200.0, 100.0));
    let count = Rc::new(Cell::new(0));
    let root = ui.set_root(Row::new());
    let first = ui.add_child(&root, FocusOutCounter(count.clone()));
    let second = ui.add_child(&root, Input::new());
    ui.layout();
    ui.set_focus(Some(first.id()));
    ui.set_focus(Some(first.id()));
    assert_eq!(count.get(), 0);
    click(&ui, second.bounds().center());
    assert_eq!(count.get(), 1);
}

// ---- StatusBar ----

#[test]
fn appear_types_the_text_in_by_characters() {
    let effect = AppearEffect::new(ms(250));
    let text = "שלום 世界";
    assert_eq!(effect.apply(text, ms(0)), "");
    assert_eq!(effect.apply(text, ms(260)), "ש");
    assert_eq!(effect.apply(text, ms(1300)), "שלום ");
    assert!(!effect.is_done(text, ms(1300)));
    assert!(effect.is_done(text, ms(7 * 250)));
    assert_eq!(effect.interval(), ms(250));
    assert_eq!(
        AppearEffect::new(ms(1)).interval(),
        ms(16),
        "at most ~60 frames a second"
    );
}

#[test]
fn spinner_turns_while_the_text_types_in() {
    let effect = SpinnerEffect::new(ms(100));
    assert_eq!(effect.apply("日本", ms(0)), " /");
    assert_eq!(effect.apply("日本", ms(110)), " |");
    assert_eq!(effect.apply("日本", ms(260)), "日 \\");
    assert_eq!(effect.apply("日本", ms(310)), "日 -");
    assert_eq!(effect.apply("日本", ms(410)), "日 /");
    assert!(effect.is_done("日本", ms(500)));
    assert_eq!(effect.interval(), ms(100));
}

#[test]
fn pulse_fills_with_stars_then_reveals() {
    let effect = PulseEffect::new(ms(100));
    let frames: Vec<String> = (0..6)
        .map(|step| effect.apply("añb", ms(step * 100 + 10)))
        .collect();
    assert_eq!(frames, ["*", "**", "***", "a**", "añ*", "añb"]);
    assert!(!effect.is_done("añb", ms(510)));
    assert!(effect.is_done("añb", ms(600)));
    assert_eq!(effect.apply("", ms(0)), "");
}

fn status_bar(ui: &Ui, bar: StatusBar) -> TypedWidgetHandle<StatusBar> {
    ui.set_size(Size::new(600.0, 100.0));
    let root = ui.set_root(Column::new().padding(0.0).margin(0.0));
    let bar = ui
        .add_child(&root, bar)
        .cast::<StatusBar>()
        .expect("status bar");
    ui.layout();
    bar
}

#[test]
fn status_bar_draws_its_visible_sections_in_order() {
    let ui = Ui::new();
    let mut bar = StatusBar::new();
    bar.add_section("status", "Ready");
    bar.add_section("line", "Line 1");
    bar.add_section("mode", "INS");
    let bar = status_bar(&ui, bar);
    assert_eq!(drawn_texts(&ui), ["Ready", "Line 1", "INS"]);

    bar.edit(|b: &mut StatusBar| {
        b.add_section("line", "Line 2");
        b.section_mut("mode").expect("mode").hide();
    });
    assert_eq!(drawn_texts(&ui), ["Ready", "Line 2"], "same id: replaced");

    bar.edit(|b: &mut StatusBar| {
        b.remove_section("status");
        b.section_mut("mode").expect("mode").show();
    });
    assert_eq!(drawn_texts(&ui), ["Line 2", "INS"]);
    assert_eq!(
        bar.with(|b: &StatusBar| b
            .sections()
            .iter()
            .map(|s| s.id().to_string())
            .collect::<Vec<_>>()),
        ["line", "mode"]
    );
    bar.edit(|b: &mut StatusBar| b.clear());
    assert!(drawn_texts(&ui).is_empty());
}

#[test]
fn status_bar_sections_sit_left_to_right_within_the_bar() {
    let ui = Ui::new();
    let mut bar = StatusBar::new();
    bar.add_section("a", "First");
    bar.add_section("b", "Second");
    let bar = status_bar(&ui, bar);
    let bounds = bar.bounds();
    assert!(
        bounds.height > 0.0 && bounds.width == 600.0,
        "full width: {bounds:?}"
    );
    let mut recorder = TextRecorder::default();
    ui.paint(&mut recorder);
    let origins = recorder.origins;
    assert_eq!(origins.len(), 2);
    assert!(origins[0].x >= bounds.x && origins[0].x < origins[1].x);
    assert!(
        origins
            .iter()
            .all(|p| p.y >= bounds.y && p.y < bounds.bottom())
    );
}

#[test]
fn status_bar_effects_animate_through_auto_repeat() {
    let ui = Ui::new();
    let mut bar = StatusBar::new();
    bar.add_section("status", "Ready");
    bar.add_section("progress", "Connecting...").appear(ms(250));
    status_bar(&ui, bar);
    let start = std::time::Instant::now();
    // Effects start at the first tick after they are set.
    ui.process_auto_repeat(start);
    assert_eq!(drawn_texts(&ui), ["Ready", ""]);

    let next = ui.process_auto_repeat(start + ms(560));
    assert_eq!(drawn_texts(&ui), ["Ready", "Co"]);
    assert!(next.is_some(), "more frames to come");
    assert!(ui.take_dirty(), "asks for a repaint");

    let next = ui.process_auto_repeat(start + ms(60_000));
    assert_eq!(drawn_texts(&ui), ["Ready", "Connecting..."]);
    assert!(next.is_none(), "done: no more frames");
    let _ = ui.take_dirty();
    assert_eq!(ui.process_auto_repeat(start + ms(61_000)), None);
    assert!(!ui.take_dirty(), "nothing to repaint once done");
}

#[test]
fn hidden_sections_do_not_animate() {
    let ui = Ui::new();
    let mut bar = StatusBar::new();
    bar.add_section("work", "Processing")
        .spinner(ms(100))
        .hide();
    status_bar(&ui, bar);
    assert_eq!(ui.process_auto_repeat(std::time::Instant::now()), None);
    assert!(drawn_texts(&ui).is_empty());
}

// ---- Clock ----

#[test]
fn ui_time_comes_from_its_clock() {
    let ui = Ui::new();
    let start = ui.now();
    let clock = Rc::new(ManualClock::starting_at(start + ms(3_600_000)));
    ui.set_clock(clock.clone());
    assert_eq!(ui.now(), start + ms(3_600_000));
    clock.advance(ms(5));
    assert_eq!(ui.now(), start + ms(3_600_005));
    clock.set(start);
    assert_eq!(ui.now(), start + ms(3_600_005), "a clock never goes back");
}

#[test]
fn timers_start_from_the_ui_clock() {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    let fired = Rc::new(Cell::new(0));
    let count = fired.clone();
    ui.start_timer(ms(100), false, move |_| count.set(count.get() + 1));
    assert_eq!(ui.next_timer_due(), Some(ui.now() + ms(100)));
    clock.advance(ms(99));
    ui.process_timers(ui.now());
    assert_eq!(fired.get(), 0);
    clock.advance(ms(1));
    ui.process_timers(ui.now());
    assert_eq!(fired.get(), 1);
}

#[test]
fn double_clicks_are_timed_by_the_ui_clock() {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    let (input, _) = single_input(&ui, Input::with_text("hello world"));
    let at = point_before_char(&ui, &input, "hello world", 2);

    click(&ui, at);
    clock.advance(ms(100));
    click(&ui, at);
    assert_eq!(
        selection_of(&input).as_deref(),
        Some("hello"),
        "double click"
    );

    clock.advance(ms(1000));
    click(&ui, at);
    clock.advance(ms(500));
    click(&ui, at);
    assert_eq!(selection_of(&input), None, "too slow: two single clicks");
}

#[test]
fn held_buttons_repeat_by_the_ui_clock() {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    let (spin, _) = spin_box(&ui, SpinBox::new());
    let (_, up, _) = spin_rects(&ui, &spin);
    ui.dispatch(Event::CursorMoved {
        position: up.center(),
    });
    ui.dispatch(Event::MouseDown {
        position: up.center(),
        button: MouseButton::Left,
    });
    clock.advance(ms(600));
    ui.process_auto_repeat(ui.now());
    assert_eq!(
        spin_value(&spin),
        2,
        "pressed, then one repeat after the delay"
    );
}

#[test]
fn listview_with_every_item_visible_has_no_scroll_bar_in_a_theme_with_shorter_rows() {
    // The rows are the theme's height, which a list only learns at layout:
    // a list whose items all fit must not scroll, whatever the row height.
    let ui = Ui::new();
    ui.set_theme(Rc::new(Windows95Theme::light()));
    let items = 5;
    let row = ui.theme().list_item_height();
    ui.set_size(Size::new(200.0, row * items as f32 + 4.0));
    let root = ui.set_root(Column::new().padding(0.0).spacing(0.0));
    let list = ui
        .add_child(
            &root,
            ListView::new((0..items).map(|i| format!("Item {i}"))),
        )
        .cast::<ListView>()
        .expect("list");
    ui.layout();
    assert!(
        !list.with(|l: &ListView| l.scrolls()),
        "every row fits: no bar"
    );
}

#[test]
fn listview_minimum_covers_its_scroll_bar_and_width() {
    // Windows 95's bar has two buttons and a thumb of twice its thickness:
    // the list's least height is the whole bar, and its least width is its
    // own floor.
    let ui = Ui::new();
    ui.set_theme(Rc::new(Windows95Theme::light()));
    let theme = ui.theme();
    let thickness = theme.scrollbar_thickness();
    let _root = ui.set_root(ListView::new((0..3).map(|i| format!("Item {i}"))));
    ui.layout();
    let min = ui.min_size();
    assert!(
        min.height >= 4.0 * thickness,
        "the bar's two buttons and a thumb: {} >= {}",
        min.height,
        4.0 * thickness
    );
    assert!(min.height >= theme.list_item_height());
    assert!(min.width >= 160.0, "the list's floor is its minimum width");
}

#[test]
fn an_input_built_disabled_starts_disabled_and_can_be_enabled() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("x").enabled(false));
    let handle = input.handle();
    assert!(!handle.is_enabled());
    handle.set_enabled(true);
    assert!(handle.is_enabled());
}

#[test]
fn an_input_is_enabled_unless_built_disabled() {
    let ui = Ui::new();
    let (input, _) = single_input(&ui, Input::with_text("x"));
    assert!(input.handle().is_enabled());
}

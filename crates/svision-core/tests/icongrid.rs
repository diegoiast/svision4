// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The icon grid's layout: items in columns, the icon sizes, and the room a
//! scroll bar takes. Sizes come from the grid and the theme, not fixed numbers.

use std::rc::Rc;

use svision_core::prelude::*;
use svision_core::{IconGrid, Item, ItemModel, StandardItemModel, WidgetHandle};

fn items(count: usize) -> Rc<StandardItemModel> {
    Rc::new(StandardItemModel::new(
        (0..count).map(|i| Item::new(format!("Item {i}"))),
    ))
}

/// A window of `size` with a grid of `model` as its only widget.
fn window(size: Size, model: Rc<dyn ItemModel>) -> (Ui, WidgetHandle) {
    let ui = Ui::new();
    ui.set_size(size);
    let grid = ui.set_root(IconGrid::new(model));
    ui.layout();
    (ui, grid)
}

/// The grid behind `grid`, read.
fn read<R>(grid: &WidgetHandle, f: impl FnOnce(&IconGrid) -> R) -> R {
    grid.cast::<IconGrid>()
        .expect("an icon grid")
        .with(|grid: &IconGrid| f(grid))
}

#[test]
fn items_fill_the_columns_of_the_width_then_wrap_to_the_next_row() {
    let (_ui, grid) = window(Size::new(600.0, 600.0), items(10));
    let cell = read(&grid, |grid| grid.cell_size());
    let columns = (600.0 / cell.width).floor() as usize;
    assert_eq!(read(&grid, |grid| grid.columns()), columns);

    let first = read(&grid, |grid| grid.cell_rect(0)).unwrap();
    let next_column = read(&grid, |grid| grid.cell_rect(1)).unwrap();
    assert_eq!(first.x, 0.0);
    assert_eq!(
        next_column.x, cell.width,
        "the next item is in the next column"
    );
    assert_eq!(next_column.y, 0.0);

    let next_row = read(&grid, |grid| grid.cell_rect(columns)).unwrap();
    assert_eq!(
        next_row.x, 0.0,
        "the item after the last column starts a row"
    );
    assert_eq!(next_row.y, cell.height);
}

#[test]
fn an_empty_model_has_no_cells() {
    let (_ui, grid) = window(Size::new(300.0, 300.0), items(0));
    assert_eq!(read(&grid, |grid| grid.cell_rect(0)), None);
}

#[test]
fn an_item_past_the_end_has_no_cell() {
    let (_ui, grid) = window(Size::new(300.0, 300.0), items(3));
    assert!(read(&grid, |grid| grid.cell_rect(2)).is_some());
    assert_eq!(read(&grid, |grid| grid.cell_rect(3)), None);
}

#[test]
fn a_scroll_bar_takes_a_column_only_when_the_rows_need_one() {
    let (ui, grid) = window(Size::new(100.0, 100.0), items(6));
    let thickness = ui.theme().scrollbar_thickness();
    let cell = read(&grid, |grid| grid.cell_size());

    // Three columns, and two rows that fit: no bar, so all three columns.
    ui.set_size(Size::new(cell.width * 3.0, cell.height * 2.5));
    ui.layout();
    assert_eq!(
        read(&grid, |grid| grid.columns()),
        3,
        "no bar: the full width"
    );

    // Only one row and a half fits: a bar shows, and takes a column's room.
    ui.set_size(Size::new(cell.width * 3.0, cell.height * 1.5));
    ui.layout();
    let expected = ((cell.width * 3.0 - thickness) / cell.width).floor() as usize;
    assert_eq!(
        read(&grid, |grid| grid.columns()),
        expected,
        "the bar's room is taken"
    );
    assert!(expected < 3, "the bar costs a column here");
}

#[test]
fn an_icon_is_drawn_at_the_nearest_standard_size_unless_scaled() {
    let (_ui, grid) = window(Size::new(300.0, 300.0), items(1));
    grid.cast::<IconGrid>()
        .unwrap()
        .edit(|grid: &mut IconGrid| {
            grid.set_icon_size(40);
        });
    assert_eq!(
        read(&grid, |grid| grid.display_icon_size()),
        32,
        "the tie goes down"
    );
    grid.cast::<IconGrid>()
        .unwrap()
        .edit(|grid: &mut IconGrid| {
            grid.set_icon_size(60);
        });
    assert_eq!(read(&grid, |grid| grid.display_icon_size()), 64);
    grid.cast::<IconGrid>()
        .unwrap()
        .edit(|grid: &mut IconGrid| {
            grid.set_scale_icons(true);
            grid.set_icon_size(60);
        });
    assert_eq!(
        read(&grid, |grid| grid.display_icon_size()),
        60,
        "scaled: exactly"
    );
}

#[test]
fn a_model_that_changes_is_laid_out_again() {
    let model = Rc::new(StandardItemModel::new([Item::new("one")]));
    let (ui, grid) = window(Size::new(300.0, 300.0), model.clone());
    assert!(read(&grid, |grid| grid.cell_rect(0)).is_some());
    assert_eq!(read(&grid, |grid| grid.cell_rect(1)), None);
    model.push(Item::new("two"));
    ui.layout();
    assert!(
        read(&grid, |grid| grid.cell_rect(1)).is_some(),
        "the new item has a cell"
    );
}

/// Counts the labels a paint draws.
#[derive(Default)]
struct Labels {
    drawn: Vec<String>,
}

impl Painter for Labels {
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

impl TextRasterizer for Labels {
    fn draw_text(&mut self, text: &str, _origin: Point, _font: &FontSpec, _color: Color) {
        self.drawn.push(text.to_string());
    }
}

#[test]
fn every_visible_item_gets_its_label_painted() {
    let (ui, _grid) = window(Size::new(600.0, 1000.0), items(6));
    let mut labels = Labels::default();
    ui.paint(&mut labels);
    let mut drawn = labels.drawn.clone();
    drawn.sort();
    let mut expected: Vec<String> = (0..6).map(|i| format!("Item {i}")).collect();
    expected.sort();
    assert_eq!(drawn, expected, "all six fit, so all six are painted");
}

use std::{cell::RefCell, time::Duration as StdDuration};

use svision_core::{ManualClock, Widget};

/// A grid of `count` items, each with a tooltip, on a clock the test moves,
/// focused, in a window of `size`. Its selection changes are recorded.
fn selecting(
    size: Size,
    count: usize,
) -> (
    Ui,
    WidgetHandle,
    Rc<ManualClock>,
    Rc<RefCell<Vec<Vec<usize>>>>,
) {
    let model =
        Rc::new(StandardItemModel::new((0..count).map(|i| {
            Item::new(format!("Item {i}")).tooltip(format!("tip {i}"))
        })));
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    ui.set_size(size);
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let sink = recorded.clone();
    let grid = ui.set_root(IconGrid::new(model).on_selection_changed(move |indices| {
        sink.borrow_mut().push(indices.iter().copied().collect());
    }));
    ui.layout();
    ui.set_focus(Some(grid.id()));
    (ui, grid, clock, recorded)
}

/// The window point at the centre of item `index`.
fn centre(grid: &WidgetHandle, index: usize) -> Point {
    let rect = read(grid, |grid| grid.cell_rect(index)).expect("an item");
    Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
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

fn selected(grid: &WidgetHandle) -> Vec<usize> {
    read(grid, |grid| {
        grid.selection().indices().iter().copied().collect()
    })
}

fn key(ui: &Ui, key: Key, shift: bool) {
    ui.dispatch(Event::KeyDown {
        key,
        modifiers: Modifiers {
            shift,
            ..Modifiers::NONE
        },
    });
}

#[test]
fn a_click_selects_one_item_and_reports_it() {
    let (ui, grid, _clock, recorded) = selecting(Size::new(600.0, 600.0), 6);
    press(&ui, centre(&grid, 2));
    assert_eq!(selected(&grid), [2]);
    assert_eq!(recorded.borrow().last().unwrap(), &[2]);
}

#[test]
fn ctrl_adds_and_removes_and_shift_takes_the_range_from_the_anchor() {
    let (ui, grid, _clock, _recorded) = selecting(Size::new(600.0, 600.0), 6);
    press(&ui, centre(&grid, 1));
    with_modifiers(&ui, true, false);
    press(&ui, centre(&grid, 4));
    assert_eq!(selected(&grid), [1, 4]);
    press(&ui, centre(&grid, 4));
    assert_eq!(selected(&grid), [1], "Ctrl on a selected item removes it");

    with_modifiers(&ui, false, false);
    press(&ui, centre(&grid, 0));
    with_modifiers(&ui, false, true);
    press(&ui, centre(&grid, 3));
    assert_eq!(
        selected(&grid),
        [0, 1, 2, 3],
        "Shift takes the range from the anchor"
    );
}

#[test]
fn a_drag_on_empty_space_is_a_rubber_band_over_its_column() {
    // Four items in two columns, and room below them: the press is empty.
    let (ui, grid, _clock, _recorded) = selecting(Size::new(600.0, 1000.0), 4);
    let cell = read(&grid, |grid| grid.cell_size());
    // Two and a half cells wide: two columns.
    ui.set_size(Size::new(cell.width * 2.5, 1000.0));
    ui.layout();
    assert_eq!(read(&grid, |grid| grid.columns()), 2);
    let start = Point::new(cell.width * 0.5, 900.0);
    ui.dispatch(Event::MouseDown {
        position: start,
        button: MouseButton::Left,
    });
    ui.dispatch(Event::CursorMoved {
        position: Point::new(cell.width * 0.5, cell.height * 0.5),
    });
    assert_eq!(selected(&grid), [0, 2], "the first column's items");
    ui.dispatch(Event::MouseUp {
        position: Point::new(cell.width * 0.5, cell.height * 0.5),
        button: MouseButton::Left,
    });
    ui.dispatch(Event::CursorMoved {
        position: Point::new(cell.width * 1.5, 5.0),
    });
    assert_eq!(selected(&grid), [0, 2], "the band ended with the release");
}

#[test]
fn the_keyboard_moves_the_cursor_and_shift_extends_the_selection() {
    let (ui, grid, _clock, _recorded) = selecting(Size::new(600.0, 600.0), 6);
    key(&ui, Key::Right, false);
    assert_eq!(
        selected(&grid),
        [0],
        "the first arrow reaches the first item"
    );
    key(&ui, Key::Right, false);
    assert_eq!(selected(&grid), [1]);
    key(&ui, Key::Right, true);
    assert_eq!(selected(&grid), [1, 2], "Shift extends from the anchor");
    key(&ui, Key::End, false);
    assert_eq!(selected(&grid), [5]);
    key(&ui, Key::Home, false);
    assert_eq!(selected(&grid), [0]);
}

#[test]
fn ctrl_a_selects_everything() {
    let (ui, grid, _clock, _recorded) = selecting(Size::new(600.0, 600.0), 5);
    ui.dispatch(Event::ModifiersChanged(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    }));
    ui.dispatch(Event::KeyDown {
        key: Key::Character('a'),
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    });
    assert_eq!(selected(&grid), [0, 1, 2, 3, 4]);
}

#[test]
fn enter_and_a_double_click_activate_the_item() {
    let activated = Rc::new(RefCell::new(Vec::new()));
    let model = Rc::new(StandardItemModel::new(
        (0..4).map(|i| Item::new(format!("Item {i}"))),
    ));
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    ui.set_size(Size::new(600.0, 600.0));
    let sink = activated.clone();
    let grid = ui.set_root(IconGrid::new(model).on_item_activated(move |index| {
        sink.borrow_mut().push(index);
    }));
    ui.layout();
    ui.set_focus(Some(grid.id()));

    press(&ui, centre(&grid, 1));
    clock.advance(StdDuration::from_millis(100));
    press(&ui, centre(&grid, 1));
    assert_eq!(
        *activated.borrow(),
        [1],
        "two quick clicks on one item activate it"
    );

    clock.advance(StdDuration::from_secs(2));
    press(&ui, centre(&grid, 1));
    assert_eq!(
        *activated.borrow(),
        [1],
        "a slow second click is a new first click"
    );

    key(&ui, Key::Enter, false);
    assert_eq!(
        *activated.borrow(),
        [1, 1],
        "Enter activates the cursor's item"
    );
}

#[test]
fn the_hovered_item_shows_its_tooltip() {
    let (ui, grid, _clock, _recorded) = selecting(Size::new(600.0, 600.0), 4);
    assert_eq!(read(&grid, |grid| grid.tooltip()), None);
    ui.dispatch(Event::CursorMoved {
        position: centre(&grid, 3),
    });
    assert_eq!(
        read(&grid, |grid| grid.tooltip()),
        Some("tip 3".to_string())
    );
}

#[test]
fn a_grid_that_is_the_root_measures_its_labels_itself() {
    // No parent measures a root: the grid's cells still fit the longest label.
    let longest = "A label that is much wider than an icon";
    let model = Rc::new(StandardItemModel::new([Item::new(longest)]));
    let ui = Ui::new();
    ui.set_size(Size::new(900.0, 300.0));
    let grid = ui.set_root(IconGrid::new(model));
    ui.layout();
    let font = FontSpec::new(ui.theme().font_size());
    let text = ui.measure_text(longest, &font);
    // A label wider than the theme's limit is cut short, so the cell fits the
    // label as drawn: the whole label, or the limit.
    let drawn = text
        .width
        .min(ui.theme().icon_grid_metrics().max_label_width);
    let cell = read(&grid, |grid| grid.cell_size());
    assert!(
        cell.width >= drawn,
        "a cell ({}) is at least the label as drawn ({})",
        cell.width,
        drawn
    );
}

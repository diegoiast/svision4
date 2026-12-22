// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The table view: its rows come from a model, its header sorts them, and its
//! selection follows its rows through a sort.

use std::{cell::RefCell, rc::Rc};

use svision_core::prelude::*;
use svision_core::{SortMode, SortOrder, StandardTableModel, TableModel, TableView};

const COLUMN: f32 = 100.0;

fn people() -> Rc<StandardTableModel> {
    Rc::new(StandardTableModel::new(
        ["Name", "Size"],
        [["b", "2"], ["a", "10"], ["c", "1"]],
    ))
}

/// A table in a window, with two fixed columns and the focus.
fn table_with(
    model: Rc<dyn TableModel>,
    configure: impl FnOnce(TableView) -> TableView,
) -> (Ui, TypedWidgetHandle<TableView>) {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let root = ui.set_root(Column::new());
    let view = configure(
        TableView::new(model)
            .column_width(0, COLUMN)
            .column_width(1, COLUMN),
    );
    let table = ui.add_child(&root, view).cast::<TableView>().unwrap();
    ui.layout();
    ui.set_focus(Some(table.id()));
    (ui, table)
}

fn key(ui: &Ui, key: Key) {
    ui.dispatch(Event::KeyDown {
        key,
        modifiers: Modifiers::NONE,
    });
}

/// A click on the header of `column`.
fn click_header(ui: &Ui, table: &TypedWidgetHandle<TableView>, column: usize) {
    let bounds = table.bounds();
    let header = ui.theme().list_item_height();
    let position = Point::new(
        bounds.x + column as f32 * COLUMN + COLUMN * 0.5,
        bounds.y + header * 0.5,
    );
    ui.dispatch(Event::MouseDown {
        position,
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position,
        button: MouseButton::Left,
    });
}

/// The model row under the cursor after moving down `steps` times from none.
fn row_after_down(ui: &Ui, table: &TypedWidgetHandle<TableView>, steps: usize) -> Option<usize> {
    for _ in 0..steps {
        key(ui, Key::Down);
    }
    table.with(|t: &TableView| t.selected_row())
}

#[test]
fn the_keys_move_over_the_model_rows_and_enter_activates_one() {
    let activated = Rc::new(RefCell::new(None));
    let sink = activated.clone();
    let (ui, table) = table_with(people(), |view| {
        view.on_activate(move |row| *sink.borrow_mut() = Some(row))
    });
    assert_eq!(table.with(|t: &TableView| t.row_count()), 3);
    assert_eq!(row_after_down(&ui, &table, 1), Some(0));
    key(&ui, Key::End);
    assert_eq!(table.with(|t: &TableView| t.selected_row()), Some(2));
    key(&ui, Key::Enter);
    assert_eq!(*activated.borrow(), Some(2));
}

#[test]
fn a_header_click_sorts_ascending_then_descending() {
    let (ui, table) = table_with(people(), |view| view);
    click_header(&ui, &table, 0);
    assert_eq!(
        table.with(|t: &TableView| t.sort()),
        Some((0, SortOrder::Ascending))
    );
    // Names a, b, c: the model rows 1, 0, 2.
    assert_eq!(row_after_down(&ui, &table, 1), Some(1));

    click_header(&ui, &table, 0);
    assert_eq!(
        table.with(|t: &TableView| t.sort()),
        Some((0, SortOrder::Descending))
    );
    // Names c, b, a: the first row is model row 2.
    key(&ui, Key::Home);
    assert_eq!(table.with(|t: &TableView| t.selected_row()), Some(2));
}

#[test]
fn numbers_sort_by_value_not_as_text() {
    let (ui, table) = table_with(people(), |view| view);
    click_header(&ui, &table, 1);
    // Sizes 1, 2, 10: the model rows 2, 0, 1 ("10" is not before "2").
    assert_eq!(row_after_down(&ui, &table, 1), Some(2));
    assert_eq!(row_after_down(&ui, &table, 1), Some(0));
    assert_eq!(row_after_down(&ui, &table, 1), Some(1));
}

#[test]
fn the_selection_follows_its_row_through_a_sort() {
    let (ui, table) = table_with(people(), |view| view);
    table.edit(|t: &mut TableView| t.set_selected_row(Some(0)));
    click_header(&ui, &table, 0);
    assert_eq!(table.with(|t: &TableView| t.selected_row()), Some(0));
}

#[test]
fn external_sorting_only_reports_the_header_click() {
    let clicked = Rc::new(RefCell::new(None));
    let sink = clicked.clone();
    let (ui, table) = table_with(people(), |view| {
        view.sort_mode(SortMode::External)
            .on_sort(move |column, order| *sink.borrow_mut() = Some((column, order)))
    });
    click_header(&ui, &table, 0);
    assert_eq!(*clicked.borrow(), Some((0, SortOrder::Ascending)));
    // The model was not reordered: the first row is still model row 0.
    assert_eq!(row_after_down(&ui, &table, 1), Some(0));
}

#[test]
fn refresh_shows_rows_the_model_gained_and_drops_a_selection_it_lost() {
    let model = people();
    let (ui, table) = table_with(model.clone(), |view| view);
    table.edit(|t: &mut TableView| t.set_selected_row(Some(2)));

    model.push_row(["d", "5"]);
    table.edit(|t: &mut TableView| t.refresh());
    assert_eq!(table.with(|t: &TableView| t.row_count()), 4);
    assert_eq!(table.with(|t: &TableView| t.selected_row()), Some(2));

    model.remove_row(2);
    model.remove_row(2);
    table.edit(|t: &mut TableView| t.refresh());
    assert_eq!(table.with(|t: &TableView| t.row_count()), 2);
    assert_eq!(table.with(|t: &TableView| t.selected_row()), None);
    let _ = ui;
}

/// The point on the header at `x`, half way down the header row.
fn header_point(ui: &Ui, table: &TypedWidgetHandle<TableView>, x: f32) -> Point {
    let bounds = table.bounds();
    Point::new(bounds.x + x, bounds.y + ui.theme().list_item_height() * 0.5)
}

#[test]
fn dragging_a_header_divider_resizes_its_column() {
    let (ui, table) = table_with(people(), |view| view);
    let at = header_point(&ui, &table, COLUMN);
    ui.dispatch(Event::MouseDown {
        position: at,
        button: MouseButton::Left,
    });
    let moved = header_point(&ui, &table, COLUMN + 60.0);
    ui.dispatch(Event::CursorMoved { position: moved });
    ui.dispatch(Event::MouseUp {
        position: moved,
        button: MouseButton::Left,
    });
    let widths = table.with(|t: &TableView| t.column_widths().to_vec());
    assert!(
        (widths[0] - (COLUMN + 60.0)).abs() < 0.5,
        "widths: {widths:?}"
    );
    assert!((widths[1] - COLUMN).abs() < 0.5, "the other column is kept");
    // A divider press is not a header click: nothing was sorted.
    assert_eq!(table.with(|t: &TableView| t.sort()), None);
}

#[test]
fn a_column_cannot_be_dragged_below_the_theme_minimum() {
    let (ui, table) = table_with(people(), |view| view);
    let minimum = ui.theme().table_metrics().min_column_width;
    ui.dispatch(Event::MouseDown {
        position: header_point(&ui, &table, COLUMN),
        button: MouseButton::Left,
    });
    ui.dispatch(Event::CursorMoved {
        position: header_point(&ui, &table, -500.0),
    });
    ui.dispatch(Event::MouseUp {
        position: header_point(&ui, &table, -500.0),
        button: MouseButton::Left,
    });
    let widths = table.with(|t: &TableView| t.column_widths().to_vec());
    assert!((widths[0] - minimum).abs() < 0.5, "widths: {widths:?}");
}

#[test]
fn the_pointer_shows_a_resize_cursor_over_a_divider() {
    let (ui, table) = table_with(people(), |view| view);
    ui.dispatch(Event::CursorMoved {
        position: header_point(&ui, &table, COLUMN),
    });
    assert_eq!(ui.cursor_shape(), CursorShape::EwResize);
    ui.dispatch(Event::CursorMoved {
        position: header_point(&ui, &table, COLUMN * 0.5),
    });
    assert_eq!(ui.cursor_shape(), CursorShape::Default);
}

/// A press and release at `position`.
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

/// Drags the divider at `from` to `to` (both on the header row).
fn drag_divider(ui: &Ui, table: &TypedWidgetHandle<TableView>, from: f32, to: f32) {
    ui.dispatch(Event::MouseDown {
        position: header_point(ui, table, from),
        button: MouseButton::Left,
    });
    ui.dispatch(Event::CursorMoved {
        position: header_point(ui, table, to),
    });
    ui.dispatch(Event::MouseUp {
        position: header_point(ui, table, to),
        button: MouseButton::Left,
    });
}

/// The width a column fits its content to: its header (with room for the
/// arrow) or its widest cell, plus the insets; never below the minimum.
fn fitted(ui: &Ui, header: &str, cells: &[&str]) -> f32 {
    let theme = ui.theme();
    let metrics = theme.table_metrics();
    let font = FontSpec::new(theme.font_size());
    let measure = |text: &str| ui.measure_text(text, &font).width;
    let widest = cells
        .iter()
        .map(|cell| measure(cell))
        .fold(measure(header) + metrics.arrow_room, f32::max);
    (widest + 2.0 * metrics.cell_inset).max(metrics.min_column_width)
}

#[test]
fn a_double_click_on_a_divider_fits_its_column_to_its_content() {
    let (ui, table) = table_with(people(), |view| view);
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    drag_divider(&ui, &table, COLUMN, COLUMN + 200.0);
    let divider = header_point(&ui, &table, COLUMN + 200.0);
    click(&ui, divider);
    clock.advance(std::time::Duration::from_millis(100));
    click(&ui, divider);

    let width = table.with(|t: &TableView| t.column_widths()[0]);
    let expected = fitted(&ui, "Name", &["b", "a", "c"]);
    assert!(
        (width - expected).abs() < 0.5,
        "width {width}, fitted {expected}"
    );
    assert!(width < COLUMN + 200.0, "the wide column came back in");
}

#[test]
fn two_slow_presses_on_a_divider_are_not_a_double_click() {
    let (ui, table) = table_with(people(), |view| view);
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    drag_divider(&ui, &table, COLUMN, COLUMN + 200.0);
    let divider = header_point(&ui, &table, COLUMN + 200.0);
    click(&ui, divider);
    clock.advance(std::time::Duration::from_secs(5));
    click(&ui, divider);

    let width = table.with(|t: &TableView| t.column_widths()[0]);
    assert!((width - (COLUMN + 200.0)).abs() < 0.5, "width {width}");
}

// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A table: rows of text under column headers, read from a
//! [`TableModel`]. The rows are the model's; the view keeps the selection,
//! the sort and the scroll, and reads only the cells it draws.
//!
//! A header click sorts by that column, ascending first, then descending.
//! In [`SortMode::View`] the view sorts the rows itself; in
//! [`SortMode::External`] it only shows the arrow and calls `on_sort`, and the
//! program (a database query, say) reorders the model and calls
//! [`TableView::refresh`]. The selection follows its rows through a sort.

use std::{
    cmp::Ordering,
    collections::{BTreeSet, HashMap},
    rc::Rc,
};

use crate::table_model::{SortOrder, TableModel};
use crate::theme::{FrameKind, Icon, TableCellSpec, TableHeaderSpec, TableMetrics, TableRowSpec};
use crate::{CursorCtx, CursorShape};
use crate::{
    Event, FontSpec, Image, Instant, Key, MouseButton, Point, Rect, Scroller, Selection, Size,
    SizePolicy, SizePolicy2D, impl_widget_any,
    widget::{ArrangeCtx, EventCtx, MeasureCtx, PaintCtx, Widget},
};

/// How a header click sorts the rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortMode {
    /// The view sorts its rows (the default).
    #[default]
    View,
    /// The view shows the arrow and calls `on_sort`; the program reorders
    /// the model and calls [`TableView::refresh`].
    External,
}

/// A column being resized: the pointer's x and the width when the drag began.
#[derive(Clone, Copy, Debug)]
struct ColumnDrag {
    column: usize,
    start_x: f32,
    start_width: f32,
}

type SelectionHandler = Box<dyn FnMut(Option<usize>)>;
type ActivateHandler = Box<dyn FnMut(usize)>;
type SortHandler = Box<dyn FnMut(usize, SortOrder)>;

pub struct TableView {
    model: Rc<dyn TableModel>,
    /// The model's rows in display order: `order[display] == model row`.
    order: Vec<usize>,
    sort: Option<(usize, SortOrder)>,
    sort_mode: SortMode,
    show_header: bool,
    /// Widths the program set; `None` fits the column to its content.
    fixed_widths: Vec<Option<f32>>,
    /// The widths in use, from the last measure.
    widths: Vec<f32>,
    /// The selected rows, by display position. Its cursor is the row the
    /// keys move.
    selection: Selection,
    multi: bool,
    alternating: bool,
    /// The theme's [`list_item_height`](crate::Theme::list_item_height).
    item_height: f32,
    on_selection_changed: Option<SelectionHandler>,
    on_activate: Option<ActivateHandler>,
    on_sort: Option<SortHandler>,
    scroller: Scroller,
    /// The divider being dragged, while the mouse is held on it.
    drag: Option<ColumnDrag>,
    /// The last press on a header divider, to tell a double click.
    last_divider_click: Option<(usize, Instant)>,
    /// The last press on a row, to tell a double click.
    last_row_click: Option<(usize, Instant)>,
    /// The icons the cells show, by name, loaded at `icon_size`.
    icons: HashMap<String, Image>,
    icon_size: u16,
}

impl TableView {
    /// A table showing `model`, with its header shown and no sort.
    pub fn new(model: Rc<dyn TableModel>) -> Self {
        let mut table = Self {
            model,
            order: Vec::new(),
            sort: None,
            sort_mode: SortMode::View,
            show_header: true,
            fixed_widths: Vec::new(),
            widths: Vec::new(),
            selection: Selection::new(),
            multi: false,
            alternating: false,
            // The theme's, from the first measure or arrange.
            item_height: 0.0,
            on_selection_changed: None,
            on_activate: None,
            on_sort: None,
            scroller: Scroller::new(),
            drag: None,
            last_divider_click: None,
            last_row_click: None,
            icons: HashMap::new(),
            icon_size: 0,
        };
        table.refresh();
        table
    }

    /// Shows the header row, or not.
    pub fn header(mut self, shown: bool) -> Self {
        self.show_header = shown;
        self
    }

    /// Lets several rows be selected: Ctrl toggles a row, Shift selects the
    /// rows from the last one chosen, and Ctrl+A selects all.
    pub fn multi_select(mut self, enabled: bool) -> Self {
        self.multi = enabled;
        self
    }

    /// Shades every other row.
    pub fn alternating(mut self, enabled: bool) -> Self {
        self.alternating = enabled;
        self
    }

    /// Fixes column `column` to `width` logical pixels; other columns fit
    /// their content.
    pub fn column_width(mut self, column: usize, width: f32) -> Self {
        self.set_column_width(column, width);
        self
    }

    /// Fixes column `column` to `width`, or (with `None`) fits it again.
    pub fn set_column_width(&mut self, column: usize, width: impl Into<Option<f32>>) {
        if self.fixed_widths.len() <= column {
            self.fixed_widths.resize(column + 1, None);
        }
        self.fixed_widths[column] = width.into();
    }

    /// How a header click sorts: see [`SortMode`].
    pub fn sort_mode(mut self, mode: SortMode) -> Self {
        self.sort_mode = mode;
        self
    }

    /// Sorts by `column` in `order` at the start.
    pub fn sorted(mut self, column: usize, order: SortOrder) -> Self {
        self.sort = Some((column, order));
        self.refresh();
        self
    }

    /// Calls `callback` with the model row of the cursor when the selection
    /// changes by the user; `None` when nothing is selected.
    pub fn on_selection_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(Option<usize>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
        self
    }

    /// Calls `callback` with the model row when the user activates a row
    /// (Enter).
    pub fn on_activate<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize) + 'static,
    {
        self.on_activate = Some(Box::new(callback));
        self
    }

    /// Calls `callback` with the column and order of a header click. In
    /// [`SortMode::External`] this is how the program learns to reorder.
    pub fn on_sort<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize, SortOrder) + 'static,
    {
        self.on_sort = Some(Box::new(callback));
        self
    }

    /// Shows another model. The selection is kept by row index, as in
    /// [`refresh`](Self::refresh).
    pub fn set_model(&mut self, model: Rc<dyn TableModel>) {
        self.model = model;
        self.refresh();
    }

    /// Call this after the model changed, so the rows, the sort and the
    /// selection follow. The selection is kept by row index: a row added or
    /// removed before the selected one moves the selection onto another row,
    /// and a selected row past the end is dropped.
    pub fn refresh(&mut self) {
        let rows = self.selected_rows();
        let cursor = self.selected_row();
        self.order = self.sorted_order();
        self.selection = self.selection_for(&rows, cursor);
    }

    /// The number of rows the model has.
    pub fn row_count(&self) -> usize {
        self.order.len()
    }

    /// The sorted column and its order, if the table is sorted.
    pub fn sort(&self) -> Option<(usize, SortOrder)> {
        self.sort
    }

    /// Sorts by `column` in `order`, as a header click would, without calling
    /// `on_sort`.
    pub fn set_sort(&mut self, column: usize, order: SortOrder) {
        self.sort = Some((column, order));
        self.refresh();
    }

    /// The model row of the cursor: the row the keys move.
    pub fn selected_row(&self) -> Option<usize> {
        self.selection
            .cursor()
            .and_then(|display| self.order.get(display).copied())
    }

    /// Every selected model row, in order.
    pub fn selected_rows(&self) -> BTreeSet<usize> {
        self.selection
            .indices()
            .iter()
            .filter_map(|&display| self.order.get(display).copied())
            .collect()
    }

    /// Selects only `row` (a model row), or nothing; no `on_selection_changed`.
    pub fn set_selected_row(&mut self, row: Option<usize>) {
        let display = row.and_then(|row| self.order.iter().position(|&model| model == row));
        let mut selection = Selection::new();
        if let Some(display) = display {
            selection.select_only(display);
        }
        self.selection = selection;
    }

    /// The widths of the columns in use, as drawn.
    pub fn column_widths(&self) -> &[f32] {
        &self.widths
    }

    /// The header divider under `position` (the right edge of its column),
    /// within `grip` pixels; `None` off the header.
    fn divider_at(&self, position: Point, grip: f32) -> Option<usize> {
        if !self.show_header {
            return None;
        }
        let viewport = self.scroller.viewport();
        let header_top = viewport.y - self.header_height();
        if position.y < header_top || position.y >= viewport.y {
            return None;
        }
        let mut right = viewport.x - self.scroller.offset().x;
        for (column, width) in self.widths.iter().enumerate() {
            right += width;
            if (position.x - right).abs() <= grip {
                return Some(column);
            }
        }
        None
    }

    /// Gives `column` `width` (fixed from now on), and resizes the content.
    fn resize_column(&mut self, ctx: &mut EventCtx, column: usize, width: f32) {
        self.set_column_width(column, Some(width));
        if let Some(current) = self.widths.get_mut(column) {
            *current = width;
        }
        self.scroller
            .set_content_size(Size::new(self.total_width(), self.content_height()));
        ctx.invalidate();
    }

    /// The width of the table's content: the sum of its columns.
    fn total_width(&self) -> f32 {
        self.widths.iter().sum()
    }

    /// The left edge of `column` in the content.
    fn column_x(&self, column: usize) -> f32 {
        self.widths.iter().take(column).sum()
    }

    fn content_height(&self) -> f32 {
        self.order.len() as f32 * self.item_height
    }

    fn header_height(&self) -> f32 {
        if self.show_header {
            self.item_height
        } else {
            0.0
        }
    }

    /// The model's rows in display order: the model's own order, or sorted by
    /// the view.
    fn sorted_order(&self) -> Vec<usize> {
        let rows = self.model.row_count();
        let mut order: Vec<usize> = (0..rows).collect();
        if let (SortMode::View, Some((column, sort))) = (self.sort_mode, self.sort) {
            let keys: Vec<String> = (0..rows).map(|row| self.model.cell(row, column)).collect();
            order.sort_by(|&a, &b| {
                let ordering = compare_cells(&keys[a], &keys[b]);
                match sort {
                    SortOrder::Ascending => ordering,
                    SortOrder::Descending => ordering.reverse(),
                }
            });
        }
        order
    }

    /// The selection of the rows `rows` (model rows) and cursor `cursor`, in
    /// the current display order; rows the model no longer has are dropped.
    fn selection_for(&self, rows: &BTreeSet<usize>, cursor: Option<usize>) -> Selection {
        let position: HashMap<usize, usize> = self
            .order
            .iter()
            .enumerate()
            .map(|(display, &row)| (row, display))
            .collect();
        let selected = rows
            .iter()
            .filter_map(|row| position.get(row).copied())
            .collect();
        let cursor = cursor.and_then(|row| position.get(&row).copied());
        Selection::restore(selected, cursor)
    }

    /// The display row under `position`, in the rows.
    fn row_at(&self, position: Point) -> Option<usize> {
        if self.item_height <= 0.0 {
            return None;
        }
        let viewport = self.scroller.viewport();
        if position.y < viewport.y || position.y >= viewport.bottom() {
            return None;
        }
        let offset = self.scroller.offset();
        let display = ((position.y - viewport.y + offset.y) / self.item_height).floor() as usize;
        (display < self.order.len()).then_some(display)
    }

    /// The column whose header is under `position`.
    fn header_column_at(&self, position: Point) -> Option<usize> {
        if !self.show_header {
            return None;
        }
        let viewport = self.scroller.viewport();
        let header_top = viewport.y - self.header_height();
        if position.y < header_top || position.y >= viewport.y {
            return None;
        }
        if position.x < viewport.x || position.x >= viewport.right() {
            return None;
        }
        let x = position.x - viewport.x + self.scroller.offset().x;
        let mut left = 0.0;
        for (column, width) in self.widths.iter().enumerate() {
            if x < left + width {
                return Some(column);
            }
            left += width;
        }
        None
    }

    fn scroll_to_row(&mut self, display: usize) {
        let item = Rect::new(
            0.0,
            display as f32 * self.item_height,
            0.0,
            self.item_height,
        );
        self.scroller.scroll_into_view(item);
    }

    /// How many rows a page holds.
    fn page(&self) -> usize {
        if self.item_height <= 0.0 {
            return 1;
        }
        (self.scroller.viewport().height / self.item_height).max(1.0) as usize
    }

    /// Changes the selection with `change`; if it moved, reports the cursor.
    fn change(&mut self, ctx: &mut EventCtx, change: impl FnOnce(&mut Selection)) {
        let before = (self.selection.indices().clone(), self.selection.cursor());
        change(&mut self.selection);
        if before == (self.selection.indices().clone(), self.selection.cursor()) {
            return;
        }
        let row = self.selected_row();
        if let Some(callback) = self.on_selection_changed.as_mut() {
            callback(row);
        }
        ctx.invalidate();
    }

    /// A header click: sorts by `column`, ascending unless it was already
    /// ascending.
    fn click_header(&mut self, ctx: &mut EventCtx, column: usize) {
        let order = match self.sort {
            Some((sorted, SortOrder::Ascending)) if sorted == column => SortOrder::Descending,
            _ => SortOrder::Ascending,
        };
        self.sort = Some((column, order));
        self.refresh();
        if let Some(callback) = self.on_sort.as_mut() {
            callback(column, order);
        }
        ctx.invalidate();
    }

    /// Fits each column to its header and its first rows, unless the program
    /// fixed it.
    fn fit_widths(&mut self, ctx: &mut MeasureCtx) {
        let theme = ctx.theme();
        self.item_height = theme.list_item_height();
        let metrics = theme.table_metrics();
        let font = FontSpec::new(theme.font_size());
        let measure = |text: &str| ctx.measure_text(text, &font).width;
        let widths: Vec<f32> = (0..self.model.column_count())
            .map(|column| match self.fixed_widths.get(column) {
                Some(Some(width)) => *width,
                _ => self.fitted_width(&measure, column, &metrics),
            })
            .collect();
        self.widths = widths;
    }

    /// The width `column` fits its header and its first rows to, by
    /// `measure` (the width of a text).
    fn fitted_width(
        &self,
        measure: &dyn Fn(&str) -> f32,
        column: usize,
        metrics: &TableMetrics,
    ) -> f32 {
        let mut widest = if self.show_header {
            measure(&self.model.header(column)) + metrics.arrow_room
        } else {
            0.0
        };
        for &row in self.order.iter().take(metrics.fit_sample_rows) {
            let room = if self.model.icon(row, column).is_some() {
                metrics.icon_size + metrics.icon_gap
            } else {
                0.0
            };
            widest = widest.max(measure(&self.model.cell(row, column)) + room);
        }
        (widest + 2.0 * metrics.cell_inset).max(metrics.min_column_width)
    }

    /// Fits `column` to its content again: a double click on its divider.
    fn fit_column(&mut self, ctx: &mut EventCtx, column: usize) {
        let theme = ctx.theme();
        let metrics = theme.table_metrics();
        let font = FontSpec::new(theme.font_size());
        let ui = ctx.ui();
        let measure = |text: &str| ui.measure_text(text, &font).width;
        let width = self.fitted_width(&measure, column, &metrics);
        self.set_column_width(column, None::<f32>);
        if let Some(current) = self.widths.get_mut(column) {
            *current = width;
        }
        self.scroller
            .set_content_size(Size::new(self.total_width(), self.content_height()));
        ctx.invalidate();
    }

    /// The cells of one row or header at `origin_x` (the content's left edge
    /// in the window), one per column.
    /// Loads the icons the cells show, by name, at `size`: once per name.
    fn load_icons(&mut self, lookup: &dyn Fn(&str, u16) -> Option<Image>, size: u16) {
        if self.icon_size != size {
            self.icons.clear();
            self.icon_size = size;
        }
        for &row in &self.order {
            for column in 0..self.model.column_count() {
                let Some(name) = self.model.icon(row, column) else {
                    continue;
                };
                if self.icons.contains_key(&name) {
                    continue;
                }
                if let Some(image) = lookup(&name, size) {
                    self.icons.insert(name, image);
                }
            }
        }
    }

    /// The loaded icon of the cell at `row` and `column`, if it has one.
    fn cell_icon(&self, row: usize, column: usize) -> Option<&Image> {
        let name = self.model.icon(row, column)?;
        self.icons.get(&name)
    }

    fn cell_specs<'a>(
        &self,
        origin_x: f32,
        texts: &'a [String],
        icons: &[Option<&'a Image>],
        icon_size: f32,
    ) -> Vec<TableCellSpec<'a>> {
        texts
            .iter()
            .enumerate()
            .map(|(column, text)| TableCellSpec {
                x: origin_x + self.column_x(column),
                width: self.widths.get(column).copied().unwrap_or(0.0),
                text: text.as_str(),
                icon: icons.get(column).copied().flatten().map(|image| Icon {
                    image,
                    size: icon_size,
                }),
            })
            .collect()
    }
}

/// Orders two cells: numbers by value, anything else as text.
fn compare_cells(a: &str, b: &str) -> Ordering {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => a.cmp(b),
    }
}

impl Widget for TableView {
    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let icon_size = ctx.theme().table_metrics().icon_size.round() as u16;
        self.load_icons(&|name, size| ctx.ui.icon(name, size), icon_size);
        self.fit_widths(ctx);
        let theme = ctx.theme();
        let thickness = theme.scrollbar_thickness();
        Size::new(
            theme.table_metrics().min_width.max(thickness),
            self.header_height() + self.item_height.max(thickness),
        )
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        self.fit_widths(ctx);
        let metrics = ctx.theme().table_metrics();
        let header = self.header_height();
        let width = if available.width.is_finite() {
            available.width
        } else {
            self.total_width().max(metrics.min_width)
        };
        let height = if available.height.is_finite() {
            available.height
        } else {
            header + metrics.default_rows * self.item_height
        };
        Size::new(
            width.max(metrics.min_width),
            height.max(header + self.item_height),
        )
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        let theme = ctx.theme();
        let icon_size = theme.table_metrics().icon_size.round() as u16;
        self.load_icons(&|name, size| ctx.icon(name, size), icon_size);
        self.item_height = theme.list_item_height();
        self.scroller
            .set_scrollbar_thickness(theme.scrollbar_thickness());
        self.scroller
            .set_line_step(theme.table_metrics().wheel_step);
        self.scroller
            .set_content_size(Size::new(self.total_width(), self.content_height()));
        // The header sits above the rows, which the scroller lays out below it.
        let header = self.header_height();
        self.scroller.arrange(Rect::new(
            bounds.x,
            bounds.y + header,
            bounds.width,
            (bounds.height - header).max(0.0),
        ));
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Expanding)
    }

    fn focusable(&self) -> bool {
        true
    }

    /// The horizontal resize cursor over a header divider, and while one is
    /// dragged.
    fn cursor_shape(&self, ctx: &CursorCtx) -> Option<CursorShape> {
        let grip = ctx.theme.table_metrics().divider_grip;
        if self.drag.is_some() || self.divider_at(ctx.position, grip).is_some() {
            Some(CursorShape::EwResize)
        } else {
            None
        }
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let bounds = ctx.bounds;
        let is_focused = ctx.state.focused && ctx.state.window_active;
        theme.draw_list_background(&mut *ctx.rasterizer, bounds, is_focused);

        // Inside the frame, its corners rounded as the frame's.
        let (inside, radius) = theme.frame_inside(bounds, FrameKind::Normal);
        ctx.rasterizer.push_round_clip(inside, radius);

        let viewport = self.scroller.viewport();
        let offset = self.scroller.offset();
        let font = FontSpec::new(theme.font_size());
        let icon_size = theme.table_metrics().icon_size;
        let columns = self.model.column_count();

        let header = self.header_height();
        if header > 0.0 {
            let titles: Vec<String> = (0..columns).map(|c| self.model.header(c)).collect();
            let cells = self.cell_specs(viewport.x - offset.x, &titles, &[], icon_size);
            let header_rect = Rect::new(viewport.x, viewport.y - header, viewport.width, header);
            ctx.rasterizer.push_clip(header_rect);
            theme.draw_table_header(
                &mut *ctx.rasterizer,
                header_rect,
                &TableHeaderSpec {
                    font: font.clone(),
                    cells: &cells,
                    sort: self.sort,
                },
            );
            ctx.rasterizer.pop_clip();
        }

        ctx.rasterizer.push_clip(viewport);
        let item = self.item_height;
        let first = (offset.y / item).floor().max(0.0) as usize;
        let last = (((offset.y + viewport.height) / item).ceil() as usize).min(self.order.len());
        for display in first..last {
            let row = self.order[display];
            let texts: Vec<String> = (0..columns).map(|c| self.model.cell(row, c)).collect();
            let icons: Vec<Option<&Image>> = (0..columns)
                .map(|column| self.cell_icon(row, column))
                .collect();
            let cells = self.cell_specs(viewport.x - offset.x, &texts, &icons, icon_size);
            let row_rect = Rect::new(
                viewport.x,
                viewport.y + display as f32 * item - offset.y,
                viewport.width,
                item,
            );
            theme.draw_table_row(
                &mut *ctx.rasterizer,
                row_rect,
                &TableRowSpec {
                    index: display,
                    selected: self.selection.contains(display),
                    alternating: self.alternating,
                    font: font.clone(),
                    cells: &cells,
                },
            );
        }
        ctx.rasterizer.pop_clip();

        self.scroller.paint(ctx);
        ctx.rasterizer.pop_clip();
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }
        if self.scroller.event(ctx, event) {
            return true;
        }

        let bounds = ctx.bounds;
        match event {
            // At either end: still the table's, it does not scroll its parent.
            Event::MouseWheel { position, .. } if bounds.contains(*position) => true,
            // A divider drag: the column follows the pointer, not below its minimum.
            Event::CursorMoved { position } if self.drag.is_some() => {
                if let Some(drag) = self.drag {
                    // A drag is not a click: it must not make a double click.
                    self.last_divider_click = None;
                    let min = ctx.theme().table_metrics().min_column_width;
                    let width = (drag.start_width + position.x - drag.start_x).max(min);
                    self.resize_column(ctx, drag.column, width);
                }
                true
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.drag.is_some() => {
                self.drag = None;
                ctx.invalidate();
                true
            }
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if bounds.contains(*position) => {
                ctx.request_focus();
                let metrics = ctx.theme().table_metrics();
                if let Some(column) = self.divider_at(*position, metrics.divider_grip) {
                    let now = ctx.now();
                    let double = matches!(
                        self.last_divider_click,
                        Some((last, when)) if last == column
                            && now.duration_since(when) <= metrics.double_click
                    );
                    self.last_divider_click = if double { None } else { Some((column, now)) };
                    if double {
                        self.fit_column(ctx, column);
                    } else {
                        let start_width = self.widths.get(column).copied().unwrap_or(0.0);
                        self.drag = Some(ColumnDrag {
                            column,
                            start_x: position.x,
                            start_width,
                        });
                    }
                } else if let Some(column) = self.header_column_at(*position) {
                    self.click_header(ctx, column);
                } else if let Some(display) = self.row_at(*position) {
                    let modifiers = ctx.modifiers();
                    let multi = self.multi;
                    self.change(ctx, |selection| {
                        if multi && modifiers.ctrl {
                            selection.toggle(display);
                        } else if multi && modifiers.shift {
                            selection.extend_to(display);
                        } else {
                            selection.select_only(display);
                        }
                    });
                    // A second press on the same row soon after the first activates it.
                    let now = ctx.now();
                    let double = matches!(
                        self.last_row_click,
                        Some((last, when)) if last == display
                            && now.duration_since(when) <= ctx.theme().double_click_time()
                    );
                    self.last_row_click = if double { None } else { Some((display, now)) };
                    if double {
                        if let (Some(row), Some(callback)) =
                            (self.selected_row(), self.on_activate.as_mut())
                        {
                            callback(row);
                        }
                    }
                }
                true
            }
            Event::KeyDown { key, modifiers } if ctx.state.focused => {
                let len = self.order.len();
                if len == 0 {
                    return false;
                }
                if let (Key::Character('a'), true, true) = (key, modifiers.ctrl, self.multi) {
                    self.change(ctx, |selection| selection.select_all(len));
                    return true;
                }
                if *key == Key::Enter {
                    if let (Some(row), Some(callback)) =
                        (self.selected_row(), self.on_activate.as_mut())
                    {
                        callback(row);
                    }
                    return true;
                }
                let page = self.page();
                let cursor = self.selection.cursor();
                let target = match key {
                    Key::Up => cursor.map_or(0, |index| index.saturating_sub(1)),
                    Key::Down => cursor.map_or(0, |index| (index + 1).min(len - 1)),
                    Key::Home => 0,
                    Key::End => len - 1,
                    Key::PageUp => cursor.unwrap_or(0).saturating_sub(page),
                    Key::PageDown => (cursor.unwrap_or(0) + page).min(len - 1),
                    _ => return false,
                };
                let extend = self.multi && modifiers.shift;
                self.change(ctx, |selection| selection.move_cursor(target, extend));
                self.scroll_to_row(target);
                true
            }
            _ => false,
        }
    }

    impl_widget_any!();
}

impl std::fmt::Debug for TableView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TableView")
            .field("rows", &self.order.len())
            .field("columns", &self.widths.len())
            .field("sort", &self.sort)
            .field("cursor", &self.selected_row())
            .finish()
    }
}

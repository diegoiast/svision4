// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Tables: the cells a table shows ([`TableModel`]). Like
//! [`ItemModel`](crate::item_model::ItemModel), it is read by index, and the
//! table view reads only the cells it draws, so a model may fetch them lazily
//! (a query's result, say).

use std::cell::{Cell, RefCell};

/// The order a column is sorted in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

impl SortOrder {
    /// The other order.
    pub fn reversed(self) -> Self {
        match self {
            SortOrder::Ascending => SortOrder::Descending,
            SortOrder::Descending => SortOrder::Ascending,
        }
    }
}

/// Rows of text under column headers.
///
/// [`revision`](Self::revision) changes whenever the rows or headers change.
/// A table that is not told (through [`TableView::refresh`](crate::TableView::refresh))
/// keeps showing what it read last.
pub trait TableModel {
    /// How many rows there are.
    fn row_count(&self) -> usize;

    /// How many columns there are.
    fn column_count(&self) -> usize;

    /// The title of `column`; empty by default.
    fn header(&self, column: usize) -> String {
        let _ = column;
        String::new()
    }

    /// The text of the cell at `row` and `column`. Asked only for the cells
    /// shown, and for the ones that size a column.
    fn cell(&self, row: usize, column: usize) -> String;

    /// The name of the icon drawn before the text of the cell at `row` and
    /// `column`, if it has one. The view loads it at the theme's
    /// [`TableMetrics::icon_size`].
    fn icon(&self, _row: usize, _column: usize) -> Option<String> {
        None
    }

    /// Changes whenever the model's contents change.
    fn revision(&self) -> u64 {
        0
    }
}

/// A table the program fills and changes itself: headers and rows of text.
#[derive(Debug, Default)]
pub struct StandardTableModel {
    headers: RefCell<Vec<String>>,
    rows: RefCell<Vec<Vec<String>>>,
    revision: Cell<u64>,
}

impl StandardTableModel {
    /// A model with `headers` and `rows`.
    pub fn new<H, R, C>(
        headers: impl IntoIterator<Item = H>,
        rows: impl IntoIterator<Item = R>,
    ) -> Self
    where
        H: Into<String>,
        R: IntoIterator<Item = C>,
        C: Into<String>,
    {
        Self {
            headers: RefCell::new(headers.into_iter().map(Into::into).collect()),
            rows: RefCell::new(
                rows.into_iter()
                    .map(|row| row.into_iter().map(Into::into).collect())
                    .collect(),
            ),
            revision: Cell::new(0),
        }
    }

    /// Replaces the headers and all the rows.
    pub fn set_data<H, R, C>(
        &self,
        headers: impl IntoIterator<Item = H>,
        rows: impl IntoIterator<Item = R>,
    ) where
        H: Into<String>,
        R: IntoIterator<Item = C>,
        C: Into<String>,
    {
        *self.headers.borrow_mut() = headers.into_iter().map(Into::into).collect();
        *self.rows.borrow_mut() = rows
            .into_iter()
            .map(|row| row.into_iter().map(Into::into).collect())
            .collect();
        self.changed();
    }

    /// Adds a row at the end.
    pub fn push_row<C: Into<String>>(&self, row: impl IntoIterator<Item = C>) {
        self.rows
            .borrow_mut()
            .push(row.into_iter().map(Into::into).collect());
        self.changed();
    }

    /// Sets the text of one cell; a missing row or cell is added empty.
    pub fn set_cell(&self, row: usize, column: usize, text: impl Into<String>) {
        let mut rows = self.rows.borrow_mut();
        if rows.len() <= row {
            rows.resize_with(row + 1, Vec::new);
        }
        let cells = &mut rows[row];
        if cells.len() <= column {
            cells.resize_with(column + 1, String::new);
        }
        cells[column] = text.into();
        drop(rows);
        self.changed();
    }

    /// Removes the row at `index`, if there is one.
    pub fn remove_row(&self, index: usize) -> Option<Vec<String>> {
        if index >= self.row_count() {
            return None;
        }
        let row = self.rows.borrow_mut().remove(index);
        self.changed();
        Some(row)
    }

    fn changed(&self) {
        self.revision.set(self.revision.get() + 1);
    }
}

impl TableModel for StandardTableModel {
    fn row_count(&self) -> usize {
        self.rows.borrow().len()
    }

    fn column_count(&self) -> usize {
        let widest_row = self.rows.borrow().iter().map(Vec::len).max().unwrap_or(0);
        self.headers.borrow().len().max(widest_row)
    }

    fn header(&self, column: usize) -> String {
        self.headers
            .borrow()
            .get(column)
            .cloned()
            .unwrap_or_default()
    }

    fn cell(&self, row: usize, column: usize) -> String {
        self.rows
            .borrow()
            .get(row)
            .and_then(|cells| cells.get(column))
            .cloned()
            .unwrap_or_default()
    }

    fn revision(&self) -> u64 {
        self.revision.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_standard_model_reads_and_changes_its_cells() {
        let model = StandardTableModel::new(["Name", "Size"], [["a.txt", "3"], ["b.txt", "10"]]);
        assert_eq!(model.row_count(), 2);
        assert_eq!(model.column_count(), 2);
        assert_eq!(model.header(1), "Size");
        assert_eq!(model.cell(1, 0), "b.txt");
        assert_eq!(model.cell(5, 0), "", "past the end is empty");

        let before = model.revision();
        model.push_row(["c.txt", "7"]);
        assert_eq!(model.row_count(), 3);
        assert_ne!(model.revision(), before);

        model.set_cell(0, 1, "4");
        assert_eq!(model.cell(0, 1), "4");
        assert_eq!(model.remove_row(0), Some(vec!["a.txt".into(), "4".into()]));
        assert_eq!(model.remove_row(9), None);
    }

    #[test]
    fn the_sort_order_reverses() {
        assert_eq!(SortOrder::Ascending.reversed(), SortOrder::Descending);
        assert_eq!(SortOrder::Descending.reversed(), SortOrder::Ascending);
    }
}

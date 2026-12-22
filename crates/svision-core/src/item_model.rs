// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Items for the views that show a list of them (icon grids, lists): what
//! each item says ([`ItemModel`]), and which of them are selected
//! ([`Selection`]). Both are plain data; the views draw them.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
};

/// One item: its text, its icon's name in the icon theme, and its tooltip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub text: String,
    pub icon: Option<String>,
    pub tooltip: Option<String>,
}

impl Item {
    /// An item with `text` and no icon or tooltip.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// The item's icon, in the icon theme.
    pub fn icon(mut self, name: impl Into<String>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /// The item's tooltip.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
}

/// A list of items, read by index. Views read it when they lay out and paint;
/// [`revision`](Self::revision) tells them when it changed since they looked.
pub trait ItemModel {
    /// How many items there are.
    fn len(&self) -> usize;

    /// Whether there are none.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The item at `index`, `None` past the end.
    fn item(&self, index: usize) -> Option<Item>;

    /// Changes whenever the items change: a view that cached its layout
    /// compares it to know that the layout is out of date.
    fn revision(&self) -> u64 {
        0
    }
}

/// A model the program fills and changes itself.
#[derive(Debug, Default)]
pub struct StandardItemModel {
    items: RefCell<Vec<Item>>,
    revision: Cell<u64>,
}

impl StandardItemModel {
    /// A model with `items`.
    pub fn new(items: impl IntoIterator<Item = Item>) -> Self {
        Self {
            items: RefCell::new(items.into_iter().collect()),
            revision: Cell::new(0),
        }
    }

    /// Replaces all the items.
    pub fn set_items(&self, items: impl IntoIterator<Item = Item>) {
        *self.items.borrow_mut() = items.into_iter().collect();
        self.changed();
    }

    /// Adds an item at the end.
    pub fn push(&self, item: Item) {
        self.items.borrow_mut().push(item);
        self.changed();
    }

    /// Removes the item at `index`, if there is one.
    pub fn remove(&self, index: usize) -> Option<Item> {
        if index >= self.len() {
            return None;
        }
        let item = self.items.borrow_mut().remove(index);
        self.changed();
        Some(item)
    }

    fn changed(&self) {
        self.revision.set(self.revision.get() + 1);
    }
}

impl ItemModel for StandardItemModel {
    fn len(&self) -> usize {
        self.items.borrow().len()
    }

    fn item(&self, index: usize) -> Option<Item> {
        self.items.borrow().get(index).cloned()
    }

    fn revision(&self) -> u64 {
        self.revision.get()
    }
}

/// Which items are selected, and where the keyboard cursor is. Clicks and
/// keys go through its methods, which follow the usual rules: a click
/// selects one item; Ctrl adds or removes one; Shift selects the range from
/// the anchor (the last item plainly selected) to the item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    selected: BTreeSet<usize>,
    cursor: Option<usize>,
    anchor: Option<usize>,
}

impl Selection {
    /// Nothing selected, no cursor.
    pub fn new() -> Self {
        Self::default()
    }

    /// The selected items, in order.
    pub fn indices(&self) -> &BTreeSet<usize> {
        &self.selected
    }

    /// Whether `index` is selected.
    pub fn contains(&self, index: usize) -> bool {
        self.selected.contains(&index)
    }

    /// The keyboard cursor: the item last clicked or moved to.
    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    /// The anchor the Shift range starts from.
    pub fn anchor(&self) -> Option<usize> {
        self.anchor
    }

    /// Whether nothing is selected.
    pub fn is_empty(&self) -> bool {
        self.selected.is_empty()
    }

    /// Selects only `index`, and makes it the cursor and anchor.
    pub fn select_only(&mut self, index: usize) {
        self.selected.clear();
        self.selected.insert(index);
        self.cursor = Some(index);
        self.anchor = Some(index);
    }

    /// Adds `index` to the selection, or removes it when it is selected.
    /// It becomes the cursor and the anchor (Ctrl+click).
    pub fn toggle(&mut self, index: usize) {
        if !self.selected.remove(&index) {
            self.selected.insert(index);
        }
        self.cursor = Some(index);
        self.anchor = Some(index);
    }

    /// Selects the range from the anchor to `index`, in place of the rest;
    /// the anchor stays (Shift+click). Without an anchor, it is
    /// [`select_only`](Self::select_only).
    pub fn extend_to(&mut self, index: usize) {
        let Some(anchor) = self.anchor else {
            self.select_only(index);
            return;
        };
        self.selected = range(anchor, index).collect();
        self.cursor = Some(index);
    }

    /// Selects every item of `0..len` (Ctrl+A).
    pub fn select_all(&mut self, len: usize) {
        self.selected = (0..len).collect();
        self.cursor = len.checked_sub(1);
        self.anchor = self.cursor.map(|_| 0);
    }

    /// Selects nothing and forgets the cursor and anchor.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// A selection of `selected`, with the cursor at `cursor` (and the anchor
    /// there too): what a view restores after its items are re-ordered.
    pub fn restore(selected: BTreeSet<usize>, cursor: Option<usize>) -> Self {
        Self {
            selected,
            cursor,
            anchor: cursor,
        }
    }

    /// Makes exactly `indices` the selection, keeping the cursor and anchor.
    pub fn replace_selected(&mut self, indices: BTreeSet<usize>) {
        self.selected = indices;
    }

    /// Replaces the selection with `indices`, or adds them to it, as a
    /// rubber band does. The cursor and anchor are unchanged.
    pub fn set_indices(&mut self, indices: impl IntoIterator<Item = usize>, add: bool) {
        if !add {
            self.selected.clear();
        }
        self.selected.extend(indices);
    }

    /// Moves the cursor to `index`, the item the keyboard reaches. Without
    /// `extend`, it also selects only that item; with it (Shift+arrow), the
    /// selection runs from the anchor to it.
    pub fn move_cursor(&mut self, index: usize, extend: bool) {
        if extend {
            self.extend_to(index);
        } else {
            self.select_only(index);
        }
    }

    /// Drops what a model of `len` items no longer has, so a shorter model
    /// leaves no stale selection.
    pub fn clamp(&mut self, len: usize) {
        self.selected.retain(|&index| index < len);
        if self.cursor.is_some_and(|index| index >= len) {
            self.cursor = len.checked_sub(1);
        }
        if self.anchor.is_some_and(|index| index >= len) {
            self.anchor = len.checked_sub(1);
        }
    }
}

/// The indices from `a` to `b`, whichever comes first, both included.
fn range(a: usize, b: usize) -> impl Iterator<Item = usize> {
    a.min(b)..=a.max(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selected(selection: &Selection) -> Vec<usize> {
        selection.indices().iter().copied().collect()
    }

    #[test]
    fn a_standard_model_counts_and_reads_its_items() {
        let model = StandardItemModel::new([
            Item::new("Folder").icon("folder"),
            Item::new("File").tooltip("a file"),
        ]);
        assert_eq!(model.len(), 2);
        assert!(!model.is_empty());
        assert_eq!(model.item(0).unwrap().icon.as_deref(), Some("folder"));
        assert_eq!(model.item(1).unwrap().tooltip.as_deref(), Some("a file"));
        assert_eq!(model.item(2), None, "past the end");
    }

    #[test]
    fn every_change_of_a_standard_model_changes_its_revision() {
        let model = StandardItemModel::new([Item::new("a")]);
        let start = model.revision();
        model.push(Item::new("b"));
        let pushed = model.revision();
        assert_ne!(pushed, start);
        model.set_items([Item::new("c")]);
        assert_ne!(model.revision(), pushed);
        let before = model.revision();
        assert_eq!(model.remove(5), None, "nothing to remove");
        assert_eq!(model.revision(), before, "a failed removal changes nothing");
        assert_eq!(model.remove(0), Some(Item::new("c")));
        assert!(model.is_empty());
    }

    #[test]
    fn a_click_selects_one_item_and_moves_the_cursor_there() {
        let mut selection = Selection::new();
        selection.select_only(3);
        assert_eq!(selected(&selection), [3]);
        assert_eq!(selection.cursor(), Some(3));
        assert_eq!(selection.anchor(), Some(3));
        selection.select_only(1);
        assert_eq!(selected(&selection), [1], "the old one is gone");
    }

    #[test]
    fn ctrl_adds_and_removes_single_items() {
        let mut selection = Selection::new();
        selection.select_only(1);
        selection.toggle(4);
        assert_eq!(selected(&selection), [1, 4]);
        selection.toggle(1);
        assert_eq!(
            selected(&selection),
            [4],
            "toggling a selected item removes it"
        );
        assert_eq!(
            selection.cursor(),
            Some(1),
            "the cursor moved to the toggled one"
        );
    }

    #[test]
    fn shift_selects_the_range_from_the_anchor_both_ways() {
        let mut selection = Selection::new();
        selection.select_only(2);
        selection.extend_to(5);
        assert_eq!(selected(&selection), [2, 3, 4, 5]);
        assert_eq!(selection.anchor(), Some(2), "the anchor stays");
        selection.extend_to(0);
        assert_eq!(selected(&selection), [0, 1, 2], "back past the anchor");
        assert_eq!(selection.cursor(), Some(0));
    }

    #[test]
    fn shift_without_an_anchor_selects_the_one_item() {
        let mut selection = Selection::new();
        selection.extend_to(7);
        assert_eq!(selected(&selection), [7]);
        assert_eq!(selection.anchor(), Some(7));
    }

    #[test]
    fn select_all_and_clear() {
        let mut selection = Selection::new();
        selection.select_all(4);
        assert_eq!(selected(&selection), [0, 1, 2, 3]);
        assert_eq!(selection.cursor(), Some(3));
        selection.clear();
        assert!(selection.is_empty());
        assert_eq!(selection.cursor(), None);
        selection.select_all(0);
        assert!(selection.is_empty(), "nothing to select in an empty model");
    }

    #[test]
    fn a_rubber_band_replaces_or_adds_to_the_selection() {
        let mut selection = Selection::new();
        selection.select_only(0);
        selection.set_indices([2, 3], false);
        assert_eq!(selected(&selection), [2, 3]);
        selection.set_indices([5], true);
        assert_eq!(selected(&selection), [2, 3, 5]);
    }

    #[test]
    fn the_keyboard_moves_the_cursor_and_extends_with_shift() {
        let mut selection = Selection::new();
        selection.move_cursor(2, false);
        assert_eq!(selected(&selection), [2]);
        selection.move_cursor(4, true);
        assert_eq!(selected(&selection), [2, 3, 4]);
        assert_eq!(selection.cursor(), Some(4));
    }

    #[test]
    fn clamp_drops_what_a_shorter_model_no_longer_has() {
        let mut selection = Selection::new();
        selection.select_only(1);
        selection.toggle(6);
        selection.clamp(4);
        assert_eq!(selected(&selection), [1]);
        assert_eq!(
            selection.cursor(),
            Some(3),
            "the cursor moves to the last item"
        );
        assert_eq!(selection.anchor(), Some(3));
        selection.clamp(0);
        assert!(selection.is_empty());
        assert_eq!(selection.cursor(), None);
    }
}

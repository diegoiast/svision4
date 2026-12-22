// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The tree view: its rows come from a model, its branches open and shut,
//! and its selection follows its node through a change.

use std::{cell::RefCell, rc::Rc};

use svision_core::prelude::*;
use svision_core::{NodeId, StandardTreeModel, TreeModel, TreeView};

/// Music, with Beatles (two albums) inside; then Pictures.
fn library() -> (Rc<StandardTreeModel>, NodeId, NodeId, NodeId) {
    let tree = Rc::new(StandardTreeModel::new());
    let music = tree.add_root("Music");
    let beatles = tree.add_child(music, "Beatles").unwrap();
    let revolver = tree.add_child(beatles, "Revolver").unwrap();
    tree.add_child(beatles, "Abbey Road").unwrap();
    tree.add_root("Pictures");
    (tree, music, beatles, revolver)
}

/// A tree in a window, with the focus.
fn tree_with(
    model: Rc<dyn TreeModel>,
    configure: impl FnOnce(TreeView) -> TreeView,
) -> (Ui, TypedWidgetHandle<TreeView>) {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 300.0));
    let root = ui.set_root(Column::new());
    let view = configure(TreeView::new(model));
    let tree = ui.add_child(&root, view).cast::<TreeView>().unwrap();
    ui.layout();
    ui.set_focus(Some(tree.id()));
    (ui, tree)
}

fn key(ui: &Ui, key: Key) {
    ui.dispatch(Event::KeyDown {
        key,
        modifiers: Modifiers::NONE,
    });
}

/// The point at the middle of row `index`, at the expander of its depth
/// (`expander`) or at its text.
fn row_point(
    ui: &Ui,
    tree: &TypedWidgetHandle<TreeView>,
    index: usize,
    depth: usize,
    expander: bool,
) -> Point {
    let metrics = ui.theme().tree_metrics();
    let item = ui.theme().list_item_height();
    let bounds = tree.bounds();
    let level = metrics.inset + depth as f32 * metrics.indent;
    let x = if expander {
        level + metrics.indent * 0.5
    } else {
        level + metrics.indent + metrics.indent
    };
    Point::new(bounds.x + x, bounds.y + index as f32 * item + item * 0.5)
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
fn clicking_an_expander_opens_and_shuts_its_branch() {
    let (tree_model, music, beatles, _) = library();
    let (ui, tree) = tree_with(tree_model, |view| view);
    assert!(!tree.with(|t: &TreeView| t.is_expanded(music)));
    click(&ui, row_point(&ui, &tree, 0, 0, true));
    assert!(tree.with(|t: &TreeView| t.is_expanded(music)));
    // The branch's child is now the second row, and it has its own expander.
    click(&ui, row_point(&ui, &tree, 1, 1, true));
    assert!(tree.with(|t: &TreeView| t.is_expanded(beatles)));
    click(&ui, row_point(&ui, &tree, 0, 0, true));
    assert!(!tree.with(|t: &TreeView| t.is_expanded(music)));
}

#[test]
fn the_keys_walk_the_shown_rows_and_right_and_left_open_and_go_up() {
    let (tree_model, music, beatles, _) = library();
    let (ui, tree) = tree_with(tree_model, |view| view.expanded(music));
    // Rows: Music, Beatles, Pictures.
    key(&ui, Key::Down);
    assert_eq!(tree.with(|t: &TreeView| t.selected_node()), Some(music));
    key(&ui, Key::Down);
    assert_eq!(tree.with(|t: &TreeView| t.selected_node()), Some(beatles));
    key(&ui, Key::Right);
    assert!(tree.with(|t: &TreeView| t.is_expanded(beatles)));
    // Right on an open branch goes to its first child, then Left goes back up.
    key(&ui, Key::Right);
    key(&ui, Key::Left);
    assert_eq!(tree.with(|t: &TreeView| t.selected_node()), Some(beatles));
    // Left on an open branch shuts it first; the next Left goes to the parent.
    key(&ui, Key::Left);
    assert!(!tree.with(|t: &TreeView| t.is_expanded(beatles)));
    assert_eq!(tree.with(|t: &TreeView| t.selected_node()), Some(beatles));
    key(&ui, Key::Left);
    assert_eq!(tree.with(|t: &TreeView| t.selected_node()), Some(music));
}

#[test]
fn shutting_a_branch_moves_a_hidden_selection_to_the_branch() {
    let (tree_model, music, beatles, revolver) = library();
    let (ui, tree) = tree_with(tree_model, |view| view.expanded(music).expanded(beatles));
    // Rows: Music, Beatles, Revolver, Abbey Road, Pictures.
    key(&ui, Key::Down);
    key(&ui, Key::Down);
    key(&ui, Key::Down);
    assert_eq!(tree.with(|t: &TreeView| t.selected_node()), Some(revolver));
    // Shutting Music hides Revolver, so the selection moves to Music.
    click(&ui, row_point(&ui, &tree, 0, 0, true));
    assert_eq!(tree.with(|t: &TreeView| t.selected_node()), Some(music));
}

#[test]
fn enter_activates_the_selected_node() {
    let (tree_model, music, _, _) = library();
    let activated = Rc::new(RefCell::new(Vec::new()));
    let seen = activated.clone();
    let (ui, _tree) = tree_with(tree_model, move |view| {
        view.on_activate(move |node| seen.borrow_mut().push(node))
    });
    key(&ui, Key::Down);
    key(&ui, Key::Enter);
    assert_eq!(*activated.borrow(), vec![music]);
}

#[test]
fn a_refresh_keeps_the_open_branches_and_the_selected_node() {
    let (tree_model, music, beatles, _) = library();
    let (ui, tree) = tree_with(tree_model.clone(), |view| view.expanded(music));
    key(&ui, Key::Down);
    key(&ui, Key::Down);
    assert_eq!(tree.with(|t: &TreeView| t.selected_node()), Some(beatles));
    tree_model.add_child(beatles, "Let It Be").unwrap();
    tree.edit(|t: &mut TreeView| t.refresh());
    assert!(tree.with(|t: &TreeView| t.is_expanded(music)));
    assert_eq!(tree.with(|t: &TreeView| t.selected_node()), Some(beatles));
}

#[test]
fn the_tree_is_as_wide_as_the_theme_says_its_minimum_is() {
    let (tree_model, _, _, _) = library();
    let (ui, tree) = tree_with(tree_model, |view| view);
    let minimum = ui.theme().tree_metrics().min_width;
    assert!(
        tree.bounds().width >= minimum - 0.5,
        "width {}",
        tree.bounds().width
    );
}

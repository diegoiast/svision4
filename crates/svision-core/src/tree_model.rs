// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Trees: the nodes a tree view shows ([`TreeModel`]). A node is named by a
//! [`NodeId`] that stays the same while the model lives, so the view keeps
//! its expansion and selection through changes. The view reads only the
//! children of the nodes it has expanded, so a model may fetch them lazily.

use std::cell::{Cell, RefCell};

/// A node's identity within its model.
pub type NodeId = usize;

/// Nodes with children, read by parent and index. `None` is the top level.
pub trait TreeModel {
    /// How many children `parent` has (`None`: the top level).
    fn child_count(&self, parent: Option<NodeId>) -> usize;

    /// The child of `parent` at `index`, `None` past the end.
    fn child(&self, parent: Option<NodeId>, index: usize) -> Option<NodeId>;

    /// The text of `node`.
    fn text(&self, node: NodeId) -> String;

    /// The name of the icon `node` shows before its text, if any.
    fn icon(&self, _node: NodeId) -> Option<String> {
        None
    }

    /// Whether `node` has children, and so an expander. Asks for the child
    /// count by default; a model that knows cheaper may say so.
    fn has_children(&self, node: NodeId) -> bool {
        self.child_count(Some(node)) > 0
    }

    /// Changes whenever the nodes change.
    fn revision(&self) -> u64 {
        0
    }
}

#[derive(Debug)]
struct Node {
    text: String,
    icon: Option<String>,
    children: Vec<NodeId>,
}

/// A tree the program builds and changes: nodes of text.
#[derive(Debug, Default)]
pub struct StandardTreeModel {
    nodes: RefCell<Vec<Node>>,
    roots: RefCell<Vec<NodeId>>,
    revision: Cell<u64>,
}

impl StandardTreeModel {
    /// An empty tree.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a top-level node.
    pub fn add_root(&self, text: impl Into<String>) -> NodeId {
        let id = self.push(text.into());
        self.roots.borrow_mut().push(id);
        self.changed();
        id
    }

    /// Adds a child of `parent`; `None` if there is no such node.
    pub fn add_child(&self, parent: NodeId, text: impl Into<String>) -> Option<NodeId> {
        if parent >= self.nodes.borrow().len() {
            return None;
        }
        let id = self.push(text.into());
        self.nodes.borrow_mut()[parent].children.push(id);
        self.changed();
        Some(id)
    }

    /// Sets the icon `node` shows (`None` for none), if there is such a node.
    pub fn set_icon(&self, node: NodeId, icon: Option<String>) {
        if let Some(entry) = self.nodes.borrow_mut().get_mut(node) {
            entry.icon = icon;
            self.changed();
        }
    }

    /// Changes the text of `node`, if there is such a node.
    pub fn set_text(&self, node: NodeId, text: impl Into<String>) {
        if let Some(entry) = self.nodes.borrow_mut().get_mut(node) {
            entry.text = text.into();
            self.changed();
        }
    }

    fn push(&self, text: String) -> NodeId {
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(Node {
            text,
            icon: None,
            children: Vec::new(),
        });
        nodes.len() - 1
    }

    fn changed(&self) {
        self.revision.set(self.revision.get() + 1);
    }
}

impl TreeModel for StandardTreeModel {
    fn child_count(&self, parent: Option<NodeId>) -> usize {
        match parent {
            None => self.roots.borrow().len(),
            Some(node) => self
                .nodes
                .borrow()
                .get(node)
                .map_or(0, |entry| entry.children.len()),
        }
    }

    fn child(&self, parent: Option<NodeId>, index: usize) -> Option<NodeId> {
        match parent {
            None => self.roots.borrow().get(index).copied(),
            Some(node) => self
                .nodes
                .borrow()
                .get(node)
                .and_then(|entry| entry.children.get(index).copied()),
        }
    }

    fn text(&self, node: NodeId) -> String {
        self.nodes
            .borrow()
            .get(node)
            .map(|entry| entry.text.clone())
            .unwrap_or_default()
    }

    fn icon(&self, node: NodeId) -> Option<String> {
        self.nodes
            .borrow()
            .get(node)
            .and_then(|entry| entry.icon.clone())
    }

    fn revision(&self) -> u64 {
        self.revision.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_standard_tree_reads_its_children_in_order() {
        let tree = StandardTreeModel::new();
        let music = tree.add_root("Music");
        let beatles = tree.add_child(music, "Beatles").unwrap();
        tree.add_child(beatles, "Revolver").unwrap();
        tree.add_root("Pictures");

        assert_eq!(tree.child_count(None), 2);
        assert_eq!(tree.child(None, 0), Some(music));
        assert_eq!(tree.text(beatles), "Beatles");
        assert!(tree.has_children(music));
        assert!(!tree.has_children(beatles + 1));
        assert_eq!(tree.add_child(99, "nowhere"), None);
    }

    #[test]
    fn a_node_shows_the_icon_it_was_given() {
        let tree = StandardTreeModel::new();
        let folder = tree.add_root("Documents");
        assert_eq!(tree.icon(folder), None);
        tree.set_icon(folder, Some("inode-directory".to_string()));
        assert_eq!(tree.icon(folder).as_deref(), Some("inode-directory"));
        tree.set_icon(folder, None);
        assert_eq!(tree.icon(folder), None);
    }
}

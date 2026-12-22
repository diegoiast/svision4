// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The tree view: a [`TreeModel`]'s nodes, with an expander on each branch
//! to open and close it. Its selection and its open branches follow their
//! nodes through a refresh.

use std::{
    collections::{BTreeSet, HashMap},
    rc::Rc,
};

use crate::Image;
use crate::theme::{FrameKind, Icon, TreeMetrics, TreeRowSpec};
use crate::tree_model::{NodeId, TreeModel};
use crate::{
    Event, FontSpec, Key, MouseButton, Point, Rect, Scroller, Size, SizePolicy, SizePolicy2D,
    impl_widget_any,
    widget::{ArrangeCtx, EventCtx, MeasureCtx, PaintCtx, Widget},
};

type SelectionHandler = Box<dyn FnMut(Option<NodeId>)>;
type ActivateHandler = Box<dyn FnMut(NodeId)>;

/// A tree of a [`TreeModel`]'s nodes.
pub struct TreeView {
    model: Rc<dyn TreeModel>,
    /// The branches that are open.
    expanded: BTreeSet<NodeId>,
    /// The nodes shown, top to bottom, each with its depth.
    rows: Vec<(NodeId, usize)>,
    selected: Option<NodeId>,
    alternating: bool,
    /// The theme's [`list_item_height`](crate::Theme::list_item_height).
    item_height: f32,
    /// The widest row, from the last measure, so the tree scrolls sideways.
    content_width: f32,
    /// The icons the rows show, by name, loaded at `icon_size`.
    icons: HashMap<String, Image>,
    icon_size: u16,
    on_selection_changed: Option<SelectionHandler>,
    on_activate: Option<ActivateHandler>,
    scroller: Scroller,
}

impl TreeView {
    /// A tree of `model`, with every branch shut.
    pub fn new(model: Rc<dyn TreeModel>) -> Self {
        let mut view = Self {
            model,
            expanded: BTreeSet::new(),
            rows: Vec::new(),
            selected: None,
            alternating: false,
            item_height: 0.0,
            content_width: 0.0,
            icons: HashMap::new(),
            icon_size: 0,
            on_selection_changed: None,
            on_activate: None,
            scroller: Scroller::new(),
        };
        view.flatten();
        view
    }

    /// Alternates the rows' background.
    pub fn alternating(mut self, alternating: bool) -> Self {
        self.alternating = alternating;
        self
    }

    /// Opens the branch `node` when the tree is built.
    pub fn expanded(mut self, node: NodeId) -> Self {
        self.expanded.insert(node);
        self.flatten();
        self
    }

    /// Runs with the selected node (`None` when nothing is selected).
    pub fn on_selection_changed(mut self, callback: impl FnMut(Option<NodeId>) + 'static) -> Self {
        self.on_selection_changed = Some(Box::new(callback));
        self
    }

    /// Runs with a node when it is activated: Enter on the selected node.
    pub fn on_activate(mut self, callback: impl FnMut(NodeId) + 'static) -> Self {
        self.on_activate = Some(Box::new(callback));
        self
    }

    /// Shows another model.
    pub fn set_model(&mut self, model: Rc<dyn TreeModel>) {
        self.model = model;
        self.refresh();
    }

    /// Reads the model again. The open branches stay open, and the selection
    /// stays on its node, if the node is still shown.
    pub fn refresh(&mut self) {
        self.flatten();
        if self
            .selected
            .is_some_and(|node| self.index_of(node).is_none())
        {
            self.selected = None;
        }
    }

    /// Whether the branch `node` is open.
    pub fn is_expanded(&self, node: NodeId) -> bool {
        self.expanded.contains(&node)
    }

    /// The selected node.
    pub fn selected_node(&self) -> Option<NodeId> {
        self.selected
    }

    /// Selects `node` if it is shown now; `None` clears the selection.
    pub fn set_selected_node(&mut self, node: Option<NodeId>) {
        match node {
            None => self.selected = None,
            Some(node) if self.index_of(node).is_some() => self.selected = Some(node),
            Some(_) => {}
        }
    }

    /// Rebuilds the rows from the model and the open branches.
    fn flatten(&mut self) {
        let mut rows = Vec::new();
        self.push_children(None, 0, &mut rows);
        self.rows = rows;
    }

    fn push_children(&self, parent: Option<NodeId>, depth: usize, rows: &mut Vec<(NodeId, usize)>) {
        for index in 0..self.model.child_count(parent) {
            let Some(node) = self.model.child(parent, index) else {
                continue;
            };
            rows.push((node, depth));
            if self.expanded.contains(&node) {
                self.push_children(Some(node), depth + 1, rows);
            }
        }
    }

    /// Loads the icons the rows show at `size` into the cache. Icons already
    /// loaded at that size are kept; a new size loads them again.
    fn load_icons(&mut self, lookup: &dyn Fn(&str, u16) -> Option<Image>, size: u16) {
        if self.icon_size != size {
            self.icons.clear();
            self.icon_size = size;
        }
        for (node, _) in &self.rows {
            let Some(name) = self.model.icon(*node) else {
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

    fn index_of(&self, node: NodeId) -> Option<usize> {
        self.rows.iter().position(|(shown, _)| *shown == node)
    }

    fn selected_index(&self) -> Option<usize> {
        self.selected.and_then(|node| self.index_of(node))
    }

    /// The widest row: its text after its indents, plus the insets.
    fn widest(&self, measure: &dyn Fn(&str) -> f32, metrics: &TreeMetrics) -> f32 {
        self.rows
            .iter()
            .map(|(node, depth)| {
                // Past the level's stub, the icon if any, then the text.
                let text_x = metrics.inset + (depth + 1) as f32 * metrics.indent + metrics.text_gap;
                let icon_room = if self.model.icon(*node).is_some() {
                    metrics.icon_size + metrics.icon_gap
                } else {
                    0.0
                };
                text_x + icon_room + measure(&self.model.text(*node)) + metrics.inset
            })
            .fold(0.0, f32::max)
    }

    fn content_height(&self) -> f32 {
        self.rows.len() as f32 * self.item_height
    }

    fn sync_content(&mut self) {
        self.scroller
            .set_content_size(Size::new(self.content_width, self.content_height()));
    }

    /// Whether row `index` has a later sibling: the next row at its depth,
    /// with nothing shallower between.
    fn sibling_below(&self, index: usize) -> bool {
        let depth = self.rows[index].1;
        self.rows[index + 1..]
            .iter()
            .find(|(_, below)| *below <= depth)
            .is_some_and(|(_, below)| *below == depth)
    }

    /// For each level above row `index`, whether that level's node has a
    /// later sibling, so a line runs down the level through this row.
    fn guides(&self, index: usize) -> Vec<bool> {
        let depth = self.rows[index].1;
        (0..depth)
            .map(|level| {
                self.rows[..index]
                    .iter()
                    .rposition(|(_, above)| *above == level)
                    .is_some_and(|ancestor| self.sibling_below(ancestor))
            })
            .collect()
    }

    /// The row under `position`, if any.
    fn row_at(&self, position: Point) -> Option<usize> {
        if self.item_height <= 0.0 {
            return None;
        }
        let viewport = self.scroller.viewport();
        if !viewport.contains(position) {
            return None;
        }
        let offset = self.scroller.offset();
        let y = position.y - viewport.y + offset.y;
        let index = (y / self.item_height).floor();
        if index < 0.0 {
            return None;
        }
        let index = index as usize;
        (index < self.rows.len()).then_some(index)
    }

    /// Whether `position` is on the expander of row `index`.
    fn expander_at(&self, position: Point, index: usize, metrics: &TreeMetrics) -> bool {
        let (node, depth) = self.rows[index];
        if !self.model.has_children(node) {
            return false;
        }
        let viewport = self.scroller.viewport();
        let offset = self.scroller.offset();
        let x = position.x - viewport.x + offset.x;
        let level = metrics.inset + depth as f32 * metrics.indent;
        x >= level && x < level + metrics.indent
    }

    /// How many rows a page holds.
    fn page(&self) -> usize {
        if self.item_height <= 0.0 {
            return 1;
        }
        (self.scroller.viewport().height / self.item_height).max(1.0) as usize
    }

    fn scroll_to_row(&mut self, index: usize) {
        let row = Rect::new(0.0, index as f32 * self.item_height, 0.0, self.item_height);
        self.scroller.scroll_into_view(row);
    }

    /// Selects the row `index` and reports it, if the selection moved.
    fn select_index(&mut self, ctx: &mut EventCtx, index: usize) {
        let node = self.rows[index].0;
        if self.selected == Some(node) {
            return;
        }
        self.selected = Some(node);
        if let Some(callback) = self.on_selection_changed.as_mut() {
            callback(Some(node));
        }
        self.scroll_to_row(index);
        ctx.invalidate();
    }

    /// Opens or shuts the branch on row `index`.
    fn toggle(&mut self, ctx: &mut EventCtx, index: usize) {
        let (node, _) = self.rows[index];
        if !self.model.has_children(node) {
            return;
        }
        if !self.expanded.remove(&node) {
            self.expanded.insert(node);
        }
        self.flatten();
        // A selection the shut branch hid moves to the branch itself.
        if self
            .selected
            .is_some_and(|shown| self.index_of(shown).is_none())
        {
            self.selected = Some(node);
            if let Some(callback) = self.on_selection_changed.as_mut() {
                callback(Some(node));
            }
        }
        let theme = ctx.theme();
        let metrics = theme.tree_metrics();
        let font = FontSpec::new(theme.font_size());
        let ui = ctx.ui();
        let measure = |text: &str| ui.measure_text(text, &font).width;
        self.content_width = self.widest(&measure, &metrics);
        self.sync_content();
        ctx.invalidate();
    }

    /// Left: shuts an open branch, or else goes to the parent.
    fn left(&mut self, ctx: &mut EventCtx) -> bool {
        let Some(index) = self.selected_index() else {
            return false;
        };
        let (node, depth) = self.rows[index];
        if self.expanded.contains(&node) {
            self.toggle(ctx, index);
        } else if let Some(parent) = self.rows[..index]
            .iter()
            .rposition(|(_, shallower)| *shallower < depth)
        {
            self.select_index(ctx, parent);
        }
        true
    }

    /// Right: opens a shut branch, or else goes to its first child.
    fn right(&mut self, ctx: &mut EventCtx) -> bool {
        let Some(index) = self.selected_index() else {
            return false;
        };
        let (node, depth) = self.rows[index];
        if self.expanded.contains(&node) {
            if self
                .rows
                .get(index + 1)
                .is_some_and(|(_, below)| *below > depth)
            {
                self.select_index(ctx, index + 1);
            }
        } else if self.model.has_children(node) {
            self.toggle(ctx, index);
        }
        true
    }
}

impl Widget for TreeView {
    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let thickness = theme.scrollbar_thickness();
        Size::new(
            theme.tree_metrics().min_width.max(thickness),
            theme.list_item_height().max(thickness),
        )
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        let theme = ctx.theme();
        let metrics = theme.tree_metrics();
        self.item_height = theme.list_item_height();
        let font = FontSpec::new(theme.font_size());
        let icon_size = metrics.icon_size.round() as u16;
        self.load_icons(&|name, size| ctx.ui.icon(name, size), icon_size);
        let measure = |text: &str| ctx.measure_text(text, &font).width;
        self.content_width = self.widest(&measure, &metrics);
        let width = if available.width.is_finite() {
            available.width
        } else {
            self.content_width.max(metrics.min_width)
        };
        let height = if available.height.is_finite() {
            available.height
        } else {
            metrics.default_rows * self.item_height
        };
        Size::new(width.max(metrics.min_width), height.max(self.item_height))
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        let theme = ctx.theme();
        let icon_size = theme.tree_metrics().icon_size.round() as u16;
        self.load_icons(&|name, size| ctx.icon(name, size), icon_size);
        self.item_height = theme.list_item_height();
        self.scroller
            .set_scrollbar_thickness(theme.scrollbar_thickness());
        self.scroller.set_line_step(theme.tree_metrics().wheel_step);
        self.sync_content();
        self.scroller.arrange(bounds);
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Expanding)
    }

    fn focusable(&self) -> bool {
        true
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
        let item = self.item_height;
        let first = (offset.y / item).floor().max(0.0) as usize;
        let last = (((offset.y + viewport.height) / item).ceil() as usize).min(self.rows.len());
        ctx.rasterizer.push_clip(viewport);
        for index in first..last {
            let (node, depth) = self.rows[index];
            let text = self.model.text(node);
            let expander = self
                .model
                .has_children(node)
                .then(|| self.expanded.contains(&node));
            let guides = self.guides(index);
            let row = Rect::new(
                viewport.x - offset.x,
                viewport.y + index as f32 * item - offset.y,
                viewport.width.max(self.content_width),
                item,
            );
            theme.draw_tree_row(
                &mut *ctx.rasterizer,
                row,
                &TreeRowSpec {
                    text: &text,
                    index,
                    depth,
                    expander,
                    guides: &guides,
                    sibling_below: self.sibling_below(index),
                    icon: self
                        .model
                        .icon(node)
                        .and_then(|name| self.icons.get(&name))
                        .map(|image| Icon {
                            image,
                            size: theme.tree_metrics().icon_size,
                        }),
                    selected: self.selected == Some(node),
                    alternating: self.alternating,
                    font: font.clone(),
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
            // At either end: still the tree's, it does not scroll its parent.
            Event::MouseWheel { position, .. } if bounds.contains(*position) => true,
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if bounds.contains(*position) => {
                ctx.request_focus();
                if let Some(index) = self.row_at(*position) {
                    let metrics = ctx.theme().tree_metrics();
                    if self.expander_at(*position, index, &metrics) {
                        self.toggle(ctx, index);
                    } else {
                        self.select_index(ctx, index);
                    }
                }
                true
            }
            Event::KeyDown { key, .. } if ctx.state.focused => {
                let len = self.rows.len();
                if len == 0 {
                    return false;
                }
                let current = self.selected_index();
                let target = match key {
                    Key::Enter => {
                        if let (Some(node), Some(callback)) =
                            (self.selected, self.on_activate.as_mut())
                        {
                            callback(node);
                        }
                        return true;
                    }
                    Key::Left => return self.left(ctx),
                    Key::Right => return self.right(ctx),
                    Key::Up => current.map_or(0, |index| index.saturating_sub(1)),
                    Key::Down => current.map_or(0, |index| (index + 1).min(len - 1)),
                    Key::Home => 0,
                    Key::End => len - 1,
                    Key::PageUp => current.unwrap_or(0).saturating_sub(self.page()),
                    Key::PageDown => (current.unwrap_or(0) + self.page()).min(len - 1),
                    _ => return false,
                };
                self.select_index(ctx, target);
                true
            }
            _ => false,
        }
    }

    impl_widget_any!();
}

impl std::fmt::Debug for TreeView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TreeView")
            .field("rows", &self.rows.len())
            .field("selected", &self.selected)
            .finish()
    }
}

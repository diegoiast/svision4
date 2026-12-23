// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{JsonObject, JsonRead, WidgetLoader, f32_to_json};
use crate::time::Instant;
use crate::{
    Event, Key, MouseButton, Point, Rect, Scroller, Selection, Size, SizePolicy, SizePolicy2D,
    impl_widget_any,
    theme::{FrameKind, ListItemSpec},
    widget::{ArrangeCtx, EventCtx, MeasureCtx, PaintCtx, Widget},
};

/// The rows a list asks for when it is not given a height.
const DEFAULT_ROWS: f32 = 4.0;
/// A row's height before the theme says (see [`Theme::list_item_height`]).
const DEFAULT_ITEM_HEIGHT: f32 = 32.0;
/// How far a notch of the wheel scrolls.
const WHEEL_STEP: f32 = 24.0;

type SelectionHandler = Box<dyn FnMut(Option<usize>)>;
type ActivateHandler = Box<dyn FnMut(usize)>;

// FIXME: can we add widgets?

pub struct ListView {
    items: Vec<String>,
    filter: String,
    visible: Vec<usize>,
    /// The selected rows, by their place among the visible ones. Its cursor
    /// is the row the keys move and [`ListView::selected_index`] reports.
    selection: Selection,
    /// Whether several rows can be selected (Ctrl and Shift clicks, Ctrl+A).
    multi: bool,
    /// The theme's [`list_item_height`](crate::Theme::list_item_height), in
    /// `measure` and `arrange`.
    item_height: f32,
    hovered: Option<usize>,
    min_width: f32,
    alternating: bool,
    on_selection_changed: Option<SelectionHandler>,
    on_activate: Option<ActivateHandler>,
    /// The last press on a row, to tell a double click.
    last_click: Option<(usize, Instant)>,
    scroller: Scroller,
}

impl ListView {
    /// Made from Export to JSON ([`crate::json`]).
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let mut list = Self::new(json.get_strings("items").unwrap_or_default());
        if let Some(enabled) = json.get_bool("alternating") {
            list.alternating = enabled;
        }
        if let Some(width) = json.get_f32("min_width") {
            list.min_width = width;
        }
        if let Some(filter) = json.get_str("filter") {
            list.set_filter(filter);
        }
        list.set_selected(json.get_usize("selected"));
        list
    }

    pub fn new<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut list = Self {
            items: items
                .into_iter()
                .map(|item| item.as_ref().to_string())
                .collect(),
            filter: String::new(),
            visible: Vec::new(),
            selection: Selection::new(),
            multi: false,
            item_height: DEFAULT_ITEM_HEIGHT,
            hovered: None,
            min_width: 160.0,
            alternating: false,
            on_selection_changed: None,
            on_activate: None,
            last_click: None,
            scroller: Scroller::new().line_step(WHEEL_STEP),
        };
        list.apply_filter();
        list
    }

    pub fn items<I, S>(mut self, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.set_items(items);
        self
    }

    pub fn set_items<I, S>(&mut self, items: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.items = items
            .into_iter()
            .map(|item| item.as_ref().to_string())
            .collect();
        self.apply_filter();
        self.scroller.scroll_to(Point::ZERO);
    }

    /// Shows only the items containing `query`.
    ///
    /// The match is case-insensitive; an empty query shows every item.
    pub fn set_filter(&mut self, query: impl Into<String>) {
        self.filter = query.into();
        self.apply_filter();
        self.scroller.scroll_to(Point::ZERO);
    }

    /// The current filter text.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Clears the filter and shows every item again.
    pub fn clear_filter(&mut self) {
        self.set_filter(String::new());
    }

    /// Recomputes the visible items from the current filter.
    fn apply_filter(&mut self) {
        let needle = self.filter.trim().to_lowercase();
        self.visible = if needle.is_empty() {
            (0..self.items.len()).collect()
        } else {
            self.items
                .iter()
                .enumerate()
                .filter(|(_, item)| item.to_lowercase().contains(&needle))
                .map(|(index, _)| index)
                .collect()
        };
        self.selection.clamp(self.visible.len());
        self.scroller
            .set_content_size(Size::new(0.0, self.content_height()));
    }

    pub fn selected(mut self, index: usize) -> Self {
        if index < self.visible.len() {
            self.selection.select_only(index);
        }
        self
    }

    /// Lets several rows be selected: Ctrl toggles a row, Shift selects the
    /// rows from the last one chosen, and Ctrl+A selects all.
    pub fn multi_select(mut self, enabled: bool) -> Self {
        self.multi = enabled;
        self
    }

    /// The items currently shown in the list.
    pub fn items_list(&self) -> &[String] {
        &self.items
    }

    /// The items matching the current filter, in display order.
    pub fn visible_items(&self) -> Vec<String> {
        self.visible
            .iter()
            .filter_map(|index| self.items.get(*index).cloned())
            .collect()
    }

    pub fn set_selected(&mut self, index: Option<usize>) {
        if index.is_some_and(|value| value >= self.visible.len()) {
            return;
        }
        self.selection.clear();
        if let Some(index) = index {
            self.selection.select_only(index);
        }
    }

    /// Reports the cursor's row to `on_activate`, if there is one.
    fn activate(&mut self) {
        if let (Some(index), Some(callback)) = (self.selection.cursor(), self.on_activate.as_mut())
        {
            callback(index);
        }
    }

    /// The row the keys move: the last one chosen.
    pub fn selected_index(&self) -> Option<usize> {
        self.selection.cursor()
    }

    /// Every selected row, in order.
    pub fn selected_indices(&self) -> Vec<usize> {
        self.selection.indices().iter().copied().collect()
    }

    pub fn alternating(mut self, enabled: bool) -> Self {
        self.alternating = enabled;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    pub fn on_selection_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(Option<usize>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
        self
    }

    /// Runs with the cursor's index when a row is activated: by Enter, or by
    /// a double click. The callback must not touch the list itself.
    pub fn on_activate<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize) + 'static,
    {
        self.on_activate = Some(Box::new(callback));
        self
    }

    pub fn on_select<F>(self, callback: F) -> Self
    where
        F: FnMut(Option<usize>) + 'static,
    {
        self.on_selection_changed(callback)
    }

    /// Whether the rows do not all fit, so a vertical scroll bar shows.
    pub fn scrolls(&self) -> bool {
        self.scroller.scrollbar_rects().0.is_some()
    }

    pub fn scroll_offset(&self) -> f32 {
        self.scroller.offset().y
    }

    pub fn set_scroll_offset(&mut self, offset: f32) {
        self.scroller.scroll_to(Point::new(0.0, offset));
    }

    pub fn auto_repeat_tick(&mut self, ctx: &mut EventCtx, now: Instant) -> Option<Instant> {
        self.scroller.auto_repeat_tick(ctx, now)
    }

    /// The least the list can be: its width, with the text, a margin and a
    /// bar; and its height, with a row and a whole scroll bar (both arrow
    /// buttons where the theme has them, and a thumb of the theme's minimum).
    fn minimum(&self, theme: &dyn crate::Theme, text_width: f32) -> Size {
        let thickness = theme.scrollbar_thickness();
        let buttons = if theme.scrollbar_buttons() {
            2.0 * thickness
        } else {
            0.0
        };
        let bar = buttons + 2.0 * thickness;
        Size::new(
            (text_width + 24.0 + thickness).max(self.min_width),
            self.item_height.max(bar),
        )
    }

    /// The height of a list given none: a few rows.
    fn default_height(&self) -> f32 {
        self.item_height * DEFAULT_ROWS
    }

    fn content_height(&self) -> f32 {
        self.visible.len() as f32 * self.item_height
    }

    fn item_rect(&self, index: usize) -> Rect {
        let viewport = self.scroller.viewport();
        Rect::new(
            viewport.x,
            viewport.y + index as f32 * self.item_height - self.scroll_offset(),
            viewport.width,
            self.item_height,
        )
    }

    fn item_index_at(&self, position: Point) -> Option<usize> {
        let viewport = self.scroller.viewport();
        if position.y < viewport.y || position.y >= viewport.bottom() {
            return None;
        }
        let index =
            ((position.y - viewport.y + self.scroll_offset()) / self.item_height).floor() as usize;
        (index < self.visible.len()).then_some(index)
    }

    fn scroll_to(&mut self, index: usize) {
        let item = Rect::new(0.0, index as f32 * self.item_height, 0.0, self.item_height);
        self.scroller.scroll_into_view(item);
    }

    /// How many items a page holds.
    fn page(&self) -> usize {
        (self.scroller.viewport().height / self.item_height).max(1.0) as usize
    }

    /// Changes the selection with `change`; if it moved, reports the cursor.
    fn change(&mut self, ctx: &mut EventCtx, change: impl FnOnce(&mut Selection)) {
        let before = (self.selection.indices().clone(), self.selection.cursor());
        change(&mut self.selection);
        if before == (self.selection.indices().clone(), self.selection.cursor()) {
            return;
        }
        if let Some(callback) = self.on_selection_changed.as_mut() {
            callback(self.selection.cursor());
        }
        ctx.invalidate();
    }
}

impl Widget for ListView {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("items".into(), self.items.clone().into());
        if let Some(selected) = self.selection.cursor() {
            json.insert("selected".into(), selected.into());
        }
        if !self.filter.is_empty() {
            json.insert("filter".into(), self.filter.clone().into());
        }
        json.insert("alternating".into(), self.alternating.into());
        json.insert("min_width".into(), f32_to_json(self.min_width));
        json
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        self.item_height = theme.list_item_height();
        let font = crate::FontSpec::new(theme.font_size());
        let mut max_text_width = 0.0f32;
        for index in &self.visible {
            let size = ctx.measure_text(&self.items[*index], &font);
            max_text_width = max_text_width.max(size.width);
        }
        self.minimum(theme.as_ref(), max_text_width)
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        self.item_height = ctx.theme().list_item_height();
        let thickness = ctx.theme().scrollbar_thickness();
        self.scroller.set_scrollbar_thickness(thickness);
        // The rows are the theme's height now: the content is their total.
        self.scroller
            .set_content_size(Size::new(0.0, self.content_height()));
        self.scroller.arrange(bounds);
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Expanding)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        let theme = ctx.theme();
        self.item_height = theme.list_item_height();
        let font = crate::FontSpec::new(theme.font_size());
        let mut max_text_width: f32 = 0.0;
        for index in &self.visible {
            let size = ctx.measure_text(&self.items[*index], &font);
            max_text_width = max_text_width.max(size.width);
        }

        let viewport_height = if available.height.is_finite() && available.height > 0.0 {
            available.height
        } else {
            self.default_height()
        };

        let content_height = self.content_height();
        let scrollable = content_height > viewport_height + 0.5;
        let bar = if scrollable {
            theme.scrollbar_thickness()
        } else {
            0.0
        };
        let width = (max_text_width + 24.0 + bar).max(self.min_width);
        let width = if available.width.is_finite() {
            width.min(available.width).max(0.0)
        } else {
            width
        };
        // The list is never given less than its minimum.
        let min = self.minimum(theme.as_ref(), max_text_width);
        let width = width.max(min.width);
        let height = if available.height.is_finite() {
            available.height
        } else {
            content_height.clamp(self.item_height, self.default_height())
        };
        Size::new(width, height.max(min.height))
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let bounds = ctx.bounds;

        let is_focused = ctx.state.focused && ctx.state.window_active;
        theme.draw_list_background(&mut *ctx.rasterizer, bounds, is_focused);

        // Inside the frame, its corners rounded as the frame's: the rows
        // and the scroll bar do not paint over them (GTK's
        // `overflow: hidden`).
        let (inside, radius) = theme.frame_inside(bounds, FrameKind::Normal);
        ctx.rasterizer.push_round_clip(inside, radius);
        let viewport = self.scroller.viewport();
        ctx.rasterizer.push_clip(viewport);

        let first = (self.scroll_offset() / self.item_height).floor() as usize;
        let last = (((self.scroll_offset() + viewport.height) / self.item_height).ceil() as usize)
            .min(self.visible.len());
        let font = crate::FontSpec::new(theme.font_size());
        for index in first..last {
            let spec = ListItemSpec {
                text: &self.items[self.visible[index]],
                index,
                selected: self.selection.contains(index),
                hovered: self.hovered == Some(index),
                alternating: self.alternating,
                font: font.clone(),
            };
            theme.draw_list_item(&mut *ctx.rasterizer, self.item_rect(index), &spec);
        }

        ctx.rasterizer.pop_clip();
        self.scroller.paint(ctx);
        ctx.rasterizer.pop_clip();
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }
        if let Event::CursorMoved { position } = event
            && self.scroller.is_over_scrollbar(*position)
            && self.hovered.take().is_some()
        {
            ctx.invalidate();
        }
        if self.scroller.event(ctx, event) {
            return true;
        }

        let bounds = ctx.bounds;
        match event {
            Event::CursorMoved { position } if bounds.contains(*position) => {
                let hovered = self.item_index_at(*position);
                if hovered != self.hovered {
                    self.hovered = hovered;
                    ctx.invalidate();
                }
                true
            }
            // At either end: still the list's, it does not scroll its parent.
            Event::MouseWheel { position, .. } if bounds.contains(*position) => true,
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if bounds.contains(*position) => {
                ctx.request_focus();
                if let Some(index) = self.item_index_at(*position) {
                    let modifiers = ctx.modifiers();
                    let multi = self.multi;
                    self.change(ctx, |selection| {
                        if multi && modifiers.ctrl {
                            selection.toggle(index);
                        } else if multi && modifiers.shift {
                            selection.extend_to(index);
                        } else {
                            selection.select_only(index);
                        }
                    });
                    // A second press on the same row soon after the first activates it.
                    let now = ctx.now();
                    let double = matches!(
                        self.last_click,
                        Some((last, when)) if last == index
                            && now.duration_since(when) <= ctx.theme().double_click_time()
                    );
                    self.last_click = if double { None } else { Some((index, now)) };
                    if double {
                        self.activate();
                    }
                }
                true
            }
            Event::KeyDown { key, modifiers } if ctx.state.focused => {
                let len = self.visible.len();
                let page = self.page();
                let cursor = self.selection.cursor();
                if let (Key::Character('a'), true, true) = (key, modifiers.ctrl, self.multi) {
                    self.change(ctx, |selection| selection.select_all(len));
                    return true;
                }
                if *key == Key::Enter {
                    if len > 0 {
                        self.activate();
                    }
                    return true;
                }
                let target = match key {
                    _ if len == 0 => return false,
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
                self.scroll_to(target);
                true
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    impl_widget_any!();
}

impl std::fmt::Debug for ListView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListView")
            .field("items", &self.items.len())
            .field("selected", &self.selection.cursor())
            .field("scroll_offset", &self.scroll_offset())
            .finish()
    }
}

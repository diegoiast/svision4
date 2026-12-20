// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{
    JsonName, JsonObject, JsonRead, Value, WidgetLoader, color_to_json, f32_to_json, parse_color,
    tab_title_from_json,
};
use crate::{
    Color, Event, FontSpec, Key, MouseButton, Point, Rect, Size, SizePolicy, SizePolicy2D, TabSpec,
    Ui, impl_widget_any,
    theme::TabClose,
    theme::TabOrientation,
    widget::{EventCtx, MeasureCtx, PaintCtx, Widget},
};

// FIXME: hardcoded values, move to the theme

/// Height of a horizontal tab strip / width of a vertical tab strip.
pub const TAB_HEIGHT: f32 = 17.0;
/// Vertical padding inside a tab.
const TAB_PADDING_Y: f32 = 6.0;
/// Horizontal padding inside a tab.
const TAB_PADDING_X: f32 = 16.0;
/// Smallest width of a tab.
const TAB_MIN_WIDTH: f32 = 36.0;
/// Side of a tab's close button.
const CLOSE_SIZE: f32 = 7.0;
/// Space between a tab's label and its close button.
const CLOSE_GAP: f32 = 6.0;
/// Extra room around the close button that still counts as a hit.
const CLOSE_HIT_SLOP: f32 = 2.0;

/// Per-tab state besides the title, parallel to `TabBar::titles`.
#[derive(Clone, Debug)]
struct TabExtra {
    background: Option<Color>,
    /// Whether this tab shows a close button when the bar is closable.
    closable: bool,
    /// Whether a [`TabWidget`](crate::TabWidget) fills this tab's page with
    /// the theme's background before painting it.
    page_background: bool,
    /// Shown while the pointer rests on the tab.
    tooltip: Option<String>,
}

impl Default for TabExtra {
    fn default() -> Self {
        Self {
            background: None,
            closable: true,
            page_background: true,
            tooltip: None,
        }
    }
}

type TabChangeHandler = Box<dyn FnMut(usize, &mut EventCtx)>;

/// A horizontal strip of tabs.
///
/// The bar owns its titles and the current selection; it does not use child
/// widgets. Clicking a tab (or using the arrow keys while it has focus)
/// selects it and fires the [`on_change`](Self::on_change) callback.
///
/// A `TabBar` is usually paired with a [`Stack`](crate::Stack) to switch
/// between pages; [`TabWidget`](crate::TabWidget) bundles both.
pub struct TabBar {
    titles: Vec<String>,
    extras: Vec<TabExtra>,
    selected: usize,
    hovered: Option<usize>,
    /// Tab whose close button is under the pointer.
    hovered_close: Option<usize>,
    /// Tab whose close button is pressed: it closes the tab on release
    /// over it ([`TabWidget`](crate::TabWidget) acts on it).
    pressed_close: Option<usize>,
    /// Whether tabs show close buttons.
    closable: bool,
    font_size: Option<f32>,
    orientation: TabOrientation,
    on_change: Option<TabChangeHandler>,
    measured: Vec<Size>,
    tab_rects: Vec<Rect>,
    tab_padding_h: f32,
    tab_padding_v: f32,
    scroll_offset: f32,
    /// Tab being dragged and how far it is moved along the strip.
    drag: Option<(usize, f32)>,
}

impl TabBar {
    /// Made from Export to JSON ([`crate::json`]).
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let tabs = json
            .get_array("tabs")
            .map(Vec::as_slice)
            .unwrap_or_default();
        let titles = tabs.iter().map(tab_title_from_json);
        let mut bar = Self::new(titles.collect::<Vec<_>>());
        if let Some(closable) = json.get_bool("closable") {
            bar.closable = closable;
        }
        for (index, tab) in tabs.iter().enumerate() {
            if let Some(closable) = tab.get("closable").and_then(Value::as_bool) {
                bar.set_tab_closable(index, closable);
            }
            if let Some(color) = tab.get("background").and_then(Value::as_str) {
                bar.set_tab_background(index, parse_color(color));
            }
            if let Some(text) = tab.get("tooltip").and_then(Value::as_str) {
                bar.set_tab_tooltip(index, Some(text.to_string()));
            }
        }
        bar.font_size = json.get_f32("font_size");
        if let Some(orientation) = json.get_name("orientation") {
            bar.orientation = orientation;
        }
        if let Some(selected) = json.get_usize("selected") {
            bar.set_selected(selected);
        }
        bar
    }

    /// Creates a bar with the given tab titles.
    pub fn new<I, S>(titles: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let titles: Vec<String> = titles
            .into_iter()
            .map(|title| title.as_ref().to_string())
            .collect();
        Self {
            extras: vec![TabExtra::default(); titles.len()],
            titles,
            selected: 0,
            hovered: None,
            hovered_close: None,
            pressed_close: None,
            closable: false,
            font_size: None,
            orientation: TabOrientation::North,
            on_change: None,
            measured: Vec::new(),
            tab_rects: Vec::new(),
            tab_padding_h: TAB_PADDING_X,
            tab_padding_v: TAB_PADDING_Y,
            scroll_offset: 0.0,
            drag: None,
        }
    }

    /// Appends a tab and returns the bar.
    pub fn add_tab(mut self, title: impl Into<String>) -> Self {
        self.titles.push(title.into());
        self.extras.push(TabExtra::default());
        self
    }

    /// The tab titles.
    pub fn titles(&self) -> &[String] {
        &self.titles
    }

    /// Replaces the tab titles, keeping the current selection in range.
    pub fn set_titles<I, S>(&mut self, titles: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.titles = titles
            .into_iter()
            .map(|title| title.as_ref().to_string())
            .collect();
        self.extras.resize(self.titles.len(), TabExtra::default());
        self.hovered_close = None;
        self.pressed_close = None;
        if self.selected >= self.titles.len() {
            self.selected = self.titles.len().saturating_sub(1);
        }
        self.measured.clear();
        self.tab_rects.clear();
    }

    /// The title of one tab.
    pub fn tab_title(&self, index: usize) -> Option<&str> {
        self.titles.get(index).map(String::as_str)
    }

    /// Renames one tab. Returns `false` if there is no such tab.
    pub fn set_tab_title(&mut self, index: usize, title: impl Into<String>) -> bool {
        let Some(slot) = self.titles.get_mut(index) else {
            return false;
        };
        *slot = title.into();
        // The new title is measured at the next layout.
        self.measured.clear();
        self.tab_rects.clear();
        true
    }

    /// Index of the selected tab.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Selects a tab programmatically. Does not fire the change callback.
    ///
    /// Returns `true` when the selection changed.
    pub fn set_selected(&mut self, index: usize) -> bool {
        if index >= self.titles.len() || index == self.selected {
            return false;
        }
        self.selected = index;
        true
    }

    /// Moves the tab at `from` to `to`, shifting the tabs in between. The
    /// selection follows the selected tab. Returns `false` if either index is
    /// out of range.
    pub fn move_tab(&mut self, from: usize, to: usize) -> bool {
        let len = self.titles.len();
        if from >= len || to >= len {
            return false;
        }
        if from == to {
            return true;
        }
        let title = self.titles.remove(from);
        self.titles.insert(to, title);
        let extra = self.extras.remove(from);
        self.extras.insert(to, extra);
        if from < self.measured.len() && to < self.measured.len() {
            let size = self.measured.remove(from);
            self.measured.insert(to, size);
        }
        self.selected = moved_index(self.selected, from, to);
        self.hovered = self.hovered.map(|index| moved_index(index, from, to));
        self.hovered_close = None;
        self.pressed_close = None;
        if let Some((index, offset)) = self.drag {
            self.drag = Some((moved_index(index, from, to), offset));
        }
        true
    }

    /// Shows `index` displaced by `offset` along the strip, as while dragging
    /// it. Takes effect at the next tab layout.
    pub(crate) fn set_drag(&mut self, drag: Option<(usize, f32)>) {
        self.drag = drag;
    }

    /// Inserts a tab at `index` (clamped to the number of tabs). The selected
    /// tab stays selected. Returns the index the tab got.
    pub fn insert_tab(&mut self, index: usize, title: impl Into<String>) -> usize {
        let index = index.min(self.titles.len());
        let was_empty = self.titles.is_empty();
        self.titles.insert(index, title.into());
        self.extras.insert(index, TabExtra::default());
        // Measured sizes are refreshed at the next layout.
        self.measured.clear();
        self.tab_rects.clear();
        if !was_empty && index <= self.selected {
            self.selected += 1;
        }
        self.hovered = None;
        self.hovered_close = None;
        self.pressed_close = None;
        self.drag = None;
        index
    }

    /// Removes the tab at `index`. When it was selected, the tab that takes
    /// its place (or the new last one) is selected. Returns `false` if there
    /// is no such tab.
    pub fn remove_tab(&mut self, index: usize) -> bool {
        if index >= self.titles.len() {
            return false;
        }
        self.titles.remove(index);
        self.extras.remove(index);
        self.measured.clear();
        self.tab_rects.clear();
        if index < self.selected {
            self.selected -= 1;
        }
        self.selected = self.selected.min(self.titles.len().saturating_sub(1));
        self.hovered = None;
        self.hovered_close = None;
        self.pressed_close = None;
        self.drag = None;
        true
    }

    /// The background color of a tab, if it has its own.
    pub fn tab_background(&self, index: usize) -> Option<Color> {
        self.extras.get(index).and_then(|extra| extra.background)
    }

    /// Gives a tab its own background color, or back the theme's with `None`.
    /// Returns `false` if there is no such tab.
    pub fn set_tab_background(&mut self, index: usize, color: Option<Color>) -> bool {
        match self.extras.get_mut(index) {
            Some(extra) => {
                extra.background = color;
                true
            }
            None => false,
        }
    }

    /// Lets go of the hovered tab and its close button. Returns whether one
    /// was hovered.
    pub(crate) fn clear_hover(&mut self) -> bool {
        let was = self.hovered.is_some() || self.hovered_close.is_some();
        self.hovered = None;
        self.hovered_close = None;
        was
    }

    /// Gives a tab a tooltip, shown while the pointer rests on it, or none
    /// with `None`. Returns `false` if there is no such tab.
    pub fn set_tab_tooltip(&mut self, index: usize, text: Option<String>) -> bool {
        match self.extras.get_mut(index) {
            Some(extra) => {
                extra.tooltip = text;
                true
            }
            None => false,
        }
    }

    /// The tooltip of a tab, if it has one.
    pub fn tab_tooltip(&self, index: usize) -> Option<String> {
        self.extras
            .get(index)
            .and_then(|extra| extra.tooltip.clone())
    }

    /// Whether a tab widget fills this tab's page with the background.
    pub(crate) fn page_background(&self, index: usize) -> bool {
        self.extras
            .get(index)
            .is_none_or(|extra| extra.page_background)
    }

    pub(crate) fn set_page_background(&mut self, index: usize, draw: bool) -> bool {
        match self.extras.get_mut(index) {
            Some(extra) => {
                extra.page_background = draw;
                true
            }
            None => false,
        }
    }

    /// Whether tabs show a close button. Off by default. Clicking it does
    /// not close anything by itself; [`TabWidget`](crate::TabWidget) acts on
    /// it.
    pub fn closable(mut self, closable: bool) -> Self {
        self.set_closable(closable);
        self
    }

    pub fn set_closable(&mut self, closable: bool) {
        self.closable = closable;
        self.hovered_close = None;
        self.pressed_close = None;
        self.tab_rects.clear();
    }

    pub fn is_closable(&self) -> bool {
        self.closable
    }

    /// Lets one tab opt out of (or back into) its close button, for when the
    /// bar is closable. Returns `false` if there is no such tab.
    pub fn set_tab_closable(&mut self, index: usize, closable: bool) -> bool {
        match self.extras.get_mut(index) {
            Some(extra) => {
                extra.closable = closable;
                self.hovered_close = None;
                self.pressed_close = None;
                self.tab_rects.clear();
                true
            }
            None => false,
        }
    }

    /// Whether a tab shows a close button: the bar is closable and the tab
    /// did not opt out.
    pub fn is_tab_closable(&self, index: usize) -> bool {
        self.closable && self.extras.get(index).is_some_and(|extra| extra.closable)
    }

    /// Room a tab's close button takes along its label.
    fn close_extra(&self, index: usize) -> f32 {
        if self.is_tab_closable(index) {
            CLOSE_SIZE + CLOSE_GAP
        } else {
            0.0
        }
    }

    /// The close button of a tab, if it has one and has been laid out.
    ///
    /// It sits at the end of the label: right of it for horizontal text, at
    /// the top of a West tab (its text reads upwards) and at the bottom of an
    /// East tab.
    pub fn close_rect(&self, index: usize) -> Option<Rect> {
        if !self.is_tab_closable(index) {
            return None;
        }
        let rect = *self.tab_rects.get(index)?;
        let text = self.measured.get(index).copied().unwrap_or(Size::ZERO);
        let (x, y) = match self.orientation {
            TabOrientation::North | TabOrientation::South => (
                rect.x + self.tab_padding_h + text.width + CLOSE_GAP,
                rect.y + (rect.height - CLOSE_SIZE) / 2.0,
            ),
            TabOrientation::West => (
                rect.x + (rect.width - CLOSE_SIZE) / 2.0,
                rect.y + self.tab_padding_h,
            ),
            TabOrientation::East => (
                rect.x + (rect.width - CLOSE_SIZE) / 2.0,
                rect.bottom() - self.tab_padding_h - CLOSE_SIZE,
            ),
            TabOrientation::WestVertical | TabOrientation::EastVertical => (
                rect.right() - self.tab_padding_h - CLOSE_SIZE,
                rect.y + (rect.height - CLOSE_SIZE) / 2.0,
            ),
        };
        Some(Rect::new(x, y, CLOSE_SIZE, CLOSE_SIZE))
    }

    /// The tab whose close button is pressed, if any.
    pub(crate) fn pressed_close(&self) -> Option<usize> {
        self.pressed_close
    }

    /// Presses or releases (`None`) a tab's close button.
    pub(crate) fn set_pressed_close(&mut self, index: Option<usize>) {
        self.pressed_close = index;
    }

    /// The tab whose close button is at `position`.
    pub fn close_index_at(&self, position: Point) -> Option<usize> {
        let index = self.tab_index_at(position)?;
        let rect = self.close_rect(index)?;
        let hit = Rect::new(
            rect.x - CLOSE_HIT_SLOP,
            rect.y - CLOSE_HIT_SLOP,
            rect.width + CLOSE_HIT_SLOP * 2.0,
            rect.height + CLOSE_HIT_SLOP * 2.0,
        );
        hit.contains(position).then_some(index)
    }

    /// Callback fired when the user selects another tab.
    pub fn on_change<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    pub fn orientation(mut self, orientation: TabOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn set_orientation(&mut self, orientation: TabOrientation) {
        self.orientation = orientation;
    }

    pub fn orientation_value(&self) -> TabOrientation {
        self.orientation
    }

    fn font(&self, default_size: f32) -> FontSpec {
        FontSpec::new(self.font_size.unwrap_or(default_size))
    }

    /// Measures the tab titles against the current theme.
    pub(crate) fn measure_titles(&mut self, ui: &Ui) {
        let font = self.font(ui.theme().font_size());
        self.tab_padding_h = ui.theme().tab_padding_h();
        self.tab_padding_v = ui.theme().tab_padding_v();
        self.measured = self
            .titles
            .iter()
            .map(|title| ui.measure_text(title, &font))
            .collect();
    }

    pub fn set_scroll_offset(&mut self, offset: f32) {
        self.scroll_offset = offset.max(0.0);
    }

    pub fn scroll_offset(&self) -> f32 {
        self.scroll_offset
    }

    /// Computes the rectangle of every tab inside `bounds`.
    pub(crate) fn layout_tabs(&mut self, bounds: Rect) {
        self.layout_tabs_in(bounds, false);
    }

    /// Computes the rectangle of every tab inside `bounds`.
    ///
    /// When `fill_cross` is true, vertical tabs expand across `bounds.width`
    /// (used by [`TabWidget`](crate::TabWidget) so tabs match a strip widened
    /// by leading/trailing widgets).
    pub(crate) fn layout_tabs_in(&mut self, bounds: Rect, fill_cross: bool) {
        self.tab_rects.clear();
        let vertical = self.orientation.is_vertical();
        let thickness = if !vertical {
            bounds.height
        } else if fill_cross {
            bounds.width
        } else if self.orientation.is_rotated() {
            self.text_strip_thickness().min(bounds.width)
        } else {
            self.side_strip_thickness().min(bounds.width)
        };
        let mut pos = if vertical { bounds.y } else { bounds.x } - self.scroll_offset;
        for index in 0..self.measured.len() {
            let size = self.tab_main_size(index);
            self.tab_rects.push(if vertical {
                Rect::new(bounds.x, pos, thickness, size)
            } else {
                Rect::new(pos, bounds.y, size, thickness)
            });
            pos += size;
        }
        if let Some((index, offset)) = self.drag {
            let vertical = self.orientation.is_vertical();
            if let Some(rect) = self.tab_rects.get_mut(index) {
                if vertical {
                    rect.y += offset;
                } else {
                    rect.x += offset;
                }
            }
        }
    }

    /// The rectangle of a tab, if it has been laid out.
    pub fn tab_rect(&self, index: usize) -> Option<Rect> {
        self.tab_rects.get(index).copied()
    }

    /// The thickness of a strip whose tabs carry horizontal text: the text
    /// with the padding above and below it, and never less than the least.
    fn text_strip_thickness(&self) -> f32 {
        let text_height = self.measured.first().map_or(0.0, |size| size.height);
        (text_height + self.tab_padding_v * 2.0).max(TAB_HEIGHT)
    }

    fn side_strip_thickness(&self) -> f32 {
        // Horizontal text across a side strip: the close button widens it.
        self.measured
            .iter()
            .enumerate()
            .map(|(index, size)| {
                (size.width + self.tab_padding_h * 2.0 + self.close_extra(index)).max(TAB_MIN_WIDTH)
            })
            .fold(TAB_MIN_WIDTH, f32::max)
    }

    /// Length of a tab along the strip.
    pub fn tab_main_size(&self, index: usize) -> f32 {
        let Some(size) = self.measured.get(index) else {
            return TAB_HEIGHT;
        };
        if self.orientation.is_rotated() {
            size.width + self.tab_padding_h * 2.0 + self.close_extra(index)
        } else if self.orientation.is_vertical() {
            (size.height + self.tab_padding_v * 2.0).max(TAB_HEIGHT)
        } else {
            (size.width + self.tab_padding_h * 2.0 + self.close_extra(index)).max(TAB_MIN_WIDTH)
        }
    }

    pub fn total_tabs_main_size(&self) -> f32 {
        (0..self.measured.len())
            .map(|i| self.tab_main_size(i))
            .sum()
    }

    /// Strip size based on already-measured titles.
    pub fn measured_strip_size(&self) -> Size {
        let length = self.total_tabs_main_size().max(TAB_HEIGHT);
        if self.orientation.is_rotated() {
            Size::new(self.text_strip_thickness(), length)
        } else if self.orientation.is_vertical() {
            Size::new(self.side_strip_thickness(), length)
        } else {
            Size::new(self.total_tabs_main_size(), self.text_strip_thickness())
        }
    }

    pub(crate) fn tab_index_at(&self, position: Point) -> Option<usize> {
        self.tab_rects
            .iter()
            .position(|rect| rect.contains(position))
    }

    fn select(&mut self, index: usize, ctx: &mut EventCtx) {
        if index >= self.titles.len() || index == self.selected {
            return;
        }
        self.selected = index;
        if let Some(callback) = self.on_change.as_mut() {
            callback(index, ctx);
        }
        ctx.invalidate();
    }
}

impl Widget for TabBar {
    /// The tooltip of the tab under the pointer, if it has one.
    fn tooltip(&self) -> Option<String> {
        self.hovered.and_then(|index| self.tab_tooltip(index))
    }

    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        let tabs: Vec<Value> = (0..self.titles.len())
            .map(|index| {
                let mut tab = JsonObject::new();
                tab.insert("title".into(), self.titles[index].clone().into());
                tab.insert("closable".into(), self.is_tab_closable(index).into());
                if let Some(color) = self.tab_background(index) {
                    tab.insert("background".into(), color_to_json(color));
                }
                if let Some(text) = self.tab_tooltip(index) {
                    tab.insert("tooltip".into(), text.into());
                }
                Value::Object(tab)
            })
            .collect();
        json.insert("tabs".into(), tabs.into());
        json.insert("selected".into(), self.selected.into());
        json.insert("closable".into(), self.closable.into());
        if let Some(size) = self.font_size {
            json.insert("font_size".into(), f32_to_json(size));
        }
        json.insert("orientation".into(), self.orientation.json_name().into());
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        if self.orientation.is_vertical() {
            SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Minimum)
        } else {
            SizePolicy2D::new(SizePolicy::Minimum, SizePolicy::Fixed)
        }
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        self.measure_titles(&ctx.ui);
        let first = if self.measured.is_empty() {
            TAB_HEIGHT
        } else {
            self.tab_main_size(0)
        };
        if self.orientation.is_rotated() {
            Size::new(self.text_strip_thickness(), first.max(TAB_HEIGHT))
        } else if self.orientation.is_vertical() {
            Size::new(self.side_strip_thickness(), first.max(TAB_HEIGHT))
        } else {
            Size::new(first.max(TAB_MIN_WIDTH), self.text_strip_thickness())
        }
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        self.measure_titles(&ctx.ui);
        self.measured_strip_size()
    }

    fn arrange(&mut self, ctx: &mut crate::widget::ArrangeCtx, bounds: Rect) {
        self.measure_titles(&ctx.ui);
        let available = if self.orientation.is_vertical() {
            bounds.height
        } else {
            bounds.width
        };
        let max_scroll = (self.total_tabs_main_size() - available).max(0.0);
        self.scroll_offset = self.scroll_offset.clamp(0.0, max_scroll);
        self.layout_tabs(bounds);
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        if ctx.bounds.width <= 0.0 || ctx.bounds.height <= 0.0 {
            return;
        }
        let theme = ctx.theme.clone();
        let font = self.font(theme.font_size());

        let mut first_visible = None;
        let mut last_visible = None;
        for (index, rect) in self.tab_rects.iter().enumerate() {
            let visible = if self.orientation.is_vertical() {
                rect.bottom() > ctx.bounds.y + 0.5 && rect.y < ctx.bounds.bottom() - 0.5
            } else {
                rect.right() > ctx.bounds.x + 0.5 && rect.x < ctx.bounds.right() - 0.5
            };
            if visible {
                if first_visible.is_none() {
                    first_visible = Some(index);
                }
                last_visible = Some(index);
            }
        }

        let (Some(first), Some(last)) = (first_visible, last_visible) else {
            return;
        };

        let spec = |index: usize| {
            let title = self.titles.get(index)?;
            let rect = *self.tab_rects.get(index)?;
            Some(TabSpec {
                title,
                size: self.measured.get(index).copied().unwrap_or(Size::ZERO),
                rect,
                background: self.tab_background(index),
                close: self.close_rect(index).map(|rect| TabClose {
                    rect,
                    hovered: self.hovered_close == Some(index),
                    // Held down, and the pointer still over it.
                    pressed: self.pressed_close == Some(index) && self.hovered_close == Some(index),
                }),
            })
        };
        // A dragged tab is drawn last, on top of the tabs it slides over.
        let dragged = self.drag.map(|(index, _)| index);
        let indices: Vec<usize> = (first..=last).filter(|i| Some(*i) != dragged).collect();
        let tabs: Vec<TabSpec<'_>> = indices.iter().filter_map(|i| spec(*i)).collect();
        // Selected/hovered are positions in `tabs`, not tab indices.
        let position = |index: usize| indices.iter().position(|i| *i == index);
        let selected = position(self.selected).unwrap_or(usize::MAX);
        let hovered = self.hovered.and_then(position);

        ctx.rasterizer.push_clip(ctx.bounds);
        theme.draw_tabs(
            ctx.rasterizer,
            &tabs,
            selected,
            hovered,
            &font,
            self.orientation,
        );
        if let Some(tab) = dragged.and_then(spec) {
            let index = dragged.unwrap_or_default();
            let selected = if index == self.selected {
                0
            } else {
                usize::MAX
            };
            let hovered = (self.hovered == Some(index)).then_some(0);
            theme.draw_tabs(
                ctx.rasterizer,
                &[tab],
                selected,
                hovered,
                &font,
                self.orientation,
            );
        }
        ctx.rasterizer.pop_clip();
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }

        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if ctx.bounds.contains(*position) => {
                ctx.request_focus();
                // A press on a close button is a close request, not a
                // selection; the owner (TabWidget) acts on it.
                if self.close_index_at(*position).is_none()
                    && let Some(index) = self.tab_index_at(*position)
                {
                    self.select(index, ctx);
                }
                true
            }
            Event::CursorMoved { position } => {
                let hovered = if ctx.bounds.contains(*position) {
                    self.tab_index_at(*position)
                } else {
                    None
                };
                let hovered_close = if ctx.bounds.contains(*position) {
                    self.close_index_at(*position)
                } else {
                    None
                };
                if hovered != self.hovered || hovered_close != self.hovered_close {
                    self.hovered = hovered;
                    self.hovered_close = hovered_close;
                    ctx.invalidate();
                }
                false
            }
            Event::MouseWheel {
                position,
                delta_x,
                delta_y,
            } if ctx.bounds.contains(*position) => {
                let available = if self.orientation.is_vertical() {
                    ctx.bounds.height
                } else {
                    ctx.bounds.width
                };
                let max_scroll = (self.total_tabs_main_size() - available).max(0.0);
                if max_scroll <= 0.5 {
                    return false;
                }
                let delta = if self.orientation.is_vertical() {
                    *delta_y
                } else if delta_x.abs() > delta_y.abs() {
                    *delta_x
                } else {
                    *delta_y
                };
                if delta == 0.0 {
                    return false;
                }
                let next = (self.scroll_offset - delta * 24.0).clamp(0.0, max_scroll);
                if (next - self.scroll_offset).abs() > f32::EPSILON {
                    self.scroll_offset = next;
                    self.layout_tabs(ctx.bounds);
                    ctx.invalidate();
                }
                true
            }
            // FIXME: alt+left/right? tab? need to think about tab navigation
            Event::KeyDown { key, .. } if ctx.state.focused => {
                let last = self.titles.len().saturating_sub(1);
                let vertical = self.orientation.is_vertical();
                let (prev_key, next_key) = if vertical {
                    (Key::Up, Key::Down)
                } else {
                    (Key::Left, Key::Right)
                };
                match key {
                    k if *k == prev_key => {
                        let next = if self.selected == 0 {
                            last
                        } else {
                            self.selected - 1
                        };
                        self.select(next, ctx);
                        true
                    }
                    k if *k == next_key => {
                        let next = if self.selected >= last {
                            0
                        } else {
                            self.selected + 1
                        };
                        self.select(next, ctx);
                        true
                    }
                    Key::Home => {
                        self.select(0, ctx);
                        true
                    }
                    Key::End => {
                        self.select(last, ctx);
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    impl_widget_any!();
}

/// Where the tab at `index` ends up after moving the tab at `from` to `to`.
fn moved_index(index: usize, from: usize, to: usize) -> usize {
    if index == from {
        to
    } else if from < index && index <= to {
        index - 1
    } else if to <= index && index < from {
        index + 1
    } else {
        index
    }
}

// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    impl_widget_any,
    widget::{ArrangeCtx, MeasureCtx, PaintCtx, Widget},
    widgets::{Stack, TabBar, TabOrientation, TAB_HEIGHT},
    ButtonState, Event, EventCtx, Point, Rect, Size, SizePolicy, SizePolicy2D, WidgetState,
};

type TabChangeHandler = Box<dyn FnMut(usize, &mut EventCtx)>;

// FIXME: add support for colored buttons
// FIXME: add support for alt+{0-9}
// FIXME: add support for icons
// FIXME: add support for reorder
// FIXME: add support for tooltips

/// A tabbed container: a tab bar on top and a stack of pages below.
///
/// The widget is assembled from two parts:
///
/// * a [`TabBar`] that draws the tabs and tracks the selection, and
/// * a [`Stack`] that holds the pages and shows only the selected one.
///
/// The pages are the children of the tab widget and are shown in the order they
/// were added; the tab titles are given to [`TabWidget::new`].
///
/// ```
/// use svision_core::prelude::*;
///
/// let ui = Ui::new();
/// let root = ui.set_root(Column::new());
/// let tabs = ui.add_child(&root, TabWidget::new(["Songs", "Albums"]));
/// ui.add_child(&tabs, Label::new("Songs"));
/// ui.add_child(&tabs, Label::new("Albums"));
/// ```
pub struct TabWidget {
    tab_bar: TabBar,
    stack: Stack,
    orientation: TabOrientation,
    on_change: Option<TabChangeHandler>,
    leading_widget: Option<Box<dyn Widget>>,
    trailing_widget: Option<Box<dyn Widget>>,
    leading_rect: Rect,
    trailing_rect: Rect,
    leading_size: Size,
    trailing_size: Size,
    leading_state: WidgetState,
    trailing_state: WidgetState,
    prev_rect: Rect,
    next_rect: Rect,
    prev_state: WidgetState,
    next_state: WidgetState,
    show_scroll_buttons: bool,
}

impl TabWidget {
    /// Creates a tab widget with the given tab titles.
    ///
    /// One child widget must be added per tab; the children are the pages and
    /// are shown in the order they were added.
    pub fn new<I, S>(titles: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self {
            tab_bar: TabBar::new(titles),
            stack: Stack::new(),
            orientation: TabOrientation::North,
            on_change: None,
            leading_widget: None,
            trailing_widget: None,
            leading_rect: Rect::ZERO,
            trailing_rect: Rect::ZERO,
            leading_size: Size::ZERO,
            trailing_size: Size::ZERO,
            leading_state: WidgetState::default(),
            trailing_state: WidgetState::default(),
            prev_rect: Rect::ZERO,
            next_rect: Rect::ZERO,
            prev_state: WidgetState::default(),
            next_state: WidgetState::default(),
            show_scroll_buttons: false,
        }
    }

    /// The tab titles.
    pub fn titles(&self) -> &[String] {
        self.tab_bar.titles()
    }

    /// Replaces the tab titles.
    pub fn set_titles<I, S>(&mut self, titles: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.tab_bar.set_titles(titles);
    }

    /// Index of the selected tab.
    pub fn selected(&self) -> usize {
        self.tab_bar.selected()
    }

    /// Selects a tab programmatically. Does not fire the change callback.
    pub fn set_selected(&mut self, index: usize) -> bool {
        let changed = self.tab_bar.set_selected(index);
        if changed {
            self.stack.set_current(index);
        }
        changed
    }

    /// Callback fired when the user selects another tab.
    pub fn on_change<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
        self
    }

    pub fn orientation(mut self, orientation: TabOrientation) -> Self {
        self.orientation = orientation;
        self.tab_bar.set_orientation(orientation);
        self
    }

    pub fn set_orientation(&mut self, orientation: TabOrientation) {
        self.orientation = orientation;
        self.tab_bar.set_orientation(orientation);
    }

    pub fn orientation_value(&self) -> TabOrientation {
        self.orientation
    }

    /// Height of the tab strip.
    pub const fn tab_bar_height() -> f32 {
        TAB_HEIGHT
    }

    /// Sets a widget displayed before the tabs in the tab strip.
    pub fn leading<W: Widget + 'static>(mut self, widget: W) -> Self {
        self.leading_widget = Some(Box::new(widget));
        self
    }

    /// Sets a widget displayed after the tabs in the tab strip.
    pub fn trailing<W: Widget + 'static>(mut self, widget: W) -> Self {
        self.trailing_widget = Some(Box::new(widget));
        self
    }

    /// Sets or replaces the leading strip widget.
    pub fn set_leading<W: Widget + 'static>(&mut self, widget: W) {
        self.leading_widget = Some(Box::new(widget));
    }

    /// Sets or replaces the trailing strip widget.
    pub fn set_trailing<W: Widget + 'static>(&mut self, widget: W) {
        self.trailing_widget = Some(Box::new(widget));
    }

    pub fn clear_leading(&mut self) {
        self.leading_widget = None;
        self.leading_rect = Rect::ZERO;
    }

    pub fn clear_trailing(&mut self) {
        self.trailing_widget = None;
        self.trailing_rect = Rect::ZERO;
    }

    /// The rectangle of a tab, if it has been laid out.
    pub fn tab_rect(&self, index: usize) -> Option<Rect> {
        self.tab_bar.tab_rect(index)
    }

    fn strip_rect(&self, bounds: Rect, strip_size: Size) -> Rect {
        match self.orientation {
            TabOrientation::North => Rect::new(
                bounds.x,
                bounds.y,
                bounds.width,
                strip_size.height.min(bounds.height),
            ),
            TabOrientation::South => {
                let h = strip_size.height.min(bounds.height);
                Rect::new(bounds.x, bounds.bottom() - h, bounds.width, h)
            }
            TabOrientation::West | TabOrientation::WestVertical => Rect::new(
                bounds.x,
                bounds.y,
                strip_size.width.min(bounds.width),
                bounds.height,
            ),
            TabOrientation::East | TabOrientation::EastVertical => {
                let w = strip_size.width.min(bounds.width);
                Rect::new(bounds.right() - w, bounds.y, w, bounds.height)
            }
        }
    }

    fn content_rect(&self, bounds: Rect, strip_size: Size) -> Rect {
        match self.orientation {
            TabOrientation::North => {
                let h = strip_size.height.min(bounds.height);
                Rect::new(
                    bounds.x,
                    bounds.y + h,
                    bounds.width,
                    (bounds.height - h).max(0.0),
                )
            }
            TabOrientation::South => {
                let h = strip_size.height.min(bounds.height);
                Rect::new(
                    bounds.x,
                    bounds.y,
                    bounds.width,
                    (bounds.height - h).max(0.0),
                )
            }
            TabOrientation::West | TabOrientation::WestVertical => {
                let w = strip_size.width.min(bounds.width);
                Rect::new(
                    bounds.x + w,
                    bounds.y,
                    (bounds.width - w).max(0.0),
                    bounds.height,
                )
            }
            TabOrientation::East | TabOrientation::EastVertical => {
                let w = strip_size.width.min(bounds.width);
                Rect::new(
                    bounds.x,
                    bounds.y,
                    (bounds.width - w).max(0.0),
                    bounds.height,
                )
            }
        }
    }

    fn measure_strip_widget(widget: &mut Option<Box<dyn Widget>>, ctx: &mut MeasureCtx, rotated: bool, strip_thickness: f32) -> Size {
        if let Some(w) = widget.as_mut() {
            let mut sz = w.measure(ctx, Size::new(f32::INFINITY, f32::INFINITY));
            if rotated && strip_thickness > 0.0 {
                // For vertical-text side tabs, make the strip widget square to the strip thickness.
                sz.width = strip_thickness;
                sz.height = strip_thickness;
            }
            sz
        } else {
            Size::ZERO
        }
    }

    fn arrange_strip_widgets(&mut self, strip: Rect) {
        let vertical = self.orientation.is_vertical();
        let rotated = self.orientation.is_rotated();
        self.leading_rect = Rect::ZERO;
        self.trailing_rect = Rect::ZERO;

        if self.leading_widget.is_some() {
            let sz = self.leading_size;
            if vertical {
                // For rotated (vertical-text) tabs the strip thickness is the
                // header height, so the button should be square to that thickness.
                let h = if rotated { strip.width.min(strip.height) } else { sz.height.min(strip.height) };
                self.leading_rect = Rect::new(strip.x, strip.y, strip.width, h);
            } else {
                let w0 = sz.width.min(strip.width);
                self.leading_rect = Rect::new(strip.x, strip.y, w0, strip.height);
            }
        }

        if self.trailing_widget.is_some() {
            let sz = self.trailing_size;
            if vertical {
                let h = if rotated { strip.width.min(strip.height) } else { sz.height.min(strip.height) };
                self.trailing_rect = Rect::new(strip.x, strip.bottom() - h, strip.width, h);
            } else {
                let w0 = sz.width.min(strip.width);
                self.trailing_rect = Rect::new(strip.right() - w0, strip.y, w0, strip.height);
            }
        }
    }

    fn tabs_area(&self, strip: Rect) -> Rect {
        let vertical = self.orientation.is_vertical();
        let lead = if vertical { self.leading_rect.height } else { self.leading_rect.width };
        let trail = if vertical { self.trailing_rect.height } else { self.trailing_rect.width };
        let mut start = lead;
        let mut end = trail;
        if self.show_scroll_buttons {
            let btn = self.nav_button_size(strip);
            // prev is after leading, next is before trailing
            start += btn;
            end += btn;
        }
        if vertical {
            let y = strip.y + start;
            let h = (strip.height - start - end).max(0.0);
            Rect::new(strip.x, y, strip.width, h)
        } else {
            let x = strip.x + start;
            let w = (strip.width - start - end).max(0.0);
            Rect::new(x, strip.y, w, strip.height)
        }
    }

    fn nav_button_size(&self, strip: Rect) -> f32 {
        // Square-ish button based on strip thickness.
        if self.orientation.is_vertical() {
            strip.width.min(28.0).max(20.0)
        } else {
            strip.height.min(28.0).max(20.0)
        }
    }

    fn layout_nav_buttons(&mut self, strip: Rect) {
        self.prev_rect = Rect::ZERO;
        self.next_rect = Rect::ZERO;
        if !self.show_scroll_buttons {
            return;
        }
        let vertical = self.orientation.is_vertical();
        let btn = self.nav_button_size(strip);
        let lead = if vertical { self.leading_rect.height } else { self.leading_rect.width };
        let trail = if vertical { self.trailing_rect.height } else { self.trailing_rect.width };
        if vertical {
            self.prev_rect = Rect::new(strip.x, strip.y + lead, strip.width, btn);
            self.next_rect = Rect::new(strip.x, strip.bottom() - trail - btn, strip.width, btn);
        } else {
            self.prev_rect = Rect::new(strip.x + lead, strip.y, btn, strip.height);
            self.next_rect = Rect::new(strip.right() - trail - btn, strip.y, btn, strip.height);
        }
    }

    fn clamp_scroll(&mut self, tabs_area: Rect) {
        let total = self.tab_bar.total_tabs_main_size();
        let available = if self.orientation.is_vertical() { tabs_area.height } else { tabs_area.width };
        let max_scroll = (total - available).max(0.0);
        let offset = self.tab_bar.scroll_offset().clamp(0.0, max_scroll);
        self.tab_bar.set_scroll_offset(offset);
    }

    fn ensure_scroll_bounds(&mut self, tabs_area: Rect) {
        let total = self.tab_bar.total_tabs_main_size();
        let available = if self.orientation.is_vertical() { tabs_area.height } else { tabs_area.width };
        let max_scroll = (total - available).max(0.0);
        let mut offset = self.tab_bar.scroll_offset().clamp(0.0, max_scroll);

        // Ensure selected tab visible.
        let mut start = 0.0f32;
        let selected = self.tab_bar.selected();
        for i in 0..self.tab_bar.titles().len() {
            let size = self.tab_bar.tab_main_size(i);
            let end = start + size;
            if i == selected {
                if start < offset {
                    offset = start;
                } else if end > offset + available {
                    offset = (end - available).max(0.0);
                }
                break;
            }
            start = end;
        }
        offset = offset.clamp(0.0, max_scroll);
        self.tab_bar.set_scroll_offset(offset);
    }

    fn scroll_by(&mut self, delta: f32, tabs_area: Rect) {
        let total = self.tab_bar.total_tabs_main_size();
        let available = if self.orientation.is_vertical() { tabs_area.height } else { tabs_area.width };
        let max_scroll = (total - available).max(0.0);
        let offset = (self.tab_bar.scroll_offset() + delta).clamp(0.0, max_scroll);
        self.tab_bar.set_scroll_offset(offset);
    }

    /// Keeps the stack in sync with the tab bar and reports the change.
    fn sync_selection(&mut self, previous: usize, ctx: &mut EventCtx) {
        let current = self.tab_bar.selected();
        if current == previous {
            return;
        }
        self.stack.set_current(current);
        if let Some(callback) = self.on_change.as_mut() {
            callback(current, ctx);
        }
        ctx.invalidate();
    }
}

fn event_position(event: &Event) -> Option<Point> {
    match event {
        Event::MouseDown { position, .. }
        | Event::MouseUp { position, .. }
        | Event::CursorMoved { position }
        | Event::MouseWheel { position, .. } => Some(*position),
        _ => None,
    }
}

impl Widget for TabWidget {
    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Expanding)
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let mut strip = self.tab_bar.measure(ctx, Size::ZERO);
        let rotated = self.orientation.is_rotated();
        let thickness = if self.orientation.is_vertical() { strip.width } else { strip.height };
        let lead = Self::measure_strip_widget(&mut self.leading_widget, ctx, rotated, thickness);
        let trail = Self::measure_strip_widget(&mut self.trailing_widget, ctx, rotated, thickness);
        self.leading_size = lead;
        self.trailing_size = trail;
        // Minimum strip main size is the size of the first tab, plus room for
        // overflow nav buttons when there is more than one tab.
        let nav_btn = if self.orientation.is_vertical() { strip.width.min(28.0).max(20.0) } else { strip.height.min(28.0).max(20.0) };
        let first = if self.tab_bar.titles().is_empty() {
            TAB_HEIGHT
        } else {
            self.tab_bar.tab_main_size(0)
        };
        let min_main = if self.tab_bar.titles().len() > 1 { first + nav_btn * 2.0 } else { first };
        if self.orientation.is_vertical() {
            strip.height = min_main + lead.height + trail.height;
            strip.width = strip.width.max(lead.width).max(trail.width);
        } else {
            strip.width = min_main + lead.width + trail.width;
            strip.height = strip.height.max(lead.height).max(trail.height);
        }
        let content = self.stack.min_size(ctx, Size::ZERO);
        if self.orientation.is_vertical() {
            Size::new(
                strip.width + content.width,
                strip.height.max(content.height),
            )
        } else {
            Size::new(
                strip.width.max(content.width),
                strip.height + content.height,
            )
        }
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        let mut strip = self.tab_bar.measure(ctx, available);
        let rotated = self.orientation.is_rotated();
        let thickness = if self.orientation.is_vertical() { strip.width } else { strip.height };
        let lead = Self::measure_strip_widget(&mut self.leading_widget, ctx, rotated, thickness);
        let trail = Self::measure_strip_widget(&mut self.trailing_widget, ctx, rotated, thickness);
        self.leading_size = lead;
        self.trailing_size = trail;
        if self.orientation.is_vertical() {
            strip.height += lead.height + trail.height;
            strip.width = strip.width.max(lead.width).max(trail.width);
        } else {
            strip.width += lead.width + trail.width;
            strip.height = strip.height.max(lead.height).max(trail.height);
        }
        let content_available = if self.orientation.is_vertical() {
            let w = if available.width.is_finite() {
                (available.width - strip.width).max(0.0)
            } else {
                f32::INFINITY
            };
            Size::new(w, available.height)
        } else {
            let h = if available.height.is_finite() {
                (available.height - strip.height).max(0.0)
            } else {
                f32::INFINITY
            };
            Size::new(available.width, h)
        };
        let content = self.stack.measure(ctx, content_available);
        if self.orientation.is_vertical() {
            Size::new(
                strip.width + content.width,
                strip.height.max(content.height),
            )
        } else {
            Size::new(
                strip.width.max(content.width),
                strip.height + content.height,
            )
        }
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        // The tab bar needs the measured titles to lay out the tabs. Measure
        // them here as well: the root widget is arranged without ever being
        // measured, so `measure` may not have run.
        self.tab_bar.measure_titles(&ctx.ui);
        // Ensure leading/trailing sizes are known even when arrange runs without
        // a prior measure pass.
        let rotated = self.orientation.is_rotated();
        let thickness = if self.orientation.is_vertical() { self.tab_bar.measured_strip_size().width } else { self.tab_bar.measured_strip_size().height };
        if self.leading_widget.is_some() && self.leading_size == Size::ZERO {
            let mut mctx = crate::widget::MeasureCtx { ui: ctx.ui.clone(), id: ctx.id(), children: vec![] };
            self.leading_size = Self::measure_strip_widget(&mut self.leading_widget, &mut mctx, rotated, thickness);
        }
        if self.trailing_widget.is_some() && self.trailing_size == Size::ZERO {
            let mut mctx = crate::widget::MeasureCtx { ui: ctx.ui.clone(), id: ctx.id(), children: vec![] };
            self.trailing_size = Self::measure_strip_widget(&mut self.trailing_widget, &mut mctx, rotated, thickness);
        }
        let mut strip_size = self.tab_bar.measured_strip_size();
        let lead = self.leading_size;
        let trail = self.trailing_size;
        if self.orientation.is_vertical() {
            strip_size.height += lead.height + trail.height;
            strip_size.width = strip_size.width.max(lead.width).max(trail.width);
        } else {
            strip_size.width += lead.width + trail.width;
            strip_size.height = strip_size.height.max(lead.height).max(trail.height);
        }

        let strip = self.strip_rect(bounds, strip_size);
        self.arrange_strip_widgets(strip);
        if let Some(w) = self.leading_widget.as_mut() {
            let mut actx = ArrangeCtx { ui: ctx.ui.clone(), id: ctx.id(), children: vec![] };
            w.arrange(&mut actx, self.leading_rect);
        }
        if let Some(w) = self.trailing_widget.as_mut() {
            let mut actx = ArrangeCtx { ui: ctx.ui.clone(), id: ctx.id(), children: vec![] };
            w.arrange(&mut actx, self.trailing_rect);
        }
        // Determine if overflow buttons are needed (match reference logic):
        // show when total tabs don't fit the area left after leading/trailing.
        let total = self.tab_bar.total_tabs_main_size();
        let base_available = if self.orientation.is_vertical() {
            (strip.height - lead.height - trail.height).max(0.0)
        } else {
            (strip.width - lead.width - trail.width).max(0.0)
        };
        let need_scroll = total > base_available + 0.5;
        self.show_scroll_buttons = need_scroll;

        // Layout nav/leading/trailing; ensure selected tab visible when scrolling.
        self.layout_nav_buttons(strip);
        let mut tabs_area = self.tabs_area(strip);
        if need_scroll {
            self.ensure_scroll_bounds(tabs_area);
            // re-layout after clamping (nav visibility is simple: always show both when scrolling)
            self.layout_nav_buttons(strip);
            tabs_area = self.tabs_area(strip);
            self.clamp_scroll(tabs_area);
        } else {
            self.tab_bar.set_scroll_offset(0.0);
        }
        self.tab_bar.layout_tabs(tabs_area);
        let content = self.content_rect(bounds, strip_size);
        self.stack.arrange(ctx, content);

        // The stack clamps itself to the number of pages; keep the tab bar in
        // sync so a tab without a page is not shown as selected.
        let current = self.stack.current_index();
        if self.tab_bar.selected() != current {
            self.tab_bar.set_selected(current);
        }
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        // Approximate strip size from current layout; tab_rects are already laid out.
        let mut strip_size = if let Some(first) = self.tab_bar.tab_rect(0) {
            // compute from laid out tabs + leading/trailing
            let lead = self.leading_size;
            let trail = self.trailing_size;
            if self.orientation.is_vertical() {
                let w = first.width.max(lead.width).max(trail.width);
                let h = ctx.bounds.height;
                Size::new(w, h)
            } else {
                let h = first.height.max(lead.height).max(trail.height);
                let w = ctx.bounds.width;
                Size::new(w, h)
            }
        } else if self.orientation.is_vertical() {
            Size::new(100.0, ctx.bounds.height)
        } else {
            Size::new(ctx.bounds.width, TAB_HEIGHT)
        };
        // Better: use measured sizes when available.
        if self.leading_widget.is_some() || self.trailing_widget.is_some() {
            let mut s = self.tab_bar.measured_strip_size();
            let lead = self.leading_size;
            let trail = self.trailing_size;
            if self.orientation.is_vertical() {
                s.height += lead.height + trail.height;
                s.width = s.width.max(lead.width).max(trail.width);
            } else {
                s.width += lead.width + trail.width;
                s.height = s.height.max(lead.height).max(trail.height);
            }
            strip_size = s;
        }

        let content = self.content_rect(ctx.bounds, strip_size);
        // Tab content sits on the window background; it has no separate panel.
        theme.draw_container_background(ctx.rasterizer, content, theme.tab_content_background());

        let strip = self.strip_rect(ctx.bounds, strip_size);
        // Fill the whole strip so unused tab-strip area doesn't show through as
        // a margin (important for vertical tabs that don't fill the full height).
        theme.draw_container_background(ctx.rasterizer, strip, theme.tab_background());

        if let Some(w) = self.leading_widget.as_ref() {
            let mut c = PaintCtx {
                rasterizer: &mut *ctx.rasterizer,
                ui: ctx.ui,
                theme: ctx.theme.clone(),
                bounds: self.leading_rect,
                state: self.leading_state,
            };
            w.paint(&mut c);
        }
        if let Some(w) = self.trailing_widget.as_ref() {
            let mut c = PaintCtx {
                rasterizer: &mut *ctx.rasterizer,
                ui: ctx.ui,
                theme: ctx.theme.clone(),
                bounds: self.trailing_rect,
                state: self.trailing_state,
            };
            w.paint(&mut c);
        }

        // Nav buttons
        if self.show_scroll_buttons {
            let paint_nav = |r: &mut dyn crate::TextRasterizer, rect: Rect, state: WidgetState, text: &str, ui: &crate::Ui, theme: &std::rc::Rc<dyn crate::Theme>| {
                let font = crate::FontSpec::new(theme.font_size());
                let text_size = ui.measure_text(text, &font);
                let spec = crate::theme::ButtonSpec {
                    text,
                    text_size,
                    font,
                    enabled: true,
                    focused: false,
                    hovered: state.is_hovered(),
                    pressed: state.is_pressed(),
                    checked: false,
                    primary: false,
                };
                theme.draw_button(r, rect, &spec);
            };
            let prev_text = if self.orientation.is_vertical() { "^" } else { "<" };
            let next_text = if self.orientation.is_vertical() { "v" } else { ">" };
            paint_nav(&mut *ctx.rasterizer, self.prev_rect, self.prev_state, prev_text, ctx.ui, &ctx.theme);
            paint_nav(&mut *ctx.rasterizer, self.next_rect, self.next_state, next_text, ctx.ui, &ctx.theme);
        }

        let tabs_area = self.tabs_area(strip);
        // Clip tab painting to the tabs area so overflowed tabs don't draw over
        // leading/trailing/nav widgets or outside the strip.
        let mut strip_ctx = PaintCtx {
            rasterizer: &mut *ctx.rasterizer,
            ui: ctx.ui,
            theme: ctx.theme.clone(),
            bounds: tabs_area,
            state: ctx.state,
        };
        // Simple manual clip by only painting tabs (tabbar already filters by bounds) and
        // relying on bounds passed as clip rect surrogate: draw_tabs uses bounds? no.
        // So we just keep bounds=tabs_area (used by tabbar for visibility) and paint.
        self.tab_bar.paint(&mut strip_ctx);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }

        let mut strip_size = if let Some(first) = self.tab_bar.tab_rect(0) {
            let lead = self.leading_size;
            let trail = self.trailing_size;
            if self.orientation.is_vertical() {
                let w = first.width.max(lead.width).max(trail.width);
                Size::new(w, ctx.bounds.height)
            } else {
                let h = first.height.max(lead.height).max(trail.height);
                Size::new(ctx.bounds.width, h)
            }
        } else if self.orientation.is_vertical() {
            Size::new(100.0, ctx.bounds.height)
        } else {
            Size::new(ctx.bounds.width, TAB_HEIGHT)
        };
        if self.leading_widget.is_some() || self.trailing_widget.is_some() {
            let mut s = self.tab_bar.measured_strip_size();
            let lead = self.leading_size;
            let trail = self.trailing_size;
            if self.orientation.is_vertical() {
                s.height += lead.height + trail.height;
                s.width = s.width.max(lead.width).max(trail.width);
            } else {
                s.width += lead.width + trail.width;
                s.height = s.height.max(lead.height).max(trail.height);
            }
            strip_size = s;
        }

        let strip = self.strip_rect(ctx.bounds, strip_size);

        // Dispatch to leading/trailing widgets first when the event targets them.
        let pos = event_position(event);

        // Update hover/press state for leading/trailing independently.
        let update_state = |state: &mut WidgetState, rect: Rect, event: &Event, pos: Option<Point>| -> bool {
            match event {
                Event::CursorMoved { .. } => {
                    let hovered = pos.map(|p| rect.contains(p)).unwrap_or(false);
                    let new_interaction = match (state.interaction, hovered) {
                        (ButtonState::ClickedInside, true) => ButtonState::ClickedInside,
                        (ButtonState::ClickedOutside, true) => ButtonState::ClickedInside,
                        (ButtonState::ClickedInside, false) => ButtonState::ClickedOutside,
                        (ButtonState::ClickedOutside, false) => ButtonState::ClickedOutside,
                        (_, true) => ButtonState::Hovered,
                        (_, false) => ButtonState::Normal,
                    };
                    if new_interaction != state.interaction {
                        state.interaction = new_interaction;
                        return true;
                    }
                    false
                }
                Event::MouseDown { button: crate::MouseButton::Left, .. } => {
                    if pos.map(|p| rect.contains(p)).unwrap_or(false) {
                        state.interaction = ButtonState::ClickedInside;
                        return true;
                    }
                    false
                }
                Event::MouseUp { button: crate::MouseButton::Left, .. } => {
                    if matches!(state.interaction, ButtonState::ClickedInside | ButtonState::ClickedOutside) {
                        let hovered = pos.map(|p| rect.contains(p)).unwrap_or(false);
                        state.interaction = if hovered { ButtonState::Hovered } else { ButtonState::Normal };
                        return true;
                    }
                    false
                }
                _ => false,
            }
        };

        let lead_changed = update_state(&mut self.leading_state, self.leading_rect, event, pos);
        let trail_changed = update_state(&mut self.trailing_state, self.trailing_rect, event, pos);
        let prev_changed = if self.show_scroll_buttons { update_state(&mut self.prev_state, self.prev_rect, event, pos) } else { false };
        let next_changed = if self.show_scroll_buttons { update_state(&mut self.next_state, self.next_rect, event, pos) } else { false };
        if lead_changed || trail_changed || prev_changed || next_changed {
            ctx.invalidate();
        }

        // Handle nav button clicks.
        if self.show_scroll_buttons {
            if let Event::MouseDown { position, button: crate::MouseButton::Left } = event {
                let tabs_area = self.tabs_area(strip);
                let step = if self.orientation.is_vertical() { tabs_area.height * 0.6 } else { tabs_area.width * 0.6 };
                if self.prev_rect.contains(*position) {
                    self.scroll_by(-step.max(40.0), tabs_area);
                    let tabs_area = self.tabs_area(strip);
                    self.tab_bar.layout_tabs(tabs_area);
                    ctx.invalidate();
                    return true;
                }
                if self.next_rect.contains(*position) {
                    self.scroll_by(step.max(40.0), tabs_area);
                    let tabs_area = self.tabs_area(strip);
                    self.tab_bar.layout_tabs(tabs_area);
                    ctx.invalidate();
                    return true;
                }
            }
        }

        if let (Some(pos), Some(w)) = (pos, self.leading_widget.as_mut()) {
            if self.leading_rect.contains(pos) {
                let mut c = EventCtx { ui: ctx.ui.clone(), id: ctx.id(), bounds: self.leading_rect, state: self.leading_state };
                if w.event(&mut c, event) {
                    ctx.invalidate();
                    return true;
                }
            }
        }
        if let (Some(pos), Some(w)) = (pos, self.trailing_widget.as_mut()) {
            if self.trailing_rect.contains(pos) {
                let mut c = EventCtx { ui: ctx.ui.clone(), id: ctx.id(), bounds: self.trailing_rect, state: self.trailing_state };
                if w.event(&mut c, event) {
                    ctx.invalidate();
                    return true;
                }
            }
        }

        let tabs_area = self.tabs_area(strip);
        let mut strip_ctx = EventCtx {
            ui: ctx.ui.clone(),
            id: ctx.id(),
            bounds: tabs_area,
            state: ctx.state,
        };
        let previous = self.tab_bar.selected();
        let handled = self.tab_bar.event(&mut strip_ctx, event);
        self.sync_selection(previous, ctx);
        handled
    }

    fn focusable(&self) -> bool {
        true
    }

    impl_widget_any!();
}

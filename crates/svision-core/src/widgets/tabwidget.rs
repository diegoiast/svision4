// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{
    JsonName, JsonObject, JsonRead, Value, WidgetLoader, color_to_json, parse_color,
    tab_title_from_json,
};
use crate::{
    ButtonState, Color, DRAG_THRESHOLD, Event, EventCtx, MouseButton, Point, Rect, Size,
    SizePolicy, SizePolicy2D, TypedWidgetHandle, WidgetHandle, WidgetState, impl_widget_any,
    widget::{ArrangeCtx, MeasureCtx, PaintCtx, Widget},
    widgets::{Stack, TAB_HEIGHT, TabBar, TabOrientation},
};

type TabChangeHandler = Box<dyn FnMut(usize, &mut EventCtx)>;
type TabMoveHandler = Box<dyn FnMut(usize, usize, &mut EventCtx)>;
type TabCloseHandler = Box<dyn FnMut(usize, &mut EventCtx) -> bool>;
type TabClickHandler = Box<dyn FnMut(usize, &mut EventCtx)>;

/// A tab press that may become a drag, along the strip's main axis.
#[derive(Clone, Copy, Debug)]
struct TabDrag {
    /// Index of the pressed tab; follows the tab as it is moved.
    tab: usize,
    /// Pointer position the tab's displacement is measured from.
    origin: f32,
    /// Past [`DRAG_THRESHOLD`]: the tab follows the pointer.
    active: bool,
}

// FIXME: add support for alt+{0-9}
// FIXME: add support for icons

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
///
/// Tabs can be reordered by dragging them (see [`TabWidget::movable`]) or
/// from code with [`TypedWidgetHandle::<TabWidget>::move_tab`].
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
    ensure_selected_visible: bool,
    size_policy: SizePolicy2D,
    movable: bool,
    on_move: Option<TabMoveHandler>,
    on_close: Option<TabCloseHandler>,
    on_middle_click: Option<TabClickHandler>,
    /// Tab the middle button went down on, waiting for its release.
    middle_pressed: Option<usize>,
    drag: Option<TabDrag>,
}

impl TabWidget {
    /// Made from Export to JSON ([`crate::json`]): its tabs' titles and
    /// settings; the loader adds the pages, its children.
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let tabs = json
            .get_array("tabs")
            .map(Vec::as_slice)
            .unwrap_or_default();
        let titles = tabs.iter().map(tab_title_from_json);
        let mut widget = Self::new(titles.collect::<Vec<_>>());
        if let Some(closable) = json.get_bool("closable") {
            widget.set_closable(closable);
        }
        for (index, tab) in tabs.iter().enumerate() {
            if let Some(closable) = tab.get("closable").and_then(Value::as_bool) {
                widget.set_tab_closable(index, closable);
            }
            if let Some(color) = tab.get("background").and_then(Value::as_str) {
                widget.set_tab_background(index, parse_color(color));
            }
            if let Some(text) = tab.get("tooltip").and_then(Value::as_str) {
                widget.set_tab_tooltip(index, Some(text.to_string()));
            }
            if let Some(draw) = tab.get("page_background").and_then(Value::as_bool) {
                widget.set_draw_page_background(index, draw);
            }
        }
        if let Some(movable) = json.get_bool("movable") {
            widget.set_movable(movable);
        }
        if let Some(orientation) = json.get_name("orientation") {
            widget.set_orientation(orientation);
        }
        if let Some(selected) = json.get_usize("selected") {
            widget.set_selected(selected);
        }
        widget
    }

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
            ensure_selected_visible: true,
            size_policy: SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Expanding),
            movable: true,
            on_move: None,
            on_close: None,
            on_middle_click: None,
            middle_pressed: None,
            drag: None,
        }
    }

    /// Gives the tab at `index` its own background color.
    pub fn with_tab_background(mut self, index: usize, color: Color) -> Self {
        self.tab_bar.set_tab_background(index, Some(color));
        self
    }

    /// Gives a tab its own background color, or back the theme's with `None`.
    /// Returns `false` if there is no such tab.
    pub fn set_tab_background(&mut self, index: usize, color: Option<Color>) -> bool {
        self.tab_bar.set_tab_background(index, color)
    }

    /// The background color of a tab, if it has its own.
    pub fn tab_background(&self, index: usize) -> Option<Color> {
        self.tab_bar.tab_background(index)
    }

    /// Gives a tab a tooltip, shown while the pointer rests on it, or none
    /// with `None`. Returns `false` if there is no such tab.
    pub fn set_tab_tooltip(&mut self, index: usize, text: Option<String>) -> bool {
        self.tab_bar.set_tab_tooltip(index, text)
    }

    /// The tooltip of a tab, if it has one.
    pub fn tab_tooltip(&self, index: usize) -> Option<String> {
        self.tab_bar.tab_tooltip(index)
    }

    /// Gives a tab a tooltip (see [`set_tab_tooltip`](Self::set_tab_tooltip)).
    pub fn with_tab_tooltip(mut self, index: usize, text: impl Into<String>) -> Self {
        self.tab_bar.set_tab_tooltip(index, Some(text.into()));
        self
    }

    /// Whether the page of the tab at `index` is filled with the theme's
    /// background before it is painted. On by default; turn it off for a
    /// page whose widgets cover it, such as an image or a document view:
    /// filling a large page costs milliseconds each frame. Uncovered parts
    /// then show the window's background, which most themes paint the same.
    /// The setting moves with the tab.
    pub fn draw_page_background(mut self, index: usize, draw: bool) -> Self {
        self.tab_bar.set_page_background(index, draw);
        self
    }

    /// As [`TabWidget::draw_page_background`]. Returns `false` if there is
    /// no such tab.
    pub fn set_draw_page_background(&mut self, index: usize, draw: bool) -> bool {
        self.tab_bar.set_page_background(index, draw)
    }

    /// Whether the page of the tab at `index` gets the background.
    pub fn draws_page_background(&self, index: usize) -> bool {
        self.tab_bar.page_background(index)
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
        self.stack.set_current(self.tab_bar.selected());
        self.ensure_selected_visible = true;
    }

    /// The title of one tab.
    pub fn tab_title(&self, index: usize) -> Option<&str> {
        self.tab_bar.tab_title(index)
    }

    /// Renames one tab. Returns `false` if there is no such tab.
    pub fn set_tab_title(&mut self, index: usize, title: impl Into<String>) -> bool {
        self.tab_bar.set_tab_title(index, title)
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
            self.ensure_selected_visible = true;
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

    /// Whether the user can reorder tabs by dragging them. On by default.
    pub fn movable(mut self, movable: bool) -> Self {
        self.movable = movable;
        self
    }

    pub fn set_movable(&mut self, movable: bool) {
        self.movable = movable;
        if !movable {
            self.drag = None;
            self.tab_bar.set_drag(None);
        }
    }

    pub fn is_movable(&self) -> bool {
        self.movable
    }

    /// Callback fired when the user drags a tab to another place, with the
    /// tab's old and new index. A long drag fires it once per step.
    pub fn on_tab_moved<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize, usize, &mut EventCtx) + 'static,
    {
        self.on_move = Some(Box::new(callback));
        self
    }

    /// Sets or replaces the callback fired when the user drags a tab.
    pub fn set_on_tab_moved<F>(&mut self, callback: F)
    where
        F: FnMut(usize, usize, &mut EventCtx) + 'static,
    {
        self.on_move = Some(Box::new(callback));
    }

    /// Gives every tab a close button ("x"). Off by default. Clicking it
    /// closes the tab, unless [`TabWidget::on_tab_close`] says otherwise.
    pub fn closable(mut self, closable: bool) -> Self {
        self.tab_bar.set_closable(closable);
        self
    }

    pub fn set_closable(&mut self, closable: bool) {
        self.tab_bar.set_closable(closable);
    }

    pub fn is_closable(&self) -> bool {
        self.tab_bar.is_closable()
    }

    /// Lets one tab opt out of (or back into) its close button, for when the
    /// tab widget is closable. Returns `false` if there is no such tab.
    pub fn set_tab_closable(&mut self, index: usize, closable: bool) -> bool {
        self.tab_bar.set_tab_closable(index, closable)
    }

    /// Whether a tab shows a close button.
    pub fn is_tab_closable(&self, index: usize) -> bool {
        self.tab_bar.is_tab_closable(index)
    }

    /// The close button of a tab, if it has one and has been laid out.
    pub fn close_rect(&self, index: usize) -> Option<Rect> {
        self.tab_bar.close_rect(index)
    }

    /// Callback fired when the user clicks a tab's close button, with the
    /// tab's index. Return `true` to close the tab, `false` to keep it (e.g.
    /// to ask about unsaved changes first). Without a callback the tab
    /// closes.
    pub fn on_tab_close<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize, &mut EventCtx) -> bool + 'static,
    {
        self.on_close = Some(Box::new(callback));
        self
    }

    /// Sets or replaces the callback fired when a tab's close button is
    /// clicked.
    pub fn set_on_tab_close<F>(&mut self, callback: F)
    where
        F: FnMut(usize, &mut EventCtx) -> bool + 'static,
    {
        self.on_close = Some(Box::new(callback));
    }

    /// Callback fired when a tab is middle-clicked: the middle button is
    /// pressed and released on the same tab. Commonly used to close it; the
    /// tab widget is busy handling the click, so do that with
    /// [`Ui::defer`](crate::Ui::defer).
    pub fn on_tab_middle_click<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize, &mut EventCtx) + 'static,
    {
        self.on_middle_click = Some(Box::new(callback));
        self
    }

    /// Sets or replaces the callback fired when a tab is middle-clicked.
    pub fn set_on_tab_middle_click<F>(&mut self, callback: F)
    where
        F: FnMut(usize, &mut EventCtx) + 'static,
    {
        self.on_middle_click = Some(Box::new(callback));
    }

    /// Asks to close a tab and, if allowed, closes it once the event is done
    /// (this widget is out of the tree while it handles the event).
    fn request_close(&mut self, index: usize, ctx: &mut EventCtx) {
        let allowed = match self.on_close.as_mut() {
            Some(callback) => callback(index, ctx),
            None => true,
        };
        if !allowed {
            return;
        }
        // Follow the page, not the index, in case tabs move before it runs.
        let Some(page) = ctx.handle().children().get(index).map(|page| page.id()) else {
            return;
        };
        let tabs = ctx.handle();
        ctx.ui().defer(move |_| {
            let Some(tabs) = tabs.cast::<TabWidget>() else {
                return;
            };
            if let Some(index) = tabs.children().iter().position(|child| child.id() == page) {
                tabs.remove_tab(index);
            }
        });
    }

    fn insert_tab_title(&mut self, index: usize, title: &str) -> usize {
        let index = self.tab_bar.insert_tab(index, title);
        self.middle_pressed = None;
        self.stack.set_current(self.tab_bar.selected());
        self.drag = None;
        index
    }

    fn remove_tab_title(&mut self, index: usize) -> bool {
        if !self.tab_bar.remove_tab(index) {
            return false;
        }
        self.middle_pressed = None;
        self.stack.set_current(self.tab_bar.selected());
        self.ensure_selected_visible = true;
        self.drag = None;
        true
    }

    /// Moves the title and keeps the stack on the selected tab. The pages are
    /// children in the widget tree and are moved by the caller.
    fn move_tab_title(&mut self, from: usize, to: usize) -> bool {
        if !self.tab_bar.move_tab(from, to) {
            return false;
        }
        self.middle_pressed = None;
        self.stack.set_current(self.tab_bar.selected());
        true
    }

    pub fn orientation(mut self, orientation: TabOrientation) -> Self {
        self.orientation = orientation;
        self.tab_bar.set_orientation(orientation);
        self.ensure_selected_visible = true;
        self
    }

    pub fn set_orientation(&mut self, orientation: TabOrientation) {
        self.orientation = orientation;
        self.tab_bar.set_orientation(orientation);
        self.tab_bar.set_scroll_offset(0.0);
        self.ensure_selected_visible = true;
    }

    pub fn orientation_value(&self) -> TabOrientation {
        self.orientation
    }

    /// Sets how the tab widget grows in its parent layout. The default
    /// expands both ways; use [`SizePolicy::Preferred`] on an axis to keep
    /// the tab widget at its preferred size there and leave the extra space
    /// to its siblings.
    pub fn with_size_policy(mut self, policy: SizePolicy2D) -> Self {
        self.size_policy = policy;
        self
    }

    pub fn set_size_policy(&mut self, policy: SizePolicy2D) {
        self.size_policy = policy;
    }

    /// Height of the tab strip.
    pub const fn tab_bar_height() -> f32 {
        TAB_HEIGHT
    }

    /// Sets a widget displayed before the tabs in the tab strip.
    ///
    /// Its callbacks get the tab widget's [`EventCtx`]: `ctx.handle()` is the
    /// tab widget. To change the tabs from there (e.g. a "+" button adding
    /// one), use [`Ui::defer`](crate::Ui::defer), since the tab widget is busy
    /// handling the event.
    pub fn leading<W: Widget + 'static>(mut self, widget: W) -> Self {
        self.leading_widget = Some(Box::new(widget));
        self
    }

    /// Sets a widget displayed after the tabs in the tab strip. See
    /// [`TabWidget::leading`] for changing the tabs from its callbacks.
    pub fn trailing<W: Widget + 'static>(mut self, widget: W) -> Self {
        self.trailing_widget = Some(Box::new(widget));
        self
    }

    /// Sets or replaces the leading strip widget.
    pub fn set_leading<W: Widget + 'static>(&mut self, widget: W) {
        self.leading_widget = Some(Box::new(widget));
        self.leading_size = Size::ZERO;
        self.leading_state = WidgetState::default();
    }

    /// Sets or replaces the trailing strip widget.
    pub fn set_trailing<W: Widget + 'static>(&mut self, widget: W) {
        self.trailing_widget = Some(Box::new(widget));
        self.trailing_size = Size::ZERO;
        self.trailing_state = WidgetState::default();
    }

    pub fn clear_leading(&mut self) {
        self.leading_widget = None;
        self.leading_rect = Rect::ZERO;
        self.leading_size = Size::ZERO;
        self.leading_state = WidgetState::default();
    }

    pub fn clear_trailing(&mut self) {
        self.trailing_widget = None;
        self.trailing_rect = Rect::ZERO;
        self.trailing_size = Size::ZERO;
        self.trailing_state = WidgetState::default();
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

    fn measure_strip_widget(
        widget: &mut Option<Box<dyn Widget>>,
        ctx: &mut MeasureCtx,
        rotated: bool,
        strip_thickness: f32,
    ) -> Size {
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

    fn computed_strip_size(&self) -> Size {
        let mut strip = self.tab_bar.measured_strip_size();
        let lead = self.leading_size;
        let trail = self.trailing_size;
        if self.orientation.is_vertical() {
            strip.height += lead.height + trail.height;
            strip.width = strip.width.max(lead.width).max(trail.width);
        } else {
            strip.width += lead.width + trail.width;
            strip.height = strip.height.max(lead.height).max(trail.height);
        }
        strip
    }

    /// Main-axis size the strip needs: the leading/trailing widgets and the
    /// two overflow buttons. The tabs themselves scroll, so they never add to
    /// the size the tab widget asks its parent for.
    fn min_strip_main_size(&self, tab_strip: Size, lead: Size, trail: Size) -> f32 {
        let thickness = if self.orientation.is_vertical() {
            tab_strip.width
        } else {
            tab_strip.height
        };
        let nav = if self.tab_bar.titles().is_empty() {
            0.0
        } else {
            thickness.min(28.0) * 2.0
        };
        if self.orientation.is_vertical() {
            nav + lead.height + trail.height
        } else {
            nav + lead.width + trail.width
        }
    }

    fn arrange_strip_widgets(&mut self, strip: Rect) {
        let vertical = self.orientation.is_vertical();
        let rotated = self.orientation.is_rotated();
        self.leading_rect = Rect::ZERO;
        self.trailing_rect = Rect::ZERO;

        let main_len = if vertical { strip.height } else { strip.width };
        let mut lead_len = 0.0f32;

        if self.leading_widget.is_some() {
            let sz = self.leading_size;
            if vertical {
                let h = if rotated {
                    strip.width.min(main_len)
                } else {
                    sz.height.min(main_len)
                };
                lead_len = h.max(0.0);
                self.leading_rect = Rect::new(strip.x, strip.y, strip.width, lead_len);
            } else {
                let w0 = sz.width.min(main_len);
                lead_len = w0.max(0.0);
                self.leading_rect = Rect::new(strip.x, strip.y, lead_len, strip.height);
            }
        }

        if self.trailing_widget.is_some() {
            let remaining = (main_len - lead_len).max(0.0);
            let sz = self.trailing_size;
            if vertical {
                let h = if rotated {
                    strip.width.min(remaining)
                } else {
                    sz.height.min(remaining)
                };
                let h = h.max(0.0);
                self.trailing_rect = Rect::new(strip.x, strip.bottom() - h, strip.width, h);
            } else {
                let w0 = sz.width.min(remaining).max(0.0);
                self.trailing_rect = Rect::new(strip.right() - w0, strip.y, w0, strip.height);
            }
        }
    }

    fn tabs_area(&self, strip: Rect) -> Rect {
        let vertical = self.orientation.is_vertical();
        let lead = if vertical {
            self.leading_rect.height
        } else {
            self.leading_rect.width
        };
        let trail = if vertical {
            self.trailing_rect.height
        } else {
            self.trailing_rect.width
        };
        let prev = if self.show_scroll_buttons {
            if vertical {
                self.prev_rect.height
            } else {
                self.prev_rect.width
            }
        } else {
            0.0
        };
        let next = if self.show_scroll_buttons {
            if vertical {
                self.next_rect.height
            } else {
                self.next_rect.width
            }
        } else {
            0.0
        };
        let start = lead + prev;
        let end = trail + next;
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
        let thickness = if self.orientation.is_vertical() {
            strip.width
        } else {
            strip.height
        };
        thickness.clamp(0.0, 28.0)
    }

    fn layout_nav_buttons(&mut self, strip: Rect) {
        self.prev_rect = Rect::ZERO;
        self.next_rect = Rect::ZERO;
        if !self.show_scroll_buttons {
            return;
        }
        let vertical = self.orientation.is_vertical();
        let lead = if vertical {
            self.leading_rect.height
        } else {
            self.leading_rect.width
        };
        let trail = if vertical {
            self.trailing_rect.height
        } else {
            self.trailing_rect.width
        };
        let main_len = if vertical { strip.height } else { strip.width };
        let remaining = (main_len - lead - trail).max(0.0);
        let btn = self.nav_button_size(strip).min(remaining * 0.5);
        if vertical {
            self.prev_rect = Rect::new(strip.x, strip.y + lead, strip.width, btn);
            self.next_rect = Rect::new(strip.x, strip.bottom() - trail - btn, strip.width, btn);
        } else {
            self.prev_rect = Rect::new(strip.x + lead, strip.y, btn, strip.height);
            self.next_rect = Rect::new(strip.right() - trail - btn, strip.y, btn, strip.height);
        }
    }

    fn max_scroll(&self, tabs_area: Rect) -> f32 {
        let total = self.tab_bar.total_tabs_main_size();
        let available = if self.orientation.is_vertical() {
            tabs_area.height
        } else {
            tabs_area.width
        };
        (total - available).max(0.0)
    }

    fn scroll_caps(&self, tabs_area: Rect) -> (bool, bool) {
        let offset = self.tab_bar.scroll_offset();
        let max_scroll = self.max_scroll(tabs_area);
        (offset > 0.5, offset < max_scroll - 0.5)
    }

    fn scroll_step(&self, tabs_area: Rect) -> f32 {
        let available = if self.orientation.is_vertical() {
            tabs_area.height
        } else {
            tabs_area.width
        };
        (available * 0.6).max(40.0)
    }

    fn clamp_scroll(&mut self, tabs_area: Rect) {
        let max_scroll = self.max_scroll(tabs_area);
        let offset = self.tab_bar.scroll_offset().clamp(0.0, max_scroll);
        self.tab_bar.set_scroll_offset(offset);
    }

    fn ensure_scroll_bounds(&mut self, tabs_area: Rect) {
        let max_scroll = self.max_scroll(tabs_area);
        let available = if self.orientation.is_vertical() {
            tabs_area.height
        } else {
            tabs_area.width
        };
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
        let max_scroll = self.max_scroll(tabs_area);
        let offset = (self.tab_bar.scroll_offset() + delta).clamp(0.0, max_scroll);
        self.tab_bar.set_scroll_offset(offset);
    }

    /// Position along the strip's main axis.
    fn main_axis(&self, point: Point) -> f32 {
        if self.orientation.is_vertical() {
            point.y
        } else {
            point.x
        }
    }

    /// Moves a tab and its page while dragging, and reports it.
    fn drag_move_tab(&mut self, from: usize, to: usize, ctx: &mut EventCtx) {
        if !self.move_tab_title(from, to) {
            return;
        }
        ctx.ui.move_child_id(ctx.id(), from, to);
        if let Some(callback) = self.on_move.as_mut() {
            callback(from, to, ctx);
        }
    }

    /// Follows the pointer during a tab drag (after svision3's
    /// `TabWidget::handle_tab_drag`): the tab moves with the pointer and swaps
    /// with a neighbour once its centre passes the neighbour's middle.
    fn drag_to(&mut self, mouse: f32, tabs_area: Rect, ctx: &mut EventCtx) {
        let Some(mut drag) = self.drag else {
            return;
        };
        let mut offset = mouse - drag.origin;
        if !drag.active {
            if offset.abs() < DRAG_THRESHOLD {
                return;
            }
            drag.active = true;
            // Move the origin to where the threshold was crossed, so the tab
            // follows the pointer 1:1 instead of jumping the whole threshold.
            drag.origin += DRAG_THRESHOLD.copysign(offset);
            offset = mouse - drag.origin;
        }

        let vertical = self.orientation.is_vertical();
        let (area_start, area_end) = if vertical {
            (tabs_area.y, tabs_area.bottom())
        } else {
            (tabs_area.x, tabs_area.right())
        };

        // Scroll when the pointer nears an end of an overflowing strip.
        if self.show_scroll_buttons {
            let speed = if mouse < area_start + 20.0 {
                -5.0
            } else if mouse > area_end - 20.0 {
                5.0
            } else {
                0.0
            };
            if speed != 0.0 {
                let before = self.tab_bar.scroll_offset();
                self.scroll_by(speed, tabs_area);
                drag.origin -= self.tab_bar.scroll_offset() - before;
                offset = mouse - drag.origin;
            }
        }

        let count = self.tab_bar.titles().len();
        loop {
            let tab = drag.tab;
            let start = area_start - self.tab_bar.scroll_offset()
                + (0..tab).map(|i| self.tab_bar.tab_main_size(i)).sum::<f32>();
            let size = self.tab_bar.tab_main_size(tab);
            let center = start + size / 2.0 + offset;
            if tab > 0 {
                let prev = self.tab_bar.tab_main_size(tab - 1);
                if center < start - prev / 2.0 {
                    self.drag_move_tab(tab, tab - 1, ctx);
                    drag.tab = tab - 1;
                    drag.origin -= prev;
                    offset = mouse - drag.origin;
                    continue;
                }
            }
            if tab + 1 < count {
                let next = self.tab_bar.tab_main_size(tab + 1);
                if center > start + size + next / 2.0 {
                    self.drag_move_tab(tab, tab + 1, ctx);
                    drag.tab = tab + 1;
                    drag.origin += next;
                    offset = mouse - drag.origin;
                    continue;
                }
            }
            break;
        }

        self.drag = Some(drag);
        self.tab_bar.set_drag(Some((drag.tab, offset)));
        self.tab_bar.layout_tabs_in(tabs_area, true);
        ctx.invalidate();
    }

    fn end_drag(&mut self, tabs_area: Rect, ctx: &mut EventCtx) {
        if let Some(drag) = self.drag.take()
            && drag.active
        {
            self.tab_bar.set_drag(None);
            self.tab_bar.layout_tabs_in(tabs_area, true);
            ctx.invalidate();
        }
    }

    /// Keeps the stack in sync with the tab bar and reports the change.
    fn sync_selection(&mut self, previous: usize, tabs_area: Rect, ctx: &mut EventCtx) {
        let current = self.tab_bar.selected();
        if current == previous {
            return;
        }
        self.stack.set_current(current);
        self.ensure_selected_visible = true;
        if self.show_scroll_buttons {
            self.ensure_scroll_bounds(tabs_area);
            self.tab_bar.layout_tabs_in(tabs_area, true);
        }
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

fn next_pointer_interaction(current: ButtonState, inside: bool) -> ButtonState {
    match (current, inside) {
        (ButtonState::ClickedInside | ButtonState::ClickedOutside, true) => {
            ButtonState::ClickedInside
        }
        (ButtonState::ClickedInside | ButtonState::ClickedOutside, false) => {
            ButtonState::ClickedOutside
        }
        (_, true) => ButtonState::Hovered,
        (_, false) => ButtonState::Normal,
    }
}

/// Updates hover/press interaction state for an overflow navigation button.
fn update_nav_state(
    state: &mut WidgetState,
    rect: Rect,
    enabled: bool,
    event: &Event,
    pos: Option<Point>,
) -> bool {
    if !enabled {
        if state.interaction != ButtonState::Normal {
            state.interaction = ButtonState::Normal;
            return true;
        }
        return false;
    }
    let inside = pos.map(|p| rect.contains(p)).unwrap_or(false);
    match event {
        Event::CursorMoved { .. } => {
            let next = next_pointer_interaction(state.interaction, inside);
            if next != state.interaction {
                state.interaction = next;
                return true;
            }
            false
        }
        Event::MouseUp {
            button: MouseButton::Left,
            ..
        } if matches!(
            state.interaction,
            ButtonState::ClickedInside | ButtonState::ClickedOutside
        ) =>
        {
            state.interaction = if inside {
                ButtonState::Hovered
            } else {
                ButtonState::Normal
            };
            true
        }
        _ => false,
    }
}

/// Dispatches pointer events to a leading/trailing strip widget while keeping
/// its press/hover state in sync with `Button`/`Checkbox` expectations.
fn dispatch_strip_widget(
    widget: &mut Option<Box<dyn Widget>>,
    state: &mut WidgetState,
    rect: Rect,
    ctx: &mut EventCtx,
    event: &Event,
    pos: Option<Point>,
) -> bool {
    let Some(w) = widget.as_mut() else {
        return false;
    };
    let inside = pos.map(|p| rect.contains(p)).unwrap_or(false);
    let pressed = matches!(
        state.interaction,
        ButtonState::ClickedInside | ButtonState::ClickedOutside
    );

    match event {
        Event::CursorMoved { .. } => {
            let next = next_pointer_interaction(state.interaction, inside);
            if next != state.interaction {
                state.interaction = next;
                ctx.invalidate();
            }
            if inside || pressed {
                let mut c = EventCtx {
                    ui: ctx.ui.clone(),
                    id: ctx.id(),
                    bounds: rect,
                    state: *state,
                };
                if w.event(&mut c, event) {
                    ctx.invalidate();
                }
            }
            false
        }
        Event::MouseDown {
            button: MouseButton::Left,
            ..
        } if inside => {
            let mut c = EventCtx {
                ui: ctx.ui.clone(),
                id: ctx.id(),
                bounds: rect,
                state: *state,
            };
            let handled = w.event(&mut c, event);
            state.interaction = ButtonState::ClickedInside;
            ctx.invalidate();
            handled || inside
        }
        Event::MouseUp {
            button: MouseButton::Left,
            ..
        } if inside || pressed => {
            // Deliver before resetting ClickedInside so child buttons fire on_click.
            let mut c = EventCtx {
                ui: ctx.ui.clone(),
                id: ctx.id(),
                bounds: rect,
                state: *state,
            };
            let handled = w.event(&mut c, event);
            state.interaction = if inside {
                ButtonState::Hovered
            } else {
                ButtonState::Normal
            };
            ctx.invalidate();
            handled
        }
        _ => false,
    }
}

impl Widget for TabWidget {
    /// The tooltip of the tab under the pointer, if it has one.
    fn tooltip(&self) -> Option<String> {
        self.tab_bar.tooltip()
    }

    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        let tabs: Vec<Value> = (0..self.titles().len())
            .map(|index| {
                let mut tab = JsonObject::new();
                let title = self.tab_title(index).unwrap_or_default();
                tab.insert("title".into(), title.into());
                tab.insert("closable".into(), self.is_tab_closable(index).into());
                if let Some(color) = self.tab_background(index) {
                    tab.insert("background".into(), color_to_json(color));
                }
                if let Some(text) = self.tab_tooltip(index) {
                    tab.insert("tooltip".into(), text.into());
                }
                let page_background = self.draws_page_background(index);
                tab.insert("page_background".into(), page_background.into());
                Value::Object(tab)
            })
            .collect();
        json.insert("tabs".into(), tabs.into());
        json.insert("selected".into(), self.selected().into());
        json.insert("closable".into(), self.is_closable().into());
        json.insert("movable".into(), self.movable.into());
        let orientation = self.orientation.json_name();
        json.insert("orientation".into(), orientation.into());
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        self.size_policy
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let mut strip = self.tab_bar.measure(ctx, Size::ZERO);
        let rotated = self.orientation.is_rotated();
        let thickness = if self.orientation.is_vertical() {
            strip.width
        } else {
            strip.height
        };
        let lead = Self::measure_strip_widget(&mut self.leading_widget, ctx, rotated, thickness);
        let trail = Self::measure_strip_widget(&mut self.trailing_widget, ctx, rotated, thickness);
        self.leading_size = lead;
        self.trailing_size = trail;
        let min_main = self.min_strip_main_size(strip, lead, trail);
        if self.orientation.is_vertical() {
            strip.height = min_main;
            strip.width = strip.width.max(lead.width).max(trail.width);
        } else {
            strip.width = min_main;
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
        let thickness = if self.orientation.is_vertical() {
            strip.width
        } else {
            strip.height
        };
        let lead = Self::measure_strip_widget(&mut self.leading_widget, ctx, rotated, thickness);
        let trail = Self::measure_strip_widget(&mut self.trailing_widget, ctx, rotated, thickness);
        self.leading_size = lead;
        self.trailing_size = trail;
        // Like the minimum, the preferred strip length leaves the tabs out:
        // they scroll when the strip is short, so the page content decides.
        let main = self.min_strip_main_size(strip, lead, trail);
        if self.orientation.is_vertical() {
            strip.height = main;
            strip.width = strip.width.max(lead.width).max(trail.width);
        } else {
            strip.width = main;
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
        let rotated = self.orientation.is_rotated();
        let tab_strip = self.tab_bar.measured_strip_size();
        let thickness = if self.orientation.is_vertical() {
            tab_strip.width
        } else {
            tab_strip.height
        };
        let mut mctx = crate::widget::MeasureCtx {
            ui: ctx.ui.clone(),
            id: ctx.id(),
            children: vec![],
        };
        self.leading_size =
            Self::measure_strip_widget(&mut self.leading_widget, &mut mctx, rotated, thickness);
        self.trailing_size =
            Self::measure_strip_widget(&mut self.trailing_widget, &mut mctx, rotated, thickness);

        let strip_size = self.computed_strip_size();

        let strip = self.strip_rect(bounds, strip_size);
        self.arrange_strip_widgets(strip);
        if let Some(w) = self.leading_widget.as_mut() {
            let mut actx = ArrangeCtx {
                ui: ctx.ui.clone(),
                id: ctx.id(),
                children: vec![],
            };
            w.arrange(&mut actx, self.leading_rect);
        }
        if let Some(w) = self.trailing_widget.as_mut() {
            let mut actx = ArrangeCtx {
                ui: ctx.ui.clone(),
                id: ctx.id(),
                children: vec![],
            };
            w.arrange(&mut actx, self.trailing_rect);
        }

        // Show overflow scroll buttons when total tabs exceed the strip space left after leading/trailing.
        let total = self.tab_bar.total_tabs_main_size();
        // Use the arranged rects: they may be clamped below the measured sizes.
        let base_available = if self.orientation.is_vertical() {
            (strip.height - self.leading_rect.height - self.trailing_rect.height).max(0.0)
        } else {
            (strip.width - self.leading_rect.width - self.trailing_rect.width).max(0.0)
        };
        let need_scroll = total > base_available + 0.5;
        let overflow_started = need_scroll && !self.show_scroll_buttons;
        self.show_scroll_buttons = need_scroll;

        self.layout_nav_buttons(strip);
        let tabs_area = self.tabs_area(strip);
        if need_scroll {
            if self.ensure_selected_visible || overflow_started {
                self.ensure_scroll_bounds(tabs_area);
                self.ensure_selected_visible = false;
            } else {
                self.clamp_scroll(tabs_area);
            }
        } else {
            self.tab_bar.set_scroll_offset(0.0);
            self.ensure_selected_visible = false;
        }
        self.tab_bar.layout_tabs_in(tabs_area, true);
        let content = self.content_rect(bounds, strip_size);
        self.stack.arrange(ctx, content);

        // The stack clamps itself to the number of pages; keep the tab bar in
        // sync so a tab without a page is not shown as selected.
        let current = self.stack.current_index();
        if self.tab_bar.selected() != current {
            self.tab_bar.set_selected(current);
            if need_scroll {
                self.ensure_scroll_bounds(tabs_area);
                self.tab_bar.layout_tabs_in(tabs_area, true);
            }
        }
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let strip_size = self.computed_strip_size();

        let content = self.content_rect(ctx.bounds, strip_size);
        // Tab content sits on the window background; it has no separate panel.
        if self.tab_bar.page_background(self.tab_bar.selected()) {
            theme.draw_container_background(
                ctx.rasterizer,
                content,
                theme.tab_content_background(),
            );
        }

        let strip = self.strip_rect(ctx.bounds, strip_size);
        // Fill the whole strip so unused tab-strip area doesn't show through as
        // a margin (important for vertical tabs that don't fill the full height).
        theme.draw_container_background(ctx.rasterizer, strip, theme.tab_background());

        let paint_strip_widget = |rasterizer: &mut dyn crate::TextRasterizer,
                                  w: &dyn Widget,
                                  rect: Rect,
                                  state: WidgetState| {
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return;
            }
            let mut ws = state;
            ws.enabled = ctx.state.enabled;
            ws.window_active = ctx.state.window_active;
            rasterizer.push_clip(rect);
            let mut c = PaintCtx {
                rasterizer: &mut *rasterizer,
                ui: ctx.ui,
                theme: ctx.theme.clone(),
                bounds: rect,
                state: ws,
            };
            w.paint(&mut c);
            rasterizer.pop_clip();
        };

        if let Some(w) = self.leading_widget.as_deref() {
            paint_strip_widget(
                &mut *ctx.rasterizer,
                w,
                self.leading_rect,
                self.leading_state,
            );
        }
        if let Some(w) = self.trailing_widget.as_deref() {
            paint_strip_widget(
                &mut *ctx.rasterizer,
                w,
                self.trailing_rect,
                self.trailing_state,
            );
        }

        let tabs_area = self.tabs_area(strip);
        // Nav buttons
        if self.show_scroll_buttons {
            let (can_prev, can_next) = self.scroll_caps(tabs_area);
            let paint_nav = |r: &mut dyn crate::TextRasterizer,
                             rect: Rect,
                             state: WidgetState,
                             enabled: bool,
                             text: &str| {
                if rect.width <= 0.0 || rect.height <= 0.0 {
                    return;
                }
                let font = crate::FontSpec::new(theme.font_size());
                let text_size = ctx.ui.measure_text(text, &font);
                let spec = crate::theme::ButtonSpec {
                    text,
                    mnemonic: None,
                    text_size,
                    font,
                    enabled: ctx.state.enabled && enabled,
                    focused: false,
                    hovered: enabled && state.is_hovered(),
                    pressed: enabled && state.is_pressed(),
                    checked: false,
                    primary: false,
                    flat: false,
                    menu: false,
                    icon: None,
                };
                theme.draw_button(r, rect, &spec);
            };
            let prev_text = if self.orientation.is_vertical() {
                "^"
            } else {
                "<"
            };
            let next_text = if self.orientation.is_vertical() {
                "v"
            } else {
                ">"
            };
            paint_nav(
                &mut *ctx.rasterizer,
                self.prev_rect,
                self.prev_state,
                can_prev,
                prev_text,
            );
            paint_nav(
                &mut *ctx.rasterizer,
                self.next_rect,
                self.next_state,
                can_next,
                next_text,
            );
        }

        if tabs_area.width > 0.0 && tabs_area.height > 0.0 {
            ctx.rasterizer.push_clip(tabs_area);
            let mut strip_ctx = PaintCtx {
                rasterizer: &mut *ctx.rasterizer,
                ui: ctx.ui,
                theme: ctx.theme.clone(),
                bounds: tabs_area,
                state: ctx.state,
            };
            self.tab_bar.paint(&mut strip_ctx);
            ctx.rasterizer.pop_clip();
        }
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }

        let strip_size = self.computed_strip_size();
        let strip = self.strip_rect(ctx.bounds, strip_size);
        let tabs_area = self.tabs_area(strip);
        let pos = event_position(event);

        // The pointer moves on to the page, or leaves the widget: the bar
        // hears of nothing, so it lets go of its hovered tab here (the event
        // goes on to the page).
        let left = match event {
            Event::CursorMoved { position } => !tabs_area.contains(*position),
            Event::CursorLeft => true,
            _ => false,
        };
        if left && self.tab_bar.clear_hover() {
            ctx.invalidate();
        }

        if self.drag.is_some() {
            match event {
                Event::CursorMoved { position } => {
                    self.drag_to(self.main_axis(*position), tabs_area, ctx);
                    return true;
                }
                Event::MouseUp {
                    button: MouseButton::Left,
                    ..
                } => {
                    self.end_drag(tabs_area, ctx);
                    return true;
                }
                _ => {}
            }
        }

        // Middle click: press and release on the same tab. Claiming the press
        // makes the release come back here.
        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Middle,
            } if tabs_area.contains(*position) => {
                self.middle_pressed = self.tab_bar.tab_index_at(*position);
                return self.middle_pressed.is_some();
            }
            Event::MouseUp {
                position,
                button: MouseButton::Middle,
            } => {
                let Some(tab) = self.middle_pressed.take() else {
                    return false;
                };
                let over = tabs_area.contains(*position)
                    && self.tab_bar.tab_index_at(*position) == Some(tab);
                if over && let Some(callback) = self.on_middle_click.as_mut() {
                    callback(tab, ctx);
                }
                return true;
            }
            _ => {}
        }

        if self.show_scroll_buttons {
            let (can_prev, can_next) = self.scroll_caps(tabs_area);
            let prev_changed =
                update_nav_state(&mut self.prev_state, self.prev_rect, can_prev, event, pos);
            let next_changed =
                update_nav_state(&mut self.next_state, self.next_rect, can_next, event, pos);
            if prev_changed || next_changed {
                ctx.invalidate();
            }

            match event {
                Event::MouseDown {
                    position,
                    button: MouseButton::Left,
                } => {
                    let step = self.scroll_step(tabs_area);
                    if self.prev_rect.contains(*position) {
                        if can_prev {
                            self.prev_state.interaction = ButtonState::ClickedInside;
                            self.scroll_by(-step, tabs_area);
                            self.tab_bar.layout_tabs_in(tabs_area, true);
                            ctx.invalidate();
                        }
                        return true;
                    }
                    if self.next_rect.contains(*position) {
                        if can_next {
                            self.next_state.interaction = ButtonState::ClickedInside;
                            self.scroll_by(step, tabs_area);
                            self.tab_bar.layout_tabs_in(tabs_area, true);
                            ctx.invalidate();
                        }
                        return true;
                    }
                }
                Event::MouseWheel {
                    position,
                    delta_x,
                    delta_y,
                } if strip.contains(*position) => {
                    let delta = if self.orientation.is_vertical() {
                        *delta_y
                    } else if delta_x.abs() > delta_y.abs() {
                        *delta_x
                    } else {
                        *delta_y
                    };
                    if delta != 0.0 {
                        self.scroll_by(-delta * 24.0, tabs_area);
                        self.tab_bar.layout_tabs_in(tabs_area, true);
                        ctx.invalidate();
                        return true;
                    }
                }
                _ => {}
            }
        }

        if dispatch_strip_widget(
            &mut self.leading_widget,
            &mut self.leading_state,
            self.leading_rect,
            ctx,
            event,
            pos,
        ) {
            return true;
        }
        if dispatch_strip_widget(
            &mut self.trailing_widget,
            &mut self.trailing_state,
            self.trailing_rect,
            ctx,
            event,
            pos,
        ) {
            return true;
        }

        let mut strip_ctx = EventCtx {
            ui: ctx.ui.clone(),
            id: ctx.id(),
            bounds: tabs_area,
            state: ctx.state,
        };
        // The close button is a button: pressed here, the tab closes on
        // release over the same one; released elsewhere, nothing happens.
        // Claiming the press makes the release come back here.
        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if tabs_area.contains(*position) => {
                if let Some(index) = self.tab_bar.close_index_at(*position) {
                    self.tab_bar.set_pressed_close(Some(index));
                    ctx.invalidate();
                    return true;
                }
            }
            Event::MouseUp {
                position,
                button: MouseButton::Left,
            } => {
                if let Some(index) = self.tab_bar.pressed_close() {
                    self.tab_bar.set_pressed_close(None);
                    ctx.invalidate();
                    let over = tabs_area.contains(*position)
                        && self.tab_bar.close_index_at(*position) == Some(index);
                    if over {
                        self.request_close(index, ctx);
                    }
                    return true;
                }
            }
            _ => {}
        }

        let previous = self.tab_bar.selected();
        let pressed_tab = match event {
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if self.movable && tabs_area.contains(*position) => self
                .tab_bar
                .tab_index_at(*position)
                .map(|tab| (tab, self.main_axis(*position))),
            _ => None,
        };
        let handled = self.tab_bar.event(&mut strip_ctx, event);
        self.sync_selection(previous, tabs_area, ctx);
        if let Some((tab, origin)) = pressed_tab {
            self.drag = Some(TabDrag {
                tab,
                origin,
                active: false,
            });
        }
        handled
    }

    fn focusable(&self) -> bool {
        true
    }

    impl_widget_any!();
}

impl TypedWidgetHandle<TabWidget> {
    /// Appends a tab with `page` as its content and returns the page.
    pub fn add_tab<W: Widget>(&self, title: impl AsRef<str>, page: W) -> WidgetHandle {
        let index = self.children().len();
        self.insert_tab(index, title, page)
    }

    /// Inserts a tab at `index` (clamped to the number of tabs) with `page`
    /// as its content and returns the page. The selected tab stays selected.
    pub fn insert_tab<W: Widget>(
        &self,
        index: usize,
        title: impl AsRef<str>,
        page: W,
    ) -> WidgetHandle {
        let pages = self.children().len();
        let index = index.min(pages);
        self.edit(|tabs: &mut TabWidget| tabs.insert_tab_title(index, title.as_ref()));
        let handle = self.handle();
        let ui = handle.ui();
        let page = ui.add_child(&handle, page);
        ui.move_child(&handle, pages, index);
        self.invalidate();
        page
    }

    /// Removes the tab at `index` and its page. When it was selected, the tab
    /// taking its place is selected. Does not fire the change callback.
    /// Returns `false` if there is no such tab.
    pub fn remove_tab(&self, index: usize) -> bool {
        let Some(page) = self.children().get(index).cloned() else {
            return false;
        };
        if !self.edit(|tabs: &mut TabWidget| tabs.remove_tab_title(index)) {
            return false;
        }
        page.remove();
        self.invalidate();
        true
    }

    /// Moves the tab at `from`, with its page, to `to`, shifting the tabs in
    /// between. The selected tab stays selected. Does not fire the move
    /// callback. Returns `false` if either index is out of range.
    pub fn move_tab(&self, from: usize, to: usize) -> bool {
        let pages = self.children().len();
        if from >= pages || to >= pages {
            return false;
        }
        if !self.edit(|tabs: &mut TabWidget| tabs.move_tab_title(from, to)) {
            return false;
        }
        let handle = self.handle();
        handle.ui().move_child(&handle, from, to);
        self.invalidate();
        true
    }
}
